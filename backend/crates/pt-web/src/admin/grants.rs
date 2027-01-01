use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use pt_domain::new_id;
use pt_store::sqlx::{PgConnection, PgPool, Row};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::access::{Freshness, ensure_platform_admin, load_snapshot, require_project_caps};
use crate::auth::{AuthSession, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{
    AuditEntry, RequestContext, audit, check_idempotency, idempotency_key, ok_json, request_hash,
    store_idempotency, ts_string,
};
use crate::state::AppState;

async fn fetch_grants(
    pool: &PgPool,
    scope_filter: Option<&str>,
    project_filter: Option<Uuid>,
) -> Result<Vec<Value>, ApiError> {
    let rows = pt_store::sqlx::query(
        r#"
        SELECT g.id, g.user_id, u.github_login, u.display_name, g.scope, g.project_id,
               p.name AS project_name, g.role, g.granted_by, g.created_at
        FROM manual_role_grants g
        JOIN users u ON u.id = g.user_id
        LEFT JOIN projects p ON p.id = g.project_id
        WHERE g.revoked_at IS NULL
          AND ($1::text IS NULL OR g.scope = $1)
          AND ($2::uuid IS NULL OR g.project_id = $2)
        ORDER BY g.created_at DESC
        LIMIT 500
        "#,
    )
    .bind(scope_filter)
    .bind(project_filter)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(json!({
            "id": Row::try_get::<Uuid, _>(&row, "id")?,
            "userId": Row::try_get::<Uuid, _>(&row, "user_id")?,
            "githubLogin": Row::try_get::<String, _>(&row, "github_login")?,
            "displayName": Row::try_get::<Option<String>, _>(&row, "display_name")?,
            "scope": Row::try_get::<String, _>(&row, "scope")?,
            "projectId": Row::try_get::<Option<Uuid>, _>(&row, "project_id")?,
            "projectName": Row::try_get::<Option<String>, _>(&row, "project_name")?,
            "role": Row::try_get::<String, _>(&row, "role")?,
            "grantedBy": Row::try_get::<Option<Uuid>, _>(&row, "granted_by")?,
            "createdAt": ts_string(Row::try_get::<OffsetDateTime, _>(&row, "created_at")?),
        }));
    }
    Ok(out)
}

