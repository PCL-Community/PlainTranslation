use std::collections::BTreeMap;

use pt_git::{CommitChange, GitError};
use pt_store::sqlx::Row;
use thiserror::Error;
use uuid::Uuid;

use crate::Worker;
use crate::gitops::{
    ComponentConfig, ProjectInfo, open_git_session, upsert_active_conflict,
};
use crate::parser::{ReplacementDto, render_xaml};

#[derive(Debug, Error)]
pub enum ExportFatal {
    #[error("git error: {0}")]
    Git(#[from] GitError),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("{message}")]
    Failed { code: &'static str, message: String },
}

#[derive(Debug, Default)]
pub struct ExportResult {
    pub finals_pushed: u32,
    pub pushed_commit_sha: Option<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
struct ExportCandidate {
    finalization_id: Uuid,
    unit_id: Uuid,
    locale: String,
    text: String,
    text_hash: Vec<u8>,
    base_repo_text_hash: Option<Vec<u8>>,
    key: String,
    source_hash: Vec<u8>,
    group_id: Uuid,
    target_path: String,
    source_path: String,
    observed_hash: Option<Vec<u8>>,
    observed_text: Option<String>,
}

#[derive(Debug, Clone)]
enum FileOrigin {
    Existing,
    Created,
}

#[derive(Debug, Clone)]
struct AppliedFinal {
    finalization_id: Uuid,
    unit_id: Uuid,
    locale: String,
    text: String,
    text_hash: Vec<u8>,
}

#[derive(Debug, Clone)]
struct AppliedFile {
    origin: FileOrigin,
    blob_oid: String,
    group_id: Uuid,
    locale: String,
    applied: Vec<AppliedFinal>,
}

#[derive(Debug, Clone)]
struct ConflictWrite {
    unit_id: Uuid,
    locale: String,
    finalization_id: Uuid,
    expected_hash: Option<Vec<u8>>,
    observed_hash: Option<Vec<u8>>,
    observed_text: Option<String>,
}

async fn load_candidates(
    worker: &Worker,
    component: &ComponentConfig,
    project: &ProjectInfo,
) -> Result<Vec<ExportCandidate>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT f.id AS finalization_id, f.unit_id, f.locale, f.text, f.text_hash,
               f.base_repo_text_hash, u.key, u.source_hash,
               rg.id AS group_id, rgf.repo_path AS target_path,
               src.repo_path AS source_path,
               rb.text_hash AS observed_hash, rb.text AS observed_text
        FROM finalizations f
        JOIN units u ON u.id = f.unit_id
        JOIN resource_groups rg ON rg.id = u.resource_group_id
        JOIN resource_group_files rgf
          ON rgf.group_id = rg.id AND rgf.locale = f.locale
        JOIN resource_group_files src
          ON src.group_id = rg.id AND src.locale = $3
        JOIN project_locales pl
          ON pl.project_id = $2 AND pl.locale = f.locale AND pl.is_target
        LEFT JOIN repo_baselines rb
          ON rb.unit_id = f.unit_id AND rb.locale = f.locale
        WHERE rg.component_id = $1
          AND f.superseded_at IS NULL
          AND f.revoked_at IS NULL
          AND f.pushed_at IS NULL
          AND u.status = 'active'
          AND f.base_source_hash = u.source_hash
          AND NOT EXISTS (
              SELECT 1 FROM sync_conflicts sc
              WHERE sc.unit_id = f.unit_id AND sc.locale = f.locale AND sc.resolved_at IS NULL
          )
        ORDER BY rgf.repo_path ASC, u.key ASC, f.id ASC
        "#,
    )
    .bind(component.id)
    .bind(project.id)
    .bind(&project.source_locale)
    .fetch_all(&worker.pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(ExportCandidate {
            finalization_id: Row::try_get(&row, "finalization_id")?,
            unit_id: Row::try_get(&row, "unit_id")?,
            locale: Row::try_get(&row, "locale")?,
            text: Row::try_get(&row, "text")?,
            text_hash: Row::try_get(&row, "text_hash")?,
            base_repo_text_hash: Row::try_get(&row, "base_repo_text_hash")?,
            key: Row::try_get(&row, "key")?,
            source_hash: Row::try_get(&row, "source_hash")?,
            group_id: Row::try_get(&row, "group_id")?,
            target_path: Row::try_get(&row, "target_path")?,
            source_path: Row::try_get(&row, "source_path")?,
            observed_hash: Row::try_get(&row, "observed_hash")?,
            observed_text: Row::try_get(&row, "observed_text")?,
        });
    }
    Ok(out)
}

async fn write_conflicts(
    worker: &Worker,
    conflicts: &[ConflictWrite],
    commit_sha: &str,
) -> Result<(), ExportFatal> {
    if conflicts.is_empty() {
        return Ok(());
    }
    let mut tx = worker.pool.begin().await?;
    for conflict in conflicts {
        upsert_active_conflict(
            &mut tx,
            conflict.unit_id,
            &conflict.locale,
            conflict.finalization_id,
            conflict.expected_hash.as_deref(),
            conflict.observed_hash.as_deref(),
            conflict.observed_text.as_deref(),
            commit_sha,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn apply_push_success(
    worker: &Worker,
    applied_files: &[AppliedFile],
    pushed_commit: &str,
) -> Result<u32, sqlx::Error> {
    let mut tx = worker.pool.begin().await?;
    let mut finals_pushed = 0u32;
    for file in applied_files {
        match file.origin {
            FileOrigin::Existing => {
                for applied in &file.applied {
                    sqlx::query(
                        r#"
                        INSERT INTO repo_baselines
                            (unit_id, locale, text, text_hash, blob_sha, commit_sha, fallback_hash, observed_at)
                        VALUES ($1, $2, $3, $4, $5, $6, NULL, now())
                        ON CONFLICT (unit_id, locale) DO UPDATE
                        SET text = EXCLUDED.text, text_hash = EXCLUDED.text_hash,
                            blob_sha = EXCLUDED.blob_sha, commit_sha = EXCLUDED.commit_sha,
                            fallback_hash = NULL, observed_at = now()
                        "#,
                    )
                    .bind(applied.unit_id)
                    .bind(&applied.locale)
                    .bind(&applied.text)
                    .bind(&applied.text_hash)
                    .bind(&file.blob_oid)
                    .bind(pushed_commit)
                    .execute(&mut *tx)
                    .await?;
                }
            }
            FileOrigin::Created => {
                let unit_rows = sqlx::query(
                    r#"
                    SELECT id, key, source_text, source_hash
                    FROM units
                    WHERE resource_group_id = $1 AND status = 'active'
                    ORDER BY key ASC
                    "#,
                )
                .bind(file.group_id)
                .fetch_all(&mut *tx)
                .await?;
                let applied_by_unit: std::collections::HashMap<Uuid, &AppliedFinal> = file
                    .applied
                    .iter()
                    .map(|a| (a.unit_id, a))
                    .collect();
                for row in unit_rows {
                    let unit_id: Uuid = Row::try_get(&row, "id")?;
                    if let Some(applied) = applied_by_unit.get(&unit_id) {
                        sqlx::query(
                            r#"
                            INSERT INTO repo_baselines
                                (unit_id, locale, text, text_hash, blob_sha, commit_sha, fallback_hash, observed_at)
                            VALUES ($1, $2, $3, $4, $5, $6, NULL, now())
                            ON CONFLICT (unit_id, locale) DO UPDATE
                            SET text = EXCLUDED.text, text_hash = EXCLUDED.text_hash,
                                blob_sha = EXCLUDED.blob_sha, commit_sha = EXCLUDED.commit_sha,
                                fallback_hash = NULL, observed_at = now()
                            "#,
                        )
                        .bind(unit_id)
                        .bind(&file.locale)
                        .bind(&applied.text)
                        .bind(&applied.text_hash)
                        .bind(&file.blob_oid)
                        .bind(pushed_commit)
                        .execute(&mut *tx)
                        .await?;
                    } else {
                        let source_text: String = Row::try_get(&row, "source_text")?;
                        let source_hash: Vec<u8> = Row::try_get(&row, "source_hash")?;
                        sqlx::query(
                            r#"
                            INSERT INTO repo_baselines
                                (unit_id, locale, text, text_hash, blob_sha, commit_sha, fallback_hash, observed_at)
                            VALUES ($1, $2, $3, $4, $5, $6, $4, now())
                            ON CONFLICT (unit_id, locale) DO UPDATE
                            SET text = EXCLUDED.text, text_hash = EXCLUDED.text_hash,
                                blob_sha = EXCLUDED.blob_sha, commit_sha = EXCLUDED.commit_sha,
                                fallback_hash = EXCLUDED.fallback_hash, observed_at = now()
                            "#,
                        )
                        .bind(unit_id)
                        .bind(&file.locale)
                        .bind(&source_text)
                        .bind(&source_hash)
                        .bind(&file.blob_oid)
                        .bind(pushed_commit)
                        .execute(&mut *tx)
                        .await?;
                    }
                }
            }
        }
    }
    for file in applied_files {
        for applied in &file.applied {
            let updated = sqlx::query(
                r#"
                UPDATE finalizations
                SET pushed_at = now(), pushed_commit_sha = $2
                WHERE id = $1 AND superseded_at IS NULL AND revoked_at IS NULL
                "#,
            )
            .bind(applied.finalization_id)
            .bind(pushed_commit)
            .execute(&mut *tx)
            .await?;
            let _ = updated;
            finals_pushed += 1;
        }
    }
    tx.commit().await?;
    Ok(finals_pushed)
}

pub async fn export_pending(
    worker: &Worker,
    component: &ComponentConfig,
    project: &ProjectInfo,
    credential: Option<pt_git::GitCredential>,
    run_id: Uuid,
) -> Result<ExportResult, ExportFatal> {
    let candidates = load_candidates(worker, component, project).await?;
    if candidates.is_empty() {
        return Ok(ExportResult::default());
    }

    let mut result = ExportResult::default();
    let mut grouped: BTreeMap<String, (Uuid, String, String, Vec<ExportCandidate>)> = BTreeMap::new();
    for candidate in candidates {
        let entry = grouped.entry(candidate.target_path.clone()).or_insert_with(|| {
            (
                candidate.group_id,
                candidate.locale.clone(),
                candidate.source_path.clone(),
                Vec::new(),
            )
        });
        entry.3.push(candidate);
    }

    for attempt in 1..=3u8 {
        let session = open_git_session(worker, component, credential.clone(), true).await?;
        let tip = session.tip_sha().to_string();
        let mut changes: Vec<CommitChange> = Vec::new();
        let mut applied_files: Vec<AppliedFile> = Vec::new();
        let mut file_errors: Vec<String> = Vec::new();

        for (target_path, (group_id, locale, source_path, group_candidates)) in &grouped {
            let target_current = match session.list_file(target_path, crate::gitops::MAX_GIT_FILE_BYTES).await {
                Ok(v) => v,
                Err(err) => {
                    file_errors.push(format!("{target_path}: {err}"));
                    continue;
                }
            };
            let (origin, base_bytes) = if let Some(file) = target_current {
                match session.read_blob(&file, crate::parser::MAX_XAML_BYTES).await {
                    Ok(bytes) => (FileOrigin::Existing, bytes),
                    Err(err) => {
                        file_errors.push(format!("{target_path}: {err}"));
                        continue;
                    }
                }
            } else {
                match session.list_file(source_path, crate::gitops::MAX_GIT_FILE_BYTES).await {
                    Ok(Some(source_file)) => {
                        match session.read_blob(&source_file, crate::parser::MAX_XAML_BYTES).await {
                            Ok(bytes) => (FileOrigin::Created, bytes),
                            Err(err) => {
                                file_errors.push(format!("{target_path}: source template error: {err}"));
                                continue;
                            }
                        }
                    }
                    Ok(None) => {
                        file_errors.push(format!(
                            "{target_path}: source file {source_path} is missing; cannot create target"
                        ));
                        continue;
                    }
                    Err(err) => {
                        file_errors.push(format!("{target_path}: source template error: {err}"));
                        continue;
                    }
                }
            };

            let mut replacements: Vec<ReplacementDto> = Vec::new();
            let mut replacement_map: BTreeMap<String, &ExportCandidate> = BTreeMap::new();
            let mut conflicts: Vec<ConflictWrite> = Vec::new();

            for candidate in group_candidates {
                match &origin {
                    FileOrigin::Existing => {
                        if let Some(expected) = &candidate.base_repo_text_hash {
                            replacements.push(ReplacementDto {
                                key: candidate.key.clone(),
                                expected_text_hash: hex::encode(expected),
                                new_text: candidate.text.clone(),
                            });
                            replacement_map.insert(candidate.key.clone(), candidate);
                        } else {
                            conflicts.push(ConflictWrite {
                                unit_id: candidate.unit_id,
                                locale: candidate.locale.clone(),
                                finalization_id: candidate.finalization_id,
                                expected_hash: None,
                                observed_hash: candidate.observed_hash.clone(),
                                observed_text: candidate.observed_text.clone(),
                            });
                        }
                    }
                    FileOrigin::Created => {
                        if candidate.base_repo_text_hash.is_none() {
                            replacements.push(ReplacementDto {
                                key: candidate.key.clone(),
                                expected_text_hash: hex::encode(&candidate.source_hash),
                                new_text: candidate.text.clone(),
                            });
                            replacement_map.insert(candidate.key.clone(), candidate);
                        } else {
                            conflicts.push(ConflictWrite {
                                unit_id: candidate.unit_id,
                                locale: candidate.locale.clone(),
                                finalization_id: candidate.finalization_id,
                                expected_hash: candidate.base_repo_text_hash.clone(),
                                observed_hash: None,
                                observed_text: None,
                            });
                        }
                    }
                }
            }

            if replacements.is_empty() {
                write_conflicts(worker, &conflicts, &tip).await?;
                continue;
            }

            let (report, rendered) = match render_xaml(&worker.pool, base_bytes.clone(), replacements).await {
                Ok(v) => v,
                Err(err) => {
                    write_conflicts(worker, &conflicts, &tip).await?;
                    file_errors.push(format!("{target_path}: parser render failed: {err}"));
                    continue;
                }
            };

            for conflict in &report.conflicts {
                if let Some(candidate) = replacement_map.get(&conflict.key) {
                    conflicts.push(ConflictWrite {
                        unit_id: candidate.unit_id,
                        locale: candidate.locale.clone(),
                        finalization_id: candidate.finalization_id,
                        expected_hash: candidate.base_repo_text_hash.clone().or_else(|| {
                            if matches!(&origin, FileOrigin::Created) {
                                Some(candidate.source_hash.clone())
                            } else {
                                None
                            }
                        }),
                        observed_hash: conflict
                            .current_text_hash
                            .as_deref()
                            .and_then(|h| hex::decode(h).ok()),
                        observed_text: None,
                    });
                }
            }
            write_conflicts(worker, &conflicts, &tip).await?;

            let applied: Vec<AppliedFinal> = report
                .applied
                .iter()
                .filter_map(|key| replacement_map.get(key).map(|candidate| AppliedFinal {
                    finalization_id: candidate.finalization_id,
                    unit_id: candidate.unit_id,
                    locale: candidate.locale.clone(),
                    text: candidate.text.clone(),
                    text_hash: candidate.text_hash.clone(),
                }))
                .collect();
            if applied.is_empty() {
                continue;
            }
            let oid = match session.write_blob(&rendered).await {
                Ok(oid) => oid,
                Err(err) => {
                    file_errors.push(format!("{target_path}: {err}"));
                    continue;
                }
            };
            changes.push(CommitChange {
                path: target_path.clone(),
                oid: oid.clone(),
            });
            applied_files.push(AppliedFile {
                origin: origin.clone(),
                blob_oid: oid,
                group_id: *group_id,
                locale: locale.clone(),
                applied,
            });
        }

        if changes.is_empty() {
            result.errors.extend(file_errors);
            return Ok(result);
        }

        let message = format!(
            "chore(i18n): sync approved translations\n\nTranslation-Sync-Id: {run_id}\n",
        );
        match session.commit_and_push(&changes, &message).await {
            Ok(push) => {
                let pushed = apply_push_success(worker, &applied_files, &push.commit_sha).await?;
                result.finals_pushed += pushed;
                result.pushed_commit_sha = Some(push.commit_sha);
                result.errors.extend(file_errors);
                return Ok(result);
            }
            Err(GitError::NonFastForward) => {
                if attempt < 3 {
                    tracing::warn!(component = %component.id, attempt, "non-fast-forward push; retrying with a fresh fetch");
                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                    continue;
                }
                return Err(ExportFatal::Failed {
                    code: "push_non_fast_forward",
                    message: "the remote branch advanced during all push retries".into(),
                });
            }
            Err(GitError::ProtectedBranch(msg)) => {
                return Err(ExportFatal::Failed {
                    code: "branch_protected",
                    message: format!("remote branch rejected the push: {msg}"),
                });
            }
            Err(GitError::PushRejected(msg)) => {
                return Err(ExportFatal::Failed {
                    code: "push_rejected",
                    message: format!("remote rejected the push: {msg}"),
                });
            }
            Err(err) => {
                return Err(ExportFatal::Failed {
                    code: "push_failed",
                    message: err.to_string(),
                });
            }
        }
    }
    Err(ExportFatal::Failed {
        code: "push_failed",
        message: "export did not complete".into(),
    })
}
