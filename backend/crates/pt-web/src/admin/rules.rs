use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use pt_domain::new_id;
use pt_domain::rules::{
    RuleCondition, normalize_rule_conditions, parse_rule_conditions, rule_assignment_allowed,
};
use pt_store::sqlx::Row;
use pt_store::sqlx::types::Json as SqlxJson;
use pt_store::sqlx::{PgConnection, PgPool};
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

fn rule_json(row: &pt_store::sqlx::postgres::PgRow) -> Result<Value, ApiError> {
    let conditions_json: SqlxJson<Value> = Row::try_get(row, "conditions")?;
    let conditions = parse_rule_conditions(&conditions_json.0).map_err(|err| {
        tracing::warn!(error = %err, "invalid persisted rule condition");
        ApiError::internal("stored permission rule is invalid")
    })?;
    let created_at: OffsetDateTime = Row::try_get(row, "created_at")?;
    let updated_at: OffsetDateTime = Row::try_get(row, "updated_at")?;
    Ok(json!({
        "id": Row::try_get::<Uuid, _>(row, "id")?,
        "scope": Row::try_get::<String, _>(row, "scope")?,
        "projectId": Row::try_get::<Option<Uuid>, _>(row, "project_id")?,
        "role": Row::try_get::<String, _>(row, "role")?,
        "conditions": serde_json::to_value(&conditions).unwrap_or(Value::Null),
        "enabled": Row::try_get::<bool, _>(row, "enabled")?,
        "version": Row::try_get::<i32, _>(row, "version")?,
        "createdAt": ts_string(created_at),
        "updatedAt": ts_string(updated_at),
    }))
}

async fn fetch_rules_for_project(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<Vec<Value>, ApiError> {
    let rows = pt_store::sqlx::query(
        r#"
        SELECT id, scope, project_id, role, conditions, enabled, version, created_at, updated_at
        FROM permission_rules
        WHERE scope = 'project' AND project_id = $1
        ORDER BY created_at ASC
        "#,
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(rule_json(&row)?);
    }
    Ok(out)
}

async fn fetch_rules_for_admin(pool: &PgPool) -> Result<Vec<Value>, ApiError> {
    let rows = pt_store::sqlx::query(
        r#"
        SELECT id, scope, project_id, role, conditions, enabled, version, created_at, updated_at
        FROM permission_rules
        ORDER BY scope ASC, project_id NULLS FIRST, created_at ASC
        "#,
    )
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(rule_json(&row)?);
    }
    Ok(out)
}

async fn fetch_rule(pool: &PgPool, rule_id: Uuid) -> Result<Value, ApiError> {
    let row = pt_store::sqlx::query(
        "SELECT id, scope, project_id, role, conditions, enabled, version, created_at, updated_at FROM permission_rules WHERE id = $1",
    )
    .bind(rule_id)
    .fetch_one(pool)
    .await?;
    rule_json(&row)
}

async fn insert_rule_tx(
    conn: &mut PgConnection,
    scope: &str,
    project_id: Option<Uuid>,
    role: &str,
    conditions: Vec<RuleCondition>,
    enabled: bool,
    actor_id: Uuid,
) -> Result<Uuid, ApiError> {
    if project_id.is_some() {
        let row =
            pt_store::sqlx::query("SELECT 1 FROM projects WHERE id = $1 AND archived_at IS NULL")
                .bind(project_id)
                .fetch_optional(&mut *conn)
                .await?;
        if row.is_none() {
            return Err(ApiError::unprocessable(
                "project_not_found",
                "projectId does not reference an active project",
            ));
        }
    }
    let normalized = normalize_rule_conditions(conditions)
        .map_err(|e| ApiError::unprocessable("invalid_rule", e.to_string()))?;
    let rule_id = new_id();
    pt_store::sqlx::query(
        r#"
        INSERT INTO permission_rules
            (id, scope, project_id, role, conditions, enabled, version, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, 1, $7)
        "#,
    )
    .bind(rule_id)
    .bind(scope)
    .bind(project_id)
    .bind(role)
    .bind(SqlxJson(
        serde_json::to_value(&normalized)
            .map_err(|_| ApiError::internal("rule serialization failed"))?,
    ))
    .bind(enabled)
    .bind(actor_id)
    .execute(&mut *conn)
    .await?;
    Ok(rule_id)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminCreateRuleRequest {
    scope: String,
    project_id: Option<Uuid>,
    role: String,
    conditions: Vec<RuleCondition>,
    enabled: Option<bool>,
}

#[derive(Serialize)]
struct RuleCreateHash<'a> {
    actor: Uuid,
    scope: &'a str,
    project_id: Option<Uuid>,
    role: &'a str,
    conditions: &'a [RuleCondition],
    enabled: bool,
}

