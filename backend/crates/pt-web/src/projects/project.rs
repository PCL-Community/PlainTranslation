use std::collections::{BTreeMap, BTreeSet, HashMap};

use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use pt_domain::new_id;
use pt_store::sqlx::Row;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::model::{
    load_project_locales, load_project_row, project_from_row, project_json,
};
use super::validation::{
    canonical_locale, validate_finalize_mode, validate_project_limits, validate_visibility,
};
use crate::access::{
    AccessSnapshot, Freshness, ensure_platform_admin, load_snapshot, require_project_caps,
};
use crate::auth::{AuthSession, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{
    AuditEntry, RequestContext, audit, check_idempotency, idempotency_key, ok_json, request_hash,
    store_idempotency,
};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateProjectRequest {
    name: String,
    description: Option<String>,
    visibility: String,
    source_locale: String,
    reference_locale: Option<String>,
    target_locales: Vec<String>,
    finalize_mode: String,
    vote_min_votes: Option<i32>,
    vote_min_participants: Option<i32>,
    vote_duration_hours: Option<i32>,
    sync_interval_minutes: Option<i32>,
}

#[derive(Serialize)]
struct ProjectCreateHash<'a> {
    name: &'a str,
    description: &'a str,
    visibility: &'a str,
    source_locale: &'a str,
    reference_locale: Option<&'a str>,
    target_locales: Vec<&'a str>,
    finalize_mode: &'a str,
    vote_min_votes: i32,
    vote_min_participants: i32,
    vote_duration_hours: i32,
    sync_interval_minutes: i32,
}

