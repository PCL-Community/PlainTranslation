use pt_domain::new_id;
use pt_store::sqlx::{PgConnection, Row};

pub(crate) async fn upsert_active_conflict(
    conn: &mut PgConnection,
    unit_id: uuid::Uuid,
    locale: &str,
    finalization_id: uuid::Uuid,
    expected_hash: Option<&[u8]>,
    observed_hash: Option<&[u8]>,
    observed_text: Option<&str>,
    commit_sha: &str,
) -> Result<(), sqlx::Error> {
    let existing = sqlx::query(
        r#"
        SELECT id FROM sync_conflicts
        WHERE unit_id = $1 AND locale = $2 AND resolved_at IS NULL
        FOR UPDATE
        "#,
    )
    .bind(unit_id)
    .bind(locale)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(row) = existing {
        let id: uuid::Uuid = Row::try_get(&row, "id")?;
        sqlx::query(
            r#"
            UPDATE sync_conflicts
            SET finalization_id = $2, expected_text_hash = $3, observed_text_hash = $4,
                observed_text = $5, commit_sha = $6
            WHERE id = $1
            "#,
        )
        .bind(id)
        .bind(finalization_id)
        .bind(expected_hash)
        .bind(observed_hash)
        .bind(observed_text)
        .bind(commit_sha)
        .execute(&mut *conn)
        .await?;
    } else {
        sqlx::query(
            r#"
            INSERT INTO sync_conflicts
                (id, unit_id, locale, finalization_id, expected_text_hash,
                 observed_text_hash, observed_text, commit_sha)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(new_id())
        .bind(unit_id)
        .bind(locale)
        .bind(finalization_id)
        .bind(expected_hash)
        .bind(observed_hash)
        .bind(observed_text)
        .bind(commit_sha)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub(crate) async fn reconcile_final_state(
    conn: &mut PgConnection,
    unit_id: uuid::Uuid,
    locale: &str,
    source_hash: &[u8],
    unit_status: &str,
    repo: Option<(&[u8], &str)>,
    commit_sha: &str,
) -> Result<bool, sqlx::Error> {
    let final_row = sqlx::query(
        r#"
        SELECT id, text_hash, base_source_hash, base_repo_text_hash
        FROM finalizations
        WHERE unit_id = $1 AND locale = $2
          AND superseded_at IS NULL AND revoked_at IS NULL
        LIMIT 1
        FOR UPDATE
        "#,
    )
    .bind(unit_id)
    .bind(locale)
    .fetch_optional(&mut *conn)
    .await?;
    let conflict_row = sqlx::query(
        "SELECT id FROM sync_conflicts WHERE unit_id = $1 AND locale = $2 AND resolved_at IS NULL FOR UPDATE",
    )
    .bind(unit_id)
    .bind(locale)
    .fetch_optional(&mut *conn)
    .await?;
    let conflict_id: Option<uuid::Uuid> = match &conflict_row {
        Some(row) => Some(Row::try_get(row, "id")?),
        None => None,
    };

    let Some(final_row) = final_row else {
        if let Some(cid) = conflict_id {
            sqlx::query(
                r#"
                UPDATE sync_conflicts
                SET resolved_at = now(), resolved_by = NULL, resolution = 'accept_repo'
                WHERE id = $1
                "#,
            )
            .bind(cid)
            .execute(&mut *conn)
            .await?;
        }
        return Ok(false);
    };
    let finalization_id: uuid::Uuid = Row::try_get(&final_row, "id")?;
    let final_text_hash: Vec<u8> = Row::try_get(&final_row, "text_hash")?;
    let base_source_hash: Vec<u8> = Row::try_get(&final_row, "base_source_hash")?;
    let base_repo_text_hash: Option<Vec<u8>> = Row::try_get(&final_row, "base_repo_text_hash")?;
    if unit_status != "active" || base_source_hash.as_slice() != source_hash {
        return Ok(false);
    }
    let new_hash = repo.map(|(h, _)| h);
    if new_hash == Some(final_text_hash.as_slice()) {
        sqlx::query(
            r#"
            UPDATE finalizations
            SET pushed_at = COALESCE(pushed_at, now()),
                pushed_commit_sha = COALESCE(pushed_commit_sha, $2)
            WHERE id = $1
            "#,
        )
        .bind(finalization_id)
        .bind(commit_sha)
        .execute(&mut *conn)
        .await?;
        if let Some(cid) = conflict_id {
            sqlx::query(
                r#"
                UPDATE sync_conflicts
                SET resolved_at = now(), resolved_by = NULL, resolution = 'reapply_final'
                WHERE id = $1
                "#,
            )
            .bind(cid)
            .execute(&mut *conn)
            .await?;
        }
        return Ok(false);
    }
    if new_hash == base_repo_text_hash.as_deref() {
        if let Some(cid) = conflict_id {
            sqlx::query(
                r#"
                UPDATE sync_conflicts
                SET resolved_at = now(), resolved_by = NULL, resolution = 'reapply_final'
                WHERE id = $1
                "#,
            )
            .bind(cid)
            .execute(&mut *conn)
            .await?;
        }
        return Ok(false);
    }
    upsert_active_conflict(
        conn,
        unit_id,
        locale,
        finalization_id,
        base_repo_text_hash.as_deref(),
        new_hash,
        repo.map(|(_, text)| text),
        commit_sha,
    )
    .await?;
    Ok(true)
}
