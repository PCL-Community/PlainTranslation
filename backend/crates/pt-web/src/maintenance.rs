use std::time::Duration;

use pt_store::sqlx::PgPool;

/// Periodically removes expired session/oauth/rate-limit/idempotency rows so
/// externally triggerable tables cannot grow without bound.
pub fn spawn_cleanup(pool: PgPool) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(3600));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            if let Err(err) = cleanup_expired(&pool).await {
                tracing::warn!(error = %err, "expired data cleanup failed");
            }
        }
    });
}

async fn cleanup_expired(pool: &PgPool) -> Result<(), pt_store::sqlx::Error> {
    pt_store::sqlx::query(
        r#"
        DELETE FROM sessions
        WHERE absolute_expires_at < now() - interval '1 day'
           OR (revoked_at IS NOT NULL AND revoked_at < now() - interval '1 day')
        "#,
    )
    .execute(pool)
    .await?;
    pt_store::sqlx::query(
        "DELETE FROM oauth_login_attempts WHERE expires_at < now() - interval '1 day'",
    )
    .execute(pool)
    .await?;
    pt_store::sqlx::query(
        "DELETE FROM rate_limits WHERE window_start < now() - interval '2 days'",
    )
    .execute(pool)
    .await?;
    pt_store::sqlx::query(
        "DELETE FROM idempotency_keys WHERE expires_at < now() - interval '1 day'",
    )
    .execute(pool)
    .await?;
    Ok(())
}
