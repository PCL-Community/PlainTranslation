use std::net::SocketAddr;
use std::process::ExitCode;

use pt_web::app::{build_app_state, build_router};
use pt_web::config::AppConfig;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .init();
    let _ = dotenvy::dotenv();

    let config = match AppConfig::from_env() {
        Ok(config) => config,
        Err(err) => {
            tracing::error!(error = %err, "invalid configuration");
            return ExitCode::from(2);
        }
    };
    if std::env::var("PT_AUTO_MIGRATE").ok().as_deref() == Some("1") {
        let pool = match pt_store::connect(&config.database_url, 2).await {
            Ok(pool) => pool,
            Err(err) => {
                tracing::error!(error = %err, "could not connect for migrations");
                return ExitCode::FAILURE;
            }
        };
        if let Err(err) = pt_store::run_migrations(&pool).await {
            tracing::error!(error = %err, "automatic migrations failed");
            return ExitCode::FAILURE;
        }
    }
    let bind_addr = match config.bind_addr.parse::<SocketAddr>() {
        Ok(addr) => addr,
        Err(err) => {
            tracing::error!(error = %err, "invalid PT_BIND_ADDR");
            return ExitCode::from(2);
        }
    };
    let state = match build_app_state(config).await {
        Ok(state) => state,
        Err(err) => {
            tracing::error!(error = %err, "could not initialize application");
            return ExitCode::FAILURE;
        }
    };
    let app = {
        pt_web::maintenance::spawn_cleanup(state.pool.clone());
        build_router(state)
    };
    let listener = match TcpListener::bind(bind_addr).await {
        Ok(listener) => listener,
        Err(err) => {
            tracing::error!(error = %err, "could not bind HTTP listener");
            return ExitCode::FAILURE;
        }
    };
    tracing::info!(addr = %bind_addr, "pt-web listening");
    let service = app.into_make_service_with_connect_info::<SocketAddr>();
    if let Err(err) = axum::serve(listener, service)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        tracing::error!(error = %err, "HTTP server error");
        return ExitCode::FAILURE;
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
