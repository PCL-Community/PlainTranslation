use std::process::ExitCode;
use std::time::Duration;

use pt_xaml::{Extraction, RenderReport, Replacement};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Json;
use sqlx::{PgPool, Row};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RenderRequest {
    replacements: Vec<Replacement>,
}

enum ClaimedJob {
    Extract { id: uuid::Uuid, input: Vec<u8> },
    Render { id: uuid::Uuid, input: Vec<u8>, payload: Value },
}

enum JobOutcome {
    Extract(Extraction),
    Render { report: RenderReport, rendered: Vec<u8> },
    Failed { code: &'static str, message: String },
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .init();
    let _ = dotenvy::dotenv();

    let database_url = match read_database_url() {
        Ok(url) => url,
        Err(err) => {
            tracing::error!(error = %err, "database configuration is missing");
            return ExitCode::from(2);
        }
    };
    let pool = match PgPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(15))
        .connect(&database_url)
        .await
    {
        Ok(pool) => pool,
        Err(err) => {
            tracing::error!(error = %err, "parser could not connect to database");
            return ExitCode::FAILURE;
        }
    };

    let worker_id = format!("pt-parser-{}", uuid::Uuid::now_v7());
    tracing::info!(worker = %worker_id, "parser worker started");

    loop {
        match claim_job(&pool, &worker_id).await {
            Ok(Some(job)) => {
                let job_id = match &job {
                    ClaimedJob::Extract { id, .. } | ClaimedJob::Render { id, .. } => *id,
                };
                let outcome = tokio::task::spawn_blocking(move || process_job(job))
                    .await
                    .unwrap_or_else(|_| JobOutcome::Failed {
                        code: "parser_panic",
                        message: "parser task crashed".into(),
                    });
                if let Err(err) = finish_job(&pool, &worker_id, job_id, outcome).await {
                    tracing::error!(job = %job_id, error = %err, "failed to persist parser result");
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }
            Ok(None) => {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(200)) => {}
                    _ = shutdown_signal() => {
                        tracing::info!("parser worker shutting down");
                        break;
                    }
                }
            }
            Err(err) => {
                tracing::warn!(error = %err, "parser claim failed");
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
    ExitCode::SUCCESS
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    {
        let mut term = match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(sig) => sig,
            Err(_) => {
                ctrl_c.await;
                return;
            }
        };
        tokio::select! {
            _ = ctrl_c => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    ctrl_c.await;
}

async fn claim_job(pool: &PgPool, worker_id: &str) -> Result<Option<ClaimedJob>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        WITH candidate AS (
            SELECT id
            FROM parser_jobs
            WHERE (
                (status = 'queued' AND attempts < 5)
                OR (status = 'running' AND lease_until < now() AND attempts < 5)
            )
            ORDER BY created_at ASC
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE parser_jobs j
        SET status = 'running',
            locked_by = $1,
            lease_until = now() + interval '120 seconds',
            attempts = attempts + 1,
            updated_at = now()
        FROM candidate
        WHERE j.id = candidate.id
        RETURNING j.id, j.kind, j.input, j.payload
        "#,
    )
    .bind(worker_id)
    .fetch_optional(pool)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };
    let id: uuid::Uuid = row.try_get("id")?;
    let kind: String = row.try_get("kind")?;
    let input: Vec<u8> = row.try_get("input")?;
    let payload: Json<Value> = row.try_get("payload")?;
    match kind.as_str() {
        "extract" => Ok(Some(ClaimedJob::Extract { id, input })),
        "render" => Ok(Some(ClaimedJob::Render {
            id,
            input,
            payload: payload.0,
        })),
        _ => Ok(Some(ClaimedJob::Render {
            id,
            input,
            payload: json!({"unknownKind": kind}),
        })),
    }
}

fn process_job(job: ClaimedJob) -> JobOutcome {
    match job {
        ClaimedJob::Extract { input, .. } => match pt_xaml::extract(&input) {
            Ok(extraction) => JobOutcome::Extract(extraction),
            Err(err) => JobOutcome::Failed {
                code: "invalid_xaml",
                message: err.to_string(),
            },
        },
        ClaimedJob::Render {
            input, payload, ..
        } => {
            let request: RenderRequest = match serde_json::from_value(payload) {
                Ok(req) => req,
                Err(_) => {
                    return JobOutcome::Failed {
                        code: "invalid_payload",
                        message: "render payload is invalid".into(),
                    };
                }
            };
            match pt_xaml::render(&input, &request.replacements) {
                Ok(output) => JobOutcome::Render {
                    report: output.report,
                    rendered: output.rendered,
                },
                Err(err) => JobOutcome::Failed {
                    code: "render_error",
                    message: err.to_string(),
                },
            }
        }
    }
}

async fn finish_job(
    pool: &PgPool,
    worker_id: &str,
    job_id: uuid::Uuid,
    outcome: JobOutcome,
) -> Result<(), sqlx::Error> {
    match outcome {
        JobOutcome::Extract(extraction) => {
            let result = Json(json!(extraction));
            sqlx::query(
                r#"
                UPDATE parser_jobs
                SET status = 'done', result = $3, output = NULL, error = NULL,
                    lease_until = NULL, finished_at = now(), updated_at = now()
                WHERE id = $1 AND locked_by = $2
                "#,
            )
            .bind(job_id)
            .bind(worker_id)
            .bind(result)
            .execute(pool)
            .await?;
        }
        JobOutcome::Render { report, rendered } => {
            let result = Json(json!(report));
            sqlx::query(
                r#"
                UPDATE parser_jobs
                SET status = 'done', result = $3, output = $4, error = NULL,
                    lease_until = NULL, finished_at = now(), updated_at = now()
                WHERE id = $1 AND locked_by = $2
                "#,
            )
            .bind(job_id)
            .bind(worker_id)
            .bind(result)
            .bind(rendered)
            .execute(pool)
            .await?;
        }
        JobOutcome::Failed { code, message } => {
            let error = Json(json!({"code": code, "message": message}));
            sqlx::query(
                r#"
                UPDATE parser_jobs
                SET status = 'failed', result = NULL, output = NULL, error = $3,
                    lease_until = NULL, finished_at = now(), updated_at = now()
                WHERE id = $1 AND locked_by = $2
                "#,
            )
            .bind(job_id)
            .bind(worker_id)
            .bind(error)
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}

fn read_database_url() -> Result<String, String> {
    if let Ok(value) = std::env::var("DATABASE_URL") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }
    if let Ok(file) = std::env::var("DATABASE_URL_FILE") {
        let path = file.trim();
        if !path.is_empty() {
            let content = std::fs::read_to_string(path)
                .map_err(|e| format!("could not read DATABASE_URL_FILE {path}: {e}"))?;
            let trimmed = content.trim();
            if !trimmed.is_empty() {
                return Ok(trimmed.to_string());
            }
        }
    }
    Err("DATABASE_URL or DATABASE_URL_FILE is required".into())
}
