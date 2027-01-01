use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use pt_domain::new_id;
use pt_domain::text::validate_xaml_translation_text;
use pt_store::sqlx::Row;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::access::Freshness;
use crate::auth::{AuthSession, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{
    AuditEntry, RequestContext, audit, check_idempotency, idempotency_key, now, ok_json,
    rate_limit_user, request_hash, store_idempotency,
};
use crate::state::AppState;
use crate::translation::common::{canonical_target_locale, load_unit_context};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSuggestionRequest {
    target_locale: String,
    text: String,
}

#[derive(Serialize)]
struct SuggestionHash<'a> {
    unit_id: Uuid,
    target_locale: &'a str,
    text: &'a str,
}

pub async fn create_suggestion(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(unit_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<CreateSuggestionRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let target_locale = canonical_target_locale(&req.target_locale).await?;
    let (ctx, caps) =
        load_unit_context(&state.pool, auth.user_id, unit_id, &target_locale, Freshness::Write)
            .await?;
    if !caps.can_suggest_vote {
        return Err(ApiError::forbidden("suggestion access denied"));
    }
    rate_limit_user(
        &state.pool,
        &state.cfg,
        "suggestion_create",
        auth.user_id,
        60,
        3600,
    )
    .await?;
    if ctx.unit_status != "active" {
        return Err(ApiError::conflict(
            "unit_orphaned",
            "this translation unit no longer exists in the source file",
        ));
    }
    let normalized = validate_xaml_translation_text(&req.text, ctx.preserve_space)
        .map_err(|e| ApiError::unprocessable("invalid_text", e.to_string()))?;
    let text_hash = pt_domain::crypto::sha256(normalized.as_bytes()).to_vec();
    let key = idempotency_key(&headers)?;
    let route = format!("POST /units/{unit_id}/suggestions");
    let hash = request_hash(&SuggestionHash {
        unit_id,
        target_locale: &target_locale,
        text: &normalized,
    })?;

    let mut tx = state.pool.begin().await?;
    if let Some((_status, Some(suggestion_id))) =
        check_idempotency(&mut tx, auth.user_id, &route, &key, &hash).await?
    {
        tx.commit().await?;
        let row = pt_store::sqlx::query("SELECT round_id FROM suggestions WHERE id = $1")
            .bind(suggestion_id)
            .fetch_one(&state.pool)
            .await?;
        let round_id: Uuid = Row::try_get(&row, "round_id")?;
        return Ok((
            StatusCode::CREATED,
            Json(json!({"data": {"suggestionId": suggestion_id, "roundId": round_id}})),
        ));
    }

    let locked_unit = pt_store::sqlx::query(
        r#"
        SELECT source_hash, status, preserve_space
        FROM units
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(unit_id)
    .fetch_one(&mut *tx)
    .await?;
    let current_source_hash: Vec<u8> = Row::try_get(&locked_unit, "source_hash")?;
    let unit_status: String = Row::try_get(&locked_unit, "status")?;
    let preserve_space: bool = Row::try_get(&locked_unit, "preserve_space")?;
    if unit_status != "active" {
        return Err(ApiError::conflict(
            "unit_orphaned",
            "this translation unit no longer exists in the source file",
        ));
    }
    if current_source_hash != ctx.source_hash {
        return Err(ApiError::conflict(
            "source_changed",
            "the source text changed; reload this unit before suggesting",
        ));
    }
    if preserve_space != ctx.preserve_space {
        validate_xaml_translation_text(&normalized, preserve_space)
            .map_err(|e| ApiError::unprocessable("invalid_text", e.to_string()))?;
    }

    let active_round = pt_store::sqlx::query(
        r#"
        SELECT id, mode, state, closes_at
        FROM rounds
        WHERE unit_id = $1 AND locale = $2
          AND state IN ('open', 'manual_review')
        FOR UPDATE
        "#,
    )
    .bind(unit_id)
    .bind(&target_locale)
    .fetch_optional(&mut *tx)
    .await?;

    let round_id = if let Some(row) = active_round {
        let round_id: Uuid = Row::try_get(&row, "id")?;
        let mode: String = Row::try_get(&row, "mode")?;
        let round_state: String = Row::try_get(&row, "state")?;
        let closes_at: Option<OffsetDateTime> = Row::try_get(&row, "closes_at")?;
        if round_state != "open" {
            return Err(ApiError::conflict(
                "round_closed",
                "this voting round is closed for manual review",
            ));
        }
        if mode == "vote" && closes_at.map(|t| t <= now()).unwrap_or(false) {
            return Err(ApiError::conflict(
                "round_closed",
                "this voting round has reached its deadline",
            ));
        }
        round_id
    } else {
        let policy = pt_store::sqlx::query(
            r#"
            SELECT finalize_mode, vote_min_votes, vote_min_participants, vote_duration_hours
            FROM projects
            WHERE id = $1
            "#,
        )
        .bind(ctx.project_id)
        .fetch_one(&mut *tx)
        .await?;
        let mode: String = Row::try_get(&policy, "finalize_mode")?;
        let min_votes: i32 = Row::try_get(&policy, "vote_min_votes")?;
        let min_participants: i32 = Row::try_get(&policy, "vote_min_participants")?;
        let duration_hours: i32 = Row::try_get(&policy, "vote_duration_hours")?;
        let closes_at = if mode == "vote" {
            Some(now() + Duration::hours(i64::from(duration_hours)))
        } else {
            None
        };
        let round_id = new_id();
        pt_store::sqlx::query(
            r#"
            INSERT INTO rounds
                (id, unit_id, locale, mode, state, closes_at, min_votes, min_participants)
            VALUES ($1, $2, $3, $4, 'open', $5, $6, $7)
            "#,
        )
        .bind(round_id)
        .bind(unit_id)
        .bind(&target_locale)
        .bind(&mode)
        .bind(closes_at)
        .bind(min_votes)
        .bind(min_participants)
        .execute(&mut *tx)
        .await?;
        round_id
    };

    let suggestion_id = new_id();
    pt_store::sqlx::query(
        r#"
        INSERT INTO suggestions
            (id, round_id, author_id, text, text_hash, base_source_hash)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(suggestion_id)
    .bind(round_id)
    .bind(auth.user_id)
    .bind(&normalized)
    .bind(&text_hash)
    .bind(&current_source_hash)
    .execute(&mut *tx)
    .await?;

    store_idempotency(
        &mut tx,
        auth.user_id,
        &route,
        &key,
        &hash,
        201,
        Some(suggestion_id),
    )
    .await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({"data": {"suggestionId": suggestion_id, "roundId": round_id}})),
    ))
}

