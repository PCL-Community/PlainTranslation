use std::net::SocketAddr;
use std::time::Instant;

use axum::Router;
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::Json;
use serde_json::json;

use crate::admin;
use crate::auth;
use crate::auth::auth_middleware;
use crate::config::AppConfig;
use crate::content;
use crate::error::ApiError;
use crate::helpers::request_context;
use crate::projects;
use crate::state::AppState;
use crate::translation::read;
use crate::translation::write;

pub fn build_router(state: AppState) -> Router {
    let protected = Router::new()
        .route("/auth/logout", post(auth::logout))
        .route("/api/v1/session", get(auth::session_full))
        .route("/api/v1/session/context", get(auth::session_context))
        .route(
            "/api/v1/projects",
            get(projects::list_projects).post(projects::create_project),
        )
        .route(
            "/api/v1/projects/{project_id}",
            get(projects::get_project).patch(projects::update_project),
        )
        .route(
            "/api/v1/projects/{project_id}/components",
            get(projects::list_components).post(projects::create_component),
        )
        .route(
            "/api/v1/projects/{project_id}/glossary",
            get(content::list_glossary).post(content::create_glossary_term),
        )
        .route(
            "/api/v1/glossary/{term_id}",
            patch(content::update_glossary_term).delete(content::delete_glossary_term),
        )
        .route(
            "/api/v1/projects/{project_id}/announcements",
            get(content::list_project_announcements)
                .post(content::create_project_announcement),
        )
        .route(
            "/api/v1/projects/{project_id}/rules",
            get(admin::project_list_rules).post(admin::project_create_rule),
        )
        .route(
            "/api/v1/projects/{project_id}/grants",
            get(admin::project_list_grants).post(admin::project_create_grant),
        )
        .route(
            "/api/v1/components/{component_id}",
            patch(projects::update_component),
        )
        .route(
            "/api/v1/components/{component_id}/credential",
            put(projects::put_component_credential),
        )
        .route(
            "/api/v1/components/{component_id}/resource-groups",
            get(projects::list_resource_groups).post(projects::create_resource_group),
        )
        .route(
            "/api/v1/resource-groups/{group_id}",
            patch(projects::update_resource_group),
        )
        .route(
            "/api/v1/components/{component_id}/sync",
            post(projects::trigger_sync),
        )
        .route(
            "/api/v1/components/{component_id}/sync-runs",
            get(projects::list_sync_runs),
        )
        .route(
            "/api/v1/components/{component_id}/units",
            get(read::list_units),
        )
        .route(
            "/api/v1/components/{component_id}/units/counts",
            get(read::unit_counts),
        )
        .route(
            "/api/v1/components/{component_id}/units/{unit_id}/neighbor",
            get(read::unit_neighbor),
        )
        .route(
            "/api/v1/components/{component_id}/conflicts",
            get(read::list_conflicts),
        )
        .route(
            "/api/v1/components/{component_id}/announcements",
            post(content::create_component_announcement),
        )
        .route("/api/v1/units/{unit_id}", get(read::get_unit_workspace))
        .route(
            "/api/v1/units/{unit_id}/suggestions",
            post(write::create_suggestion),
        )
        .route("/api/v1/rounds/{round_id}/vote", put(write::put_vote))
        .route(
            "/api/v1/rounds/{round_id}/finalize",
            post(write::finalize_round),
        )
        .route(
            "/api/v1/suggestions/{suggestion_id}/withdraw",
            post(write::withdraw_suggestion),
        )
        .route(
            "/api/v1/finalizations/{finalization_id}/revoke",
            post(write::revoke_finalization),
        )
        .route(
            "/api/v1/conflicts/{conflict_id}/resolve",
            post(write::resolve_conflict),
        )
        .route(
            "/api/v1/announcements",
            get(content::list_announcements_feed).post(content::create_global_announcement),
        )
        .route(
            "/api/v1/announcements/{announcement_id}",
            patch(content::update_announcement).delete(content::archive_announcement),
        )
        .route("/api/v1/admin/users", get(admin::admin_list_users))
        .route(
            "/api/v1/admin/rules",
            get(admin::admin_list_rules).post(admin::admin_create_rule),
        )
        .route("/api/v1/rules/{rule_id}", patch(admin::update_rule))
        .route(
            "/api/v1/admin/grants",
            get(admin::admin_list_grants).post(admin::admin_create_grant),
        )
        .route("/api/v1/grants/{grant_id}/revoke", post(admin::revoke_grant))
        .route(
            "/api/v1/admin/host-keys",
            get(admin::admin_list_host_keys).post(admin::admin_add_host_key),
        )
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ));

    let public = Router::new()
        .route("/healthz", get(health))
        .route("/readyz", get(ready))
        .route("/api/v1/meta", get(auth::public_meta))
        .route("/auth/github/start", get(auth::github_start))
        .route("/auth/github/callback", get(auth::github_callback));

    let body_limit = state.cfg.max_body_bytes;
    Router::new()
        .merge(public)
        .merge(protected)
        .fallback(not_found)
        .layer(DefaultBodyLimit::max(body_limit))
        .layer(middleware::from_fn(security_and_context_middleware))
        .with_state(state)
}

async fn security_and_context_middleware(mut req: Request, next: Next) -> Response {
    let started = Instant::now();
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let peer = req
        .extensions()
        .get::<axum::extract::ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0);
    let ctx = request_context(req.headers(), peer);
    let request_id = ctx.request_id.clone();
    req.extensions_mut().insert(ctx);
    let mut response = next.run(req).await;
    if let Ok(value) = HeaderValue::from_str(&request_id) {
        response.headers_mut().insert("x-request-id", value);
    }
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static("DENY"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000; includeSubDomains"),
    );
    tracing::info!(
        method = %method,
        path = %path,
        status = response.status().as_u16(),
        elapsed_ms = started.elapsed().as_millis() as u64,
        "request completed"
    );
    response
}

async fn health() -> impl IntoResponse {
    Json(json!({"status": "ok"}))
}

async fn ready(State(state): State<AppState>) -> Result<Json<serde_json::Value>, ApiError> {
    pt_store::sqlx::query("SELECT 1").execute(&state.pool).await?;
    Ok(Json(json!({"status": "ready", "authEnabled": state.github.is_configured()})))
}

async fn not_found(method: Method, req: Request) -> Response {
    let _ = method;
    let _ = req;
    ApiError::new(StatusCode::NOT_FOUND, "route_not_found", "route not found").into_response()
}

pub async fn build_app_state(config: AppConfig) -> Result<AppState, String> {
    let pool = pt_store::connect(&config.database_url, 20)
        .await
        .map_err(|e| format!("database connection failed: {e}"))?;
    let github = crate::github::GithubClient::new(
        &config.github_oauth_base,
        &config.github_api_base,
        config.github_client_id.clone(),
        config.github_client_secret.clone(),
        config.egress_proxy.as_deref(),
    )
    .map_err(|e| format!("GitHub client configuration failed: {e}"))?;
    Ok(AppState {
        pool,
        cfg: std::sync::Arc::new(config),
        github,
        fact_refresh_locks: std::sync::Arc::new(crate::state::FactRefreshLocks::default()),
        auth_failures: std::sync::Arc::new(crate::state::AuthFailureLimiter::default()),
    })
}
