use axum::Json;
use axum::extract::{Extension, Path, State};
use pt_domain::new_id;
use pt_store::sqlx::Row;
use pt_store::sqlx::types::Json as SqlxJson;
use pt_store::sync_queue::{EnqueueError, EnqueueOutcome, enqueue_sync_run};
use pt_store::voting::{NewFinalization, replace_active_finalization};
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::access::{Freshness, require_project_caps};
use crate::auth::{AuthSession, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{
    AuditEntry, RequestContext, audit, ok_json, rate_limit_user,
};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolveConflictRequest {
    resolution: String,
}

pub async fn resolve_conflict(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(conflict_id): Path<Uuid>,
    Json(req): Json<ResolveConflictRequest>,
) -> Result<Json<Value>, ApiError> {
    if req.resolution != "acceptRepo" && req.resolution != "reapplyFinal" {
        return Err(ApiError::unprocessable(
            "invalid_resolution",
            "resolution must be acceptRepo or reapplyFinal",
        ));
    }
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let context_row = pt_store::sqlx::query(
        r#"
        SELECT c.project_id, rg.component_id
        FROM sync_conflicts sc
        JOIN units u ON u.id = sc.unit_id
        JOIN resource_groups rg ON rg.id = u.resource_group_id
        JOIN components c ON c.id = rg.component_id
        WHERE sc.id = $1 AND c.archived_at IS NULL
        "#,
    )
    .bind(conflict_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let project_id: Uuid = Row::try_get(&context_row, "project_id")?;
    let component_id: Uuid = Row::try_get(&context_row, "component_id")?;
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
    let anchor = pt_store::sqlx::query(
        "SELECT unit_id, finalization_id FROM sync_conflicts WHERE id = $1",
    )
    .bind(conflict_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let unit_id: Uuid = Row::try_get(&anchor, "unit_id")?;
    let finalization_id: Uuid = Row::try_get(&anchor, "finalization_id")?;

    // Lock order: unit -> finalization -> conflict, consistent with finalization writes.
    let unit = pt_store::sqlx::query(
        r#"
        SELECT status, source_hash
        FROM units
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(unit_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let unit_status: String = Row::try_get(&unit, "status")?;
    let current_source_hash: Vec<u8> = Row::try_get(&unit, "source_hash")?;

    let final_row = pt_store::sqlx::query(
        r#"
        SELECT id, unit_id, locale, suggestion_id, text, text_hash,
               base_source_hash, decision_snapshot, superseded_at, revoked_at
        FROM finalizations
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(finalization_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let final_unit_id: Uuid = Row::try_get(&final_row, "unit_id")?;
    let final_locale: String = Row::try_get(&final_row, "locale")?;
    let final_superseded_at: Option<OffsetDateTime> = Row::try_get(&final_row, "superseded_at")?;
    let final_revoked_at: Option<OffsetDateTime> = Row::try_get(&final_row, "revoked_at")?;
    let is_active = final_superseded_at.is_none() && final_revoked_at.is_none();
    if final_unit_id != unit_id {
        return Err(ApiError::internal("conflict data is inconsistent"));
    }
    let final_suggestion_id: Option<Uuid> = Row::try_get(&final_row, "suggestion_id")?;
    let final_text: String = Row::try_get(&final_row, "text")?;
    let final_text_hash: Vec<u8> = Row::try_get(&final_row, "text_hash")?;
    let final_base_source_hash: Vec<u8> = Row::try_get(&final_row, "base_source_hash")?;
    let previous_decision: SqlxJson<Value> = Row::try_get(&final_row, "decision_snapshot")?;

    let conflict = pt_store::sqlx::query(
        r#"
        SELECT unit_id, locale, finalization_id, observed_text_hash, resolved_at
        FROM sync_conflicts
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(conflict_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let conflict_resolved_at: Option<OffsetDateTime> = Row::try_get(&conflict, "resolved_at")?;
    if conflict_resolved_at.is_some() {
        return Err(ApiError::conflict(
            "conflict_resolved",
            "this conflict was already resolved",
        ));
    }
    let conflict_unit_id: Uuid = Row::try_get(&conflict, "unit_id")?;
    let conflict_finalization_id: Uuid = Row::try_get(&conflict, "finalization_id")?;
    if conflict_unit_id != unit_id || conflict_finalization_id != finalization_id {
        return Err(ApiError::conflict(
            "conflict_changed",
            "the conflict target changed; reload and retry",
        ));
    }
    let locale: String = Row::try_get(&conflict, "locale")?;
    if final_locale != locale {
        return Err(ApiError::internal("conflict data is inconsistent"));
    }
    let observed_text_hash: Option<Vec<u8>> = Row::try_get(&conflict, "observed_text_hash")?;

    let mut result_finalization_id = finalization_id;
    let mut export_run_id: Option<Uuid> = None;

    if req.resolution == "acceptRepo" {
        if is_active {
            pt_store::sqlx::query(
                r#"
                UPDATE finalizations
                SET revoked_at = now(), revoked_by = $2, revoke_reason = 'accepted_repo'
                WHERE id = $1
                "#,
            )
            .bind(finalization_id)
            .bind(auth.user_id)
            .execute(&mut *tx)
            .await?;
        }
        pt_store::sqlx::query(
            r#"
            UPDATE sync_conflicts
            SET resolved_at = now(), resolved_by = $2, resolution = 'accept_repo'
            WHERE id = $1
            "#,
        )
        .bind(conflict_id)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    } else {
        if !is_active {
            return Err(ApiError::conflict(
                "finalization_not_active",
                "the conflicted finalization is no longer active",
            ));
        }
        if unit_status != "active" {
            return Err(ApiError::conflict(
                "unit_orphaned",
                "this translation unit is orphaned",
            ));
        }
        if final_base_source_hash != current_source_hash {
            return Err(ApiError::conflict(
                "stale_source",
                "the source text changed; create a new suggestion instead of reapplying",
            ));
        }
        let new_final_id = new_id();
        let snapshot = json!({
            "selectedBy": "manual",
            "resolution": "reapply_final",
            "sourceFinalizationId": finalization_id,
            "resolvedBy": auth.user_id,
            "previousDecision": previous_decision.0,
        });
        replace_active_finalization(
            &mut *tx,
            Some(finalization_id),
            NewFinalization {
                id: new_final_id,
                unit_id,
                locale: &locale,
                round_id: None,
                suggestion_id: final_suggestion_id,
                text: &final_text,
                text_hash: &final_text_hash,
                base_source_hash: &current_source_hash,
                base_repo_text_hash: observed_text_hash.as_deref(),
                method: "manual",
                decision_snapshot: snapshot,
                decided_by: Some(auth.user_id),
                override_of: Some(finalization_id),
            },
        )
        .await?;
        pt_store::sqlx::query(
            r#"
            UPDATE sync_conflicts
            SET resolved_at = now(), resolved_by = $2, resolution = 'reapply_final'
            WHERE id = $1
            "#,
        )
        .bind(conflict_id)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
        export_run_id =
            match enqueue_sync_run(&mut *tx, component_id, "export", Some(auth.user_id)).await {
                Ok(EnqueueOutcome::Created(run_id)) => Some(run_id),
                Ok(_) => None,
                Err(EnqueueError::Disabled) | Err(EnqueueError::NotFound) => None,
                Err(EnqueueError::Database(err)) => return Err(ApiError::from(err)),
            };
        result_finalization_id = new_final_id;
    }
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "sync_conflict.resolve",
            target_type: "sync_conflict",
            target_id: &conflict_id.to_string(),
            outcome: "ok",
            metadata: json!({
                "resolution": req.resolution,
                "unitId": unit_id,
                "locale": locale,
                "finalizationId": result_finalization_id,
                "exportRunId": export_run_id,
            }),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    Ok(ok_json(json!({
        "conflictId": conflict_id,
        "resolution": req.resolution,
        "finalizationId": result_finalization_id,
        "exportRunId": export_run_id,
    })))
}
