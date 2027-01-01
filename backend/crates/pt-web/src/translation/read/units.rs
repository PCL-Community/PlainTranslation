use axum::Json;
use axum::extract::{Extension, Path, Query, State};
use pt_domain::crypto::b64url;
use pt_domain::crypto::b64url_decode;
use pt_store::sqlx::{AssertSqlSafe, PgPool, Row};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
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

/// Shared scope for unit list, status counts and neighbor lookup.
///
/// Bindings $1..$5 are: component id, target locale, source locale,
/// reference locale (nullable) and escaped search pattern (nullable).
/// Keeping the status expression here prevents the three endpoints from
/// disagreeing about which state a unit is in.
const UNIT_SCOPE_CTE: &str = r#"
WITH unit_scope AS (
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
)
"#;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListUnitsQuery {
    target_locale: String,
    status: Option<String>,
    search: Option<String>,
    cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitCountsQuery {
    target_locale: String,
    search: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitNeighborQuery {
    target_locale: String,
    status: Option<String>,
    search: Option<String>,
    direction: String,
}

struct UnitScope {
    target_locale: String,
    source_locale: String,
    reference_locale: Option<String>,
    search_pattern: Option<String>,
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

fn normalize_search(raw: Option<&str>) -> Result<Option<&str>, ApiError> {
    let search = raw.map(str::trim).filter(|value| !value.is_empty());
    if search.is_some_and(|value| value.chars().count() > 200) {
        return Err(ApiError::bad_request("search query is too long"));
    }
    Ok(search)
}

async fn resolve_scope(
    pool: &PgPool,
    component_id: Uuid,
    target_locale_input: &str,
    search: Option<&str>,
) -> Result<UnitScope, ApiError> {
    let target_locale = canonical_target_locale(target_locale_input).await?;
    let row = pt_store::sqlx::query(
        r#"
        SELECT p.source_locale, p.reference_locale
        FROM components c
        JOIN projects p ON p.id = c.project_id
        JOIN project_locales pl
          ON pl.project_id = p.id AND pl.locale = $2 AND pl.is_target
        WHERE c.id = $1
        "#,
    )
    .bind(component_id)
    .bind(&target_locale)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| {
        ApiError::unprocessable(
            "invalid_target_locale",
            "targetLocale is not an enabled target language of this project",
        )
    })?;
    let source_locale: String = Row::try_get(&row, "source_locale")?;
    let reference_locale: Option<String> = Row::try_get(&row, "reference_locale")?;
    Ok(UnitScope {
        target_locale,
        search_pattern: search.map(like_pattern),
        source_locale,
        reference_locale,
    })
}

pub async fn list_units(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(component_id): Path<Uuid>,
    Query(query): Query<ListUnitsQuery>,
) -> Result<Json<Value>, ApiError> {
    let (_, caps) = component_project_read(&state.pool, auth.user_id, component_id).await?;
    let search = normalize_search(query.search.as_deref())?;
    let status_filter = validate_status_filter(query.status.as_deref())?;
    let scope = resolve_scope(
        &state.pool,
        component_id,
        &query.target_locale,
        search,
    )
    .await?;
    let cursor = decode_cursor(query.cursor.as_deref())?;
    let (cursor_key, cursor_id) = match cursor {
        Some((key, id)) => (Some(key), Some(id)),
        None => (None, None),
    };

    let sql = format!(
        r#"{UNIT_SCOPE_CTE}
        SELECT unit_id, group_id, key, source_text, source_hash, updated_at,
               reference_text, computed_status, round_id, round_state
        FROM unit_scope
        WHERE ($6::text = 'all' OR computed_status = $6)
          AND (key, unit_id) > (
              COALESCE($7::text, ''),
              COALESCE($8::uuid, '00000000-0000-0000-0000-000000000000'::uuid)
          )
        ORDER BY key ASC, unit_id ASC
        LIMIT $9
        "#
    );
    let rows = pt_store::sqlx::query(AssertSqlSafe(sql))
        .bind(component_id)
        .bind(&scope.target_locale)
        .bind(&scope.source_locale)
        .bind(&scope.reference_locale)
        .bind(&scope.search_pattern)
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
        "targetLocale": scope.target_locale,
        "sourceLocale": scope.source_locale,
        "referenceLocale": scope.reference_locale,
        "capabilities": caps_json(caps),
    })))
}

pub async fn unit_counts(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(component_id): Path<Uuid>,
    Query(query): Query<UnitCountsQuery>,
) -> Result<Json<Value>, ApiError> {
    let _ = component_project_read(&state.pool, auth.user_id, component_id).await?;
    let search = normalize_search(query.search.as_deref())?;
    let scope = resolve_scope(
        &state.pool,
        component_id,
        &query.target_locale,
        search,
    )
    .await?;

    let sql = format!(
        r#"{UNIT_SCOPE_CTE}
        SELECT computed_status, COUNT(*)::bigint AS unit_count
        FROM unit_scope
        GROUP BY computed_status
        "#
    );
    let rows = pt_store::sqlx::query(AssertSqlSafe(sql))
        .bind(component_id)
        .bind(&scope.target_locale)
        .bind(&scope.source_locale)
        .bind(&scope.reference_locale)
        .bind(&scope.search_pattern)
        .fetch_all(&state.pool)
        .await?;

    let mut counts = Map::new();
    for row in rows {
        let status: String = Row::try_get(&row, "computed_status")?;
        let count: i64 = Row::try_get(&row, "unit_count")?;
        if count > 0 {
            counts.insert(status, Value::from(count));
        }
    }

    Ok(ok_json(json!({ "counts": counts })))
}

pub async fn unit_neighbor(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path((component_id, unit_id)): Path<(Uuid, Uuid)>,
    Query(query): Query<UnitNeighborQuery>,
) -> Result<Json<Value>, ApiError> {
    let _ = component_project_read(&state.pool, auth.user_id, component_id).await?;
    let status_filter = validate_status_filter(query.status.as_deref())?;
    let search = normalize_search(query.search.as_deref())?;
    let scope = resolve_scope(
        &state.pool,
        component_id,
        &query.target_locale,
        search,
    )
    .await?;

    let (comparison, order) = match query.direction.as_str() {
        "next" => (">", "ASC"),
        "prev" => ("<", "DESC"),
        _ => return Err(ApiError::bad_request("direction must be next or prev")),
    };

    let current = pt_store::sqlx::query(
        r#"
        SELECT u.key
        FROM units u
        JOIN resource_groups rg ON rg.id = u.resource_group_id
        WHERE u.id = $1 AND rg.component_id = $2
        "#,
    )
    .bind(unit_id)
    .bind(component_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let current_key: String = Row::try_get(&current, "key")?;

    let sql = format!(
        r#"{UNIT_SCOPE_CTE}
        SELECT unit_id
        FROM unit_scope
        WHERE ($6::text = 'all' OR computed_status = $6)
          AND (key, unit_id) {comparison} ($7::text, $8::uuid)
        ORDER BY key {order}, unit_id {order}
        LIMIT 1
        "#
    );
    let row = pt_store::sqlx::query(AssertSqlSafe(sql))
        .bind(component_id)
        .bind(&scope.target_locale)
        .bind(&scope.source_locale)
        .bind(&scope.reference_locale)
        .bind(&scope.search_pattern)
        .bind(status_filter)
        .bind(&current_key)
        .bind(unit_id)
        .fetch_optional(&state.pool)
        .await?;
    let neighbor: Option<Uuid> = match row {
        Some(row) => Some(Row::try_get(&row, "unit_id")?),
        None => None,
    };

    Ok(ok_json(json!({ "unitId": neighbor })))
}
