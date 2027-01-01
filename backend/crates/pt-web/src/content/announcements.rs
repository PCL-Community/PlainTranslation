use std::collections::HashMap;

use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use pt_domain::new_id;
use pt_store::sqlx::postgres::PgRow;
use pt_store::sqlx::{PgPool, Row};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use super::validation::{normalize_plain, normalize_single_line, parse_rfc3339_opt};
use crate::access::{
    Freshness, ProjectCaps, ensure_platform_admin, load_snapshot, require_project_caps,
};
use crate::auth::{AuthSession, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{
    AuditEntry, RequestContext, audit, check_idempotency, idempotency_key, now, ok_json,
    request_hash, store_idempotency, ts_opt, ts_string,
};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnnouncementRequest {
    title: String,
    body: String,
    pinned: Option<bool>,
    publish_at: Option<String>,
    expires_at: Option<String>,
}

#[derive(Serialize)]
struct AnnouncementHash<'a> {
    scope: &'a str,
    project_id: Option<Uuid>,
    component_id: Option<Uuid>,
    title: &'a str,
    body: &'a str,
    pinned: bool,
    publish_at: Option<String>,
    expires_at: Option<String>,
}

fn announcement_row_json(row: &PgRow, can_manage: bool) -> Result<Value, sqlx::Error> {
    let published_at: OffsetDateTime = Row::try_get(row, "published_at")?;
    let expires_at: Option<OffsetDateTime> = Row::try_get(row, "expires_at")?;
    Ok(json!({
        "id": Row::try_get::<Uuid, _>(row, "id")?,
        "scope": Row::try_get::<String, _>(row, "scope")?,
        "projectId": Row::try_get::<Option<Uuid>, _>(row, "project_id")?,
        "componentId": Row::try_get::<Option<Uuid>, _>(row, "component_id")?,
        "projectName": Row::try_get::<Option<String>, _>(row, "project_name")?,
        "componentName": Row::try_get::<Option<String>, _>(row, "component_name")?,
        "title": Row::try_get::<String, _>(row, "title")?,
        "body": Row::try_get::<String, _>(row, "body")?,
        "pinned": Row::try_get::<bool, _>(row, "pinned")?,
        "publishedAt": ts_string(published_at),
        "expiresAt": ts_opt(expires_at),
        "canManage": can_manage,
    }))
}

async fn fetch_announcement(
    pool: &PgPool,
    announcement_id: Uuid,
    can_manage: bool,
) -> Result<Value, ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT a.id, a.scope, a.project_id, a.component_id,
               p.name AS project_name, c.name AS component_name,
               a.title, a.body, a.pinned, a.published_at, a.expires_at
        FROM announcements a
        LEFT JOIN projects p ON p.id = a.project_id
        LEFT JOIN components c ON c.id = a.component_id
        WHERE a.id = $1
        "#,
    )
    .bind(announcement_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    Ok(announcement_row_json(&row, can_manage)?)
}

fn normalize_announcement_request(
    req: &AnnouncementRequest,
) -> Result<(String, String, bool, OffsetDateTime, Option<OffsetDateTime>), ApiError> {
    let title = normalize_single_line(&req.title, "title", 200)?;
    let body = normalize_plain(&req.body, "body", 20_000, false)?;
    let pinned = req.pinned.unwrap_or(false);
    let publish_at =
        parse_rfc3339_opt(req.publish_at.as_deref(), "publishAt")?.unwrap_or_else(now);
    let expires_at = parse_rfc3339_opt(req.expires_at.as_deref(), "expiresAt")?;
    if let Some(expires) = expires_at {
        if expires <= publish_at {
            return Err(ApiError::unprocessable(
                "invalid_expiry",
                "expiresAt must be later than publishAt",
            ));
        }
    }
    Ok((title, body, pinned, publish_at, expires_at))
}

