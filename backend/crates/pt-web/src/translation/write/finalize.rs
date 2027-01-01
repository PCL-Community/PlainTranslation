use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use pt_store::sqlx::Row;
use pt_store::voting::{FinalizeError, FinalizeParams, finalize_suggestion, round_tallies};
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::access::{Freshness, require_project_caps};
use crate::auth::{AuthSession, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{
    AuditEntry, RequestContext, audit, now, ok_json, rate_limit_user, ts_opt,
};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FinalizeRoundRequest {
    suggestion_id: Uuid,
}

pub async fn finalize_round(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(round_id): Path<Uuid>,
    Json(req): Json<FinalizeRoundRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let context_row = pt_store::sqlx::query(
        r#"
        SELECT c.project_id, rg.component_id, r.unit_id
        FROM rounds r
        JOIN units u ON u.id = r.unit_id
        JOIN resource_groups rg ON rg.id = u.resource_group_id
        JOIN components c ON c.id = rg.component_id
        WHERE r.id = $1 AND c.archived_at IS NULL
        "#,
    )
    .bind(round_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let project_id: Uuid = Row::try_get(&context_row, "project_id")?;
    let component_id: Uuid = Row::try_get(&context_row, "component_id")?;
    let unit_id: Uuid = Row::try_get(&context_row, "unit_id")?;
    let (caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Write).await?;
    if !caps.can_review {
        return Err(ApiError::forbidden("reviewer access required"));
    }
    rate_limit_user(
        &state.pool,
        &state.cfg,
        "review_action",
        auth.user_id,
        120,
        3600,
    )
    .await?;

    let mut tx = state.pool.begin().await?;
    let _ = pt_store::sqlx::query("SELECT id FROM units WHERE id = $1 FOR UPDATE")
        .bind(unit_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let round = pt_store::sqlx::query(
        r#"
        SELECT state, mode, min_votes, min_participants, closes_at
        FROM rounds
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(round_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let round_state: String = Row::try_get(&round, "state")?;
    if round_state != "open" && round_state != "manual_review" {
        return Err(ApiError::conflict(
            "round_not_open",
            "this round is not open for finalization",
        ));
    }
    let mode: String = Row::try_get(&round, "mode")?;
    let min_votes: i32 = Row::try_get(&round, "min_votes")?;
    let min_participants: i32 = Row::try_get(&round, "min_participants")?;
    let closes_at: Option<OffsetDateTime> = Row::try_get(&round, "closes_at")?;
    let tallies = round_tallies(&mut *tx, round_id).await?;
    let winner_votes = tallies
        .by_suggestion
        .get(&req.suggestion_id)
        .copied()
        .unwrap_or(0);
    let decision_snapshot = json!({
        "selectedBy": "manual",
        "actorId": auth.user_id,
        "participants": tallies.participants,
        "winnerVotes": winner_votes,
        "minVotes": min_votes,
        "minParticipants": min_participants,
        "roundMode": mode,
        "roundState": round_state,
        "closesAt": ts_opt(closes_at),
        "voteTallies": tallies.candidates,
        "earlyFinalization": mode == "vote" && closes_at.map(|t| t > now()).unwrap_or(false),
    });

    let result = finalize_suggestion(
        &mut *tx,
        FinalizeParams {
            round_id,
            suggestion_id: req.suggestion_id,
            component_id,
            method: "manual".into(),
            decided_by: Some(auth.user_id),
            decision_snapshot,
            trigger_user: Some(auth.user_id),
        },
    )
    .await
    .map_err(map_finalize_error)?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "finalization.manual",
            target_type: "finalization",
            target_id: &result.finalization_id.to_string(),
            outcome: "ok",
            metadata: json!({
                "unitId": result.unit_id,
                "locale": result.locale,
                "roundId": round_id,
                "suggestionId": req.suggestion_id,
                "supersededFinalizationId": result.superseded_finalization_id,
                "exportRunId": result.export_run_id,
            }),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "data": {
                "finalizationId": result.finalization_id,
                "supersededFinalizationId": result.superseded_finalization_id,
                "roundId": round_id,
                "exportRunId": result.export_run_id,
            }
        })),
    ))
}

