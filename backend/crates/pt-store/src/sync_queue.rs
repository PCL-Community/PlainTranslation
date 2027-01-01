use pt_domain::new_id;
use sqlx::PgConnection;
use sqlx::Row;
use sqlx::types::Json;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum EnqueueError {
    #[error("component not found")]
    NotFound,
    #[error("component synchronization is paused")]
    Disabled,
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnqueueOutcome {
    Created(Uuid),
    ExistingActive { run_id: Uuid, pending_followup: bool },
}

pub async fn enqueue_sync_run(
    conn: &mut PgConnection,
    component_id: Uuid,
    trigger: &str,
    requested_by: Option<Uuid>,
) -> Result<EnqueueOutcome, EnqueueError> {
    if !matches!(trigger, "manual" | "export" | "periodic") {
        return Err(EnqueueError::Database(sqlx::Error::Protocol(
            "invalid sync trigger".into(),
        )));
    }
    let component = sqlx::query(
        r#"
        SELECT sync_enabled
        FROM components
        WHERE id = $1 AND archived_at IS NULL
        FOR UPDATE
        "#,
    )
    .bind(component_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(EnqueueError::NotFound)?;
    let enabled: bool = Row::try_get(&component, "sync_enabled")?;
    if !enabled {
        return Err(EnqueueError::Disabled);
    }

    let active = sqlx::query(
        r#"
        SELECT id FROM sync_runs
        WHERE component_id = $1 AND status IN ('queued', 'running')
        LIMIT 1
        "#,
    )
    .bind(component_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(row) = active {
        let run_id: Uuid = Row::try_get(&row, "id")?;
        let pending_followup = trigger != "periodic";
        if pending_followup {
            sqlx::query(
                "UPDATE components SET resync_requested = true, updated_at = now() WHERE id = $1",
            )
            .bind(component_id)
            .execute(&mut *conn)
            .await?;
        }
        return Ok(EnqueueOutcome::ExistingActive {
            run_id,
            pending_followup,
        });
    }

    let run_id = new_id();
    sqlx::query(
        r#"
        INSERT INTO sync_runs (id, component_id, trigger, requested_by, status, phase)
        VALUES ($1, $2, $3, $4, 'queued', 'queued')
        "#,
    )
    .bind(run_id)
    .bind(component_id)
    .bind(trigger)
    .bind(requested_by)
    .execute(&mut *conn)
    .await?;

    let job_id = new_id();
    sqlx::query(
        r#"
        INSERT INTO jobs (id, kind, dedupe_key, payload)
        VALUES ($1, 'sync_component', $2, $3)
        ON CONFLICT DO NOTHING
        "#,
    )
    .bind(job_id)
    .bind(component_id.to_string())
    .bind(Json(serde_json::json!({"runId": run_id})))
    .execute(&mut *conn)
    .await?;

    Ok(EnqueueOutcome::Created(run_id))
}
