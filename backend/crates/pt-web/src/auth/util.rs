use axum::http::HeaderValue;
use axum::http::StatusCode;
use axum::http::header::{LOCATION, SET_COOKIE};
use axum::response::{IntoResponse, Response};

use crate::config::AppConfig;
use crate::error::ApiError;
use crate::helpers::{RequestContext, hashed_bucket, rate_limit};
use crate::state::AppState;

pub const CURRENT_KEY_ID: &str = "v1";

pub(super) fn validate_return_to(input: Option<&str>) -> Result<String, ApiError> {
    let Some(raw) = input else {
        return Ok("/projects".into());
    };
    if raw.is_empty()
        || raw.len() > 512
        || !raw.starts_with('/')
        || raw.starts_with("//")
        || raw.contains('\\')
        || raw.chars().any(|c| c.is_control())
        || raw.starts_with("/auth/")
        || raw.starts_with("/api/")
    {
        return Err(ApiError::bad_request(
            "return_to must be a local application path",
        ));
    }
    Ok(raw.to_string())
}

pub(super) fn login_error_url(cfg: &AppConfig, code: &str) -> String {
    format!("{}/login?error={code}", cfg.public_url)
}

pub(super) fn redirect_response(location: &str, cookies: Vec<String>) -> Response {
    let mut response = StatusCode::SEE_OTHER.into_response();
    if let Ok(value) = HeaderValue::from_str(location) {
        response.headers_mut().insert(LOCATION, value);
    }
    for cookie in cookies {
        if let Ok(value) = HeaderValue::from_str(&cookie) {
            response.headers_mut().append(SET_COOKIE, value);
        }
    }
    response
}

pub(super) async fn rate_limited_ip(
    state: &AppState,
    prefix: &str,
    ctx: &RequestContext,
    limit: i64,
    window_seconds: i64,
) -> Result<(), ApiError> {
    let bucket = hashed_bucket(&state.cfg, prefix, &ctx.client_ip.to_string());
    rate_limit(&state.pool, &bucket, limit, window_seconds).await
}
