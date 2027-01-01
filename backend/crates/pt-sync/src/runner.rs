use pt_git::{GitError, GitSession};
use pt_store::sqlx::Row;
use pt_store::sync_queue::{EnqueueError, EnqueueOutcome, enqueue_sync_run};
use uuid::Uuid;

use crate::Worker;
use crate::export::{ExportFatal, export_pending};
use crate::gitops::{
    ComponentConfig, ProjectInfo, ResourceGroup, load_credential, load_project_info,
    load_resource_groups, open_git_session, read_optional_file,
};
use crate::parser::extract_xaml;

pub struct StartInfo {
    pub run_id: Uuid,
    pub component: ComponentConfig,
}

pub struct RunResult {
    pub status: &'static str,
    pub error_code: Option<&'static str>,
    pub message: Option<String>,
    pub files_scanned: i32,
    pub units_updated: i32,
    pub finals_pushed: i32,
    pub base_commit_sha: Option<String>,
    pub pushed_commit_sha: Option<String>,
}

impl RunResult {
    fn failed(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status: "failed",
            error_code: Some(code),
            message: Some(truncate(&message.into(), 1800)),
            files_scanned: 0,
            units_updated: 0,
            finals_pushed: 0,
            base_commit_sha: None,
            pushed_commit_sha: None,
        }
    }
}

fn truncate(input: &str, max_chars: usize) -> String {
    let cleaned: String = input
        .chars()
        .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let mut out: String = trimmed.chars().take(max_chars).collect();
        out.push('…');
        out
    }
}

fn join_errors(errors: &[String]) -> String {
    truncate(&errors.join("; "), 1800)
}

pub async fn start_run(worker: &Worker, run_id: Uuid) -> Result<StartInfo, sqlx::Error> {
    let component_id_row = pt_store::sqlx::query("SELECT component_id FROM sync_runs WHERE id = $1")
        .bind(run_id)
        .fetch_optional(&worker.pool)
        .await?;
    let Some(component_id_row) = component_id_row else {
        return Err(sqlx::Error::RowNotFound);
    };
    let component_id: Uuid = Row::try_get(&component_id_row, "component_id")?;
    let mut tx = worker.pool.begin().await?;
    let row = pt_store::sqlx::query(
        r#"
        SELECT id, project_id, git_scheme, git_host, git_port, git_path, ssh_user,
               branch, sync_enabled, archived_at
        FROM components
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(component_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        tx.rollback().await?;
        return Err(sqlx::Error::RowNotFound);
    };
    let component = ComponentConfig {
        id: Row::try_get(&row, "id")?,
        project_id: Row::try_get(&row, "project_id")?,
        git_scheme: Row::try_get(&row, "git_scheme")?,
        git_host: Row::try_get(&row, "git_host")?,
        git_port: Row::try_get(&row, "git_port")?,
        git_path: Row::try_get(&row, "git_path")?,
        ssh_user: Row::try_get(&row, "ssh_user")?,
        branch: Row::try_get(&row, "branch")?,
        sync_enabled: Row::try_get(&row, "sync_enabled")?,
    };
    pt_store::sqlx::query(
        "UPDATE components SET resync_requested = false, updated_at = now() WHERE id = $1",
    )
    .bind(component_id)
    .execute(&mut *tx)
    .await?;
    let updated = pt_store::sqlx::query(
        r#"
        UPDATE sync_runs
        SET status = 'running', phase = 'fetching', started_at = COALESCE(started_at, now()),
            finished_at = NULL, error_code = NULL, message = NULL, updated_at = now()
        WHERE id = $1 AND status IN ('queued', 'running')
        "#,
    )
    .bind(run_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        tx.rollback().await?;
        return Err(sqlx::Error::RowNotFound);
    }
    tx.commit().await?;
    let archived_at: Option<time::OffsetDateTime> = Row::try_get(&row, "archived_at")?;
    let mut info = StartInfo {
        run_id,
        component,
    };
    if archived_at.is_some() {
        // Mark it as disabled so execute_run fails early without touching Git.
        info.component.sync_enabled = false;
    }
    Ok(info)
}

async fn set_phase(worker: &Worker, run_id: Uuid, phase: &str) {
    let _ = pt_store::sqlx::query("UPDATE sync_runs SET phase = $2, updated_at = now() WHERE id = $1")
        .bind(run_id)
        .bind(phase)
        .execute(&worker.pool)
        .await;
}

async fn set_base_commit(worker: &Worker, run_id: Uuid, sha: &str) {
    let _ = pt_store::sqlx::query("UPDATE sync_runs SET base_commit_sha = $2, updated_at = now() WHERE id = $1")
        .bind(run_id)
        .bind(sha)
        .execute(&worker.pool)
        .await;
}

fn git_error_code(err: &GitError) -> &'static str {
    match err {
        GitError::Timeout { .. } => "git_timeout",
        GitError::InvalidRemote | GitError::CredentialMismatch | GitError::MissingAskpass => {
            "git_configuration_error"
        }
        GitError::ProtectedBranch(_) => "branch_protected",
        GitError::NonFastForward => "push_non_fast_forward",
        _ => "git_failed",
    }
}

