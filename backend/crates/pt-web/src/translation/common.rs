use pt_store::sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::access::{Freshness, ProjectCaps, require_project_caps};
use crate::error::ApiError;

#[derive(Clone, Debug)]
pub(crate) struct UnitContext {
    pub unit_id: Uuid,
    pub resource_group_id: Uuid,
    pub component_id: Uuid,
    pub project_id: Uuid,
    pub key: String,
    pub source_text: String,
    pub source_hash: Vec<u8>,
    pub unit_status: String,
    pub preserve_space: bool,
    pub source_locale: String,
    pub reference_locale: Option<String>,
    pub finalize_mode: String,
    pub vote_min_votes: i32,
    pub vote_min_participants: i32,
    pub vote_duration_hours: i32,
    pub reference_is_target: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct RepoRaw {
    pub text: String,
    pub hash: Vec<u8>,
    pub is_fallback: bool,
    pub commit_sha: Option<String>,
    pub observed_at: Option<time::OffsetDateTime>,
}

#[derive(Clone, Debug)]
pub(crate) struct FinalRaw {
    pub text_hash: Vec<u8>,
    pub base_source_hash: Vec<u8>,
    pub base_repo_text_hash: Option<Vec<u8>>,
}

pub(crate) async fn canonical_target_locale(input: &str) -> Result<String, ApiError> {
    pt_domain::locale::canonicalize_locale(input).map_err(|_| {
        ApiError::unprocessable("invalid_locale", "targetLocale must be a valid BCP 47 tag")
    })
}

pub(crate) async fn load_unit_context(
    pool: &PgPool,
    user_id: Uuid,
    unit_id: Uuid,
    target_locale: &str,
    freshness: Freshness,
) -> Result<(UnitContext, ProjectCaps), ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT u.id, u.resource_group_id, u.key, u.source_text, u.source_hash, u.status,
               u.preserve_space, rg.component_id, c.project_id, p.source_locale,
               p.reference_locale, p.visibility, p.finalize_mode, p.vote_min_votes,
               p.vote_min_participants, p.vote_duration_hours,
               EXISTS (
                   SELECT 1 FROM project_locales pl
                   WHERE pl.project_id = p.id AND pl.locale = $2 AND pl.is_target
               ) AS target_is_project_locale,
               EXISTS (
                   SELECT 1 FROM project_locales pl
                   WHERE pl.project_id = p.id AND pl.locale = p.reference_locale AND pl.is_target
               ) AS reference_is_target,
               EXISTS (
                   SELECT 1 FROM resource_group_files f
                   WHERE f.group_id = u.resource_group_id AND f.locale = $2
               ) AS target_mapped,
               EXISTS (
                   SELECT 1 FROM resource_group_files f
                   WHERE f.group_id = u.resource_group_id AND f.locale = p.source_locale
               ) AS source_mapped
        FROM units u
        JOIN resource_groups rg ON rg.id = u.resource_group_id
        JOIN components c ON c.id = rg.component_id
        JOIN projects p ON p.id = c.project_id
        WHERE u.id = $1 AND c.archived_at IS NULL AND p.archived_at IS NULL
        "#,
    )
    .bind(unit_id)
    .bind(target_locale)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::not_found)?;

    let project_id: Uuid = Row::try_get(&row, "project_id")?;
    let (caps, _) = require_project_caps(pool, user_id, project_id, freshness).await?;
    let target_is_project_locale: bool = Row::try_get(&row, "target_is_project_locale")?;
    let target_mapped: bool = Row::try_get(&row, "target_mapped")?;
    let source_mapped: bool = Row::try_get(&row, "source_mapped")?;
    if !target_is_project_locale || !target_mapped {
        return Err(ApiError::unprocessable(
            "locale_not_mapped",
            "this resource group has no target file mapping for the requested locale",
        ));
    }
    if !source_mapped {
        return Err(ApiError::unprocessable(
            "source_not_mapped",
            "this resource group has no source file mapping",
        ));
    }

    let ctx = UnitContext {
        unit_id,
        resource_group_id: Row::try_get(&row, "resource_group_id")?,
        component_id: Row::try_get(&row, "component_id")?,
        project_id,
        key: Row::try_get(&row, "key")?,
        source_text: Row::try_get(&row, "source_text")?,
        source_hash: Row::try_get(&row, "source_hash")?,
        unit_status: Row::try_get(&row, "status")?,
        preserve_space: Row::try_get(&row, "preserve_space")?,
        source_locale: Row::try_get(&row, "source_locale")?,
        reference_locale: Row::try_get(&row, "reference_locale")?,
        finalize_mode: Row::try_get(&row, "finalize_mode")?,
        vote_min_votes: Row::try_get(&row, "vote_min_votes")?,
        vote_min_participants: Row::try_get(&row, "vote_min_participants")?,
        vote_duration_hours: Row::try_get(&row, "vote_duration_hours")?,
        reference_is_target: Row::try_get(&row, "reference_is_target")?,
    };
    Ok((ctx, caps))
}

