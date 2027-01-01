use std::collections::{HashMap, HashSet};

use pt_domain::new_id;
use pt_git::{GitError, GitSession};
use pt_store::sqlx::{PgConnection, Row};

use super::constants::MAX_GIT_FILE_BYTES;
use super::reconcile::reconcile_final_state;
use crate::Worker;
use crate::parser::{ExtractionDto, MAX_XAML_BYTES};

pub async fn read_optional_file(
    session: &GitSession,
    path: &str,
) -> Result<Option<(String, Vec<u8>)>, GitError> {
    let Some(file) = session.list_file(path, MAX_GIT_FILE_BYTES).await? else {
        return Ok(None);
    };
    let bytes = session.read_blob(&file, MAX_XAML_BYTES).await?;
    Ok(Some((file.oid, bytes)))
}

fn decode_hash_hex(hex_str: &str) -> Result<Vec<u8>, String> {
    let bytes = hex::decode(hex_str)
        .map_err(|_| "parser returned an invalid text hash".to_string())?;
    if bytes.len() != 32 {
        return Err("parser returned an unexpected hash length".into());
    }
    Ok(bytes)
}

async fn cancel_rounds_for_unit(
    conn: &mut PgConnection,
    unit_id: uuid::Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE suggestions
        SET invalidated_at = now(), invalidation_reason = 'source_changed'
        WHERE invalidated_at IS NULL
          AND round_id IN (
              SELECT id FROM rounds
              WHERE unit_id = $1 AND state IN ('open', 'manual_review')
          )
        "#,
    )
    .bind(unit_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        r#"
        UPDATE rounds
        SET state = 'cancelled', closed_at = COALESCE(closed_at, now()), updated_at = now()
        WHERE unit_id = $1 AND state IN ('open', 'manual_review')
        "#,
    )
    .bind(unit_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn import_source_file(
    worker: &Worker,
    group_id: uuid::Uuid,
    extraction: &ExtractionDto,
) -> Result<u32, String> {
    let mut parsed: Vec<(String, String, Vec<u8>, bool)> =
        Vec::with_capacity(extraction.units.len());
    let mut seen = HashSet::new();
    for unit in &extraction.units {
        if !seen.insert(unit.key.clone()) {
            return Err("parser returned duplicate keys".into());
        }
        let hash = decode_hash_hex(&unit.text_hash)?;
        parsed.push((
            unit.key.clone(),
            unit.text.clone(),
            hash,
            unit.preserve_space,
        ));
    }

    let existing_rows = sqlx::query(
        "SELECT id, key, source_hash, status FROM units WHERE resource_group_id = $1",
    )
    .bind(group_id)
    .fetch_all(&worker.pool)
    .await
    .map_err(|e| format!("database error: {e}"))?;
    let mut existing: HashMap<String, (uuid::Uuid, Vec<u8>, String)> = HashMap::new();
    for row in existing_rows {
        let id: uuid::Uuid = row
            .try_get("id")
            .map_err(|e| format!("database error: {e}"))?;
        let key: String = row
            .try_get("key")
            .map_err(|e| format!("database error: {e}"))?;
        let hash: Vec<u8> = row
            .try_get("source_hash")
            .map_err(|e| format!("database error: {e}"))?;
        let status: String = row
            .try_get("status")
            .map_err(|e| format!("database error: {e}"))?;
        existing.insert(key, (id, hash, status));
    }

    let mut tx = worker
        .pool
        .begin()
        .await
        .map_err(|e| format!("database error: {e}"))?;
    let mut updated = 0u32;
    for (key, text, hash, preserve_space) in &parsed {
        if let Some((unit_id, old_hash, old_status)) = existing.get(key) {
            let changed = old_hash != hash || old_status != "active";
            sqlx::query(
                r#"
                UPDATE units
                SET source_text = $2, source_hash = $3, source_type = 'string',
                    status = 'active', preserve_space = $4, orphaned_at = NULL, updated_at = now()
                WHERE id = $1
                "#,
            )
            .bind(unit_id)
            .bind(text)
            .bind(hash)
            .bind(*preserve_space)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("database error: {e}"))?;
            if changed {
                cancel_rounds_for_unit(&mut tx, *unit_id)
                    .await
                    .map_err(|e| format!("database error: {e}"))?;
                updated += 1;
            }
        } else {
            let unit_id = new_id();
            sqlx::query(
                r#"
                INSERT INTO units
                    (id, resource_group_id, key, source_text, source_hash, source_type,
                     status, preserve_space)
                VALUES ($1, $2, $3, $4, $5, 'string', 'active', $6)
                "#,
            )
            .bind(unit_id)
            .bind(group_id)
            .bind(key)
            .bind(text)
            .bind(hash)
            .bind(*preserve_space)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("database error: {e}"))?;
            updated += 1;
        }
    }
    for (key, (unit_id, _, old_status)) in &existing {
        if !seen.contains(key) && old_status == "active" {
            sqlx::query(
                "UPDATE units SET status = 'orphan', orphaned_at = now(), updated_at = now() WHERE id = $1",
            )
            .bind(unit_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("database error: {e}"))?;
            cancel_rounds_for_unit(&mut tx, *unit_id)
                .await
                .map_err(|e| format!("database error: {e}"))?;
            updated += 1;
        }
    }
    tx.commit()
        .await
        .map_err(|e| format!("database error: {e}"))?;
    Ok(updated)
}