pub async fn execute_run(worker: &Worker, start: StartInfo) -> RunResult {
    let component = &start.component;
    let run_id = start.run_id;
    if !component.sync_enabled {
        return RunResult::failed(
            "sync_paused",
            "synchronization is disabled for this component",
        );
    }
    let project = match load_project_info(&worker.pool, component.project_id).await {
        Ok(project) => project,
        Err(err) => {
            tracing::error!(run = %run_id, error = %err, "failed to load project");
            return RunResult::failed("database_error", "failed to load project configuration");
        }
    };
    let groups = match load_resource_groups(&worker.pool, component.id).await {
        Ok(groups) => groups,
        Err(err) => {
            tracing::error!(run = %run_id, error = %err, "failed to load resource groups");
            return RunResult::failed("database_error", "failed to load resource groups");
        }
    };

    let use_local_override =
        worker.allow_local_for_tests && worker.local_remote_override.is_some();
    let credential = if use_local_override {
        None
    } else {
        match load_credential(worker, component).await {
            Ok(credential) => credential,
            Err(err) => return RunResult::failed("credential_error", err),
        }
    };

    let session = match open_git_session(worker, component, credential.clone(), true).await {
        Ok(session) => session,
        Err(err) => {
            tracing::warn!(run = %run_id, component = %component.id, error = %err, "git fetch failed");
            return RunResult::failed(git_error_code(&err), err.to_string());
        }
    };
    let base_tip = session.tip_sha().to_string();
    set_base_commit(worker, run_id, &base_tip).await;

    let mut files_scanned = 0i32;
    let mut units_updated = 0i32;
    let mut errors: Vec<String> = Vec::new();

    set_phase(worker, run_id, "importing").await;
    for group in &groups {
        import_group(
            worker,
            &session,
            group,
            &project,
            &base_tip,
            &mut files_scanned,
            &mut units_updated,
            &mut errors,
        )
        .await;
    }

    set_phase(worker, run_id, "exporting").await;
    let mut finals_pushed = 0i32;
    let mut pushed_commit_sha: Option<String> = None;
    match export_pending(worker, component, &project, credential.clone(), run_id).await {
        Ok(export) => {
            finals_pushed += export.finals_pushed as i32;
            pushed_commit_sha = export.pushed_commit_sha;
            for err in export.errors {
                errors.push(err);
            }
        }
        Err(ExportFatal::Failed { code, message }) => {
            tracing::warn!(run = %run_id, code, message = %message, "export failed");
            let mut result = RunResult::failed(code, message);
            result.files_scanned = files_scanned;
            result.units_updated = units_updated;
            result.finals_pushed = finals_pushed;
            result.base_commit_sha = Some(base_tip);
            result.pushed_commit_sha = pushed_commit_sha;
            return result;
        }
        Err(ExportFatal::Git(err)) => {
            tracing::warn!(run = %run_id, error = %err, "export git failure");
            let mut result = RunResult::failed(git_error_code(&err), err.to_string());
            result.files_scanned = files_scanned;
            result.units_updated = units_updated;
            result.finals_pushed = finals_pushed;
            result.base_commit_sha = Some(base_tip);
            return result;
        }
        Err(ExportFatal::Database(err)) => {
            tracing::error!(run = %run_id, error = %err, "export database failure");
            let mut result = RunResult::failed("database_error", "database error during export");
            result.files_scanned = files_scanned;
            result.units_updated = units_updated;
            result.finals_pushed = finals_pushed;
            result.base_commit_sha = Some(base_tip);
            return result;
        }
    }

    let conflict_count: i64 = match pt_store::sqlx::query(
        r#"
        SELECT count(*)::bigint AS n
        FROM sync_conflicts sc
        JOIN units u ON u.id = sc.unit_id
        JOIN resource_groups rg ON rg.id = u.resource_group_id
        WHERE rg.component_id = $1 AND sc.resolved_at IS NULL
        "#,
    )
    .bind(component.id)
    .fetch_one(&worker.pool)
    .await
    {
        Ok(row) => Row::try_get(&row, "n").unwrap_or(0),
        Err(_) => 0,
    };

    if !errors.is_empty() {
        return RunResult {
            status: "failed",
            error_code: Some("sync_partial_failure"),
            message: Some(join_errors(&errors)),
            files_scanned,
            units_updated,
            finals_pushed,
            base_commit_sha: Some(base_tip),
            pushed_commit_sha,
        };
    }
    if conflict_count > 0 {
        return RunResult {
            status: "conflict",
            error_code: None,
            message: Some(format!(
                "{conflict_count} unresolved sync conflict(s) require reviewer resolution"
            )),
            files_scanned,
            units_updated,
            finals_pushed,
            base_commit_sha: Some(base_tip),
            pushed_commit_sha,
        };
    }
    RunResult {
        status: "succeeded",
        error_code: None,
        message: None,
        files_scanned,
        units_updated,
        finals_pushed,
        base_commit_sha: Some(base_tip),
        pushed_commit_sha,
    }
}

