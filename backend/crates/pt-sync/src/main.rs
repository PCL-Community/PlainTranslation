mod export;
mod gitops;
mod parser;
mod runner;
mod votes;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use pt_domain::crypto::decode_key;
use pt_domain::new_id;
use pt_store::sqlx::postgres::PgPoolOptions;
use pt_store::sqlx::pool::PoolConnection;
use pt_store::sqlx::types::Json;
use pt_store::sqlx::{PgPool, Postgres, Row};
use serde_json::Value;
use tokio::time::sleep;
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

const ADVISORY_LOCK_NAMESPACE: i32 = 20_564;

pub(crate) struct Worker {
    pub pool: PgPool,
    pub credential_key: [u8; 32],
    pub egress_proxy: Option<String>,
    pub static_known_hosts: String,
    pub require_pq_kex: bool,
    pub allow_local_for_tests: bool,
    pub local_remote_override: Option<String>,
    pub askpass_exe: PathBuf,
    pub worker_id: String,
}

struct Config {
    database_url: String,
    credential_key: [u8; 32],
    egress_proxy: Option<String>,
    static_known_hosts: String,
    require_pq_kex: bool,
    allow_local_for_tests: bool,
    local_remote_override: Option<String>,
    askpass_exe: PathBuf,
}

struct ClaimedJob {
    id: Uuid,
    payload: Value,
}

fn main() -> ExitCode {
    if pt_git::is_askpass_invocation() {
        return pt_git::run_askpass_helper();
    }
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("could not start tokio runtime: {err}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(async_main())
}

async fn async_main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .init();
    let _ = dotenvy::dotenv();

    let config = match load_config() {
        Ok(config) => config,
        Err(err) => {
            tracing::error!(error = %err, "invalid configuration");
            return ExitCode::from(2);
        }
    };
    let pool = match PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(15))
        .connect(&config.database_url)
        .await
    {
        Ok(pool) => pool,
        Err(err) => {
            tracing::error!(error = %err, "could not connect to database");
            return ExitCode::FAILURE;
        }
    };
    let worker = Worker {
        pool,
        credential_key: config.credential_key,
        egress_proxy: config.egress_proxy,
        static_known_hosts: config.static_known_hosts,
        require_pq_kex: config.require_pq_kex,
        allow_local_for_tests: config.allow_local_for_tests,
        local_remote_override: config.local_remote_override,
        askpass_exe: config.askpass_exe,
        worker_id: format!("pt-sync-{}", new_id()),
    };
    tracing::info!(worker = %worker.worker_id, "sync worker started");
    if worker.allow_local_for_tests {
        tracing::warn!("PT_GIT_ALLOW_LOCAL_FOR_TESTS is enabled; this setting is for test environments only");
    }

    let mut last_vote_tick = Instant::now() - Duration::from_secs(60);
    let mut last_periodic_tick = Instant::now() - Duration::from_secs(120);

    loop {
        match claim_job(&worker).await {
            Ok(Some(job)) => {
                handle_claimed_job(&worker, job).await;
                continue;
            }
            Ok(None) => {}
            Err(err) => {
                tracing::warn!(error = %err, "job claim failed");
                sleep(Duration::from_secs(1)).await;
                continue;
            }
        }

        if last_vote_tick.elapsed() >= Duration::from_secs(2) {
            match votes::close_due_rounds(&worker).await {
                Ok(n) if n > 0 => tracing::info!(rounds = n, "closed due voting rounds"),
                Ok(_) => {}
                Err(err) => tracing::warn!(error = %err, "due voting round scan failed"),
            }
            last_vote_tick = Instant::now();
        }
        if last_periodic_tick.elapsed() >= Duration::from_secs(30) {
            match votes::enqueue_periodic_syncs(&worker).await {
                Ok(n) if n > 0 => tracing::info!(components = n, "enqueued periodic sync runs"),
                Ok(_) => {}
                Err(err) => tracing::warn!(error = %err, "periodic sync scan failed"),
            }
            last_periodic_tick = Instant::now();
        }

        tokio::select! {
            _ = sleep(Duration::from_millis(250)) => {}
            _ = shutdown_signal() => {
                tracing::info!("sync worker shutting down");
                break;
            }
        }
    }
    ExitCode::SUCCESS
}

