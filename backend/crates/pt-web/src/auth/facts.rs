use pt_domain::crypto::{open, password_aad, seal};
use pt_store::sqlx::{PgPool, Row};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::error::ApiError;
use crate::github::FetchedFacts;
use crate::helpers::now;
use crate::state::AppState;

use super::util::CURRENT_KEY_ID;

pub async fn ensure_facts_fresh(
    state: &AppState,
    user_id: Uuid,
    min_interval_secs: i64,
) -> Result<bool, ApiError> {
    let row = pt_store::sqlx::query("SELECT facts_synced_at FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(ApiError::unauthenticated)?;
    let synced_at: Option<OffsetDateTime> = Row::try_get(&row, "facts_synced_at")?;
    if let Some(ts) = synced_at {
        if now() - ts <= Duration::seconds(min_interval_secs) {
            return Ok(false);
        }
    }
    refresh_github_facts(state, user_id, min_interval_secs).await
}

pub async fn ensure_write_facts_fresh(state: &AppState, user_id: Uuid) -> Result<(), ApiError> {
    let ttl = state.cfg.github_facts_ttl_write_seconds;
    let row = pt_store::sqlx::query("SELECT facts_synced_at FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(ApiError::unauthenticated)?;
    let synced_at: Option<OffsetDateTime> = Row::try_get(&row, "facts_synced_at")?;
    let due = synced_at
        .map(|ts| now() - ts > Duration::seconds(ttl))
        .unwrap_or(true);
    if due && state.github.is_configured() {
        if let Err(err) = refresh_github_facts(state, user_id, ttl).await {
            tracing::warn!(error = %err.message, "write-time GitHub facts refresh failed");
        }
    }
    Ok(())
}

async fn refresh_github_facts(
    state: &AppState,
    user_id: Uuid,
    min_interval_secs: i64,
) -> Result<bool, ApiError> {
    if !state.github.is_configured() {
        return Ok(false);
    }
    // Coalesce concurrent refreshes for the same user in this process. No
    // database connection or row lock is held across the network calls below.
    let _refresh_guard = state.fact_refresh_locks.acquire(user_id).await;

    let cred_row = pt_store::sqlx::query(
        r#"
        SELECT c.token_ciphertext, c.key_id, c.refresh_expires_at, u.facts_synced_at
        FROM github_oauth_credentials c
        JOIN users u ON u.id = c.user_id
        WHERE c.user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some(cred_row) = cred_row else {
        return Ok(false);
    };
    let synced_at: Option<OffsetDateTime> = Row::try_get(&cred_row, "facts_synced_at")?;
    if let Some(ts) = synced_at {
        if now() - ts <= Duration::seconds(min_interval_secs) {
            return Ok(false);
        }
    }

    let ciphertext: Vec<u8> = Row::try_get(&cred_row, "token_ciphertext")?;
    let key_id: String = Row::try_get(&cred_row, "key_id")?;
    let refresh_expires_at: Option<OffsetDateTime> =
        Row::try_get(&cred_row, "refresh_expires_at")?;
    if key_id != CURRENT_KEY_ID
        || refresh_expires_at
            .map(|ts| ts <= now())
            .unwrap_or(false)
    {
        remove_stale_credential_and_mark_error(state, user_id, &ciphertext, &key_id).await?;
        return Ok(false);
    }

    let refresh_secret = match open(
        &state.cfg.oauth_key,
        &password_aad("github_refresh_token", &user_id.to_string()),
        &ciphertext,
    ) {
        Ok(secret) => secret,
        Err(_) => {
            remove_stale_credential_and_mark_error(state, user_id, &ciphertext, &key_id).await?;
            return Ok(false);
        }
    };

    let refreshed = match state.github.refresh_access_token(&refresh_secret).await {
        Ok(tokens) => tokens,
        Err(err) => {
            tracing::warn!(user = %user_id, error = %err, "GitHub refresh token exchange failed");
            let fatal = err.to_string().contains("bad_refresh_token")
                || err.to_string().contains("invalid_grant")
                || err.to_string().contains("unauthorized");
            mark_refresh_error_if_unchanged(state, user_id, &ciphertext, &key_id, fatal).await?;
            return Ok(false);
        }
    };
    drop(refresh_secret);

    if let Some(new_refresh) = &refreshed.refresh_token {
        let sealed = seal(
            &state.cfg.oauth_key,
            &password_aad("github_refresh_token", &user_id.to_string()),
            new_refresh.expose().as_bytes(),
        )
        .map_err(|_| ApiError::internal("secret encryption failed"))?;
        let mut tx = state.pool.begin().await?;
        // Conditional update (or re-insert after a concurrent cleanup): never
        // overwrite a newer rotated token written by another replica.
        pt_store::sqlx::query(
            r#"
            INSERT INTO github_oauth_credentials
                (user_id, token_ciphertext, key_id, refresh_expires_at, scopes)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (user_id) DO UPDATE
            SET token_ciphertext = EXCLUDED.token_ciphertext,
                key_id = EXCLUDED.key_id,
                refresh_expires_at = COALESCE(EXCLUDED.refresh_expires_at, github_oauth_credentials.refresh_expires_at),
                scopes = EXCLUDED.scopes,
                updated_at = now()
            WHERE github_oauth_credentials.token_ciphertext = $6
              AND github_oauth_credentials.key_id = $7
            "#,
        )
        .bind(user_id)
        .bind(&sealed)
        .bind(CURRENT_KEY_ID)
        .bind(refreshed.refresh_expires_at)
        .bind(&refreshed.scopes)
        .bind(&ciphertext)
        .bind(&key_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
    }

    match state.github.fetch_identity_facts(&refreshed.access_token).await {
        Ok(facts) => {
            let mut tx = state.pool.begin().await?;
            store_identity_facts_in_tx(&mut tx, user_id, &facts).await?;
            tx.commit().await?;
            Ok(true)
        }
        Err(err) => {
            tracing::warn!(user = %user_id, error = %err, "GitHub facts fetch failed after refresh");
            let mut tx = state.pool.begin().await?;
            upsert_facts_error_in_tx(&mut tx, user_id).await?;
            tx.commit().await?;
            Ok(false)
        }
    }
}

async fn remove_stale_credential_and_mark_error(
    state: &AppState,
    user_id: Uuid,
    ciphertext: &[u8],
    key_id: &str,
) -> Result<(), ApiError> {
    let mut tx = state.pool.begin().await?;
    let deleted = pt_store::sqlx::query(
        "DELETE FROM github_oauth_credentials WHERE user_id = $1 AND token_ciphertext = $2 AND key_id = $3",
    )
    .bind(user_id)
    .bind(ciphertext)
    .bind(key_id)
    .execute(&mut *tx)
    .await?;
    if deleted.rows_affected() > 0 {
        upsert_facts_error_in_tx(&mut tx, user_id).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn mark_refresh_error_if_unchanged(
    state: &AppState,
    user_id: Uuid,
    ciphertext: &[u8],
    key_id: &str,
    fatal: bool,
) -> Result<(), ApiError> {
    let mut tx = state.pool.begin().await?;
    let current = pt_store::sqlx::query(
        "SELECT token_ciphertext, key_id FROM github_oauth_credentials WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(current) = current else {
        tx.commit().await?;
        return Ok(());
    };
    let current_ciphertext: Vec<u8> = Row::try_get(&current, "token_ciphertext")?;
    let current_key_id: String = Row::try_get(&current, "key_id")?;
    if current_ciphertext == ciphertext && current_key_id == key_id {
        if fatal {
            pt_store::sqlx::query(
                "DELETE FROM github_oauth_credentials WHERE user_id = $1 AND token_ciphertext = $2 AND key_id = $3",
            )
            .bind(user_id)
            .bind(ciphertext)
            .bind(key_id)
            .execute(&mut *tx)
            .await?;
        }
        upsert_facts_error_in_tx(&mut tx, user_id).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub(super) async fn upsert_github_credential(
    pool: &PgPool,
    user_id: Uuid,
    ciphertext: &[u8],
    key_id: &str,
    refresh_expires_at: Option<OffsetDateTime>,
    scopes: &str,
) -> Result<(), ApiError> {
    let updated = pt_store::sqlx::query(
        r#"
        UPDATE github_oauth_credentials
        SET token_ciphertext = $2,
            key_id = $3,
            refresh_expires_at = $4,
            scopes = $5,
            updated_at = now()
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .bind(ciphertext)
    .bind(key_id)
    .bind(refresh_expires_at)
    .bind(scopes)
    .execute(pool)
    .await?;
    if updated.rows_affected() == 0 {
        pt_store::sqlx::query(
            r#"
            INSERT INTO github_oauth_credentials
                (user_id, token_ciphertext, key_id, refresh_expires_at, scopes)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(user_id)
        .bind(ciphertext)
        .bind(key_id)
        .bind(refresh_expires_at)
        .bind(scopes)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub(super) async fn store_identity_facts(
    pool: &PgPool,
    user_id: Uuid,
    facts: &FetchedFacts,
) -> Result<(), ApiError> {
    let mut tx = pool.begin().await?;
    store_identity_facts_in_tx(&mut tx, user_id, facts).await?;
    tx.commit().await?;
    Ok(())
}

async fn store_identity_facts_in_tx(
    tx: &mut pt_store::sqlx::Transaction<'_, pt_store::sqlx::Postgres>,
    user_id: Uuid,
    facts: &FetchedFacts,
) -> Result<(), ApiError> {
    pt_store::sqlx::query(
        r#"
        UPDATE users
        SET primary_email_domain = $2,
            email_verified = $3,
            facts_status = 'ok',
            facts_synced_at = now(),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .bind(&facts.primary_email_domain)
    .bind(facts.email_verified)
    .execute(&mut **tx)
    .await?;
    pt_store::sqlx::query("DELETE FROM github_org_memberships WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    pt_store::sqlx::query("DELETE FROM github_team_memberships WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    for (org_id, login) in &facts.orgs {
        pt_store::sqlx::query(
            "INSERT INTO github_org_memberships (user_id, org_id, org_login) VALUES ($1, $2, $3)",
        )
        .bind(user_id)
        .bind(org_id)
        .bind(login)
        .execute(&mut **tx)
        .await?;
    }
    for (org_id, team_id, slug) in &facts.teams {
        pt_store::sqlx::query(
            "INSERT INTO github_team_memberships (user_id, org_id, team_id, team_slug) VALUES ($1, $2, $3, $4)",
        )
        .bind(user_id)
        .bind(org_id)
        .bind(team_id)
        .bind(slug)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

pub(super) async fn mark_facts_error(pool: &PgPool, user_id: Uuid) -> Result<(), ApiError> {
    let mut tx = pool.begin().await?;
    upsert_facts_error_in_tx(&mut tx, user_id).await?;
    tx.commit().await?;
    Ok(())
}

async fn upsert_facts_error_in_tx(
    tx: &mut pt_store::sqlx::Transaction<'_, pt_store::sqlx::Postgres>,
    user_id: Uuid,
) -> Result<(), ApiError> {
    pt_store::sqlx::query(
        r#"
        UPDATE users
        SET facts_status = 'error', facts_synced_at = now(), updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
