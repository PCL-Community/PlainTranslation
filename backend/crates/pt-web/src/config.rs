use std::collections::HashSet;
use std::sync::Arc;

use pt_domain::crypto::{SecretString, decode_key, derive_subkey, KEY_LEN};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required setting: {0}")]
    Missing(String),
    #[error("invalid setting {0}: {1}")]
    Invalid(String, String),
}

#[derive(Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub bind_addr: String,
    pub public_url: String,
    pub cookie_secure: bool,
    pub session_cookie_name: String,
    pub login_cookie_name: String,
    pub session_idle_hours: i64,
    pub session_absolute_hours: i64,
    pub github_client_id: Option<String>,
    pub github_client_secret: Option<Arc<SecretString>>,
    pub github_oauth_base: String,
    pub github_api_base: String,
    pub session_key: [u8; KEY_LEN],
    pub csrf_key: [u8; KEY_LEN],
    pub oauth_key: [u8; KEY_LEN],
    pub git_credential_key: [u8; KEY_LEN],
    pub bootstrap_admins: HashSet<i64>,
    pub egress_proxy: Option<String>,
    pub max_body_bytes: usize,
    pub github_facts_ttl_read_seconds: i64,
    pub github_facts_ttl_write_seconds: i64,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();
        let database_url = pt_store::database_url_from_env()
            .map_err(|e| ConfigError::Invalid("DATABASE_URL".into(), e))?;
        let bind_addr = std::env::var("PT_BIND_ADDR")
            .unwrap_or_else(|_| "0.0.0.0:8080".to_string());
        let public_url = required("PT_PUBLIC_URL")?.trim_end_matches('/').to_string();
        let parsed = url::Url::parse(&public_url)
            .map_err(|e| ConfigError::Invalid("PT_PUBLIC_URL".into(), e.to_string()))?;
        if !(parsed.scheme() == "https" || parsed.scheme() == "http")
            || parsed.host_str().is_none()
            || parsed.path() != "/"
            || parsed.query().is_some()
            || parsed.fragment().is_some()
        {
            return Err(ConfigError::Invalid(
                "PT_PUBLIC_URL".into(),
                "must be an origin such as https://translate.example.com".into(),
            ));
        }
        let cookie_secure = env_bool("PT_COOKIE_SECURE", true);
        let session_cookie_name = std::env::var("PT_SESSION_COOKIE_NAME").unwrap_or_else(|_| {
            if cookie_secure {
                "__Host-pt_session".into()
            } else {
                "pt_session".into()
            }
        });
        let login_cookie_name = std::env::var("PT_LOGIN_COOKIE_NAME").unwrap_or_else(|_| {
            if cookie_secure {
                "__Host-pt_login".into()
            } else {
                "pt_login".into()
            }
        });
        validate_cookie_name(&session_cookie_name)?;
        validate_cookie_name(&login_cookie_name)?;

        let session_idle_hours = env_i64("PT_SESSION_IDLE_HOURS", 168)?;
        let session_absolute_hours = env_i64("PT_SESSION_ABSOLUTE_HOURS", 720)?;
        if session_idle_hours <= 0 || session_absolute_hours < session_idle_hours {
            return Err(ConfigError::Invalid(
                "PT_SESSION_IDLE_HOURS".into(),
                "session lifetimes must be positive and absolute >= idle".into(),
            ));
        }

        let github_client_id = std::env::var("PT_GITHUB_CLIENT_ID")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let github_client_secret = secret_optional("PT_GITHUB_CLIENT_SECRET")?.map(|s| {
            Arc::new(SecretString::new(s))
        });
        if github_client_id.is_some() != github_client_secret.is_some() {
            return Err(ConfigError::Invalid(
                "PT_GITHUB_CLIENT_ID".into(),
                "PT_GITHUB_CLIENT_ID and PT_GITHUB_CLIENT_SECRET must be set together".into(),
            ));
        }

        let allow_insecure_github_http = env_bool("PT_GITHUB_ALLOW_INSECURE_HTTP", false);
        let github_oauth_base = std::env::var("PT_GITHUB_OAUTH_BASE")
            .unwrap_or_else(|_| "https://github.com".into())
            .trim_end_matches('/')
            .to_string();
        let github_api_base = std::env::var("PT_GITHUB_API_BASE")
            .unwrap_or_else(|_| "https://api.github.com".into())
            .trim_end_matches('/')
            .to_string();
        validate_http_base(
            "PT_GITHUB_OAUTH_BASE",
            &github_oauth_base,
            allow_insecure_github_http,
        )?;
        validate_http_base(
            "PT_GITHUB_API_BASE",
            &github_api_base,
            allow_insecure_github_http,
        )?;

        let session_key = read_key("PT_SESSION_KEY")?;
        let csrf_key = derive_subkey(&session_key, b"plaintranslation:csrf:v1")
            .map_err(|e| ConfigError::Invalid("PT_SESSION_KEY".into(), e.to_string()))?;
        let oauth_key = read_key("PT_OAUTH_KEY")?;
        let git_credential_key = read_key("PT_GIT_CREDENTIAL_KEY")?;

        let mut bootstrap_admins = HashSet::new();
        if let Ok(raw) = std::env::var("PT_BOOTSTRAP_ADMIN_GITHUB_IDS") {
            for part in raw.split(',') {
                let part = part.trim();
                if part.is_empty() {
                    continue;
                }
                let id: i64 = part.parse().map_err(|_| {
                    ConfigError::Invalid(
                        "PT_BOOTSTRAP_ADMIN_GITHUB_IDS".into(),
                        "entries must be numeric GitHub user IDs".into(),
                    )
                })?;
                if id <= 0 {
                    return Err(ConfigError::Invalid(
                        "PT_BOOTSTRAP_ADMIN_GITHUB_IDS".into(),
                        "entries must be positive".into(),
                    ));
                }
                bootstrap_admins.insert(id);
            }
        }

        let egress_proxy = std::env::var("PT_EGRESS_PROXY")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let max_body_bytes = env_i64("PT_MAX_BODY_BYTES", 262_144)? as usize;
        if !(1024..=4 * 1024 * 1024).contains(&max_body_bytes) {
            return Err(ConfigError::Invalid(
                "PT_MAX_BODY_BYTES".into(),
                "must be between 1024 and 4194304".into(),
            ));
        }
        let github_facts_ttl_read_seconds = env_i64("PT_GITHUB_FACTS_TTL_READ_SECONDS", 86_400)?;
        let github_facts_ttl_write_seconds = env_i64("PT_GITHUB_FACTS_TTL_WRITE_SECONDS", 900)?;

        Ok(Self {
            database_url,
            bind_addr,
            public_url,
            cookie_secure,
            session_cookie_name,
            login_cookie_name,
            session_idle_hours,
            session_absolute_hours,
            github_client_id,
            github_client_secret,
            github_oauth_base,
            github_api_base,
            session_key,
            csrf_key,
            oauth_key,
            git_credential_key,
            bootstrap_admins,
            egress_proxy,
            max_body_bytes,
            github_facts_ttl_read_seconds,
            github_facts_ttl_write_seconds,
        })
    }

    pub fn redirect_uri(&self) -> String {
        format!("{}/auth/github/callback", self.public_url)
    }
}