pub async fn admin_create_rule(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    headers: HeaderMap,
    Json(req): Json<AdminCreateRuleRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    ensure_platform_admin(&snapshot, Freshness::Write)?;
    if !rule_assignment_allowed(&req.scope, &req.role) {
        return Err(ApiError::unprocessable(
            "invalid_rule_target",
            "this scope cannot grant the requested role",
        ));
    }
    if req.scope == "platform" && req.project_id.is_some() {
        return Err(ApiError::unprocessable(
            "invalid_rule_scope",
            "platform rules must not include projectId",
        ));
    }
    if req.scope == "project" && req.project_id.is_none() {
        return Err(ApiError::unprocessable(
            "invalid_rule_scope",
            "project rules require projectId",
        ));
    }
    let enabled = req.enabled.unwrap_or(true);
    let normalized = normalize_rule_conditions(req.conditions.clone())
        .map_err(|e| ApiError::unprocessable("invalid_rule", e.to_string()))?;
    let key = idempotency_key(&headers)?;
    let route = "POST /admin/rules";
    let hash = request_hash(&RuleCreateHash {
        actor: auth.user_id,
        scope: &req.scope,
        project_id: req.project_id,
        role: &req.role,
        conditions: &normalized,
        enabled,
    })?;
    let mut tx = state.pool.begin().await?;
    if let Some((_status, Some(rule_id))) =
        check_idempotency(&mut tx, auth.user_id, route, &key, &hash).await?
    {
        tx.commit().await?;
        return Ok((StatusCode::CREATED, Json(json!({"data": fetch_rule(&state.pool, rule_id).await?}))));
    }
    let rule_id = insert_rule_tx(
        &mut *tx,
        &req.scope,
        req.project_id,
        &req.role,
        normalized,
        enabled,
        auth.user_id,
    )
    .await?;
    store_idempotency(&mut tx, auth.user_id, route, &key, &hash, 201, Some(rule_id)).await?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "rule.create",
            target_type: "permission_rule",
            target_id: &rule_id.to_string(),
            outcome: "ok",
            metadata: json!({"scope": req.scope, "projectId": req.project_id, "role": req.role}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    Ok((StatusCode::CREATED, Json(json!({"data": fetch_rule(&state.pool, rule_id).await?}))))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectCreateRuleRequest {
    role: String,
    conditions: Vec<RuleCondition>,
    enabled: Option<bool>,
}

pub async fn project_list_rules(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let (caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Read).await?;
    if !caps.can_manage && !caps.platform_admin {
        return Err(ApiError::forbidden("project manager access required"));
    }
    let rules = fetch_rules_for_project(&state.pool, project_id).await?;
    Ok(ok_json(json!({"rules": rules})))
}

pub async fn project_create_rule(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(project_id): Path<Uuid>,
    Json(req): Json<ProjectCreateRuleRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (caps, _) =
        require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Write).await?;
    if !caps.can_manage && !caps.platform_admin {
        return Err(ApiError::forbidden("project manager access required"));
    }
    if !rule_assignment_allowed("project", &req.role) {
        return Err(ApiError::unprocessable(
            "invalid_rule_target",
            "project rules may only grant member, reviewer, or manager",
        ));
    }
    let mut conn = state.pool.acquire().await?;
    let rule_id = insert_rule_tx(
        &mut conn,
        "project",
        Some(project_id),
        &req.role,
        req.conditions,
        req.enabled.unwrap_or(true),
        auth.user_id,
    )
    .await?;
    drop(conn);
    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "rule.create",
            target_type: "permission_rule",
            target_id: &rule_id.to_string(),
            outcome: "ok",
            metadata: json!({"scope": "project", "projectId": project_id, "role": req.role}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    Ok((StatusCode::CREATED, Json(json!({"data": fetch_rule(&state.pool, rule_id).await?}))))
}

pub async fn admin_list_rules(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
) -> Result<Json<Value>, ApiError> {
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    ensure_platform_admin(&snapshot, Freshness::Read)?;
    let rules = fetch_rules_for_admin(&state.pool).await?;
    Ok(ok_json(json!({"rules": rules})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateRuleRequest {
    role: Option<String>,
    conditions: Option<Vec<RuleCondition>>,
    enabled: Option<bool>,
}

pub async fn update_rule(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(rule_id): Path<Uuid>,
    Json(req): Json<UpdateRuleRequest>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let row = pt_store::sqlx::query(
        "SELECT scope, project_id, role, conditions, enabled, version FROM permission_rules WHERE id = $1",
    )
    .bind(rule_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let scope: String = Row::try_get(&row, "scope")?;
    let project_id: Option<Uuid> = Row::try_get(&row, "project_id")?;
    let current_role: String = Row::try_get(&row, "role")?;
    let conditions_json: SqlxJson<Value> = Row::try_get(&row, "conditions")?;
    let current_conditions = parse_rule_conditions(&conditions_json.0)
        .map_err(|_| ApiError::internal("stored permission rule is invalid"))?;
    let current_enabled: bool = Row::try_get(&row, "enabled")?;
    let current_version: i32 = Row::try_get(&row, "version")?;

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
    let new_role = req.role.unwrap_or(current_role);
    if !rule_assignment_allowed(&scope, &new_role) {
        return Err(ApiError::unprocessable(
            "invalid_rule_target",
            "this scope cannot grant the requested role",
        ));
    }
    let new_conditions = match req.conditions {
        Some(c) => normalize_rule_conditions(c)
            .map_err(|e| ApiError::unprocessable("invalid_rule", e.to_string()))?,
        None => current_conditions,
    };
    let enabled = req.enabled.unwrap_or(current_enabled);
    let updated = pt_store::sqlx::query(
        r#"
        UPDATE permission_rules
        SET role = $2, conditions = $3, enabled = $4, version = version + 1, updated_at = now()
        WHERE id = $1 AND version = $5
        "#,
    )
    .bind(rule_id)
    .bind(&new_role)
    .bind(SqlxJson(
        serde_json::to_value(&new_conditions)
            .map_err(|_| ApiError::internal("rule serialization failed"))?,
    ))
    .bind(enabled)
    .bind(current_version)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(ApiError::conflict(
            "rule_version_conflict",
            "the rule changed; reload and retry",
        ));
    }

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "rule.update",
            target_type: "permission_rule",
            target_id: &rule_id.to_string(),
            outcome: "ok",
            metadata: json!({"scope": scope, "projectId": project_id, "role": new_role, "enabled": enabled}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    Ok(ok_json(fetch_rule(&state.pool, rule_id).await?))
}
