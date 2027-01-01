use pt_store::sqlx::{PgPool, Row};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::ApiError;
use crate::helpers::ts_opt;
use crate::translation::common::{RepoRaw, hex_bytes};

pub(super) async fn load_repo_raw(
    pool: &PgPool,
    unit_id: Uuid,
    locale: &str,
) -> Result<Option<RepoRaw>, ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT text, text_hash, fallback_hash, commit_sha, observed_at
        FROM repo_baselines
        WHERE unit_id = $1 AND locale = $2
        "#,
    )
    .bind(unit_id)
    .bind(locale)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let text: String = Row::try_get(&row, "text")?;
    let hash: Vec<u8> = Row::try_get(&row, "text_hash")?;
    let fallback_hash: Option<Vec<u8>> = Row::try_get(&row, "fallback_hash")?;
    let commit_sha: Option<String> = Row::try_get(&row, "commit_sha")?;
    let observed_at: Option<OffsetDateTime> = Row::try_get(&row, "observed_at")?;
    let is_fallback = fallback_hash
        .as_ref()
        .map(|f| f == &hash)
        .unwrap_or(false);
    Ok(Some(RepoRaw {
        text,
        hash,
        is_fallback,
        commit_sha,
        observed_at,
    }))
}

pub(super) fn repo_json(repo: Option<&RepoRaw>) -> Value {
    match repo {
        None => Value::Null,
        Some(repo) if repo.is_fallback => json!({
            "text": null,
            "hash": hex_bytes(&repo.hash),
            "isFallback": true,
            "commitSha": repo.commit_sha,
            "observedAt": ts_opt(repo.observed_at),
        }),
        Some(repo) => json!({
            "text": repo.text,
            "hash": hex_bytes(&repo.hash),
            "isFallback": false,
            "commitSha": repo.commit_sha,
            "observedAt": ts_opt(repo.observed_at),
        }),
    }
}