fn required(name: &str) -> Result<String, ConfigError> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ConfigError::Missing(name.to_string()))
}

fn env_bool(name: &str, default: bool) -> bool {
    match std::env::var(name) {
        Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => true,
            "0" | "false" | "no" | "off" => false,
            _ => default,
        },
        Err(_) => default,
    }
}

fn env_i64(name: &str, default: i64) -> Result<i64, ConfigError> {
    match std::env::var(name) {
        Ok(v) if !v.trim().is_empty() => v
            .trim()
            .parse::<i64>()
            .map_err(|_| ConfigError::Invalid(name.to_string(), "must be an integer".into())),
        _ => Ok(default),
    }
}

fn secret_optional(name: &str) -> Result<Option<String>, ConfigError> {
    if let Ok(file) = std::env::var(format!("{name}_FILE")) {
        let content = std::fs::read_to_string(file.trim())
            .map_err(|e| ConfigError::Invalid(format!("{name}_FILE"), e.to_string()))?;
        let value = content.trim().to_string();
        if value.is_empty() {
            return Ok(None);
        }
        return Ok(Some(value));
    }
    Ok(std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty()))
}

fn read_key(name: &str) -> Result<[u8; KEY_LEN], ConfigError> {
    let encoded = secret_optional(name)?.ok_or_else(|| ConfigError::Missing(name.to_string()))?;
    decode_key(&encoded).map_err(|_| {
        ConfigError::Invalid(
            name.to_string(),
            "must be a 32-byte key encoded as base64url or hex".into(),
        )
    })
}

fn validate_http_base(name: &str, value: &str, allow_insecure_http: bool) -> Result<(), ConfigError> {
    let parsed = url::Url::parse(value)
        .map_err(|e| ConfigError::Invalid(name.to_string(), e.to_string()))?;
    if parsed.scheme() == "http" && !allow_insecure_http {
        return Err(ConfigError::Invalid(
            name.to_string(),
            "must use https; set PT_GITHUB_ALLOW_INSECURE_HTTP=true only for container tests".into(),
        ));
    }
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err(ConfigError::Invalid(
            name.to_string(),
            "must use https".into(),
        ));
    }
    Ok(())
}

fn validate_cookie_name(name: &str) -> Result<(), ConfigError> {
    if name.is_empty()
        || name.len() > 64
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(ConfigError::Invalid(
            "cookie name".into(),
            "contains invalid characters".into(),
        ));
    }
    Ok(())
}
