use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use pt_domain::crypto::sha256;
use pt_store::sync_queue::{EnqueueError, EnqueueOutcome, enqueue_sync_run};
use pt_store::sqlx::Row;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use super::model::component_access;
use crate::access::Freshness;
use crate::auth::{AuthSession, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{
    AuditEntry, RequestContext, audit, check_idempotency, idempotency_key, ok_json,
    store_idempotency, ts_opt, ts_string,
};
use crate::state::AppState;

pub async fn trigger_sync(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(component_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (_component, caps, _) =
        component_access(&state.pool, auth.user_id, component_id, Freshness::Write).await?;
    if !caps.can_manage {
        return Err(ApiError::forbidden("project manager access required"));
    }
    let key = idempotency_key(&headers)?;
    let route = format!("POST /components/{component_id}/sync");
    let hash = sha256(b"trigger-sync").to_vec();

    let mut tx = state.pool.begin().await?;
    if let Some((_status, Some(run_id))) =
        check_idempotency(&mut tx, auth.user_id, &route, &key, &hash).await?
    {
        tx.commit().await?;
        return Ok((
            StatusCode::ACCEPTED,
            Json(json!({"data": {"runId": run_id, "coalesced": false}})),
        ));
    }
    let outcome = enqueue_sync_run(&mut *tx, component_id, "manual", Some(auth.user_id))
        .await
        .map_err(|err| match err {
            EnqueueError::NotFound => ApiError::not_found(),
            EnqueueError::Disabled => {
                ApiError::conflict("sync_paused", "synchronization is paused for this component")
            }
            EnqueueError::Database(e) => ApiError::from(e),
        })?;
    let (run_id, coalesced) = match outcome {
        EnqueueOutcome::Created(run_id) => (run_id, false),
        EnqueueOutcome::ExistingActive { run_id, .. } => (run_id, true),
    };
    store_idempotency(
        &mut tx,
        auth.user_id,
        &route,
        &key,
        &hash,
        202,
        Some(run_id),
    )
    .await?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "sync.trigger",
            target_type: "component",
            target_id: &component_id.to_string(),
            outcome: "ok",
            metadata: json!({"runId": run_id, "coalesced": coalesced}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    Ok((
        StatusCode::ACCEPTED,
        Json(json!({"data": {"runId": run_id, "coalesced": coalesced}})),
    ))
}

pub async fn list_sync_runs(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(component_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let (_component, _caps, _snapshot) =
        component_access(&state.pool, auth.user_id, component_id, Freshness::Read).await?;
    let rows = pt_store::sqlx::query(
        r#"
        SELECT id, trigger, requested_by, status, phase, message, files_scanned,
               units_updated, finals_pushed, base_commit_sha, pushed_commit_sha,
               error_code, created_at, started_at, finished_at
        FROM sync_runs
        WHERE component_id = $1
        ORDER BY created_at DESC
        LIMIT 30
        "#,
    )
    .bind(component_id)
    .fetch_all(&state.pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let created_at: OffsetDateTime = Row::try_get(&row, "created_at")?;
        let started_at: Option<OffsetDateTime> = Row::try_get(&row, "started_at")?;
        let finished_at: Option<OffsetDateTime> = Row::try_get(&row, "finished_at")?;
        out.push(json!({
            "id": Row::try_get::<Uuid, _>(&row, "id")?,
            "trigger": Row::try_get::<String, _>(&row, "trigger")?,
            "requestedBy": Row::try_get::<Option<Uuid>, _>(&row, "requested_by")?,
            "status": Row::try_get::<String, _>(&row, "status")?,
            "phase": Row::try_get::<Option<String>, _>(&row, "phase")?,
            "message": Row::try_get::<Option<String>, _>(&row, "message")?,
            "filesScanned": Row::try_get::<i32, _>(&row, "files_scanned")?,
            "unitsUpdated": Row::try_get::<i32, _>(&row, "units_updated")?,
            "finalsPushed": Row::try_get::<i32, _>(&row, "finals_pushed")?,
            "baseCommitSha": Row::try_get::<Option<String>, _>(&row, "base_commit_sha")?,
            "pushedCommitSha": Row::try_get::<Option<String>, _>(&row, "pushed_commit_sha")?,
            "errorCode": Row::try_get::<Option<String>, _>(&row, "error_code")?,
            "createdAt": ts_string(created_at),
            "startedAt": ts_opt(started_at),
            "finishedAt": ts_opt(finished_at),
        }));
    }
    Ok(ok_json(json!({"syncRuns": out})))
}
