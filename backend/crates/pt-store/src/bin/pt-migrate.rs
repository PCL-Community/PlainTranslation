use std::process::ExitCode;

use pt_store::sqlx::postgres::PgPoolOptions;
use pt_store::{connect, run_migrations};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with_target(false)
        .init();

    let _ = dotenvy::dotenv();
    let url = match pt_store::database_url_from_env() {
        Ok(url) => url,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::from(2);
        }
    };
    let connection_result = if std::env::var("PT_MIGRATE_WAIT_SECONDS").is_ok() {
        let secs: u64 = std::env::var("PT_MIGRATE_WAIT_SECONDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(30);
        PgPoolOptions::new()
            .max_connections(2)
            .acquire_timeout(std::time::Duration::from_secs(secs))
            .connect(&url)
            .await
            .map_err(pt_store::StoreError::Database)
    } else {
        connect(&url, 2).await
    };
    let pool = match connection_result {
        Ok(pool) => pool,
        Err(err) => {
            tracing::error!(error = %err, "could not connect to database");
            return ExitCode::FAILURE;
        }
    };

    match run_migrations(&pool).await {
        Ok(()) => {
            tracing::info!("migrations applied");
            ExitCode::SUCCESS
        }
        Err(err) => {
            tracing::error!(error = %err, "migration failed");
            ExitCode::FAILURE
        }
    }
}
