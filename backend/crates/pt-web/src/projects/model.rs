use pt_store::sqlx::postgres::PgRow;
use pt_store::sqlx::{PgPool, Row};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::access::{
    AccessSnapshot, Freshness, ProjectCaps, require_project_caps,
};
use crate::error::ApiError;
use crate::helpers::{ts_opt, ts_string};

pub(super) struct ProjectRecord {
    pub(super) id: Uuid,
    pub(super) name: String,
    pub(super) description: String,
    pub(super) visibility: String,
    pub(super) source_locale: String,
    pub(super) reference_locale: Option<String>,
    pub(super) finalize_mode: String,
    pub(super) vote_min_votes: i32,
    pub(super) vote_min_participants: i32,
    pub(super) vote_duration_hours: i32,
    pub(super) sync_interval_minutes: i32,
    pub(super) created_at: OffsetDateTime,
    pub(super) updated_at: OffsetDateTime,
}

pub(super) struct ComponentRecord {
    pub(super) id: Uuid,
    pub(super) project_id: Uuid,
    pub(super) name: String,
    pub(super) git_scheme: String,
    pub(super) git_host: String,
    pub(super) git_port: i32,
    pub(super) git_path: String,
    pub(super) ssh_user: Option<String>,
    pub(super) branch: String,
    pub(super) sync_enabled: bool,
    pub(super) resync_requested: bool,
    pub(super) created_at: OffsetDateTime,
    pub(super) updated_at: OffsetDateTime,
}

pub(super) fn project_from_row(row: &PgRow) -> Result<ProjectRecord, sqlx::Error> {
    Ok(ProjectRecord {
        id: Row::try_get(row, "id")?,
        name: Row::try_get(row, "name")?,
        description: Row::try_get(row, "description")?,
        visibility: Row::try_get(row, "visibility")?,
        source_locale: Row::try_get(row, "source_locale")?,
        reference_locale: Row::try_get(row, "reference_locale")?,
        finalize_mode: Row::try_get(row, "finalize_mode")?,
        vote_min_votes: Row::try_get(row, "vote_min_votes")?,
        vote_min_participants: Row::try_get(row, "vote_min_participants")?,
        vote_duration_hours: Row::try_get(row, "vote_duration_hours")?,
        sync_interval_minutes: Row::try_get(row, "sync_interval_minutes")?,
        created_at: Row::try_get(row, "created_at")?,
        updated_at: Row::try_get(row, "updated_at")?,
    })
}

pub(super) fn component_from_row(row: &PgRow) -> Result<ComponentRecord, sqlx::Error> {
    Ok(ComponentRecord {
        id: Row::try_get(row, "id")?,
        project_id: Row::try_get(row, "project_id")?,
        name: Row::try_get(row, "name")?,
        git_scheme: Row::try_get(row, "git_scheme")?,
        git_host: Row::try_get(row, "git_host")?,
        git_port: Row::try_get(row, "git_port")?,
        git_path: Row::try_get(row, "git_path")?,
        ssh_user: Row::try_get(row, "ssh_user")?,
        branch: Row::try_get(row, "branch")?,
        sync_enabled: Row::try_get(row, "sync_enabled")?,
        resync_requested: Row::try_get(row, "resync_requested")?,
        created_at: Row::try_get(row, "created_at")?,
        updated_at: Row::try_get(row, "updated_at")?,
    })
}

fn caps_json(caps: ProjectCaps) -> Value {
    json!({
        "canRead": caps.can_read,
        "canSuggestVote": caps.can_suggest_vote,
        "canReview": caps.can_review,
        "canManage": caps.can_manage,
        "projectRank": caps.project_rank,
        "platformAdmin": caps.platform_admin,
        "platformReviewer": caps.platform_reviewer,
    })
}

pub(super) fn project_json(
    project: &ProjectRecord,
    locales: &[(String, bool)],
    caps: ProjectCaps,
) -> Value {
    let targets: Vec<&str> = locales
        .iter()
        .filter(|(_, is_target)| *is_target)
        .map(|(l, _)| l.as_str())
        .collect();
    json!({
        "id": project.id,
        "name": project.name,
        "description": project.description,
        "visibility": project.visibility,
        "sourceLocale": project.source_locale,
        "referenceLocale": project.reference_locale,
        "targetLocales": targets,
        "locales": locales.iter().map(|(locale, is_target)| {
            json!({"locale": locale, "isTarget": is_target})
        }).collect::<Vec<_>>(),
        "finalizeMode": project.finalize_mode,
        "voteMinVotes": project.vote_min_votes,
        "voteMinParticipants": project.vote_min_participants,
        "voteDurationHours": project.vote_duration_hours,
        "syncIntervalMinutes": project.sync_interval_minutes,
        "createdAt": ts_string(project.created_at),
        "updatedAt": ts_string(project.updated_at),
        "capabilities": caps_json(caps),
    })
}