pub async fn import_reference_file(
    worker: &Worker,
    group_id: uuid::Uuid,
    locale: &str,
    extraction: Option<&ExtractionDto>,
) -> Result<(), String> {
    let unit_rows = sqlx::query("SELECT id, key FROM units WHERE resource_group_id = $1")
        .bind(group_id)
        .fetch_all(&worker.pool)
        .await
        .map_err(|e| format!("database error: {e}"))?;
    let mut by_key: HashMap<String, uuid::Uuid> = HashMap::new();
    for row in unit_rows {
        let id: uuid::Uuid = row
            .try_get("id")
            .map_err(|e| format!("database error: {e}"))?;
        let key: String = row
            .try_get("key")
            .map_err(|e| format!("database error: {e}"))?;
        by_key.insert(key, id);
    }
    let existing_rows = sqlx::query(
        r#"
        SELECT urt.unit_id
        FROM unit_reference_texts urt
        JOIN units u ON u.id = urt.unit_id
        WHERE u.resource_group_id = $1 AND urt.locale = $2
        "#,
    )
    .bind(group_id)
    .bind(locale)
    .fetch_all(&worker.pool)
    .await
    .map_err(|e| format!("database error: {e}"))?;
    let existing_ids: HashSet<uuid::Uuid> = existing_rows
        .iter()
        .filter_map(|r| r.try_get::<uuid::Uuid, _>("unit_id").ok())
        .collect();

    let mut tx = worker
        .pool
        .begin()
        .await
        .map_err(|e| format!("database error: {e}"))?;
    let mut seen_ids: HashSet<uuid::Uuid> = HashSet::new();
    if let Some(extraction) = extraction {
        for unit in &extraction.units {
            let Some(unit_id) = by_key.get(&unit.key) else {
                continue;
            };
            let hash = decode_hash_hex(&unit.text_hash)?;
            sqlx::query(
                r#"
                INSERT INTO unit_reference_texts (unit_id, locale, text, text_hash, updated_at)
                VALUES ($1, $2, $3, $4, now())
                ON CONFLICT (unit_id, locale) DO UPDATE
                SET text = EXCLUDED.text, text_hash = EXCLUDED.text_hash, updated_at = now()
                "#,
            )
            .bind(unit_id)
            .bind(locale)
            .bind(&unit.text)
            .bind(&hash)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("database error: {e}"))?;
            seen_ids.insert(*unit_id);
        }
    }
    for unit_id in existing_ids.difference(&seen_ids) {
        sqlx::query("DELETE FROM unit_reference_texts WHERE unit_id = $1 AND locale = $2")
            .bind(unit_id)
            .bind(locale)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("database error: {e}"))?;
    }
    tx.commit()
        .await
        .map_err(|e| format!("database error: {e}"))?;
    Ok(())
}

