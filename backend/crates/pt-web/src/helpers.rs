use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::http::HeaderMap;
use pt_domain::crypto::{b64url, hmac_sha256, sha256};
use pt_store::sqlx::types::Json;
use pt_store::sqlx::{PgPool, Postgres, Transaction};
use serde::Serialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use crate::config::AppConfig;
use crate::error::ApiError;

#[derive(Clone, Debug)]
pub struct RequestContext {
    pub request_id: String,
    pub client_ip: IpAddr,
}

pub fn request_context(headers: &HeaderMap, peer: Option<SocketAddr>) -> RequestContext {
    let peer_ip = peer.map(|p| p.ip()).unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    let client_ip = if is_trusted_proxy(peer_ip) {
        headers
            .get("x-real-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<IpAddr>().ok())
            .unwrap_or(peer_ip)
    } else {
        peer_ip
    };
    RequestContext {
        request_id: Uuid::now_v7().to_string(),
        client_ip,
    }
}

fn is_trusted_proxy(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4 == Ipv4Addr::UNSPECIFIED
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
                || v6
                    .to_ipv4_mapped()
                    .map(|v4| v4.is_loopback() || v4.is_private())
                    .unwrap_or(false)
        }
    }
}

pub fn hashed_bucket(cfg: &AppConfig, prefix: &str, value: &str) -> String {
    let digest = hmac_sha256(&cfg.session_key, format!("{prefix}:{value}").as_bytes());
    format!("{prefix}:{}", hex::encode(&digest[..16]))
}

pub async fn rate_limit(
    pool: &PgPool,
    bucket: &str,
    limit: i64,
    window_seconds: i64,
) -> Result<(), ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        INSERT INTO rate_limits (bucket, window_start, count)
        VALUES ($1, to_timestamp(floor(extract(epoch from now()) / $2) * $2), 1)
        ON CONFLICT (bucket, window_start)
        DO UPDATE SET count = rate_limits.count + 1
        RETURNING count
        "#,
    )
    .bind(bucket)
    .bind(window_seconds)
    .fetch_one(pool)
    .await?;
    let count: i32 = pt_store::Row::try_get(&row, "count")?;
    if i64::from(count) > limit {
        return Err(ApiError::too_many_requests());
    }
    Ok(())
}

pub async fn rate_limit_user(
    pool: &PgPool,
    cfg: &AppConfig,
    prefix: &str,
    user_id: Uuid,
    limit: i64,
    window_seconds: i64,
) -> Result<(), ApiError> {
    let bucket = hashed_bucket(cfg, prefix, &user_id.to_string());
    rate_limit(pool, &bucket, limit, window_seconds).await
}

pub fn idempotency_key(headers: &HeaderMap) -> Result<String, ApiError> {
    let key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    if key.len() < 8 || key.len() > 200 || key.chars().any(|c| c.is_control()) {
        return Err(ApiError::bad_request(
            "a valid Idempotency-Key header (8-200 characters) is required",
        ));
    }
    Ok(key.to_string())
}

pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    for value in headers.get_all(axum::http::header::COOKIE) {
        let Ok(raw) = value.to_str() else {
            continue;
        };
        for pair in raw.split(';') {
            let pair = pair.trim();
            let Some((key, val)) = pair.split_once('=') else {
                continue;
            };
            if key.trim() == name {
                return Some(val.trim().to_string());
            }
        }
    }
    None
}

pub fn cookie_header(
    name: &str,
    value: &str,
    path: &str,
    max_age_seconds: i64,
    secure: bool,
) -> String {
    let mut out = format!(
        "{name}={value}; Path={path}; HttpOnly; SameSite=Lax; Max-Age={max_age_seconds}"
    );
    if secure {
        out.push_str("; Secure");
    }
    out
}

pub fn token_hmac(key: &[u8], token: &str) -> Vec<u8> {
    hmac_sha256(key, token.as_bytes()).to_vec()
}

pub fn csrf_token(cfg: &AppConfig, session_id: Uuid) -> String {
    b64url(&hmac_sha256(&cfg.csrf_key, session_id.as_bytes()))
}

