use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use pt_domain::crypto::{
    SecretString, generate_ed25519_ssh_key, password_aad, seal, sha256,
};
use pt_domain::git::{parse_git_remote, validate_branch};
use pt_domain::new_id;
use pt_store::sqlx::Row;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::model::{
    component_access, component_from_row, component_json, component_remote_spec,
    credential_metadata, load_component_row,
};
use crate::access::Freshness;
use crate::auth::{AuthSession, CURRENT_KEY_ID, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{
    AuditEntry, RequestContext, audit, check_idempotency, idempotency_key, ok_json, request_hash,
    store_idempotency,
};
use crate::state::AppState;

pub async fn list_components(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Path(project_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let (caps, _) =
        crate::access::require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Read)
            .await?;
    let rows = pt_store::sqlx::query(
        r#"
        SELECT id, project_id, name, git_scheme, git_host, git_port, git_path, ssh_user,
               branch, sync_enabled, resync_requested, created_at, updated_at
        FROM components
        WHERE project_id = $1 AND archived_at IS NULL
        ORDER BY name ASC, id ASC
        "#,
    )
    .bind(project_id)
    .fetch_all(&state.pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let component = component_from_row(&row)?;
        let credential = credential_metadata(&state.pool, component.id).await?;
        out.push(component_json(&component, caps, credential));
    }
    Ok(ok_json(json!({"components": out})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateComponentRequest {
    name: String,
    remote_url: String,
    branch: String,
    sync_enabled: Option<bool>,
}

#[derive(Serialize)]
struct ComponentHash<'a> {
    project_id: Uuid,
    name: &'a str,
    remote_url: &'a str,
    branch: &'a str,
    sync_enabled: bool,
}

pub async fn create_component(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(project_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<CreateComponentRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (caps, _snapshot) =
        crate::access::require_project_caps(&state.pool, auth.user_id, project_id, Freshness::Write)
            .await?;
    if !caps.can_manage {
        return Err(ApiError::forbidden("project manager access required"));
    }
    let key = idempotency_key(&headers)?;
    let route = format!("POST /projects/{project_id}/components");

    let name = req.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiError::unprocessable(
            "invalid_name",
            "component name must be 1-120 characters",
        ));
    }
    let remote = parse_git_remote(&req.remote_url).map_err(|_| {
        ApiError::unprocessable(
            "invalid_remote_url",
            "remoteUrl must be a safe public https or ssh Git URL",
        )
    })?;
    validate_branch(req.branch.trim()).map_err(|_| {
        ApiError::unprocessable("invalid_branch", "branch is not a valid Git branch name")
    })?;
    let branch = req.branch.trim().to_string();
    let sync_enabled = req.sync_enabled.unwrap_or(true);
    let hash = request_hash(&ComponentHash {
        project_id,
        name: &name,
        remote_url: req.remote_url.trim(),
        branch: &branch,
        sync_enabled,
    })?;

    let mut tx = state.pool.begin().await?;
    if let Some((_status, Some(resource_id))) =
        check_idempotency(&mut tx, auth.user_id, &route, &key, &hash).await?
    {
        tx.commit().await?;
        let component = load_component_row(&state.pool, resource_id).await?;
        let credential = credential_metadata(&state.pool, resource_id).await?;
        let (caps, _) = crate::access::require_project_caps(
            &state.pool,
            auth.user_id,
            component.project_id,
            Freshness::Read,
        )
        .await?;
        return Ok((
            StatusCode::CREATED,
            Json(json!({"data": component_json(&component, caps, credential)})),
        ));
    }

    let component_id = new_id();
    pt_store::sqlx::query(
        r#"
        INSERT INTO components
            (id, project_id, name, git_scheme, git_host, git_port, git_path, ssh_user,
             branch, sync_enabled, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        "#,
    )
    .bind(component_id)
    .bind(project_id)
    .bind(&name)
    .bind(&remote.scheme)
    .bind(&remote.host)
    .bind(remote.port)
    .bind(&remote.path)
    .bind(&remote.ssh_user)
    .bind(&branch)
    .bind(sync_enabled)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    store_idempotency(
        &mut tx,
        auth.user_id,
        &route,
        &key,
        &hash,
        201,
        Some(component_id),
    )
    .await?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "component.create",
            target_type: "component",
            target_id: &component_id.to_string(),
            outcome: "ok",
            metadata: json!({"projectId": project_id, "remote": remote.canonical_url(), "branch": branch}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    let component = load_component_row(&state.pool, component_id).await?;
    let (fresh_caps, _) = crate::access::require_project_caps(
        &state.pool,
        auth.user_id,
        project_id,
        Freshness::Read,
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"data": component_json(&component, fresh_caps, None)})),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateComponentRequest {
    name: Option<String>,
    remote_url: Option<String>,
    branch: Option<String>,
    sync_enabled: Option<bool>,
}

pub async fn update_component(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(component_id): Path<Uuid>,
    Json(req): Json<UpdateComponentRequest>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (component, caps, _) =
        component_access(&state.pool, auth.user_id, component_id, Freshness::Write).await?;
    if !caps.can_manage {
        return Err(ApiError::forbidden("project manager access required"));
    }
    let requested_remote = match req.remote_url {
        Some(v) => Some(parse_git_remote(&v).map_err(|_| {
            ApiError::unprocessable(
                "invalid_remote_url",
                "remoteUrl must be a safe public https or ssh Git URL",
            )
        })?),
        None => None,
    };
    if let Some(v) = req.branch.as_deref() {
        validate_branch(v.trim()).map_err(|_| {
            ApiError::unprocessable("invalid_branch", "branch is not a valid Git branch name")
        })?;
    }

    let mut tx = state.pool.begin().await?;
    let locked = pt_store::sqlx::query(
        r#"
        SELECT name, git_scheme, git_host, git_port, git_path, ssh_user, branch, sync_enabled
        FROM components
        WHERE id = $1 AND archived_at IS NULL
        FOR UPDATE
        "#,
    )
    .bind(component_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let locked_name: String = Row::try_get(&locked, "name")?;
    let locked_branch: String = Row::try_get(&locked, "branch")?;
    let locked_sync_enabled: bool = Row::try_get(&locked, "sync_enabled")?;
    let current_remote = pt_domain::git::GitRemoteSpec {
        scheme: Row::try_get(&locked, "git_scheme")?,
        host: Row::try_get(&locked, "git_host")?,
        port: Row::try_get(&locked, "git_port")?,
        path: Row::try_get(&locked, "git_path")?,
        ssh_user: Row::try_get(&locked, "ssh_user")?,
    };
    let new_remote = requested_remote.unwrap_or_else(|| current_remote.clone());
    let name = match req.name {
        Some(v) => {
            let trimmed = v.trim().to_string();
            if trimmed.is_empty() || trimmed.chars().count() > 120 {
                return Err(ApiError::unprocessable(
                    "invalid_name",
                    "component name must be 1-120 characters",
                ));
            }
            trimmed
        }
        None => locked_name,
    };
    let branch = match req.branch {
        Some(v) => v.trim().to_string(),
        None => locked_branch,
    };
    let sync_enabled = req.sync_enabled.unwrap_or(locked_sync_enabled);
    let remote_changed = current_remote.canonical_url() != new_remote.canonical_url();
    pt_store::sqlx::query(
        r#"
        UPDATE components
        SET name = $2, git_scheme = $3, git_host = $4, git_port = $5, git_path = $6,
            ssh_user = $7, branch = $8, sync_enabled = $9, updated_at = now()
        WHERE id = $1 AND archived_at IS NULL
        "#,
    )
    .bind(component_id)
    .bind(&name)
    .bind(&new_remote.scheme)
    .bind(&new_remote.host)
    .bind(new_remote.port)
    .bind(&new_remote.path)
    .bind(&new_remote.ssh_user)
    .bind(&branch)
    .bind(sync_enabled)
    .execute(&mut *tx)
    .await?;
    if remote_changed {
        pt_store::sqlx::query("DELETE FROM component_credentials WHERE component_id = $1")
            .bind(component_id)
            .execute(&mut *tx)
            .await?;
        pt_store::sqlx::query(
            "DELETE FROM component_credential_secrets WHERE component_id = $1",
        )
        .bind(component_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "component.update",
            target_type: "component",
            target_id: &component_id.to_string(),
            outcome: "ok",
            metadata: json!({
                "syncEnabled": sync_enabled,
                "remoteChanged": remote_changed,
                "credentialCleared": remote_changed
            }),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    let updated = load_component_row(&state.pool, component_id).await?;
    let credential = credential_metadata(&state.pool, component_id).await?;
    let (fresh_caps, _) = crate::access::require_project_caps(
        &state.pool,
        auth.user_id,
        component.project_id,
        Freshness::Read,
    )
    .await?;
    Ok(ok_json(component_json(&updated, fresh_caps, credential)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialRequest {
    #[serde(rename = "type")]
    kind: String,
    username: Option<String>,
    token: Option<String>,
}

pub async fn put_component_credential(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Path(component_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<CredentialRequest>,
) -> Result<Json<Value>, ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let (component, caps, _) =
        component_access(&state.pool, auth.user_id, component_id, Freshness::Write).await?;
    if !caps.can_manage {
        return Err(ApiError::forbidden("project manager access required"));
    }
    let key = idempotency_key(&headers)?;
    let route = format!("PUT /components/{component_id}/credential");

    let (credential_kind, username, secret_plaintext, ssh_public_key, ssh_fingerprint) =
        match req.kind.as_str() {
            "httpsToken" => {
                if component.git_scheme != "https" {
                    return Err(ApiError::unprocessable(
                        "credential_scheme_mismatch",
                        "httpsToken can only be used with an https remote",
                    ));
                }
                let username = req
                    .username
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| {
                        ApiError::unprocessable(
                            "invalid_username",
                            "username is required for httpsToken credentials",
                        )
                    })?
                    .to_string();
                if username.len() > 256 || username.chars().any(|c| c.is_control()) {
                    return Err(ApiError::unprocessable(
                        "invalid_username",
                        "username is invalid",
                    ));
                }
                let token = req.token.as_deref().unwrap_or("");
                if token.is_empty()
                    || token.len() > 8192
                    || token.chars().any(|c| c.is_control() || c.is_whitespace())
                {
                    return Err(ApiError::unprocessable(
                        "invalid_token",
                        "token must be 1-8192 non-whitespace characters",
                    ));
                }
                let secret = SecretString::new(token.to_string());
                (
                    "https_token",
                    Some(username),
                    secret.expose().as_bytes().to_vec(),
                    None,
                    None,
                )
            }
            "sshKey" => {
                if component.git_scheme != "ssh" {
                    return Err(ApiError::unprocessable(
                        "credential_scheme_mismatch",
                        "sshKey can only be used with an ssh remote",
                    ));
                }
                if req.username.is_some() || req.token.is_some() {
                    return Err(ApiError::unprocessable(
                        "invalid_credential_payload",
                        "sshKey credentials are generated by the server and take no token or username",
                    ));
                }
                let generated = generate_ed25519_ssh_key()
                    .map_err(|_| ApiError::internal("could not generate SSH key"))?;
                (
                    "ssh_key",
                    None,
                    generated.private_openssh.expose().as_bytes().to_vec(),
                    Some(generated.public_openssh),
                    Some(generated.fingerprint_sha256),
                )
            }
            _ => {
                return Err(ApiError::unprocessable(
                    "invalid_credential_type",
                    "type must be httpsToken or sshKey",
                ));
            }
        };

    let request_fingerprint = sha256(
        format!(
            "{}:{}:{}:{}",
            req.kind,
            credential_kind,
            component_id,
            username.as_deref().unwrap_or("")
        )
        .as_bytes(),
    )
    .to_vec();
    let secret_hash = sha256(&secret_plaintext);
    let mut combined = request_fingerprint;
    combined.extend_from_slice(&secret_hash);

    let sealed = seal_credential(&state.cfg.git_credential_key, component_id, &secret_plaintext)?;
    drop(secret_plaintext);

    let mut tx = state.pool.begin().await?;
    if let Some((_status, _resource_id)) =
        check_idempotency(&mut tx, auth.user_id, &route, &key, &combined).await?
    {
        tx.commit().await?;
        let credential = credential_metadata(&state.pool, component_id).await?;
        return Ok(ok_json(json!({"componentId": component_id, "credential": credential})));
    }

    let locked = pt_store::sqlx::query(
        r#"
        SELECT git_scheme, git_host, git_port, git_path, ssh_user
        FROM components
        WHERE id = $1 AND archived_at IS NULL
        FOR UPDATE
        "#,
    )
    .bind(component_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    let locked_scheme: String = Row::try_get(&locked, "git_scheme")?;
    let locked_remote = pt_domain::git::GitRemoteSpec {
        scheme: locked_scheme,
        host: Row::try_get(&locked, "git_host")?,
        port: Row::try_get(&locked, "git_port")?,
        path: Row::try_get(&locked, "git_path")?,
        ssh_user: Row::try_get(&locked, "ssh_user")?,
    };
    if locked_remote.canonical_url() != component_remote_spec(&component).canonical_url() {
        return Err(ApiError::conflict(
            "component_changed",
            "the component remote changed; reload it before saving credentials",
        ));
    }
    let bound_origin = locked_remote.canonical_url();

    let updated = pt_store::sqlx::query(
        r#"
        UPDATE component_credentials
        SET credential_type = $2, credential_username = $3, ssh_public_key = $4,
            ssh_fingerprint = $5, bound_origin = $7, updated_by = $6, updated_at = now()
        WHERE component_id = $1
        "#,
    )
    .bind(component_id)
    .bind(credential_kind)
    .bind(&username)
    .bind(&ssh_public_key)
    .bind(&ssh_fingerprint)
    .bind(auth.user_id)
    .bind(&bound_origin)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        pt_store::sqlx::query(
            r#"
            INSERT INTO component_credentials
                (component_id, credential_type, credential_username, ssh_public_key,
                 ssh_fingerprint, bound_origin, created_by, updated_by)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $7)
            "#,
        )
        .bind(component_id)
        .bind(credential_kind)
        .bind(&username)
        .bind(&ssh_public_key)
        .bind(&ssh_fingerprint)
        .bind(&bound_origin)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    }
    let secret_updated = pt_store::sqlx::query(
        r#"
        UPDATE component_credential_secrets
        SET ciphertext = $2, key_id = $3, updated_at = now()
        WHERE component_id = $1
        "#,
    )
    .bind(component_id)
    .bind(&sealed)
    .bind(CURRENT_KEY_ID)
    .execute(&mut *tx)
    .await?;
    if secret_updated.rows_affected() == 0 {
        pt_store::sqlx::query(
            r#"
            INSERT INTO component_credential_secrets (component_id, ciphertext, key_id)
            VALUES ($1, $2, $3)
            "#,
        )
        .bind(component_id)
        .bind(&sealed)
        .bind(CURRENT_KEY_ID)
        .execute(&mut *tx)
        .await?;
    }
    store_idempotency(
        &mut tx,
        auth.user_id,
        &route,
        &key,
        &combined,
        200,
        Some(component_id),
    )
    .await?;
    tx.commit().await?;

    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "component.credential.update",
            target_type: "component",
            target_id: &component_id.to_string(),
            outcome: "ok",
            metadata: json!({"credentialType": credential_kind}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;

    let credential = credential_metadata(&state.pool, component_id).await?;
    Ok(ok_json(json!({
        "componentId": component_id,
        "credential": credential,
        "sshPublicKey": ssh_public_key,
        "sshFingerprint": ssh_fingerprint,
    })))
}

fn seal_credential(
    key: &[u8; 32],
    component_id: Uuid,
    plaintext: &[u8],
) -> Result<Vec<u8>, ApiError> {
    let aad = password_aad("git_credential", &component_id.to_string());
    seal(key, &aad, plaintext).map_err(|_| ApiError::internal("secret encryption failed"))
}