pub async fn import_target_file(
    worker: &Worker,
    group_id: uuid::Uuid,
    locale: &str,
    extraction: Option<&ExtractionDto>,
    commit_sha: &str,
    blob_sha: Option<&str>,
) -> Result<u32, String> {
    let mut extracted: HashMap<String, (String, Vec<u8>)> = HashMap::new();
    if let Some(extraction) = extraction {
        for unit in &extraction.units {
            let hash = decode_hash_hex(&unit.text_hash)?;
            extracted.insert(unit.key.clone(), (unit.text.clone(), hash));
        }
    }

    let unit_rows = sqlx::query(
        "SELECT id, key, source_hash, status FROM units WHERE resource_group_id = $1",
    )
    .bind(group_id)
    .fetch_all(&worker.pool)
    .await
    .map_err(|e| format!("database error: {e}"))?;
    let mut units = Vec::with_capacity(unit_rows.len());
    for row in unit_rows {
        units.push((
            row.try_get::<uuid::Uuid, _>("id")
                .map_err(|e| format!("database error: {e}"))?,
            row.try_get::<String, _>("key")
                .map_err(|e| format!("database error: {e}"))?,
            row.try_get::<Vec<u8>, _>("source_hash")
                .map_err(|e| format!("database error: {e}"))?,
            row.try_get::<String, _>("status")
                .map_err(|e| format!("database error: {e}"))?,
        ));
    }

    let baseline_rows = sqlx::query(
        r#"
        SELECT rb.unit_id, rb.text_hash, rb.fallback_hash
        FROM repo_baselines rb
        JOIN units u ON u.id = rb.unit_id
        WHERE u.resource_group_id = $1 AND rb.locale = $2
        "#,
    )
    .bind(group_id)
    .bind(locale)
    .fetch_all(&worker.pool)
    .await
    .map_err(|e| format!("database error: {e}"))?;
    let mut existing: HashMap<uuid::Uuid, (Vec<u8>, Option<Vec<u8>>)> = HashMap::new();
    for row in baseline_rows {
        existing.insert(
            row.try_get("unit_id")
                .map_err(|e| format!("database error: {e}"))?,
            (
                row.try_get("text_hash")
                    .map_err(|e| format!("database error: {e}"))?,
                row.try_get("fallback_hash")
                    .map_err(|e| format!("database error: {e}"))?,
            ),
        );
    }

    let mut tx = worker
        .pool
        .begin()
        .await
        .map_err(|e| format!("database error: {e}"))?;
    let mut changed = 0u32;
    let commit = commit_sha.to_string();
    for (unit_id, key, source_hash, unit_status) in &units {
        let new_value = extracted.get(key);
        match (new_value, existing.get(unit_id)) {
            (Some((text, hash)), previous) => {
                let fallback_hash: Option<Vec<u8>> = previous.and_then(|(old_hash, fb)| {
                    fb.as_ref().filter(|_| old_hash == hash).cloned()
                });
                if previous
                    .map(|(old_hash, _)| old_hash != hash)
                    .unwrap_or(true)
                {
                    changed += 1;
                }
                sqlx::query(
                    r#"
                    INSERT INTO repo_baselines
                        (unit_id, locale, text, text_hash, blob_sha, commit_sha, fallback_hash, observed_at)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, now())
                    ON CONFLICT (unit_id, locale) DO UPDATE
                    SET text = EXCLUDED.text, text_hash = EXCLUDED.text_hash,
                        blob_sha = EXCLUDED.blob_sha, commit_sha = EXCLUDED.commit_sha,
                        fallback_hash = EXCLUDED.fallback_hash, observed_at = now()
                    "#,
                )
                .bind(unit_id)
                .bind(locale)
                .bind(text)
                .bind(hash)
                .bind(blob_sha.unwrap_or(""))
                .bind(&commit)
                .bind(&fallback_hash)
                .execute(&mut *tx)
                .await
                .map_err(|e| format!("database error: {e}"))?;
                let repo = Some((hash.as_slice(), text.as_str()));
                reconcile_final_state(
                    &mut tx,
                    *unit_id,
                    locale,
                    source_hash,
                    unit_status,
                    repo,
                    &commit,
                )
                .await
                .map_err(|e| format!("database error: {e}"))?;
            }
            (None, previous) => {
                if previous.is_some() {
                    sqlx::query("DELETE FROM repo_baselines WHERE unit_id = $1 AND locale = $2")
                        .bind(unit_id)
                        .bind(locale)
                        .execute(&mut *tx)
                        .await
                        .map_err(|e| format!("database error: {e}"))?;
                    changed += 1;
                }
                reconcile_final_state(
                    &mut tx,
                    *unit_id,
                    locale,
                    source_hash,
                    unit_status,
                    None,
                    &commit,
                )
                .await
                .map_err(|e| format!("database error: {e}"))?;
            }
        }
    }
    tx.commit()
        .await
        .map_err(|e| format!("database error: {e}"))?;
    Ok(changed)
}
