use axum::extract::{Extension, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use pt_domain::crypto::{
    constant_time_eq, hmac_sha256, open, password_aad, pkce_challenge, random_token, seal,
};
use pt_store::sqlx::Row;
use serde::Deserialize;
use serde_json::json;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::error::ApiError;
use crate::helpers::{AuditEntry, RequestContext, audit, cookie_header, cookie_value, now};
use crate::state::AppState;

use super::facts::{mark_facts_error, store_identity_facts, upsert_github_credential};
use super::session::create_session;
use super::util::{
    CURRENT_KEY_ID, login_error_url, rate_limited_ip, redirect_response, validate_return_to,
};

#[derive(Deserialize)]
pub struct StartQuery {
    pub return_to: Option<String>,
}

#[derive(Deserialize)]
pub struct CallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

pub async fn github_start(
    State(state): State<AppState>,
    Extension(ctx): Extension<RequestContext>,
    Query(query): Query<StartQuery>,
) -> Result<Response, ApiError> {
    rate_limited_ip(&state, "oauth_start", &ctx, 30, 600).await?;
    let return_to = validate_return_to(query.return_to.as_deref())?;
    if !state.github.is_configured() {
        return Ok(redirect_response(
            &login_error_url(&state.cfg, "github_not_configured"),
            Vec::new(),
        ));
    }

    let (_, state_token) = random_token().map_err(|_| ApiError::internal("random failure"))?;
    let (_, browser_token) = random_token().map_err(|_| ApiError::internal("random failure"))?;
    let (_, verifier) = random_token().map_err(|_| ApiError::internal("random failure"))?;
    let challenge = pkce_challenge(&verifier);
    let attempt_id = Uuid::now_v7();
    let aad = password_aad("oauth_verifier", &attempt_id.to_string());
    let verifier_ciphertext = seal(&state.cfg.oauth_key, &aad, verifier.as_bytes())
        .map_err(|_| ApiError::internal("secret encryption failed"))?;
    let state_hmac = hmac_sha256(&state.cfg.session_key, state_token.as_bytes()).to_vec();
    let browser_hmac = hmac_sha256(&state.cfg.session_key, browser_token.as_bytes()).to_vec();
    let redirect_uri = state.cfg.redirect_uri();
    let expires_at = now() + Duration::minutes(10);

    pt_store::sqlx::query(
        r#"
        INSERT INTO oauth_login_attempts
            (id, state_hmac, browser_hmac, verifier_ciphertext, key_id, redirect_uri, return_to, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(attempt_id)
    .bind(&state_hmac)
    .bind(&browser_hmac)
    .bind(&verifier_ciphertext)
    .bind(CURRENT_KEY_ID)
    .bind(&redirect_uri)
    .bind(&return_to)
    .bind(expires_at)
    .execute(&state.pool)
    .await?;

    let authorize_url = state
        .github
        .authorize_url(&redirect_uri, &state_token, &challenge)
        .map_err(|_| ApiError::internal("could not build GitHub authorization URL"))?;
    let login_cookie = cookie_header(
        &state.cfg.login_cookie_name,
        &browser_token,
        "/",
        600,
        state.cfg.cookie_secure,
    );
    Ok(redirect_response(&authorize_url, vec![login_cookie]))
}

pub async fn github_callback(
    State(state): State<AppState>,
    Extension(ctx): Extension<RequestContext>,
    headers: HeaderMap,
    Query(query): Query<CallbackQuery>,
) -> Result<Response, ApiError> {
    rate_limited_ip(&state, "oauth_callback", &ctx, 60, 600).await?;
    let clear_login = cookie_header(
        &state.cfg.login_cookie_name,
        "",
        "/",
        0,
        state.cfg.cookie_secure,
    );

    if query.error.is_some() {
        return Ok(redirect_response(
            &login_error_url(&state.cfg, "oauth_denied"),
            vec![clear_login],
        ));
    }
    let Some(code) = query.code.filter(|c| !c.is_empty() && c.len() <= 512) else {
        return Ok(redirect_response(
            &login_error_url(&state.cfg, "oauth_failed"),
            vec![clear_login],
        ));
    };
    let Some(state_token) = query.state.filter(|s| !s.is_empty() && s.len() <= 256) else {
        return Ok(redirect_response(
            &login_error_url(&state.cfg, "state_failed"),
            vec![clear_login],
        ));
    };
    let Some(browser_token) = cookie_value(&headers, &state.cfg.login_cookie_name) else {
        return Ok(redirect_response(
            &login_error_url(&state.cfg, "state_failed"),
            vec![clear_login],
        ));
    };
    if browser_token.is_empty() || browser_token.len() > 256 {
        return Ok(redirect_response(
            &login_error_url(&state.cfg, "state_failed"),
            vec![clear_login],
        ));
    }
    if !state.github.is_configured() {
        return Ok(redirect_response(
            &login_error_url(&state.cfg, "github_not_configured"),
            vec![clear_login],
        ));
    }

    let state_hmac = hmac_sha256(&state.cfg.session_key, state_token.as_bytes()).to_vec();
    let browser_hmac = hmac_sha256(&state.cfg.session_key, browser_token.as_bytes()).to_vec();

    let mut tx = state.pool.begin().await?;
    let row = pt_store::sqlx::query(
        r#"
        SELECT id, browser_hmac, verifier_ciphertext, key_id, redirect_uri, return_to, expires_at, consumed_at
        FROM oauth_login_attempts
        WHERE state_hmac = $1
        FOR UPDATE
        "#,
    )
    .bind(&state_hmac)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        tx.rollback().await?;
        return Ok(redirect_response(
            &login_error_url(&state.cfg, "state_failed"),
            vec![clear_login],
        ));
    };
    let attempt_id: Uuid = Row::try_get(&row, "id")?;
    let stored_browser_hmac: Vec<u8> = Row::try_get(&row, "browser_hmac")?;
    let verifier_ciphertext: Vec<u8> = Row::try_get(&row, "verifier_ciphertext")?;
    let key_id: String = Row::try_get(&row, "key_id")?;
    let redirect_uri: String = Row::try_get(&row, "redirect_uri")?;
    let return_to: String = Row::try_get(&row, "return_to")?;
    let expires_at: OffsetDateTime = Row::try_get(&row, "expires_at")?;
    let consumed_at: Option<OffsetDateTime> = Row::try_get(&row, "consumed_at")?;
    if consumed_at.is_some()
        || expires_at <= now()
        || !constant_time_eq(&stored_browser_hmac, &browser_hmac)
    {
        tx.rollback().await?;
        return Ok(redirect_response(
            &login_error_url(&state.cfg, "state_failed"),
            vec![clear_login],
        ));
    }
    pt_store::sqlx::query("UPDATE oauth_login_attempts SET consumed_at = now() WHERE id = $1")
        .bind(attempt_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    if key_id != CURRENT_KEY_ID {
        return Ok(redirect_response(
            &login_error_url(&state.cfg, "oauth_failed"),
            vec![clear_login],
        ));
    }
    let verifier_secret = match open(
        &state.cfg.oauth_key,
        &password_aad("oauth_verifier", &attempt_id.to_string()),
        &verifier_ciphertext,
    ) {
        Ok(secret) => secret,
        Err(_) => {
            return Ok(redirect_response(
                &login_error_url(&state.cfg, "oauth_failed"),
                vec![clear_login],
            ));
        }
    };
    let verifier_str = match std::str::from_utf8(verifier_secret.expose()) {
        Ok(s) => s,
        Err(_) => {
            return Ok(redirect_response(
                &login_error_url(&state.cfg, "oauth_failed"),
                vec![clear_login],
            ));
        }
    };
    let tokens = match state
        .github
        .exchange_code(&code, verifier_str, &redirect_uri)
        .await
    {
        Ok(t) => t,
        Err(err) => {
            tracing::warn!(error = %err, "GitHub OAuth code exchange failed");
            return Ok(redirect_response(
                &login_error_url(&state.cfg, "oauth_exchange_failed"),
                vec![clear_login],
            ));
        }
    };
    drop(verifier_secret);

    let identity = match state.github.get_user(&tokens.access_token).await {
        Ok(identity) => identity,
        Err(err) => {
            tracing::warn!(error = %err, "GitHub identity lookup failed");
            return Ok(redirect_response(
                &login_error_url(&state.cfg, "identity_failed"),
                vec![clear_login],
            ));
        }
    };

    let candidate_id = Uuid::now_v7();
    let user_row = pt_store::sqlx::query(
        r#"
        INSERT INTO users
            (id, github_id, github_login, display_name, account_created_at, facts_status)
        VALUES ($1, $2, $3, $4, $5, 'missing')
        ON CONFLICT (github_id) DO UPDATE
        SET github_login = EXCLUDED.github_login,
            display_name = EXCLUDED.display_name,
            updated_at = now()
        RETURNING id
        "#,
    )
    .bind(candidate_id)
    .bind(identity.id)
    .bind(&identity.login)
    .bind(&identity.name)
    .bind(identity.account_created_at)
    .fetch_one(&state.pool)
    .await?;
    let user_id: Uuid = Row::try_get(&user_row, "id")?;

    let mut bootstrap_admin_granted = false;
    if state.cfg.bootstrap_admins.contains(&identity.id) {
        let inserted = pt_store::sqlx::query(
            r#"
            INSERT INTO manual_role_grants (id, user_id, scope, project_id, role, granted_by)
            SELECT $1, $2, 'platform', NULL, 'platform_admin', NULL
            WHERE NOT EXISTS (
                SELECT 1 FROM manual_role_grants
                WHERE user_id = $2 AND scope = 'platform' AND project_id IS NULL AND role = 'platform_admin'
            )
            ON CONFLICT DO NOTHING
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(user_id)
        .execute(&state.pool)
        .await?;
        bootstrap_admin_granted = inserted.rows_affected() > 0;
    }

    match state.github.fetch_identity_facts(&tokens.access_token).await {
        Ok(facts) => {
            if let Err(err) = store_identity_facts(&state.pool, user_id, &facts).await {
                tracing::warn!(error = %err.message, "failed to store GitHub facts");
            }
        }
        Err(err) => {
            tracing::warn!(error = %err, "GitHub membership/email lookup failed");
            if let Err(mark_err) = mark_facts_error(&state.pool, user_id).await {
                tracing::warn!(error = %mark_err.message, "failed to mark GitHub facts error");
            }
        }
    }

    if let Some(refresh_token) = &tokens.refresh_token {
        let aad = password_aad("github_refresh_token", &user_id.to_string());
        if let Ok(sealed) = seal(&state.cfg.oauth_key, &aad, refresh_token.expose().as_bytes()) {
            if let Err(err) = upsert_github_credential(
                &state.pool,
                user_id,
                &sealed,
                CURRENT_KEY_ID,
                tokens.refresh_expires_at,
                &tokens.scopes,
            )
            .await
            {
                tracing::warn!(error = %err.message, "failed to store GitHub refresh credential");
            }
        }
    }

    let session_token = create_session(&state, user_id).await?;
    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(user_id),
            action: "auth.login",
            target_type: "user",
            target_id: &user_id.to_string(),
            outcome: "ok",
            metadata: json!({
                "githubLogin": identity.login,
                "bootstrapAdminGranted": bootstrap_admin_granted
            }),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    let session_cookie = cookie_header(
        &state.cfg.session_cookie_name,
        &session_token,
        "/",
        state.cfg.session_absolute_hours * 3600,
        state.cfg.cookie_secure,
    );
    let target = format!("{}{}", state.cfg.public_url, return_to);
    Ok(redirect_response(&target, vec![session_cookie, clear_login]))
}