fn map_finalize_error(err: FinalizeError) -> ApiError {
    match err {
        FinalizeError::SuggestionUnavailable => ApiError::unprocessable(
            "suggestion_unavailable",
            "suggestion is withdrawn, invalidated, or not part of this round",
        ),
        FinalizeError::RoundNotActive => {
            ApiError::conflict("round_not_open", "this round is not open for finalization")
        }
        FinalizeError::StaleSource => ApiError::conflict(
            "stale_source",
            "the source text changed; this suggestion can no longer be finalized",
        ),
        FinalizeError::UnitOrphan => ApiError::conflict(
            "unit_orphaned",
            "this translation unit is orphaned",
        ),
        FinalizeError::UnitNotFound => ApiError::not_found(),
        FinalizeError::Database(e) => ApiError::from(e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RevokeFinalizationRequest {
    reason: Option<String>,
}

pub async fn revoke_finalization(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(finalization_id): Path<Uuid>,
    Json(req): Json<RevokeFinalizationRequest>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let context_row = pt_store::sqlx::query(
        r#"
        SELECT c.project_id
        FROM finalizations f
        JOIN units u ON u.id = f.unit_id
        JOIN resource_groups rg ON rg.id = u.resource_group_id
        JOIN components c ON c.id = rg.component_id
        WHERE f.id = $1 AND c.archived_at IS NULL
        "#,
    )
    .bind(finalization_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let project_id: Uuid = Row::try_get(&context_row, "project_id")?;
    let (caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Write).await?;
    if !caps.can_review {
        return Err(ApiError::forbidden("reviewer access required"));
    }
    rate_limit_user(
        &state.pool,
        &state.cfg,
        "review_action",
        auth.user_id,
        120,
        3600,
    )
    .await?;
    let reason = req
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| {
            if v.chars().count() > 1000 || v.chars().any(|c| c.is_control()) {
                Err(ApiError::unprocessable(
                    "invalid_reason",
                    "reason must be at most 1000 printable characters",
                ))
            } else {
                Ok(v.to_string())
            }
        })
        .transpose()?;

    let mut tx = state.pool.begin().await?;
    let anchor = pt_store::sqlx::query("SELECT unit_id FROM finalizations WHERE id = $1")
        .bind(finalization_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let unit_id: Uuid = Row::try_get(&anchor, "unit_id")?;
    let _ = pt_store::sqlx::query("SELECT id FROM units WHERE id = $1 FOR UPDATE")
        .bind(unit_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let row = pt_store::sqlx::query(
        r#"
        SELECT unit_id, locale, superseded_at, revoked_at
        FROM finalizations
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(finalization_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let final_unit_id: Uuid = Row::try_get(&row, "unit_id")?;
    if final_unit_id != unit_id {
        return Err(ApiError::internal("finalization data is inconsistent"));
    }
    let locale: String = Row::try_get(&row, "locale")?;
    let superseded_at: Option<OffsetDateTime> = Row::try_get(&row, "superseded_at")?;
    let revoked_at: Option<OffsetDateTime> = Row::try_get(&row, "revoked_at")?;
    if superseded_at.is_some() || revoked_at.is_some() {
        return Err(ApiError::conflict(
            "finalization_not_active",
            "only the active finalization can be revoked",
        ));
    }
    pt_store::sqlx::query(
        r#"
        UPDATE finalizations
        SET revoked_at = now(), revoked_by = $2, revoke_reason = $3
        WHERE id = $1
        "#,
    )
    .bind(finalization_id)
    .bind(auth.user_id)
    .bind(&reason)
    .execute(&mut *tx)
    .await?;
    pt_store::sqlx::query(
        r#"
        UPDATE sync_conflicts
        SET resolved_at = now(), resolved_by = $3, resolution = 'accept_repo'
        WHERE unit_id = $1 AND locale = $2 AND resolved_at IS NULL
        "#,
    )
    .bind(unit_id)
    .bind(&locale)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "finalization.revoke",
            target_type: "finalization",
            target_id: &finalization_id.to_string(),
            outcome: "ok",
            metadata: json!({"unitId": unit_id, "locale": locale, "reason": reason}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    Ok(ok_json(json!({"finalizationId": finalization_id, "revoked": true})))
}