pub fn request_hash<T: Serialize>(payload: &T) -> Result<Vec<u8>, ApiError> {
    let bytes = serde_json::to_vec(payload).map_err(|_| ApiError::bad_request("invalid request"))?;
    Ok(sha256(&bytes).to_vec())
}

pub async fn check_idempotency(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    route: &str,
    key: &str,
    request_hash: &[u8],
) -> Result<Option<(i32, Option<Uuid>)>, ApiError> {
    let row = pt_store::sqlx::query(
        r#"
        SELECT request_hash, status_code, resource_id
        FROM idempotency_keys
        WHERE user_id = $1 AND route = $2 AND key = $3 AND expires_at > now()
        "#,
    )
    .bind(user_id)
    .bind(route)
    .bind(key)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let stored_hash: Vec<u8> = pt_store::Row::try_get(&row, "request_hash")?;
    if stored_hash.as_slice() != request_hash {
        return Err(ApiError::conflict(
            "idempotency_conflict",
            "this Idempotency-Key was already used with a different request",
        ));
    }
    let status_code: i32 = pt_store::Row::try_get(&row, "status_code")?;
    let resource_id: Option<Uuid> = pt_store::Row::try_get(&row, "resource_id")?;
    Ok(Some((status_code, resource_id)))
}

pub async fn store_idempotency(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    route: &str,
    key: &str,
    request_hash: &[u8],
    status_code: i32,
    resource_id: Option<Uuid>,
) -> Result<(), ApiError> {
    let stored = pt_store::sqlx::query(
        r#"
        INSERT INTO idempotency_keys
            (user_id, route, key, request_hash, status_code, resource_id, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6, now() + interval '24 hours')
        ON CONFLICT (user_id, route, key) DO UPDATE
        SET request_hash = EXCLUDED.request_hash,
            status_code = EXCLUDED.status_code,
            resource_id = EXCLUDED.resource_id,
            created_at = now(),
            expires_at = EXCLUDED.expires_at
        WHERE idempotency_keys.expires_at <= now()
        "#,
    )
    .bind(user_id)
    .bind(route)
    .bind(key)
    .bind(request_hash)
    .bind(status_code)
    .bind(resource_id)
    .execute(&mut **tx)
    .await?;
    if stored.rows_affected() == 0 {
        return Err(ApiError::conflict(
            "idempotency_conflict",
            "this Idempotency-Key was already used for another in-progress request",
        ));
    }
    Ok(())
}

pub struct AuditEntry<'a> {
    pub actor_user_id: Option<Uuid>,
    pub action: &'a str,
    pub target_type: &'a str,
    pub target_id: &'a str,
    pub outcome: &'a str,
    pub metadata: Value,
    pub request_id: Option<&'a str>,
    pub client_ip: Option<IpAddr>,
    pub hmac_key: &'a [u8],
}

pub async fn audit(pool: &PgPool, entry: AuditEntry<'_>) -> Result<(), ApiError> {
    let ip_hash = entry.client_ip.map(|ip| {
        hmac_sha256(entry.hmac_key, format!("audit-ip:{ip}").as_bytes()).to_vec()
    });
    pt_store::sqlx::query(
        r#"
        INSERT INTO audit_events
            (actor_user_id, action, target_type, target_id, outcome, metadata, request_id, ip_hash)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(entry.actor_user_id)
    .bind(entry.action)
    .bind(entry.target_type)
    .bind(entry.target_id)
    .bind(entry.outcome)
    .bind(Json(entry.metadata))
    .bind(entry.request_id)
    .bind(ip_hash)
    .execute(pool)
    .await?;
    Ok(())
}

pub fn now() -> OffsetDateTime {
    OffsetDateTime::now_utc()
}

pub fn ts_string(value: OffsetDateTime) -> String {
    value.format(&Rfc3339).unwrap_or_default()
}

pub fn ts_opt(value: Option<OffsetDateTime>) -> Value {
    value.map(|v| json!(ts_string(v))).unwrap_or(Value::Null)
}

pub fn ok_json<T: Serialize>(value: T) -> axum::Json<Value> {
    axum::Json(json!({ "data": value }))
}