async fn claim_job(worker: &Worker) -> Result<Option<ClaimedJob>, sqlx::Error> {
    let row = pt_store::sqlx::query(
        r#"
        WITH candidate AS (
            SELECT id
            FROM jobs
            WHERE (
                (status = 'queued' AND run_at <= now() AND attempts < max_attempts)
                OR (status = 'running' AND lease_until < now() AND attempts < max_attempts)
            )
            ORDER BY run_at ASC, created_at ASC
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE jobs j
        SET status = 'running',
            attempts = attempts + 1,
            locked_by = $1,
            lease_until = now() + interval '30 minutes',
            updated_at = now()
        FROM candidate
        WHERE j.id = candidate.id
        RETURNING j.id, j.payload
        "#,
    )
    .bind(&worker.worker_id)
    .fetch_optional(&worker.pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let id: Uuid = Row::try_get(&row, "id")?;
    let payload: Json<Value> = Row::try_get(&row, "payload")?;
    Ok(Some(ClaimedJob { id, payload: payload.0 }))
}

async fn mark_job_failed(
    worker: &Worker,
    job_id: Uuid,
    error: &str,
) -> Result<(), sqlx::Error> {
    pt_store::sqlx::query(
        r#"
        UPDATE jobs
        SET status = 'failed', last_error = $2, lease_until = NULL, updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(job_id)
    .bind(error)
    .execute(&worker.pool)
    .await?;
    Ok(())
}

async fn handle_claimed_job(worker: &Worker, job: ClaimedJob) {
    let run_id = match job
        .payload
        .get("runId")
        .and_then(Value::as_str)
        .and_then(|v| Uuid::parse_str(v).ok())
    {
        Some(id) => id,
        None => {
            let _ = mark_job_failed(worker, job.id, "job payload is missing a valid runId").await;
            return;
        }
    };

    let component_row = match pt_store::sqlx::query(
        "SELECT component_id FROM sync_runs WHERE id = $1",
    )
    .bind(run_id)
    .fetch_optional(&worker.pool)
    .await
    {
        Ok(Some(row)) => row,
        Ok(None) => {
            let _ = mark_job_failed(worker, job.id, "sync run does not exist").await;
            return;
        }
        Err(err) => {
            tracing::warn!(error = %err, "failed to look up sync run");
            return;
        }
    };
    let component_id: Uuid = match Row::try_get(&component_row, "component_id") {
        Ok(id) => id,
        Err(err) => {
            tracing::warn!(error = %err, "failed to decode component id");
            return;
        }
    };
    let component_key = component_id.to_string();

    let mut lock_conn: PoolConnection<Postgres> = match worker.pool.acquire().await {
        Ok(conn) => conn,
        Err(err) => {
            tracing::warn!(error = %err, "failed to acquire advisory lock connection");
            return;
        }
    };
    let locked: bool = match pt_store::sqlx::query_scalar(
        "SELECT pg_try_advisory_lock(hashtext($1), $2)",
    )
    .bind(&component_key)
    .bind(ADVISORY_LOCK_NAMESPACE)
    .fetch_one(&mut *lock_conn)
    .await
    {
        Ok(locked) => locked,
        Err(err) => {
            tracing::warn!(error = %err, "failed to acquire advisory lock");
            return;
        }
    };
    if !locked {
        let _ = pt_store::sqlx::query(
            r#"
            UPDATE jobs
            SET status = 'queued', locked_by = NULL, lease_until = NULL, updated_at = now()
            WHERE id = $1 AND locked_by = $2
            "#,
        )
        .bind(job.id)
        .bind(&worker.worker_id)
        .execute(&worker.pool)
        .await;
        sleep(Duration::from_millis(500)).await;
        return;
    }

    let outcome = process_locked_job(worker, job.id, run_id).await;

    if let Err(err) = pt_store::sqlx::query_scalar::<_, bool>(
        "SELECT pg_advisory_unlock(hashtext($1), $2)",
    )
    .bind(&component_key)
    .bind(ADVISORY_LOCK_NAMESPACE)
    .fetch_one(&mut *lock_conn)
    .await
    {
        tracing::warn!(error = %err, "failed to release advisory lock");
    }
    drop(lock_conn);

    if let Err(err) = outcome {
        tracing::warn!(error = %err, run = %run_id, "sync job processing failed");
    }
}

async fn process_locked_job(worker: &Worker, job_id: Uuid, run_id: Uuid) -> Result<(), String> {
    let start = match runner::start_run(worker, run_id).await {
        Ok(start) => start,
        Err(sqlx::Error::RowNotFound) => {
            let _ = mark_job_failed(worker, job_id, "sync run could not be started").await;
            return Ok(());
        }
        Err(err) => return Err(format!("start_run failed: {err}")),
    };
    let result = runner::execute_run(worker, start).await;
    match runner::finish_run(worker, run_id, job_id, &result).await {
        Ok(()) => {
            tracing::info!(
                run = %run_id,
                status = result.status,
                files = result.files_scanned,
                units = result.units_updated,
                pushed = result.finals_pushed,
                "sync run completed"
            );
            Ok(())
        }
        Err(err) => Err(format!("finish_run failed: {err}")),
    }
}

fn load_config() -> Result<Config, String> {
    let database_url = pt_store::database_url_from_env()?;
    let credential_key = match read_secret("PT_GIT_CREDENTIAL_KEY")? {
        Some(value) => decode_key(&value).map_err(|_| "PT_GIT_CREDENTIAL_KEY is invalid".to_string())?,
        None => return Err("PT_GIT_CREDENTIAL_KEY is required".into()),
    };
    let egress_proxy = std::env::var("PT_EGRESS_PROXY")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let static_known_hosts = match std::env::var("PT_KNOWN_HOSTS_FILE")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
    {
        Some(path) => std::fs::read_to_string(&path)
            .map_err(|e| format!("could not read PT_KNOWN_HOSTS_FILE {path}: {e}"))?,
        None => String::new(),
    };
    let require_pq_kex = env_bool("PT_SYNC_REQUIRE_PQ_KEX", true);
    let allow_local_for_tests = env_bool("PT_GIT_ALLOW_LOCAL_FOR_TESTS", false);
    let local_remote_override = std::env::var("PT_GIT_LOCAL_REMOTE_URL")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    if local_remote_override.is_some() && !allow_local_for_tests {
        return Err(
            "PT_GIT_LOCAL_REMOTE_URL requires PT_GIT_ALLOW_LOCAL_FOR_TESTS=1 (test environments only)"
                .into(),
        );
    }
    let askpass_exe = std::env::current_exe()
        .map_err(|e| format!("could not resolve current executable: {e}"))?;
    Ok(Config {
        database_url,
        credential_key,
        egress_proxy,
        static_known_hosts,
        require_pq_kex,
        allow_local_for_tests,
        local_remote_override,
        askpass_exe,
    })
}

fn read_secret(name: &str) -> Result<Option<String>, String> {
    if let Ok(file) = std::env::var(format!("{name}_FILE")) {
        let content = std::fs::read_to_string(file.trim())
            .map_err(|e| format!("could not read {name}_FILE: {e}"))?;
        let trimmed = content.trim().to_string();
        return Ok((!trimmed.is_empty()).then_some(trimmed));
    }
    Ok(std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty()))
}

fn env_bool(name: &str, default: bool) -> bool {
    match std::env::var(name) {
        Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => true,
            "0" | "false" | "no" | "off" => false,
            _ => default,
        },
        Err(_) => default,
    }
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