pub async fn list_projects(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
) -> Result<Json<Value>, ApiError> {
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    let rows = pt_store::sqlx::query(
        r#"
        SELECT id, name, description, visibility, source_locale, reference_locale,
               finalize_mode, vote_min_votes, vote_min_participants, vote_duration_hours,
               sync_interval_minutes, created_by, created_at, updated_at
        FROM projects
        WHERE archived_at IS NULL
        ORDER BY name ASC, id ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;
    let locale_rows = pt_store::sqlx::query(
        r#"
        SELECT project_id, locale, is_target
        FROM project_locales
        ORDER BY project_id, sort_order ASC, locale ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;
    let mut locales_by_project: HashMap<Uuid, Vec<(String, bool)>> = HashMap::new();
    for row in locale_rows {
        let project_id: Uuid = Row::try_get(&row, "project_id")?;
        locales_by_project.entry(project_id).or_default().push((
            Row::try_get(&row, "locale")?,
            Row::try_get(&row, "is_target")?,
        ));
    }
    let mut out = Vec::new();
    for row in rows {
        let project = project_from_row(&row)?;
        let caps = snapshot.project_caps(project.id, &project.visibility, Freshness::Read);
        if !caps.can_read {
            continue;
        }
        let locales = locales_by_project
            .remove(&project.id)
            .unwrap_or_default();
        out.push(project_json(&project, &locales, caps));
    }
    Ok(ok_json(json!({"projects": out})))
}

pub async fn create_project(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    headers: HeaderMap,
    Json(req): Json<CreateProjectRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    ensure_platform_admin(&snapshot, Freshness::Write)?;
    let key = idempotency_key(&headers)?;
    let route = "POST /projects";

    let name = req.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiError::unprocessable(
            "invalid_name",
            "project name must be 1-120 characters",
        ));
    }
    let description = req
        .description
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if description.chars().count() > 4000 {
        return Err(ApiError::unprocessable(
            "invalid_description",
            "description exceeds 4000 characters",
        ));
    }
    let visibility = validate_visibility(req.visibility.trim())?.to_string();
    let finalize_mode = validate_finalize_mode(req.finalize_mode.trim())?.to_string();
    let source_locale = canonical_locale(&req.source_locale)?;
    let reference_locale = match req
        .reference_locale
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(v) => {
            let canonical = canonical_locale(v)?;
            if canonical == source_locale {
                return Err(ApiError::unprocessable(
                    "invalid_reference_locale",
                    "referenceLocale must differ from sourceLocale",
                ));
            }
            Some(canonical)
        }
        None => None,
    };
    if req.target_locales.is_empty() || req.target_locales.len() > 64 {
        return Err(ApiError::unprocessable(
            "invalid_target_locales",
            "at least one and at most 64 target locales are required",
        ));
    }
    let mut target_locales = Vec::new();
    let mut target_set = BTreeSet::new();
    for raw in &req.target_locales {
        let canonical = canonical_locale(raw)?;
        if canonical == source_locale {
            return Err(ApiError::unprocessable(
                "invalid_target_locales",
                "targetLocales must not include sourceLocale",
            ));
        }
        if !target_set.insert(canonical.clone()) {
            return Err(ApiError::unprocessable(
                "invalid_target_locales",
                "targetLocales contains duplicates",
            ));
        }
        target_locales.push(canonical);
    }
    let vote_min_votes = req.vote_min_votes.unwrap_or(2);
    let vote_min_participants = req.vote_min_participants.unwrap_or(2);
    let vote_duration_hours = req.vote_duration_hours.unwrap_or(168);
    let sync_interval_minutes = req.sync_interval_minutes.unwrap_or(15);
    validate_project_limits(
        vote_min_votes,
        vote_min_participants,
        vote_duration_hours,
        sync_interval_minutes,
    )?;

    let hash_payload = ProjectCreateHash {
        name: &name,
        description: &description,
        visibility: &visibility,
        source_locale: &source_locale,
        reference_locale: reference_locale.as_deref(),
        target_locales: target_locales.iter().map(String::as_str).collect(),
        finalize_mode: &finalize_mode,
        vote_min_votes,
        vote_min_participants,
        vote_duration_hours,
        sync_interval_minutes,
    };
    let hash = request_hash(&hash_payload)?;

    let mut tx = state.pool.begin().await?;
    if let Some((_status, Some(resource_id))) =
        check_idempotency(&mut tx, auth.user_id, route, &key, &hash).await?
    {
        tx.commit().await?;
        return project_create_response(&state.pool, &snapshot, resource_id).await;
    }

    let project_id = new_id();
    pt_store::sqlx::query(
        r#"
        INSERT INTO projects
            (id, name, description, visibility, source_locale, reference_locale,
             finalize_mode, vote_min_votes, vote_min_participants, vote_duration_hours,
             sync_interval_minutes, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        "#,
    )
    .bind(project_id)
    .bind(&name)
    .bind(&description)
    .bind(&visibility)
    .bind(&source_locale)
    .bind(&reference_locale)
    .bind(&finalize_mode)
    .bind(vote_min_votes)
    .bind(vote_min_participants)
    .bind(vote_duration_hours)
    .bind(sync_interval_minutes)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    let mut ordered: Vec<(String, bool, i32)> = vec![(source_locale.clone(), false, 0)];
    if let Some(reference) = &reference_locale {
        ordered.push((reference.clone(), target_set.contains(reference), 1));
    }
    for (idx, target) in target_locales.iter().enumerate() {
        if reference_locale.as_deref() == Some(target.as_str()) {
            continue;
        }
        ordered.push((target.clone(), true, idx as i32 + 2));
    }
    for (locale, is_target, sort_order) in ordered {
        pt_store::sqlx::query(
            r#"
            INSERT INTO project_locales (project_id, locale, is_target, sort_order)
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(project_id)
        .bind(&locale)
        .bind(is_target)
        .bind(sort_order)
        .execute(&mut *tx)
        .await?;
    }

    store_idempotency(
        &mut tx,
        auth.user_id,
        route,
        &key,
        &hash,
        201,
        Some(project_id),
    )
    .await?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "project.create",
            target_type: "project",
            target_id: &project_id.to_string(),
            outcome: "ok",
            metadata: json!({"name": name, "visibility": visibility}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    project_create_response(&state.pool, &snapshot, project_id).await
}

async fn project_create_response(
    pool: &pt_store::sqlx::PgPool,
    snapshot: &AccessSnapshot,
    project_id: Uuid,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let project = load_project_row(pool, project_id).await?;
    let locales = load_project_locales(pool, project_id).await?;
    let caps = snapshot.project_caps(project.id, &project.visibility, Freshness::Read);
    if !caps.can_read {
        return Err(ApiError::not_found());
    }
    Ok((
        StatusCode::CREATED,
        Json(json!({"data": project_json(&project, &locales, caps)})),
    ))
}

pub async fn get_project(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let (caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Read).await?;
    let project = load_project_row(&state.pool, project_id).await?;
    let locales = load_project_locales(&state.pool, project_id).await?;
    Ok(ok_json(project_json(&project, &locales, caps)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateProjectRequest {
    name: Option<String>,
    description: Option<String>,
    visibility: Option<String>,
    reference_locale: Option<String>,
    target_locales: Option<Vec<String>>,
    finalize_mode: Option<String>,
    vote_min_votes: Option<i32>,
    vote_min_participants: Option<i32>,
    vote_duration_hours: Option<i32>,
    sync_interval_minutes: Option<i32>,
}

pub async fn update_project(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(project_id): Path<Uuid>,
    Json(req): Json<UpdateProjectRequest>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (caps, snapshot) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Write).await?;
    if !caps.can_manage {
        return Err(ApiError::forbidden("project manager access required"));
    }
    let current = load_project_row(&state.pool, project_id).await?;
    let current_locales = load_project_locales(&state.pool, project_id).await?;
    let current_targets: Vec<String> = current_locales
        .iter()
        .filter(|(_, is_target)| *is_target)
        .map(|(l, _)| l.clone())
        .collect();

    let name = match req.name {
        Some(v) => {
            let trimmed = v.trim().to_string();
            if trimmed.is_empty() || trimmed.chars().count() > 120 {
                return Err(ApiError::unprocessable(
                    "invalid_name",
                    "project name must be 1-120 characters",
                ));
            }
            trimmed
        }
        None => current.name.clone(),
    };
    let description = match req.description {
        Some(v) => {
            let trimmed = v.trim().to_string();
            if trimmed.chars().count() > 4000 {
                return Err(ApiError::unprocessable(
                    "invalid_description",
                    "description exceeds 4000 characters",
                ));
            }
            trimmed
        }
        None => current.description.clone(),
    };
    let visibility = match req.visibility {
        Some(v) => validate_visibility(v.trim())?.to_string(),
        None => current.visibility.clone(),
    };
    let finalize_mode = match req.finalize_mode {
        Some(v) => validate_finalize_mode(v.trim())?.to_string(),
        None => current.finalize_mode.clone(),
    };
    let reference_locale = match req.reference_locale {
        Some(v) => {
            let canonical = canonical_locale(&v)?;
            if canonical == current.source_locale {
                return Err(ApiError::unprocessable(
                    "invalid_reference_locale",
                    "referenceLocale must differ from sourceLocale",
                ));
            }
            Some(canonical)
        }
        None => current.reference_locale.clone(),
    };
    let target_locales = match req.target_locales {
        Some(list) => {
            if list.is_empty() || list.len() > 64 {
                return Err(ApiError::unprocessable(
                    "invalid_target_locales",
                    "at least one and at most 64 target locales are required",
                ));
            }
            let mut seen = BTreeSet::new();
            let mut out = Vec::new();
            for raw in list {
                let canonical = canonical_locale(&raw)?;
                if canonical == current.source_locale {
                    return Err(ApiError::unprocessable(
                        "invalid_target_locales",
                        "targetLocales must not include sourceLocale",
                    ));
                }
                if !seen.insert(canonical.clone()) {
                    return Err(ApiError::unprocessable(
                        "invalid_target_locales",
                        "targetLocales contains duplicates",
                    ));
                }
                out.push(canonical);
            }
            out
        }
        None => current_targets,
    };
    let vote_min_votes = req.vote_min_votes.unwrap_or(current.vote_min_votes);
    let vote_min_participants = req
        .vote_min_participants
        .unwrap_or(current.vote_min_participants);
    let vote_duration_hours = req
        .vote_duration_hours
        .unwrap_or(current.vote_duration_hours);
    let sync_interval_minutes = req
        .sync_interval_minutes
        .unwrap_or(current.sync_interval_minutes);
    validate_project_limits(
        vote_min_votes,
        vote_min_participants,
        vote_duration_hours,
        sync_interval_minutes,
    )?;

    let target_set: BTreeSet<String> = target_locales.iter().cloned().collect();
    let mut keep: BTreeMap<String, (bool, i32)> = BTreeMap::new();
    keep.insert(current.source_locale.clone(), (false, 0));
    if let Some(reference) = &reference_locale {
        keep.insert(reference.clone(), (target_set.contains(reference), 1));
    }
    for (idx, target) in target_locales.iter().enumerate() {
        let entry = keep
            .entry(target.clone())
            .or_insert((true, idx as i32 + 2));
        entry.0 = true;
    }

    let mut tx = state.pool.begin().await?;
    let updated = pt_store::sqlx::query(
        r#"
        UPDATE projects
        SET name = $2, description = $3, visibility = $4, reference_locale = $5,
            finalize_mode = $6, vote_min_votes = $7, vote_min_participants = $8,
            vote_duration_hours = $9, sync_interval_minutes = $10, updated_at = now()
        WHERE id = $1 AND archived_at IS NULL
        "#,
    )
    .bind(project_id)
    .bind(&name)
    .bind(&description)
    .bind(&visibility)
    .bind(&reference_locale)
    .bind(&finalize_mode)
    .bind(vote_min_votes)
    .bind(vote_min_participants)
    .bind(vote_duration_hours)
    .bind(sync_interval_minutes)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        tx.rollback().await?;
        return Err(ApiError::not_found());
    }
    for (locale, (is_target, sort_order)) in &keep {
        pt_store::sqlx::query(
            r#"
            INSERT INTO project_locales (project_id, locale, is_target, sort_order)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (project_id, locale) DO UPDATE
            SET is_target = EXCLUDED.is_target, sort_order = EXCLUDED.sort_order
            "#,
        )
        .bind(project_id)
        .bind(locale)
        .bind(*is_target)
        .bind(*sort_order)
        .execute(&mut *tx)
        .await?;
    }
    for (old_locale, _) in &current_locales {
        if !keep.contains_key(old_locale) {
            pt_store::sqlx::query(
                "DELETE FROM project_locales WHERE project_id = $1 AND locale = $2",
            )
            .bind(project_id)
            .bind(old_locale)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "project.update",
            target_type: "project",
            target_id: &project_id.to_string(),
            outcome: "ok",
            metadata: json!({"visibility": visibility, "finalizeMode": finalize_mode}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    let project = load_project_row(&state.pool, project_id).await?;
    let locales = load_project_locales(&state.pool, project_id).await?;
    let caps = snapshot.project_caps(project.id, &project.visibility, Freshness::Read);
    Ok(ok_json(project_json(&project, &locales, caps)))
}