async fn create_announcement_impl(
    state: &AppState,
    auth: &AuthSession,
    ctx: &RequestContext,
    scope: &str,
    project_id: Option<Uuid>,
    component_id: Option<Uuid>,
    headers: &HeaderMap,
    req: AnnouncementRequest,
    route: &str,
    can_manage: bool,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let key = idempotency_key(headers)?;
    let (title, body, pinned, publish_at, expires_at) = normalize_announcement_request(&req)?;
    let publish_raw = req.publish_at.clone().filter(|v| !v.trim().is_empty());
    let expires_raw = req.expires_at.clone().filter(|v| !v.trim().is_empty());
    let hash = request_hash(&AnnouncementHash {
        scope,
        project_id,
        component_id,
        title: &title,
        body: &body,
        pinned,
        publish_at: publish_raw,
        expires_at: expires_raw,
    })?;

    let mut tx = state.pool.begin().await?;
    if let Some((_status, Some(announcement_id))) =
        check_idempotency(&mut tx, auth.user_id, route, &key, &hash).await?
    {
        tx.commit().await?;
        let value = fetch_announcement(&state.pool, announcement_id, can_manage).await?;
        return Ok((StatusCode::CREATED, Json(json!({"data": value}))));
    }
    let announcement_id = new_id();
    pt_store::sqlx::query(
        r#"
        INSERT INTO announcements
            (id, scope, project_id, component_id, title, body, pinned,
             published_at, expires_at, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(announcement_id)
    .bind(scope)
    .bind(project_id)
    .bind(component_id)
    .bind(&title)
    .bind(&body)
    .bind(pinned)
    .bind(publish_at)
    .bind(expires_at)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    store_idempotency(
        &mut tx,
        auth.user_id,
        route,
        &key,
        &hash,
        201,
        Some(announcement_id),
    )
    .await?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "announcement.create",
            target_type: "announcement",
            target_id: &announcement_id.to_string(),
            outcome: "ok",
            metadata: json!({"scope": scope, "projectId": project_id, "componentId": component_id}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    let value = fetch_announcement(&state.pool, announcement_id, can_manage).await?;
    Ok((StatusCode::CREATED, Json(json!({"data": value}))))
}

pub async fn create_global_announcement(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    headers: HeaderMap,
    Json(req): Json<AnnouncementRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    ensure_platform_admin(&snapshot, Freshness::Write)?;
    create_announcement_impl(
        &state,
        &auth,
        &ctx,
        "global",
        None,
        None,
        &headers,
        req,
        "POST /announcements",
        true,
    )
    .await
}

pub async fn create_project_announcement(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(project_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<AnnouncementRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Write).await?;
    if !caps.can_manage {
        return Err(ApiError::forbidden("project manager access required"));
    }
    let route = format!("POST /projects/{project_id}/announcements");
    create_announcement_impl(
        &state,
        &auth,
        &ctx,
        "project",
        Some(project_id),
        None,
        &headers,
        req,
        &route,
        true,
    )
    .await
}

async fn component_project_for_manage(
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
    let (caps, _) =
        require_project_caps(pool, user_id, project_id, Freshness::Write).await?;
    if !caps.can_manage {
        return Err(ApiError::forbidden("project manager access required"));
    }
    Ok((project_id, caps))
}

pub async fn create_component_announcement(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(component_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<AnnouncementRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (project_id, _caps) =
        component_project_for_manage(&state.pool, auth.user_id, component_id).await?;
    let route = format!("POST /components/{component_id}/announcements");
    create_announcement_impl(
        &state,
        &auth,
        &ctx,
        "component",
        Some(project_id),
        Some(component_id),
        &headers,
        req,
        &route,
        true,
    )
    .await
}

async fn announcement_context(
    pool: &PgPool,
    user_id: Uuid,
    announcement_id: Uuid,
) -> Result<(String, Option<Uuid>, Option<Uuid>, bool, bool), ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT scope, project_id, component_id, archived_at
        FROM announcements
        WHERE id = $1
        "#,
    )
    .bind(announcement_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let scope: String = Row::try_get(&row, "scope")?;
    let project_id: Option<Uuid> = Row::try_get(&row, "project_id")?;
    let component_id: Option<Uuid> = Row::try_get(&row, "component_id")?;
    let archived_at: Option<OffsetDateTime> = Row::try_get(&row, "archived_at")?;
    if archived_at.is_some() {
        return Err(ApiError::not_found());
    }
    let (can_manage, is_admin) = match scope.as_str() {
        "global" => {
            let snapshot = load_snapshot(pool, user_id).await?;
            let platform = snapshot.platform_caps(Freshness::Write);
            (platform.admin, platform.admin)
        }
        _ => {
            let project_id =
                project_id.ok_or_else(|| ApiError::internal("inconsistent data"))?;
            let (caps, _) =
                require_project_caps(pool, user_id, project_id, Freshness::Write).await?;
            if !caps.can_manage {
                return Err(ApiError::forbidden("project manager access required"));
            }
            (caps.can_manage, caps.platform_admin)
        }
    };
    Ok((scope, project_id, component_id, can_manage, is_admin))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateAnnouncementRequest {
    title: Option<String>,
    body: Option<String>,
    pinned: Option<bool>,
}

pub async fn update_announcement(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(announcement_id): Path<Uuid>,
    Json(req): Json<UpdateAnnouncementRequest>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (scope, _pid, _cid, can_manage, _is_admin) =
        announcement_context(&state.pool, auth.user_id, announcement_id).await?;
    if !can_manage {
        return Err(ApiError::forbidden("announcement management access required"));
    }
    let current =
        pt_store::sqlx::query("SELECT title, body, pinned FROM announcements WHERE id = $1")
            .bind(announcement_id)
            .fetch_one(&state.pool)
            .await?;
    let title = match req.title {
        Some(v) => normalize_single_line(&v, "title", 200)?,
        None => Row::try_get(&current, "title")?,
    };
    let body = match req.body {
        Some(v) => normalize_plain(&v, "body", 20_000, false)?,
        None => Row::try_get(&current, "body")?,
    };
    let pinned = req
        .pinned
        .unwrap_or(Row::try_get(&current, "pinned")?);
    pt_store::sqlx::query(
        r#"
        UPDATE announcements
        SET title = $2, body = $3, pinned = $4, updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(announcement_id)
    .bind(&title)
    .bind(&body)
    .bind(pinned)
    .execute(&state.pool)
    .await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "announcement.update",
            target_type: "announcement",
            target_id: &announcement_id.to_string(),
            outcome: "ok",
            metadata: json!({"scope": scope}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    let value = fetch_announcement(&state.pool, announcement_id, can_manage).await?;
    Ok(ok_json(value))
}

pub async fn archive_announcement(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(announcement_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (scope, _pid, _cid, can_manage, _is_admin) =
        announcement_context(&state.pool, auth.user_id, announcement_id).await?;
    if !can_manage {
        return Err(ApiError::forbidden("announcement management access required"));
    }
    pt_store::sqlx::query(
        "UPDATE announcements SET archived_at = now(), updated_at = now() WHERE id = $1 AND archived_at IS NULL",
    )
    .bind(announcement_id)
    .execute(&state.pool)
    .await?;
    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "announcement.archive",
            target_type: "announcement",
            target_id: &announcement_id.to_string(),
            outcome: "ok",
            metadata: json!({"scope": scope}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    Ok(ok_json(json!({"announcementId": announcement_id, "archived": true})))
}

pub async fn list_announcements_feed(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
) -> Result<Json<Value>, ApiError> {
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    let platform = snapshot.platform_caps(Freshness::Read);
    let rows = pt_store::sqlx::query(
        r#"
        SELECT a.id, a.scope, a.project_id, a.component_id,
               p.name AS project_name, p.visibility AS project_visibility,
               c.name AS component_name, a.title, a.body, a.pinned,
               a.published_at, a.expires_at
        FROM announcements a
        LEFT JOIN projects p ON p.id = a.project_id
        LEFT JOIN components c ON c.id = a.component_id
        WHERE a.archived_at IS NULL
          AND a.published_at <= now()
          AND (a.expires_at IS NULL OR a.expires_at > now())
          AND (a.project_id IS NULL OR (p.archived_at IS NULL))
          AND (a.component_id IS NULL OR (c.archived_at IS NULL))
        ORDER BY a.pinned DESC, a.published_at DESC
        LIMIT 100
        "#,
    )
    .fetch_all(&state.pool)
    .await?;
    let mut caps_cache: HashMap<Uuid, ProjectCaps> = HashMap::new();
    let mut out = Vec::new();
    for row in rows {
        let scope: String = Row::try_get(&row, "scope")?;
        let project_id: Option<Uuid> = Row::try_get(&row, "project_id")?;
        let (allowed, can_manage, project_name, component_name) = if scope == "global" {
            (true, platform.admin, None::<String>, None::<String>)
        } else {
            let pid = project_id.ok_or_else(|| ApiError::internal("inconsistent data"))?;
            let visibility: Option<String> = Row::try_get(&row, "project_visibility")?;
            let visibility = visibility.unwrap_or_else(|| "restricted".into());
            let caps = if let Some(caps) = caps_cache.get(&pid) {
                *caps
            } else {
                let caps = snapshot.project_caps(pid, &visibility, Freshness::Read);
                caps_cache.insert(pid, caps);
                caps
            };
            (
                caps.can_read,
                caps.can_manage || caps.platform_admin,
                Row::try_get(&row, "project_name")?,
                Row::try_get(&row, "component_name")?,
            )
        };
        if !allowed {
            continue;
        }
        let published_at: OffsetDateTime = Row::try_get(&row, "published_at")?;
        let expires_at: Option<OffsetDateTime> = Row::try_get(&row, "expires_at")?;
        out.push(json!({
            "id": Row::try_get::<Uuid, _>(&row, "id")?,
            "scope": scope,
            "projectId": project_id,
            "componentId": Row::try_get::<Option<Uuid>, _>(&row, "component_id")?,
            "projectName": project_name,
            "componentName": component_name,
            "title": Row::try_get::<String, _>(&row, "title")?,
            "body": Row::try_get::<String, _>(&row, "body")?,
            "pinned": Row::try_get::<bool, _>(&row, "pinned")?,
            "publishedAt": ts_string(published_at),
            "expiresAt": ts_opt(expires_at),
            "canManage": can_manage,
        }));
    }
    Ok(ok_json(json!({"announcements": out})))
}

pub async fn list_project_announcements(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let (caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Read).await?;
    let rows = pt_store::sqlx::query(
        r#"
        SELECT a.id, a.scope, a.project_id, a.component_id,
               p.name AS project_name, c.name AS component_name,
               a.title, a.body, a.pinned, a.published_at, a.expires_at
        FROM announcements a
        LEFT JOIN projects p ON p.id = a.project_id
        LEFT JOIN components c ON c.id = a.component_id
        WHERE a.project_id = $1
          AND a.archived_at IS NULL
          AND a.published_at <= now()
          AND (a.expires_at IS NULL OR a.expires_at > now())
          AND (a.scope = 'project' OR (a.scope = 'component' AND c.archived_at IS NULL))
        ORDER BY a.pinned DESC, a.published_at DESC
        LIMIT 100
        "#,
    )
    .bind(project_id)
    .fetch_all(&state.pool)
    .await?;
    let can_manage = caps.can_manage || caps.platform_admin;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(announcement_row_json(&row, can_manage)?);
    }
    Ok(ok_json(json!({"announcements": out})))
}