pub(super) fn component_remote_spec(component: &ComponentRecord) -> pt_domain::git::GitRemoteSpec {
    pt_domain::git::GitRemoteSpec {
        scheme: component.git_scheme.clone(),
        host: component.git_host.clone(),
        port: component.git_port,
        path: component.git_path.clone(),
        ssh_user: component.ssh_user.clone(),
    }
}

pub(super) fn component_json(
    component: &ComponentRecord,
    caps: ProjectCaps,
    credential: Option<Value>,
) -> Value {
    let spec = component_remote_spec(component);
    json!({
        "id": component.id,
        "projectId": component.project_id,
        "name": component.name,
        "remoteUrl": spec.canonical_url(),
        "gitScheme": component.git_scheme,
        "gitHost": component.git_host,
        "gitPort": component.git_port,
        "gitPath": component.git_path,
        "sshUser": component.ssh_user,
        "branch": component.branch,
        "syncEnabled": component.sync_enabled,
        "resyncRequested": component.resync_requested,
        "credential": credential,
        "createdAt": ts_string(component.created_at),
        "updatedAt": ts_string(component.updated_at),
        "capabilities": {
            "canManage": caps.can_manage,
            "canReview": caps.can_review,
        },
    })
}

pub(super) async fn load_project_row(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<ProjectRecord, ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT id, name, description, visibility, source_locale, reference_locale,
               finalize_mode, vote_min_votes, vote_min_participants, vote_duration_hours,
               sync_interval_minutes, created_by, created_at, updated_at
        FROM projects
        WHERE id = $1 AND archived_at IS NULL
        "#,
    )
    .bind(project_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    project_from_row(&row).map_err(ApiError::from)
}

pub(super) async fn load_project_locales(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<Vec<(String, bool)>, ApiError> {
    let rows = pt_store::sqlx::query(
        r#"
        SELECT locale, is_target
        FROM project_locales
        WHERE project_id = $1
        ORDER BY sort_order ASC, locale ASC
        "#,
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push((
            Row::try_get::<String, _>(&row, "locale")?,
            Row::try_get::<bool, _>(&row, "is_target")?,
        ));
    }
    Ok(out)
}

pub(super) async fn load_component_row(
    pool: &PgPool,
    component_id: Uuid,
) -> Result<ComponentRecord, ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT id, project_id, name, git_scheme, git_host, git_port, git_path, ssh_user,
               branch, sync_enabled, resync_requested, created_at, updated_at
        FROM components
        WHERE id = $1 AND archived_at IS NULL
        "#,
    )
    .bind(component_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    component_from_row(&row).map_err(ApiError::from)
}

pub(super) async fn component_access(
    pool: &PgPool,
    user_id: Uuid,
    component_id: Uuid,
    freshness: Freshness,
) -> Result<(ComponentRecord, ProjectCaps, AccessSnapshot), ApiError> {
    let component = load_component_row(pool, component_id).await?;
    let (caps, snapshot) =
        require_project_caps(pool, user_id, component.project_id, freshness).await?;
    Ok((component, caps, snapshot))
}

pub(super) async fn credential_metadata(
    pool: &PgPool,
    component_id: Uuid,
) -> Result<Option<Value>, ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT credential_type, credential_username, ssh_public_key, ssh_fingerprint,
               created_at, updated_at, last_used_at
        FROM component_credentials
        WHERE component_id = $1
        "#,
    )
    .bind(component_id)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let kind: String = Row::try_get(&row, "credential_type")?;
    let username: Option<String> = Row::try_get(&row, "credential_username")?;
    let public_key: Option<String> = Row::try_get(&row, "ssh_public_key")?;
    let fingerprint: Option<String> = Row::try_get(&row, "ssh_fingerprint")?;
    let created_at: OffsetDateTime = Row::try_get(&row, "created_at")?;
    let updated_at: OffsetDateTime = Row::try_get(&row, "updated_at")?;
    let last_used_at: Option<OffsetDateTime> = Row::try_get(&row, "last_used_at")?;
    Ok(Some(json!({
        "type": if kind == "https_token" { "httpsToken" } else { "sshKey" },
        "username": username,
        "sshPublicKey": public_key,
        "sshFingerprint": fingerprint,
        "createdAt": ts_string(created_at),
        "updatedAt": ts_string(updated_at),
        "lastUsedAt": ts_opt(last_used_at),
    })))
}