async fn import_group(
    worker: &Worker,
    session: &GitSession,
    group: &ResourceGroup,
    project: &ProjectInfo,
    commit_sha: &str,
    files_scanned: &mut i32,
    units_updated: &mut i32,
    errors: &mut Vec<String>,
) {
    let Some(source_path) = group.files.get(&project.source_locale) else {
        errors.push(format!("group {} has no source file mapping", group.name));
        return;
    };
    let source_file = match read_optional_file(session, source_path).await {
        Ok(Some(file)) => file,
        Ok(None) => {
            errors.push(format!(
                "group {}: source file {source_path} is missing",
                group.name
            ));
            return;
        }
        Err(err) => {
            errors.push(format!("group {}: source {source_path}: {err}", group.name));
            return;
        }
    };
    *files_scanned += 1;
    let source_extraction = match extract_xaml(&worker.pool, source_file.1).await {
        Ok(extraction) => extraction,
        Err(err) => {
            errors.push(format!("group {}: source {source_path}: {err}", group.name));
            return;
        }
    };
    match crate::gitops::import_source_file(worker, group.id, &source_extraction).await {
        Ok(count) => *units_updated += count as i32,
        Err(err) => {
            errors.push(format!("group {}: source import: {err}", group.name));
            return;
        }
    }

    if let Some(reference_locale) = &project.reference_locale {
        if project.all_locales.contains(reference_locale) {
            match group.files.get(reference_locale) {
                Some(reference_path) => {
                    match read_optional_file(session, reference_path).await {
                        Ok(Some(file)) => {
                            *files_scanned += 1;
                            match extract_xaml(&worker.pool, file.1).await {
                                Ok(extraction) => {
                                    if let Err(err) = crate::gitops::import_reference_file(
                                        worker,
                                        group.id,
                                        reference_locale,
                                        Some(&extraction),
                                    )
                                    .await
                                    {
                                        errors.push(format!(
                                            "group {}: reference {reference_path}: {err}",
                                            group.name
                                        ));
                                    }
                                }
                                Err(err) => errors.push(format!(
                                    "group {}: reference {reference_path}: {err}",
                                    group.name
                                )),
                            }
                        }
                        Ok(None) => {
                            let _ = crate::gitops::import_reference_file(
                                worker,
                                group.id,
                                reference_locale,
                                None,
                            )
                            .await;
                        }
                        Err(err) => errors.push(format!(
                            "group {}: reference {reference_path}: {err}",
                            group.name
                        )),
                    }
                }
                None => {
                    let _ = crate::gitops::import_reference_file(
                        worker,
                        group.id,
                        reference_locale,
                        None,
                    )
                    .await;
                }
            }
        }
    }

    for locale in &project.target_locales {
        let Some(target_path) = group.files.get(locale) else {
            continue;
        };
        match read_optional_file(session, target_path).await {
            Ok(Some(file)) => {
                *files_scanned += 1;
                match extract_xaml(&worker.pool, file.1).await {
                    Ok(extraction) => {
                        match crate::gitops::import_target_file(
                            worker,
                            group.id,
                            locale,
                            Some(&extraction),
                            commit_sha,
                            Some(&file.0),
                        )
                        .await
                        {
                            Ok(count) => *units_updated += count as i32,
                            Err(err) => errors.push(format!(
                                "group {}: target {target_path}: {err}",
                                group.name
                            )),
                        }
                    }
                    Err(err) => errors.push(format!(
                        "group {}: target {target_path}: {err}",
                        group.name
                    )),
                }
            }
            Ok(None) => {
                if let Err(err) = crate::gitops::import_target_file(
                    worker, group.id, locale, None, commit_sha, None,
                )
                .await
                {
                    errors.push(format!(
                        "group {}: target {target_path}: {err}",
                        group.name
                    ));
                }
            }
            Err(err) => errors.push(format!(
                "group {}: target {target_path}: {err}",
                group.name
            )),
        }
    }
}