async fn insert_manual_grant(
    conn: &mut PgConnection,
    user_id: Uuid,
    scope: &str,
    project_id: Option<Uuid>,
    role: &str,
    granted_by: Uuid,
) -> Result<Uuid, ApiError> {
    let user_row = pt_store::sqlx::query("SELECT 1 FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&mut *conn)
        .await?;
    if user_row.is_none() {
        return Err(ApiError::unprocessable(
            "user_not_found",
            "target user has not signed in yet",
        ));
    }
    if let Some(pid) = project_id {
        let project_row =
            pt_store::sqlx::query("SELECT 1 FROM projects WHERE id = $1 AND archived_at IS NULL")
                .bind(pid)
                .fetch_optional(&mut *conn)
                .await?;
        if project_row.is_none() {
            return Err(ApiError::unprocessable(
                "project_not_found",
                "projectId does not reference an active project",
            ));
        }
    }
    let grant_id = new_id();
    pt_store::sqlx::query(
        r#"
        INSERT INTO manual_role_grants (id, user_id, scope, project_id, role, granted_by)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(grant_id)
    .bind(user_id)
    .bind(scope)
    .bind(project_id)
    .bind(role)
    .bind(granted_by)
    .execute(&mut *conn)
    .await?;
    Ok(grant_id)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminGrantRequest {
    user_id: Uuid,
    scope: String,
    project_id: Option<Uuid>,
    role: String,
}

fn manual_grant_allowed(scope: &str, role: &str) -> bool {
    matches!(
        (scope, role),
        ("platform", "platform_admin" | "platform_reviewer")
            | ("project", "member" | "reviewer" | "manager")
    )
}

pub async fn admin_list_grants(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
) -> Result<Json<Value>, ApiError> {
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    ensure_platform_admin(&snapshot, Freshness::Read)?;
    let grants = fetch_grants(&state.pool, None, None).await?;
    Ok(ok_json(json!({"grants": grants})))
}

#[derive(Serialize)]
struct GrantHash<'a> {
    user_id: Uuid,
    scope: &'a str,
    project_id: Option<Uuid>,
    role: &'a str,
}

pub async fn admin_create_grant(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    headers: HeaderMap,
    Json(req): Json<AdminGrantRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    ensure_platform_admin(&snapshot, Freshness::Write)?;
    if !manual_grant_allowed(&req.scope, &req.role) {
        return Err(ApiError::unprocessable(
            "invalid_grant",
            "this scope/role combination cannot be manually granted",
        ));
    }
    if req.scope == "platform" && req.project_id.is_some() {
        return Err(ApiError::unprocessable(
            "invalid_grant",
            "platform grants must not include projectId",
        ));
    }
    if req.scope == "project" && req.project_id.is_none() {
        return Err(ApiError::unprocessable(
            "invalid_grant",
            "project grants require projectId",
        ));
    }
    let key = idempotency_key(&headers)?;
    let route = "POST /admin/grants";
    let hash = request_hash(&GrantHash {
        user_id: req.user_id,
        scope: &req.scope,
        project_id: req.project_id,
        role: &req.role,
    })?;
    let mut tx = state.pool.begin().await?;
    if let Some((_status, Some(grant_id))) =
        check_idempotency(&mut tx, auth.user_id, route, &key, &hash).await?
    {
        tx.commit().await?;
        return Ok((
            StatusCode::CREATED,
            Json(json!({"data": {"id": grant_id}})),
        ));
    }
    let grant_id = insert_manual_grant(
        &mut *tx,
        req.user_id,
        &req.scope,
        req.project_id,
        &req.role,
        auth.user_id,
    )
    .await?;
    store_idempotency(&mut tx, auth.user_id, route, &key, &hash, 201, Some(grant_id)).await?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "grant.create",
            target_type: "manual_role_grant",
            target_id: &grant_id.to_string(),
            outcome: "ok",
            metadata: json!({
                "userId": req.user_id, "scope": req.scope,
                "projectId": req.project_id, "role": req.role
            }),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    let grants = fetch_grants(&state.pool, Some(&req.scope), req.project_id).await?;
    let grant_id_string = grant_id.to_string();
    let value = grants
        .into_iter()
        .find(|g| g["id"].as_str() == Some(grant_id_string.as_str()))
        .unwrap_or_else(|| json!({"id": grant_id}));
    Ok((StatusCode::CREATED, Json(json!({"data": value}))))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectGrantRequest {
    user_id: Uuid,
    role: String,
}

pub async fn project_list_grants(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let (caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Read).await?;
    if !caps.can_manage && !caps.platform_admin {
        return Err(ApiError::forbidden("project manager access required"));
    }
    let grants = fetch_grants(&state.pool, Some("project"), Some(project_id)).await?;
    Ok(ok_json(json!({"grants": grants})))
}

pub async fn project_create_grant(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(project_id): Path<Uuid>,
    Json(req): Json<ProjectGrantRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Write).await?;
    if !caps.can_manage && !caps.platform_admin {
        return Err(ApiError::forbidden("project manager access required"));
    }
    if !manual_grant_allowed("project", &req.role) {
        return Err(ApiError::unprocessable(
            "invalid_grant",
            "project grants may only grant member, reviewer, or manager",
        ));
    }
    let mut conn = state.pool.acquire().await?;
    let grant_id = insert_manual_grant(
        &mut conn,
        req.user_id,
        "project",
        Some(project_id),
        &req.role,
        auth.user_id,
    )
    .await?;
    drop(conn);
    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "grant.create",
            target_type: "manual_role_grant",
            target_id: &grant_id.to_string(),
            outcome: "ok",
            metadata: json!({"userId": req.user_id, "scope": "project", "projectId": project_id, "role": req.role}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    let grants = fetch_grants(&state.pool, Some("project"), Some(project_id)).await?;
    let grant_id_string = grant_id.to_string();
    let value = grants
        .into_iter()
        .find(|g| g["id"].as_str() == Some(grant_id_string.as_str()))
        .unwrap_or_else(|| json!({"id": grant_id}));
    Ok((StatusCode::CREATED, Json(json!({"data": value}))))
}

pub async fn revoke_grant(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(grant_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let grant_row = pt_store::sqlx::query(
        "SELECT scope, project_id, role FROM manual_role_grants WHERE id = $1 AND revoked_at IS NULL",
    )
    .bind(grant_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let scope: String = Row::try_get(&grant_row, "scope")?;
    let project_id: Option<Uuid> = Row::try_get(&grant_row, "project_id")?;
    let role: String = Row::try_get(&grant_row, "role")?;
    if scope == "platform" {
        let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
        ensure_platform_admin(&snapshot, Freshness::Write)?;
    } else {
        let pid = project_id.ok_or_else(|| ApiError::internal("inconsistent data"))?;
        let (caps, _) =
            require_project_caps(&state.pool, auth.user_id, pid, Freshness::Write).await?;
        if !caps.can_manage && !caps.platform_admin {
            return Err(ApiError::forbidden("project manager access required"));
        }
    }
    pt_store::sqlx::query(
        "UPDATE manual_role_grants SET revoked_at = now(), revoked_by = $2 WHERE id = $1 AND revoked_at IS NULL",
    )
    .bind(grant_id)
    .bind(auth.user_id)
    .execute(&state.pool)
    .await?;
    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "grant.revoke",
            target_type: "manual_role_grant",
            target_id: &grant_id.to_string(),
            outcome: "ok",
            metadata: json!({"scope": scope, "projectId": project_id, "role": role}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    Ok(ok_json(json!({"grantId": grant_id, "revoked": true})))
}
