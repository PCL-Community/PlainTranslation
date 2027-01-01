use axum::extract::{Request, State};
use axum::http::header::{CONTENT_TYPE, ORIGIN};
use axum::http::{HeaderMap, Method};
use axum::middleware::Next;
use axum::response::Response;
use pt_domain::crypto::constant_time_eq;
use pt_store::sqlx::Row;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::config::AppConfig;
use crate::error::ApiError;
use crate::helpers::{RequestContext, cookie_value, csrf_token, now, token_hmac};
use crate::state::AppState;

use super::facts::ensure_facts_fresh;

#[derive(Clone, Debug)]
pub struct AuthSession {
    pub session_id: Uuid,
    pub user_id: Uuid,
    pub csrf_token: String,
}

pub async fn auth_middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let token = cookie_value(req.headers(), &state.cfg.session_cookie_name)
        .ok_or_else(ApiError::unauthenticated)?;
    if token.is_empty() || token.len() > 256 {
        return Err(ApiError::unauthenticated());
    }
    let client_ip = req
        .extensions()
        .get::<RequestContext>()
        .map(|ctx| ctx.client_ip);
    if let Some(ip) = client_ip {
        if state.auth_failures.is_limited(ip) {
            return Err(ApiError::too_many_requests());
        }
    }
    let token_hmac = token_hmac(&state.cfg.session_key, &token);
    let row = pt_store::sqlx::query(
        r#"
        SELECT s.id, s.user_id, s.last_seen_at, u.facts_synced_at
        FROM sessions s
        JOIN users u ON u.id = s.user_id
        WHERE s.token_hmac = $1
          AND s.revoked_at IS NULL
          AND s.idle_expires_at > now()
          AND s.absolute_expires_at > now()
        "#,
    )
    .bind(&token_hmac)
    .fetch_optional(&state.pool)
    .await?;
    let Some(row) = row else {
        if let Some(ip) = client_ip {
            state.auth_failures.record_failure(ip);
        }
        return Err(ApiError::unauthenticated());
    };
    let session_id: Uuid = Row::try_get(&row, "id")?;
    let user_id: Uuid = Row::try_get(&row, "user_id")?;
    let last_seen_at: OffsetDateTime = Row::try_get(&row, "last_seen_at")?;
    let facts_synced_at: Option<OffsetDateTime> = Row::try_get(&row, "facts_synced_at")?;
    let csrf = csrf_token(&state.cfg, session_id);

    if !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        verify_csrf(&state.cfg, req.headers(), &csrf)?;
    }

    if now() - last_seen_at > Duration::seconds(60) {
        let idle_seconds = state.cfg.session_idle_hours * 3600;
        pt_store::sqlx::query(
            r#"
            UPDATE sessions
            SET last_seen_at = now(),
                idle_expires_at = LEAST(now() + ($2 * interval '1 second'), absolute_expires_at)
            WHERE id = $1
            "#,
        )
        .bind(session_id)
        .bind(idle_seconds as f64)
        .execute(&state.pool)
        .await?;
    }

    let ttl = state.cfg.github_facts_ttl_read_seconds;
    let stale = facts_synced_at
        .map(|ts| now() - ts > Duration::seconds(ttl))
        .unwrap_or(true);
    if stale {
        if let Err(err) = ensure_facts_fresh(&state, user_id, ttl).await {
            tracing::warn!(error = %err.message, "GitHub facts refresh failed");
        }
    }

    req.extensions_mut().insert(AuthSession {
        session_id,
        user_id,
        csrf_token: csrf,
    });
    Ok(next.run(req).await)
}

fn verify_csrf(cfg: &AppConfig, headers: &HeaderMap, expected: &str) -> Result<(), ApiError> {
    let origin = headers
        .get(ORIGIN)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            ApiError::forbidden("missing Origin header on state-changing request")
        })?;
    if origin != cfg.public_url {
        return Err(ApiError::forbidden("cross-origin request rejected"));
    }
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !content_type
        .split(';')
        .next()
        .map(|v| v.trim().eq_ignore_ascii_case("application/json"))
        .unwrap_or(false)
    {
        return Err(ApiError::forbidden(
            "state-changing requests must use application/json",
        ));
    }
    let provided = headers
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::forbidden("missing CSRF token"))?;
    if !constant_time_eq(provided.as_bytes(), expected.as_bytes()) {
        return Err(ApiError::forbidden("invalid CSRF token"));
    }
    Ok(())
}
