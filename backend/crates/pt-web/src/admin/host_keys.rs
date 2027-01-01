use axum::Json;
use axum::extract::{Extension, State};
use axum::http::StatusCode;
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use pt_domain::new_id;
use sha2::{Digest, Sha256};
use pt_store::sqlx::Row;
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::access::{Freshness, ensure_platform_admin, load_snapshot};
use crate::auth::{AuthSession, ensure_write_facts_fresh};
use crate::error::ApiError;
use crate::helpers::{AuditEntry, RequestContext, audit, ok_json, ts_string};
use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HostKeyRequest {
    host: String,
    port: i32,
    key_type: String,
    public_key: String,
    fingerprint_sha256: String,
}

fn validate_host_key_request(
    req: &HostKeyRequest,
) -> Result<(String, String, String, String), ApiError> {
    let host = req.host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty()
        || host.len() > 253
        || host == "localhost"
        || host.starts_with('-')
        || !host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
    {
        return Err(ApiError::unprocessable(
            "invalid_host",
            "host must be a lowercase DNS hostname without localhost",
        ));
    }
    if !(1..=65535).contains(&req.port) {
        return Err(ApiError::unprocessable(
            "invalid_port",
            "port must be between 1 and 65535",
        ));
    }
    let key_type = req.key_type.trim().to_string();
    if !matches!(
        key_type.as_str(),
        "ssh-ed25519"
            | "ecdsa-sha2-nistp256"
            | "ecdsa-sha2-nistp384"
            | "ecdsa-sha2-nistp521"
            | "ssh-rsa"
    ) {
        return Err(ApiError::unprocessable(
            "invalid_key_type",
            "unsupported SSH host key type",
        ));
    }
    let public_key = req.public_key.trim().to_string();
    if public_key.len() < 32
        || public_key.len() > 8192
        || !public_key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
    {
        return Err(ApiError::unprocessable(
            "invalid_public_key",
            "publicKey must be the base64 public key blob from a pinned known_hosts entry",
        ));
    }
    let blob = STANDARD
        .decode(&public_key)
        .or_else(|_| STANDARD_NO_PAD.decode(&public_key))
        .map_err(|_| {
            ApiError::unprocessable("invalid_public_key", "publicKey must be valid base64")
        })?;
    if blob.len() < 4 {
        return Err(ApiError::unprocessable(
            "invalid_public_key",
            "publicKey is not a valid SSH public key blob",
        ));
    }
    let key_name_len = u32::from_be_bytes([blob[0], blob[1], blob[2], blob[3]]) as usize;
    if key_name_len == 0 || key_name_len > blob.len() - 4 {
        return Err(ApiError::unprocessable(
            "invalid_public_key",
            "publicKey is not a valid SSH public key blob",
        ));
    }
    let key_name = std::str::from_utf8(&blob[4..4 + key_name_len]).map_err(|_| {
        ApiError::unprocessable(
            "invalid_public_key",
            "publicKey is not a valid SSH public key blob",
        )
    })?;
    if key_name != key_type {
        return Err(ApiError::unprocessable(
            "invalid_public_key",
            "publicKey algorithm does not match keyType",
        ));
    }
    let fingerprint = req.fingerprint_sha256.trim();
    let Some(fp_body) = fingerprint.strip_prefix("SHA256:") else {
        return Err(ApiError::unprocessable(
            "invalid_fingerprint",
            "fingerprintSha256 must have the SHA256:<base64> form",
        ));
    };
    if fp_body.len() < 40
        || fp_body.len() > 48
        || !fp_body
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
    {
        return Err(ApiError::unprocessable(
            "invalid_fingerprint",
            "fingerprintSha256 must have the SHA256:<base64> form",
        ));
    }
    let computed = STANDARD_NO_PAD.encode(Sha256::digest(&blob));
    if fp_body.trim_end_matches('=') != computed {
        return Err(ApiError::unprocessable(
            "fingerprint_mismatch",
            "fingerprintSha256 does not match the provided publicKey",
        ));
    }
    let canonical_fingerprint = format!("SHA256:{computed}");
    Ok((host, key_type, public_key, canonical_fingerprint))
}

pub async fn admin_list_host_keys(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
) -> Result<Json<Value>, ApiError> {
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    ensure_platform_admin(&snapshot, Freshness::Read)?;
    let rows = pt_store::sqlx::query(
        r#"
        SELECT id, host, port, key_type, public_key, fingerprint_sha256, confirmed_by, confirmed_at
        FROM git_host_keys
        ORDER BY host ASC, port ASC, key_type ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;
    let keys: Vec<Value> = rows
        .iter()
        .map(|row| {
            Ok(json!({
                "id": Row::try_get::<Uuid, _>(row, "id")?,
                "host": Row::try_get::<String, _>(row, "host")?,
                "port": Row::try_get::<i32, _>(row, "port")?,
                "keyType": Row::try_get::<String, _>(row, "key_type")?,
                "publicKey": Row::try_get::<String, _>(row, "public_key")?,
                "fingerprintSha256": Row::try_get::<String, _>(row, "fingerprint_sha256")?,
                "confirmedBy": Row::try_get::<Option<Uuid>, _>(row, "confirmed_by")?,
                "confirmedAt": ts_string(Row::try_get::<OffsetDateTime, _>(row, "confirmed_at")?),
            }))
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;
    Ok(ok_json(json!({"hostKeys": keys})))
}

pub async fn admin_add_host_key(
    State(state): State<AppState>,
    Extension(auth): Extension<AuthSession>,
    Extension(ctx): Extension<RequestContext>,
    Json(req): Json<HostKeyRequest>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    ensure_write_facts_fresh(&state, auth.user_id).await?;
    let snapshot = load_snapshot(&state.pool, auth.user_id).await?;
    ensure_platform_admin(&snapshot, Freshness::Write)?;
    let (host, key_type, public_key, fingerprint) = validate_host_key_request(&req)?;
    let key_id = new_id();
    pt_store::sqlx::query(
        r#"
        INSERT INTO git_host_keys
            (id, host, port, key_type, public_key, fingerprint_sha256, confirmed_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(key_id)
    .bind(&host)
    .bind(req.port)
    .bind(&key_type)
    .bind(&public_key)
    .bind(&fingerprint)
    .bind(auth.user_id)
    .execute(&state.pool)
    .await?;
    let _ = audit(
        &state.pool,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            action: "host_key.add",
            target_type: "git_host_key",
            target_id: &key_id.to_string(),
            outcome: "ok",
            metadata: json!({"host": host, "port": req.port, "keyType": key_type}),
            request_id: Some(&ctx.request_id),
            client_ip: Some(ctx.client_ip),
            hmac_key: &state.cfg.session_key,
        },
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({"data": {
            "id": key_id, "host": host, "port": req.port, "keyType": key_type,
            "publicKey": public_key, "fingerprintSha256": fingerprint
        }})),
    ))
}