pub async fn withdraw_suggestion(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(suggestion_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let context_row = pt_store::sqlx::query(
        r#"
        SELECT c.project_id
        FROM suggestions s
        JOIN rounds r ON r.id = s.round_id
        JOIN units u ON u.id = r.unit_id
        JOIN resource_groups rg ON rg.id = u.resource_group_id
        JOIN components c ON c.id = rg.component_id
        WHERE s.id = $1 AND c.archived_at IS NULL
        "#,
    )
    .bind(suggestion_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let project_id: Uuid = Row::try_get(&context_row, "project_id")?;
    let (caps, _) =
        crate::access::require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Write)
            .await?;
    if !caps.can_suggest_vote {
        return Err(ApiError::forbidden("access denied"));
    }

    let mut tx = state.pool.begin().await?;
    let row = pt_store::sqlx::query(
        r#"
        SELECT s.author_id, s.withdrawn_at, s.invalidated_at, s.round_id,
               r.state AS round_state
        FROM suggestions s
        JOIN rounds r ON r.id = s.round_id
        WHERE s.id = $1
        FOR UPDATE OF s, r
        "#,
    )
    .bind(suggestion_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let author_id: Uuid = Row::try_get(&row, "author_id")?;
    let withdrawn_at: Option<OffsetDateTime> = Row::try_get(&row, "withdrawn_at")?;
    let invalidated_at: Option<OffsetDateTime> = Row::try_get(&row, "invalidated_at")?;
    let round_state: String = Row::try_get(&row, "round_state")?;
    if author_id != auth.user_id {
        return Err(ApiError::forbidden(
            "only the author can withdraw this suggestion",
        ));
    }
    if withdrawn_at.is_some() {
        tx.commit().await?;
        return Ok(ok_json(json!({"suggestionId": suggestion_id, "withdrawn": true})));
    }
    if invalidated_at.is_some() {
        return Err(ApiError::conflict(
            "suggestion_invalidated",
            "an invalidated suggestion cannot be changed",
        ));
    }
    if round_state != "open" && round_state != "manual_review" {
        return Err(ApiError::conflict(
            "round_finalized",
            "suggestions cannot be withdrawn after a round is finalized",
        ));
    }
    let active_final = pt_store::sqlx::query(
        r#"
        SELECT 1 FROM finalizations
        WHERE suggestion_id = $1 AND superseded_at IS NULL AND revoked_at IS NULL
        LIMIT 1
        "#,
    )
    .bind(suggestion_id)
    .fetch_optional(&mut *tx)
    .await?;
    if active_final.is_some() {
        return Err(ApiError::conflict(
            "suggestion_finalized",
            "a finalized suggestion cannot be withdrawn",
        ));
    }
    pt_store::sqlx::query("UPDATE suggestions SET withdrawn_at = now() WHERE id = $1")
        .bind(suggestion_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "suggestion.withdraw",
            target_type: "suggestion",
            target_id: &suggestion_id.to_string(),
            outcome: "ok",
            metadata: json!({}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    Ok(ok_json(json!({"suggestionId": suggestion_id, "withdrawn": true})))
}
