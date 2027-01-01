use std::collections::HashSet;

use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use pt_domain::new_id;
use pt_store::sqlx::{PgConnection, PgPool, Row};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::model::component_access;
use super::validation::{project_locale_set, validate_group_files, ResourceFileInput};
use crate::access::{Freshness, ProjectCaps, require_project_caps};
use crate::auth::{AuthSession, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{
    AuditEntry, RequestContext, audit, check_idempotency, idempotency_key, ok_json, request_hash,
    store_idempotency,
};
use crate::state::AppState;

async fn existing_component_paths(
    conn: &mut PgConnection,
    component_id: Uuid,
    exclude_group: Option<Uuid>,
) -> Result<HashSet<String>, ApiError> {
    let rows = pt_store::sqlx::query(
        r#"
        SELECT rgf.repo_path
        FROM resource_group_files rgf
        JOIN resource_groups rg ON rg.id = rgf.group_id
        WHERE rg.component_id = $1
          AND ($2::uuid IS NULL OR rg.id <> $2)
        "#,
    )
    .bind(component_id)
    .bind(exclude_group)
    .fetch_all(&mut *conn)
    .await?;
    let mut out = HashSet::new();
    for row in rows {
        out.insert(Row::try_get::<String, _>(&row, "repo_path")?);
    }
    Ok(out)
}

fn group_json(
    group_id: Uuid,
    component_id: Uuid,
    name: &str,
    files: &[(String, String)],
) -> Value {
    json!({
        "id": group_id,
        "componentId": component_id,
        "name": name,
        "files": files.iter().map(|(locale, path)| {
            json!({"locale": locale, "repoPath": path})
        }).collect::<Vec<_>>(),
    })
}

async fn load_group_files(
    pool: &PgPool,
    group_id: Uuid,
) -> Result<Vec<(String, String)>, ApiError> {
    let rows = pt_store::sqlx::query(
        "SELECT locale, repo_path FROM resource_group_files WHERE group_id = $1 ORDER BY locale ASC",
    )
    .bind(group_id)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push((
            Row::try_get::<String, _>(&row, "locale")?,
            Row::try_get::<String, _>(&row, "repo_path")?,
        ));
    }
    Ok(out)
}

