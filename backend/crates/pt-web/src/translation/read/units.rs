use axum::Json;
use axum::extract::{Extension, Path, Query, State};
use pt_domain::crypto::b64url;
use pt_domain::crypto::b64url_decode;
use pt_store::sqlx::Row;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::auth::AuthSession;
use crate::error::ApiError;
use crate::helpers::{ok_json, ts_string};
use crate::state::AppState;
use crate::translation::common::{
    canonical_target_locale, caps_json, component_project_read, hex_bytes, like_pattern,
    validate_status_filter,
};

const UNIT_PAGE_SIZE: i64 = 50;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListUnitsQuery {
    target_locale: String,
    status: Option<String>,
    search: Option<String>,
    cursor: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct UnitCursor {
    key: String,
    id: Uuid,
}

fn encode_cursor(key: &str, id: Uuid) -> String {
    let raw = serde_json::to_vec(&UnitCursor {
        key: key.to_string(),
        id,
    })
    .unwrap_or_default();
    b64url(&raw)
}

fn decode_cursor(raw: Option<&str>) -> Result<Option<(String, Uuid)>, ApiError> {
    let Some(raw) = raw.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let bytes = b64url_decode(raw).map_err(|_| ApiError::bad_request("invalid cursor"))?;
    let cursor: UnitCursor =
        serde_json::from_slice(&bytes).map_err(|_| ApiError::bad_request("invalid cursor"))?;
    if cursor.key.len() > 1024 {
        return Err(ApiError::bad_request("invalid cursor"));
    }
    Ok(Some((cursor.key, cursor.id)))
}

pub async fn list_units(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(component_id): Path<Uuid>,
    Query(query): Query<ListUnitsQuery>,
) -> Result<Json<Value>, ApiError> {
    let target_locale = canonical_target_locale(&query.target_locale).await?;
    let (project_id, caps) =
        component_project_read(&state.pool, auth.user_id, component_id).await?;
    let target_check = pt_store::sqlx::query(
        r#"
        SELECT p.source_locale, p.reference_locale,
               EXISTS (
                   SELECT 1 FROM project_locales pl
                   WHERE pl.project_id = p.id AND pl.locale = $2 AND pl.is_target
               ) AS target_ok
        FROM projects p
        WHERE p.id = $1
        "#,
    )
    .bind(project_id)
    .bind(&target_locale)
    .fetch_one(&state.pool)
    .await?;
    let target_ok: bool = Row::try_get(&target_check, "target_ok")?;
    if !target_ok {
        return Err(ApiError::unprocessable(
            "invalid_target_locale",
            "targetLocale is not an enabled target language of this project",
        ));
    }
    let source_locale: String = Row::try_get(&target_check, "source_locale")?;
    let reference_locale: Option<String> = Row::try_get(&target_check, "reference_locale")?;
    let status_filter = validate_status_filter(query.status.as_deref())?;
    let search = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    if let Some(s) = search {
        if s.chars().count() > 200 {
            return Err(ApiError::bad_request("search query is too long"));
        }
    }
    let search_pattern = search.map(like_pattern);
    let cursor = decode_cursor(query.cursor.as_deref())?;
    let (cursor_key, cursor_id) = match cursor {
        Some((key, id)) => (Some(key), Some(id)),
        None => (None, None),
    };

    let rows = pt_store::sqlx::query(
        r#"
        SELECT e.unit_id, e.group_id, e.key, e.source_text, e.source_hash,
               e.updated_at, e.reference_text, e.computed_status,
               e.round_id, e.round_state
        FROM (
            SELECT u.id AS unit_id,
                   u.resource_group_id AS group_id,
                   u.key,
                   u.source_text,
                   u.source_hash,
                   u.updated_at,
                   rt.text AS reference_text,
                   r.id AS round_id,
                   r.state AS round_state,
                   CASE
                       WHEN u.status = 'orphan' THEN 'orphan'
                       WHEN f.id IS NOT NULL AND f.base_source_hash <> u.source_hash THEN 'stale_source'
                       WHEN f.id IS NOT NULL AND cf.id IS NOT NULL THEN 'conflict'
                       WHEN f.id IS NOT NULL AND rb.text_hash = f.text_hash THEN 'in_sync'
                       WHEN f.id IS NOT NULL AND rb.text_hash IS NOT DISTINCT FROM f.base_repo_text_hash THEN 'pending_push'
                       WHEN f.id IS NOT NULL THEN 'conflict'
                       WHEN rb.text_hash IS NOT NULL
                            AND (rb.fallback_hash IS NULL OR rb.fallback_hash <> rb.text_hash)
                           THEN 'repo_published'
                       WHEN r.id IS NOT NULL THEN 'open'
                       ELSE 'untranslated'
                   END AS computed_status
            FROM units u
            JOIN resource_groups rg ON rg.id = u.resource_group_id
            JOIN resource_group_files src
              ON src.group_id = rg.id AND src.locale = $3
            JOIN resource_group_files tgt
              ON tgt.group_id = rg.id AND tgt.locale = $2
            LEFT JOIN unit_reference_texts rt
              ON rt.unit_id = u.id AND rt.locale = COALESCE($4::text, '')
            LEFT JOIN repo_baselines rb
              ON rb.unit_id = u.id AND rb.locale = $2
            LEFT JOIN LATERAL (
                SELECT f.id, f.base_source_hash, f.text_hash, f.base_repo_text_hash
                FROM finalizations f
                WHERE f.unit_id = u.id AND f.locale = $2
                  AND f.superseded_at IS NULL AND f.revoked_at IS NULL
                ORDER BY f.created_at DESC
                LIMIT 1
            ) f ON true
            LEFT JOIN LATERAL (
                SELECT r.id, r.state
                FROM rounds r
                WHERE r.unit_id = u.id AND r.locale = $2
                  AND r.state IN ('open', 'manual_review')
                ORDER BY r.opened_at DESC
                LIMIT 1
            ) r ON true
            LEFT JOIN LATERAL (
                SELECT cf.id
                FROM sync_conflicts cf
                WHERE cf.unit_id = u.id AND cf.locale = $2
                  AND cf.resolved_at IS NULL
                LIMIT 1
            ) cf ON true
            WHERE rg.component_id = $1
              AND ($5::text IS NULL OR u.key ILIKE $5 ESCAPE '\' OR u.source_text ILIKE $5 ESCAPE '\')
              AND (u.key, u.id) > (
                  COALESCE($7::text, ''),
                  COALESCE($8::uuid, '00000000-0000-0000-0000-000000000000'::uuid)
              )
        ) e
        WHERE ($6::text = 'all' OR e.computed_status = $6)
        ORDER BY e.key ASC, e.unit_id ASC
        LIMIT $9
        "#,
    )
    .bind(component_id)
    .bind(&target_locale)
    .bind(&source_locale)
    .bind(&reference_locale)
    .bind(&search_pattern)
    .bind(status_filter)
    .bind(&cursor_key)
    .bind(cursor_id)
    .bind(UNIT_PAGE_SIZE)
    .fetch_all(&state.pool)
    .await?;

    let mut last_cursor: Option<(String, Uuid)> = None;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let unit_id: Uuid = Row::try_get(&row, "unit_id")?;
        let group_id: Uuid = Row::try_get(&row, "group_id")?;
        let key: String = Row::try_get(&row, "key")?;
        let source_text: String = Row::try_get(&row, "source_text")?;
        let source_hash: Vec<u8> = Row::try_get(&row, "source_hash")?;
        let updated_at: OffsetDateTime = Row::try_get(&row, "updated_at")?;
        let reference_text: Option<String> = Row::try_get(&row, "reference_text")?;
        let computed_status: String = Row::try_get(&row, "computed_status")?;
        let round_id: Option<Uuid> = Row::try_get(&row, "round_id")?;
        let round_state: Option<String> = Row::try_get(&row, "round_state")?;
        last_cursor = Some((key.clone(), unit_id));
        items.push(json!({
            "unitId": unit_id,
            "groupId": group_id,
            "key": key,
            "sourceText": source_text,
            "sourceHash": hex_bytes(&source_hash),
            "status": computed_status,
            "referenceText": reference_text,
            "roundId": round_id,
            "roundState": round_state,
            "updatedAt": ts_string(updated_at),
        }));
    }
    let next_cursor = if items.len() as i64 == UNIT_PAGE_SIZE {
        last_cursor.map(|(key, id)| encode_cursor(&key, id))
    } else {
        None
    };

    Ok(ok_json(json!({
        "items": items,
        "nextCursor": next_cursor,
        "targetLocale": target_locale,
        "sourceLocale": source_locale,
        "referenceLocale": reference_locale,
        "capabilities": caps_json(caps),
    })))
}