pub async fn finish_run(
    worker: &Worker,
    run_id: Uuid,
    job_id: Uuid,
    result: &RunResult,
) -> Result<(), sqlx::Error> {
    let mut tx = worker.pool.begin().await?;
    let row = pt_store::sqlx::query(
        r#"
        SELECT sr.component_id, c.sync_enabled, c.resync_requested
        FROM sync_runs sr
        JOIN components c ON c.id = sr.component_id
        WHERE sr.id = $1
        FOR UPDATE OF c
        "#,
    )
    .bind(run_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        pt_store::sqlx::query(
            "UPDATE jobs SET status = 'done', lease_until = NULL, updated_at = now() WHERE id = $1",
        )
        .bind(job_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(());
    };
    let component_id: Uuid = Row::try_get(&row, "component_id")?;
    let sync_enabled: bool = Row::try_get(&row, "sync_enabled")?;
    let pending = Row::try_get::<bool, _>(&row, "resync_requested")?;

    pt_store::sqlx::query(
        r#"
        UPDATE sync_runs
        SET status = $2, phase = 'done', error_code = $3, message = $4,
            files_scanned = $5, units_updated = $6, finals_pushed = $7,
            base_commit_sha = COALESCE($8, base_commit_sha),
            pushed_commit_sha = COALESCE($9, pushed_commit_sha),
            finished_at = now(), updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(run_id)
    .bind(result.status)
    .bind(result.error_code)
    .bind(&result.message)
    .bind(result.files_scanned)
    .bind(result.units_updated)
    .bind(result.finals_pushed)
    .bind(&result.base_commit_sha)
    .bind(&result.pushed_commit_sha)
    .execute(&mut *tx)
    .await?;

    let job_error = if result.status == "failed" {
        result
            .message
            .as_deref()
            .map(|m| truncate(m, 800))
    } else {
        None
    };
    pt_store::sqlx::query(
        r#"
        UPDATE jobs
        SET status = 'done', lease_until = NULL, last_error = $2, updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(job_id)
    .bind(&job_error)
    .execute(&mut *tx)
    .await?;

    if pending && sync_enabled && result.status != "failed" {
        pt_store::sqlx::query(
            "UPDATE components SET resync_requested = false, updated_at = now() WHERE id = $1",
        )
        .bind(component_id)
        .execute(&mut *tx)
        .await?;
        match enqueue_sync_run(&mut *tx, component_id, "export", None).await {
            Ok(EnqueueOutcome::Created(_)) => {
                tracing::info!(component = %component_id, "queued follow-up sync run");
            }
            Ok(EnqueueOutcome::ExistingActive { .. }) => {}
            Err(EnqueueError::Disabled) | Err(EnqueueError::NotFound) => {}
            Err(EnqueueError::Database(err)) => {
                return Err(err);
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