pub async fn list_resource_groups(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(component_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let (component, _caps, _snapshot) =
        component_access(&state.pool, auth.user_id, component_id, Freshness::Read).await?;
    let rows = pt_store::sqlx::query(
        "SELECT id, name FROM resource_groups WHERE component_id = $1 ORDER BY name ASC, id ASC",
    )
    .bind(component_id)
    .fetch_all(&state.pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let group_id: Uuid = Row::try_get(&row, "id")?;
        let name: String = Row::try_get(&row, "name")?;
        let files = load_group_files(&state.pool, group_id).await?;
        out.push(group_json(group_id, component.id, &name, &files));
    }
    Ok(ok_json(json!({"resourceGroups": out})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateResourceGroupRequest {
    name: String,
    files: Vec<ResourceFileInput>,
}

pub async fn create_resource_group(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(component_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<CreateResourceGroupRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (component, caps, _) =
        component_access(&state.pool, auth.user_id, component_id, Freshness::Write).await?;
    if !caps.can_manage {
        return Err(ApiError::forbidden("project manager access required"));
    }
    let key = idempotency_key(&headers)?;
    let route = format!("POST /components/{component_id}/resource-groups");
    let name = req.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiError::unprocessable(
            "invalid_name",
            "resource group name must be 1-120 characters",
        ));
    }
    let (source_locale, project_locales) =
        project_locale_set(&state.pool, component.project_id).await?;
    let files = validate_group_files(&req.files, &source_locale, &project_locales)?;

    #[derive(Serialize)]
    struct Hash<'a> {
        component_id: Uuid,
        name: &'a str,
        files: &'a [(String, String)],
    }
    let hash = request_hash(&Hash {
        component_id,
        name: &name,
        files: &files,
    })?;

    let mut tx = state.pool.begin().await?;
    if let Some((_status, Some(group_id))) =
        check_idempotency(&mut tx, auth.user_id, &route, &key, &hash).await?
    {
        tx.commit().await?;
        let files = load_group_files(&state.pool, group_id).await?;
        return Ok((
            StatusCode::CREATED,
            Json(json!({"data": group_json(group_id, component_id, &name, &files)})),
        ));
    }

    let _ = pt_store::sqlx::query(
        "SELECT id FROM components WHERE id = $1 AND archived_at IS NULL FOR UPDATE",
    )
    .bind(component_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let existing_paths = existing_component_paths(&mut *tx, component_id, None).await?;
    for (_, path) in &files {
        if existing_paths.contains(path) {
            return Err(ApiError::conflict(
                "path_already_mapped",
                format!("{path} is already mapped in another resource group of this component"),
            ));
        }
    }

    let group_id = new_id();
    pt_store::sqlx::query(
        "INSERT INTO resource_groups (id, component_id, name) VALUES ($1, $2, $3)",
    )
    .bind(group_id)
    .bind(component_id)
    .bind(&name)
    .execute(&mut *tx)
    .await?;
    for (locale, path) in &files {
        pt_store::sqlx::query(
            "INSERT INTO resource_group_files (group_id, locale, repo_path) VALUES ($1, $2, $3)",
        )
        .bind(group_id)
        .bind(locale)
        .bind(path)
        .execute(&mut *tx)
        .await?;
    }
    store_idempotency(
        &mut tx,
        auth.user_id,
        &route,
        &key,
        &hash,
        201,
        Some(group_id),
    )
    .await?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "resource_group.create",
            target_type: "resource_group",
            target_id: &group_id.to_string(),
            outcome: "ok",
            metadata: json!({"componentId": component_id, "name": name}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(json!({"data": group_json(group_id, component_id, &name, &files)})),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateResourceGroupRequest {
    name: Option<String>,
    files: Option<Vec<ResourceFileInput>>,
}

async fn group_context(
    pool: &PgPool,
    user_id: Uuid,
    group_id: Uuid,
    freshness: Freshness,
) -> Result<(Uuid, Uuid, String, ProjectCaps), ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT rg.component_id, rg.name, c.project_id
        FROM resource_groups rg
        JOIN components c ON c.id = rg.component_id
        WHERE rg.id = $1 AND c.archived_at IS NULL
        "#,
    )
    .bind(group_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let component_id: Uuid = Row::try_get(&row, "component_id")?;
    let project_id: Uuid = Row::try_get(&row, "project_id")?;
    let name: String = Row::try_get(&row, "name")?;
    let (caps, _) = require_project_caps(pool, user_id, project_id, freshness).await?;
    Ok((component_id, project_id, name, caps))
}

pub async fn update_resource_group(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(group_id): Path<Uuid>,
    Json(req): Json<UpdateResourceGroupRequest>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (component_id, project_id, current_name, caps) =
        group_context(&state.pool, auth.user_id, group_id, Freshness::Write).await?;
    if !caps.can_manage {
        return Err(ApiError::forbidden("project manager access required"));
    }
    let name = match req.name {
        Some(v) => {
            let trimmed = v.trim().to_string();
            if trimmed.is_empty() || trimmed.chars().count() > 120 {
                return Err(ApiError::unprocessable(
                    "invalid_name",
                    "resource group name must be 1-120 characters",
                ));
            }
            trimmed
        }
        None => current_name,
    };
    let validated_files = match req.files {
        Some(input) => {
            let (source_locale, project_locales) =
                project_locale_set(&state.pool, project_id).await?;
            Some(validate_group_files(&input, &source_locale, &project_locales)?)
        }
        None => None,
    };
    let mut tx = state.pool.begin().await?;
    let _ = pt_store::sqlx::query(
        "SELECT id FROM components WHERE id = $1 AND archived_at IS NULL FOR UPDATE",
    )
    .bind(component_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    if let Some(files) = &validated_files {
        let existing_paths =
            existing_component_paths(&mut *tx, component_id, Some(group_id)).await?;
        for (_, path) in files {
            if existing_paths.contains(path) {
                return Err(ApiError::conflict(
                    "path_already_mapped",
                    format!("{path} is already mapped in another resource group of this component"),
                ));
            }
        }
    }
    pt_store::sqlx::query(
        "UPDATE resource_groups SET name = $2, updated_at = now() WHERE id = $1",
    )
    .bind(group_id)
    .bind(&name)
    .execute(&mut *tx)
    .await?;
    if let Some(files) = &validated_files {
        pt_store::sqlx::query("DELETE FROM resource_group_files WHERE group_id = $1")
            .bind(group_id)
            .execute(&mut *tx)
            .await?;
        for (locale, path) in files {
            pt_store::sqlx::query(
                "INSERT INTO resource_group_files (group_id, locale, repo_path) VALUES ($1, $2, $3)",
            )
            .bind(group_id)
            .bind(locale)
            .bind(path)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    let files = load_group_files(&state.pool, group_id).await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "resource_group.update",
            target_type: "resource_group",
            target_id: &group_id.to_string(),
            outcome: "ok",
            metadata: json!({"componentId": component_id, "name": name, "filesReplaced": validated_files.is_some()}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    Ok(ok_json(group_json(group_id, component_id, &name, &files)))
}
