use axum::Json;
use axum::extract::{Extension, State};
use axum::http::HeaderValue;
use axum::http::header::SET_COOKIE;
use axum::response::{IntoResponse, Response};
use pt_domain::crypto::{hmac_sha256, random_token};
use pt_store::sqlx::Row;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::access::{Freshness, load_snapshot};
use crate::error::ApiError;
use crate::helpers::{AuditEntry, RequestContext, audit, cookie_header, ok_json};
use crate::state::AppState;

use super::middleware::AuthSession;

pub async fn logout(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
) -> Result<Response, ApiError> {
    let mut tx = state.pool.begin().await?;
    pt_store::sqlx::query("UPDATE sessions SET revoked_at = now() WHERE id = $1")
        .bind(auth.session_id)
        .execute(&mut *tx)
        .await?;
    let remaining = pt_store::sqlx::query(
        r#"
        SELECT count(*)::bigint AS n
        FROM sessions
        WHERE user_id = $1 AND revoked_at IS NULL
          AND idle_expires_at > now() AND absolute_expires_at > now()
        "#,
    )
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    let remaining_count: i64 = Row::try_get(&remaining, "n")?;
    if remaining_count == 0 {
        pt_store::sqlx::query("DELETE FROM github_oauth_credentials WHERE user_id = $1")
            .bind(auth.user_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "auth.logout",
            target_type: "session",
            target_id: &auth.session_id.to_string(),
            outcome: "ok",
            metadata: json!({}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    let clear_cookie = cookie_header(
        &state.cfg.session_cookie_name,
        "",
        "/",
        0,
        state.cfg.cookie_secure,
    );
    let mut response = ok_json(json!({"loggedOut": true})).into_response();
    response.headers_mut().insert(
        SET_COOKIE,
        HeaderValue::from_str(&clear_cookie).map_err(|_| ApiError::internal("cookie error"))?,
    );
    Ok(response)
}

pub async fn session_full(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
) -> Result<Json<Value>, ApiError> {
    let value = build_session_payload(&state, &auth, true).await?;
    Ok(ok_json(value))
}

pub async fn session_context(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
) -> Result<Json<Value>, ApiError> {
    let value = build_session_payload(&state, &auth, false).await?;
    Ok(ok_json(value))
}

async fn build_session_payload(
    state: &AppState,
    auth: &AuthSession,
    include_csrf: bool,
) -> Result<Value, ApiError> {
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    let platform = snapshot.platform_caps(Freshness::Read);
    let mut value = json!({
        "user": {
            "id": snapshot.user_id,
            "githubLogin": snapshot.github_login,
            "displayName": snapshot.display_name,
        },
        "platform": {
            "admin": platform.admin,
            "reviewer": platform.reviewer,
        },
    });
    if include_csrf {
        value["csrfToken"] = json!(auth.csrf_token);
    }
    Ok(value)
}

pub async fn public_meta(State(state): State<AppState>) -> Json<Value> {
    ok_json(json!({
        "authEnabled": state.github.is_configured(),
        "publicUrl": state.cfg.public_url,
    }))
}

pub(super) async fn create_session(state: &AppState, user_id: Uuid) -> Result<String, ApiError> {
    let (_, token) = random_token().map_err(|_| ApiError::internal("random failure"))?;
    let hmac = hmac_sha256(&state.cfg.session_key, token.as_bytes()).to_vec();
    let session_id = Uuid::now_v7();
    pt_store::sqlx::query(
        r#"
        INSERT INTO sessions
            (id, user_id, token_hmac, idle_expires_at, absolute_expires_at)
        VALUES (
            $1, $2, $3,
            now() + ($4 * interval '1 second'),
            now() + ($5 * interval '1 second')
        )
        "#,
    )
    .bind(session_id)
    .bind(user_id)
    .bind(&hmac)
    .bind((state.cfg.session_idle_hours * 3600) as f64)
    .bind((state.cfg.session_absolute_hours * 3600) as f64)
    .execute(&state.pool)
    .await?;
    Ok(token)
}
