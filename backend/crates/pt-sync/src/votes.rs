use pt_domain::voting::{VoteDecision, decide_vote};
use pt_store::Row;
use pt_store::sqlx::types::Json;
use pt_store::sync_queue::{EnqueueError, EnqueueOutcome, enqueue_sync_run};
use pt_store::voting::{FinalizeError, FinalizeParams, finalize_suggestion, round_tallies};
use serde_json::json;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use uuid::Uuid;

use crate::Worker;

fn ts_opt(value: Option<OffsetDateTime>) -> serde_json::Value {
    value
        .map(|v| json!(v.format(&Rfc3339).unwrap_or_default()))
        .unwrap_or(serde_json::Value::Null)
}

async fn audit_sync(
    worker: &Worker,
    action: &str,
    target_type: &str,
    target_id: &str,
    metadata: serde_json::Value,
) {
    let _ = pt_store::sqlx::query(
        r#"
        INSERT INTO audit_events
            (actor_user_id, action, target_type, target_id, outcome, metadata)
        VALUES (NULL, $1, $2, $3, 'ok', $4)
        "#,
    )
    .bind(action)
    .bind(target_type)
    .bind(target_id)
    .bind(Json(metadata))
    .execute(&worker.pool)
    .await;
}

pub async fn close_due_rounds(worker: &Worker) -> Result<u32, String> {
    let rows = pt_store::sqlx::query(
        r#"
        SELECT id
        FROM rounds
        WHERE state = 'open' AND mode = 'vote' AND closes_at <= now()
        ORDER BY closes_at ASC
        LIMIT 100
        "#,
    )
    .fetch_all(&worker.pool)
    .await
    .map_err(|e| format!("due round query failed: {e}"))?;
    let mut processed = 0u32;
    for row in rows {
        let round_id: Uuid = row
            .try_get("id")
            .map_err(|e| format!("due round decode failed: {e}"))?;
        match process_due_round(worker, round_id).await {
            Ok(true) => processed += 1,
            Ok(false) => {}
            Err(err) => tracing::warn!(round = %round_id, error = %err, "failed to close voting round"),
        }
    }
    Ok(processed)
}

async fn process_due_round(worker: &Worker, round_id: Uuid) -> Result<bool, String> {
    let mut tx = worker
        .pool
        .begin()
        .await
        .map_err(|e| format!("database error: {e}"))?;
    let anchor = pt_store::sqlx::query("SELECT unit_id FROM rounds WHERE id = $1")
        .bind(round_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| format!("database error: {e}"))?;
    let Some(anchor) = anchor else {
        tx.commit().await.map_err(|e| format!("database error: {e}"))?;
        return Ok(false);
    };
    let anchor_unit_id: Uuid = anchor.try_get("unit_id").map_err(|e| e.to_string())?;
    let locked_unit = pt_store::sqlx::query("SELECT id FROM units WHERE id = $1 FOR UPDATE")
        .bind(anchor_unit_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| format!("database error: {e}"))?;
    if locked_unit.is_none() {
        tx.commit().await.map_err(|e| format!("database error: {e}"))?;
        return Ok(false);
    }
    let row = pt_store::sqlx::query(
        r#"
        SELECT r.unit_id, r.locale, r.mode, r.state, r.closes_at,
               r.min_votes, r.min_participants, rg.component_id
        FROM rounds r
        JOIN units u ON u.id = r.unit_id
        JOIN resource_groups rg ON rg.id = u.resource_group_id
        WHERE r.id = $1
        FOR UPDATE OF r
        "#,
    )
    .bind(round_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| format!("database error: {e}"))?;
    let Some(row) = row else {
        tx.commit().await.map_err(|e| format!("database error: {e}"))?;
        return Ok(false);
    };
    let mode: String = row.try_get("mode").map_err(|e| e.to_string())?;
    let state: String = row.try_get("state").map_err(|e| e.to_string())?;
    let closes_at: Option<OffsetDateTime> = row.try_get("closes_at").map_err(|e| e.to_string())?;
    let min_votes: i32 = row.try_get("min_votes").map_err(|e| e.to_string())?;
    let min_participants: i32 = row.try_get("min_participants").map_err(|e| e.to_string())?;
    let component_id: Uuid = row.try_get("component_id").map_err(|e| e.to_string())?;
    let locale: String = row.try_get("locale").map_err(|e| e.to_string())?;
    let unit_id: Uuid = row.try_get("unit_id").map_err(|e| e.to_string())?;
    if unit_id != anchor_unit_id {
        tx.commit().await.map_err(|e| format!("database error: {e}"))?;
        return Ok(false);
    }

    if mode != "vote"
        || state != "open"
        || closes_at.map(|t| t > OffsetDateTime::now_utc()).unwrap_or(true)
    {
        tx.commit().await.map_err(|e| format!("database error: {e}"))?;
        return Ok(false);
    }

    let tallies = round_tallies(&mut *tx, round_id)
        .await
        .map_err(|e| format!("tally failed: {e}"))?;
    let decision = decide_vote(
        &tallies.candidates,
        tallies.participants,
        i64::from(min_votes),
        i64::from(min_participants),
    );

    match decision {
        VoteDecision::AutoFinalize {
            suggestion_id,
            votes,
            participants,
        } => {
            let snapshot = json!({
                "selectedBy": "vote",
                "participants": participants,
                "winnerVotes": votes,
                "minVotes": min_votes,
                "minParticipants": min_participants,
                "roundMode": "vote",
                "closesAt": ts_opt(closes_at),
                "voteTallies": tallies.candidates,
                "decision": "auto",
            });
            match finalize_suggestion(
                &mut *tx,
                FinalizeParams {
                    round_id,
                    suggestion_id,
                    component_id,
                    method: "vote".into(),
                    decided_by: None,
                    decision_snapshot: snapshot,
                    trigger_user: None,
                },
            )
            .await
            {
                Ok(result) => {
                    tx.commit().await.map_err(|e| format!("database error: {e}"))?;
                    audit_sync(
                        worker,
                        "finalization.vote",
                        "finalization",
                        &result.finalization_id.to_string(),
                        json!({
                            "unitId": result.unit_id,
                            "locale": result.locale,
                            "roundId": round_id,
                            "suggestionId": suggestion_id,
                            "votes": votes,
                            "participants": participants,
                            "exportRunId": result.export_run_id,
                        }),
                    )
                    .await;
                    Ok(true)
                }
                Err(FinalizeError::StaleSource) | Err(FinalizeError::UnitOrphan) => {
                    pt_store::sqlx::query(
                        "UPDATE rounds SET state = 'manual_review', closed_at = now(), updated_at = now() WHERE id = $1",
                    )
                    .bind(round_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| format!("database error: {e}"))?;
                    tx.commit().await.map_err(|e| format!("database error: {e}"))?;
                    Ok(true)
                }
                Err(FinalizeError::RoundNotActive) | Err(FinalizeError::SuggestionUnavailable) => {
                    tx.commit().await.map_err(|e| format!("database error: {e}"))?;
                    Ok(false)
                }
                Err(FinalizeError::UnitNotFound) => {
                    pt_store::sqlx::query(
                        "UPDATE rounds SET state = 'cancelled', closed_at = now(), updated_at = now() WHERE id = $1",
                    )
                    .bind(round_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| format!("database error: {e}"))?;
                    tx.commit().await.map_err(|e| format!("database error: {e}"))?;
                    Ok(true)
                }
                Err(FinalizeError::Database(err)) => {
                    Err(format!("auto finalization failed: {err}"))
                }
            }
        }
        VoteDecision::ManualReview(reason) => {
            pt_store::sqlx::query(
                "UPDATE rounds SET state = 'manual_review', closed_at = now(), updated_at = now() WHERE id = $1",
            )
            .bind(round_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("database error: {e}"))?;
            tx.commit().await.map_err(|e| format!("database error: {e}"))?;
            tracing::info!(
                round = %round_id,
                unit = %unit_id,
                locale = %locale,
                reason = reason.as_str(),
                "voting round moved to manual review"
            );
            audit_sync(
                worker,
                "round.manual_review",
                "round",
                &round_id.to_string(),
                json!({"reason": reason.as_str(), "unitId": unit_id, "locale": locale}),
            )
            .await;
            Ok(true)
        }
    }
}