pub(crate) fn compute_status(
    unit_status: &str,
    source_hash: &[u8],
    repo: Option<&RepoRaw>,
    finalization: Option<&FinalRaw>,
    conflict_active: bool,
    round_active: bool,
) -> &'static str {
    if unit_status == "orphan" {
        return "orphan";
    }
    if let Some(finalization) = finalization {
        if finalization.base_source_hash.as_slice() != source_hash {
            return "stale_source";
        }
        if conflict_active {
            return "conflict";
        }
        let repo_hash = repo.map(|r| r.hash.as_slice());
        if repo_hash == Some(finalization.text_hash.as_slice()) {
            return "in_sync";
        }
        if repo_hash == finalization.base_repo_text_hash.as_deref() {
            return "pending_push";
        }
        return "conflict";
    }
    if let Some(repo) = repo {
        if !repo.is_fallback {
            return "repo_published";
        }
    }
    if round_active {
        return "open";
    }
    "untranslated"
}

pub(crate) fn hex_bytes(bytes: &[u8]) -> String {
    hex::encode(bytes)
}

pub(crate) fn caps_json(caps: ProjectCaps) -> serde_json::Value {
    serde_json::json!({
        "canSuggestVote": caps.can_suggest_vote,
        "canReview": caps.can_review,
        "canManage": caps.can_manage,
        "platformAdmin": caps.platform_admin,
        "platformReviewer": caps.platform_reviewer,
    })
}

pub(crate) fn like_pattern(search: &str) -> String {
    let mut escaped = String::with_capacity(search.len() + 2);
    escaped.push('%');
    for ch in search.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped.push('%');
    escaped
}

pub(crate) fn validate_status_filter(raw: Option<&str>) -> Result<&'static str, ApiError> {
    match raw.unwrap_or("all") {
        "all" => Ok("all"),
        "untranslated" => Ok("untranslated"),
        "open" => Ok("open"),
        "repo_published" => Ok("repo_published"),
        "pending_push" => Ok("pending_push"),
        "in_sync" => Ok("in_sync"),
        "stale_source" => Ok("stale_source"),
        "conflict" => Ok("conflict"),
        "orphan" => Ok("orphan"),
        _ => Err(ApiError::bad_request("invalid status filter")),
    }
}

pub(crate) async fn component_project_read(
    pool: &PgPool,
    user_id: Uuid,
    component_id: Uuid,
) -> Result<(Uuid, ProjectCaps), ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT c.project_id
        FROM components c
        WHERE c.id = $1 AND c.archived_at IS NULL
        "#,
    )
    .bind(component_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let project_id: Uuid = Row::try_get(&row, "project_id")?;
    let (caps, _) = require_project_caps(pool, user_id, project_id, Freshness::Read).await?;
    Ok((project_id, caps))
}
