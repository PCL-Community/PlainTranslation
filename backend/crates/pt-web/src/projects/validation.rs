use std::collections::HashSet;

use pt_domain::git::validate_repo_file_path;
use pt_domain::locale::canonicalize_locale;
use pt_store::sqlx::PgPool;
use serde::Deserialize;
use uuid::Uuid;

use super::model::{load_project_locales, load_project_row};
use crate::error::ApiError;

pub(super) fn validate_visibility(value: &str) -> Result<&str, ApiError> {
    match value {
        "authenticated" | "restricted" => Ok(value),
        _ => Err(ApiError::unprocessable(
            "invalid_visibility",
            "visibility must be authenticated or restricted",
        )),
    }
}

pub(super) fn validate_finalize_mode(value: &str) -> Result<&str, ApiError> {
    match value {
        "manual" | "vote" => Ok(value),
        _ => Err(ApiError::unprocessable(
            "invalid_finalize_mode",
            "finalizeMode must be manual or vote",
        )),
    }
}

pub(super) fn validate_project_limits(
    min_votes: i32,
    min_participants: i32,
    duration_hours: i32,
    sync_interval_minutes: i32,
) -> Result<(), ApiError> {
    if !(1..=1000).contains(&min_votes)
        || !(1..=10_000).contains(&min_participants)
        || !(1..=2160).contains(&duration_hours)
        || !(1..=10_080).contains(&sync_interval_minutes)
    {
        return Err(ApiError::unprocessable(
            "invalid_limits",
            "project voting or sync limits are out of range",
        ));
    }
    Ok(())
}

pub(super) fn canonical_locale(input: &str) -> Result<String, ApiError> {
    canonicalize_locale(input)
        .map_err(|_| ApiError::unprocessable("invalid_locale", "invalid BCP 47 locale tag"))
}

pub(super) async fn project_locale_set(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<(String, HashSet<String>), ApiError> {
    let project = load_project_row(pool, project_id).await?;
    let locales = load_project_locales(pool, project_id).await?;
    let source_locale = project.source_locale.clone();
    let set: HashSet<String> = locales.into_iter().map(|(l, _)| l).collect();
    Ok((source_locale, set))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ResourceFileInput {
    locale: String,
    repo_path: String,
}

pub(super) fn validate_group_files(
    files: &[ResourceFileInput],
    source_locale: &str,
    project_locales: &HashSet<String>,
) -> Result<Vec<(String, String)>, ApiError> {
    if files.is_empty() || files.len() > 64 {
        return Err(ApiError::unprocessable(
            "invalid_files",
            "files must contain between 1 and 64 locale mappings",
        ));
    }
    let mut seen_locales = HashSet::new();
    let mut seen_paths = HashSet::new();
    let mut out = Vec::with_capacity(files.len());
    let mut has_source = false;
    for file in files {
        let locale = canonical_locale(&file.locale)?;
        if !project_locales.contains(&locale) {
            return Err(ApiError::unprocessable(
                "unknown_locale",
                format!("locale {locale} is not configured for this project"),
            ));
        }
        if !seen_locales.insert(locale.clone()) {
            return Err(ApiError::unprocessable(
                "duplicate_locale",
                format!("locale {locale} is mapped more than once"),
            ));
        }
        let raw_path = file.repo_path.trim();
        validate_repo_file_path(raw_path).map_err(|_| {
            ApiError::unprocessable(
                "invalid_repo_path",
                "repoPath must be a safe repository-relative file path",
            )
        })?;
        if !seen_paths.insert(raw_path.to_string()) {
            return Err(ApiError::unprocessable(
                "duplicate_repo_path",
                "the same repoPath cannot be mapped twice in a resource group",
            ));
        }
        if locale == source_locale {
            has_source = true;
        }
        out.push((locale, raw_path.to_string()));
    }
    if !has_source {
        return Err(ApiError::unprocessable(
            "missing_source_file",
            "the source locale must be mapped in every resource group",
        ));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}