pub async fn enqueue_periodic_syncs(worker: &Worker) -> Result<u32, String> {
    let rows = pt_store::sqlx::query(
        r#"
        SELECT c.id
        FROM components c
        JOIN projects p ON p.id = c.project_id
        WHERE c.archived_at IS NULL
          AND p.archived_at IS NULL
          AND c.sync_enabled
          AND NOT EXISTS (
              SELECT 1 FROM sync_runs sr
              WHERE sr.component_id = c.id AND sr.status IN ('queued', 'running')
          )
          AND NOT EXISTS (
              SELECT 1 FROM jobs j
              WHERE j.kind = 'sync_component' AND j.dedupe_key = c.id::text
                AND j.status IN ('queued', 'running')
          )
          AND COALESCE(
              (SELECT max(sr.created_at) FROM sync_runs sr WHERE sr.component_id = c.id),
              c.created_at
          ) < now() - (p.sync_interval_minutes * interval '1 minute')
        ORDER BY c.id ASC
        LIMIT 50
        "#,
    )
    .fetch_all(&worker.pool)
    .await
    .map_err(|e| format!("periodic query failed: {e}"))?;
    let mut enqueued = 0u32;
    for row in rows {
        let component_id: Uuid = row
            .try_get("id")
            .map_err(|e| format!("periodic decode failed: {e}"))?;
        let mut tx = worker
            .pool
            .begin()
            .await
            .map_err(|e| format!("database error: {e}"))?;
        match enqueue_sync_run(&mut *tx, component_id, "periodic", None).await {
            Ok(EnqueueOutcome::Created(_)) => {
                tx.commit().await.map_err(|e| format!("database error: {e}"))?;
                enqueued += 1;
            }
            Ok(EnqueueOutcome::ExistingActive { .. }) => {
                tx.commit().await.map_err(|e| format!("database error: {e}"))?;
            }
            Err(EnqueueError::Disabled) | Err(EnqueueError::NotFound) => {
                tx.rollback().await.ok();
            }
            Err(EnqueueError::Database(err)) => {
                tracing::warn!(component = %component_id, error = %err, "periodic sync enqueue failed");
            }
        }
    }
    Ok(enqueued)
}
