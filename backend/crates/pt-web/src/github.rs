use std::sync::Arc;
use std::time::Duration;

use pt_domain::crypto::{SecretBytes, SecretString};
use pt_domain::locale::normalize_domain;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, USER_AGENT};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use thiserror::Error;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use url::Url;

const GITHUB_SCOPES: &str = "read:user user:email read:org offline_access";
const API_VERSION: &str = "2022-11-28";
const PER_PAGE: usize = 100;
const MAX_PAGES: usize = 20;

#[derive(Debug, Error)]
pub enum GithubError {
    #[error("GitHub OAuth is not configured")]
    NotConfigured,
    #[error("GitHub HTTP request failed")]
    Http(#[from] reqwest::Error),
    #[error("GitHub OAuth error: {0}")]
    OAuth(String),
    #[error("GitHub API {endpoint} returned HTTP {status}")]
    Api { endpoint: &'static str, status: u16 },
    #[error("GitHub API {endpoint} returned an invalid response: {message}")]
    Parse { endpoint: &'static str, message: String },
}

pub struct OAuthTokens {
    pub access_token: SecretString,
    pub refresh_token: Option<SecretString>,
    pub refresh_expires_at: Option<OffsetDateTime>,
    pub scopes: String,
}

#[derive(Deserialize)]
struct TokenWire {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
    refresh_token_expires_in: Option<i64>,
    scope: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

impl Drop for TokenWire {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        if let Some(token) = &mut self.access_token {
            token.zeroize();
        }
        if let Some(token) = &mut self.refresh_token {
            token.zeroize();
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct UserWire {
    id: i64,
    login: String,
    name: Option<String>,
    created_at: String,
}

pub struct GithubIdentity {
    pub id: i64,
    pub login: String,
    pub name: Option<String>,
    pub account_created_at: OffsetDateTime,
}

#[derive(Debug, Clone, Deserialize)]
struct EmailWire {
    email: String,
    primary: bool,
    verified: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct OrgWire {
    id: i64,
    login: String,
}

#[derive(Debug, Clone, Deserialize)]
struct TeamWire {
    id: i64,
    slug: String,
    organization: OrgWire,
}

#[derive(Debug, Clone)]
pub struct FetchedFacts {
    pub primary_email_domain: Option<String>,
    pub email_verified: bool,
    pub orgs: Vec<(i64, String)>,
    pub teams: Vec<(i64, i64, String)>,
}

impl FetchedFacts {
    pub fn into_memberships(self) -> (Vec<(i64, String)>, Vec<(i64, i64, String)>) {
        (self.orgs, self.teams)
    }
}

#[derive(Clone)]
pub struct GithubClient {
    http: reqwest::Client,
    oauth_base: String,
    api_base: String,
    client_id: Option<String>,
    client_secret: Option<Arc<SecretString>>,
}

impl GithubClient {
    pub fn new(
        oauth_base: &str,
        api_base: &str,
        client_id: Option<String>,
        client_secret: Option<Arc<SecretString>>,
        egress_proxy: Option<&str>,
    ) -> Result<Self, GithubError> {
        let http = build_http_client(egress_proxy)?;
        Ok(Self {
            http,
            oauth_base: oauth_base.trim_end_matches('/').to_string(),
            api_base: api_base.trim_end_matches('/').to_string(),
            client_id,
            client_secret,
        })
    }

    pub fn is_configured(&self) -> bool {
        self.client_id.is_some() && self.client_secret.is_some()
    }

    pub fn authorize_url(
        &self,
        redirect_uri: &str,
        state: &str,
        code_challenge: &str,
    ) -> Result<String, GithubError> {
        let client_id = self.client_id.as_deref().ok_or(GithubError::NotConfigured)?;
        let mut url = Url::parse(&format!("{}/login/oauth/authorize", self.oauth_base))
            .map_err(|_| GithubError::OAuth("invalid OAuth base URL".into()))?;
        url.query_pairs_mut()
            .append_pair("client_id", client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("scope", GITHUB_SCOPES)
            .append_pair("state", state)
            .append_pair("code_challenge", code_challenge)
            .append_pair("code_challenge_method", "S256");
        Ok(url.to_string())
    }

    pub async fn exchange_code(
        &self,
        code: &str,
        code_verifier: &str,
        redirect_uri: &str,
    ) -> Result<OAuthTokens, GithubError> {
        let client_id = self.client_id.as_deref().ok_or(GithubError::NotConfigured)?;
        let client_secret = self
            .client_secret
            .as_deref()
            .ok_or(GithubError::NotConfigured)?
            .expose();
        let body = form_body(&[
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", code_verifier),
        ]);
        self.token_request(body).await
    }

    pub async fn refresh_access_token(
        &self,
        refresh_token: &SecretBytes,
    ) -> Result<OAuthTokens, GithubError> {
        let client_id = self.client_id.as_deref().ok_or(GithubError::NotConfigured)?;
        let client_secret = self
            .client_secret
            .as_deref()
            .ok_or(GithubError::NotConfigured)?
            .expose();
        let refresh_str = std::str::from_utf8(refresh_token.expose())
            .map_err(|_| GithubError::OAuth("refresh token is not valid UTF-8".into()))?;
        let body = form_body(&[
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_str),
        ]);
        self.token_request(body).await
    }

    async fn token_request(&self, body: String) -> Result<OAuthTokens, GithubError> {
        let url = format!("{}/login/oauth/access_token", self.oauth_base);
        let response = self
            .http
            .post(url)
            .header(ACCEPT, "application/json")
            .header(USER_AGENT, "PlainTranslation/0.1")
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(GithubError::OAuth(format!(
                "token endpoint returned HTTP {}",
                response.status().as_u16()
            )));
        }
        let wire: TokenWire = response.json().await?;
        let Some(access_token) = wire.access_token.clone() else {
            let message = wire
                .error
                .clone()
                .unwrap_or_else(|| "missing access token".into());
            return Err(GithubError::OAuth(message));
        };
        let now = OffsetDateTime::now_utc();
        let refresh_expires_at = wire
            .refresh_token_expires_in
            .map(|secs| now + time::Duration::seconds(secs));
        let _ = wire.expires_in;
        let _ = wire.error_description;
        let tokens = OAuthTokens {
            access_token: SecretString::new(access_token),
            refresh_token: wire.refresh_token.as_ref().map(|v| SecretString::new(v.clone())),
            refresh_expires_at,
            scopes: wire.scope.clone().unwrap_or_default(),
        };
        Ok(tokens)
    }

    pub async fn get_user(&self, access_token: &SecretString) -> Result<GithubIdentity, GithubError> {
        let wire: UserWire = self
            .get_api_json("/user", access_token, "user")
            .await?;
        let account_created_at = OffsetDateTime::parse(&wire.created_at, &Rfc3339).map_err(|e| {
            GithubError::Parse {
                endpoint: "user",
                message: format!("invalid created_at: {e}"),
            }
        })?;
        Ok(GithubIdentity {
            id: wire.id,
            login: wire.login,
            name: wire.name,
            account_created_at,
        })
    }

    pub async fn fetch_identity_facts(
        &self,
        access_token: &SecretString,
    ) -> Result<FetchedFacts, GithubError> {
        let emails: Vec<EmailWire> = self
            .get_api_json("/user/emails", access_token, "emails")
            .await?;
        let primary = emails.iter().find(|e| e.primary);
        let (primary_email_domain, email_verified) = match primary {
            Some(e) if e.verified => {
                let domain = e
                    .email
                    .rsplit_once('@')
                    .and_then(|(_, d)| normalize_domain(d));
                (domain, true)
            }
            Some(_) => (None, false),
            None => (None, false),
        };
        let orgs: Vec<OrgWire> = self
            .get_paginated("/user/orgs", access_token, "orgs")
            .await?;
        let teams: Vec<TeamWire> = self
            .get_paginated("/user/teams", access_token, "teams")
            .await?;
        Ok(FetchedFacts {
            primary_email_domain,
            email_verified,
            orgs: orgs
                .iter()
                .map(|o| (o.id, o.login.clone()))
                .collect(),
            teams: teams
                .iter()
                .map(|t| (t.organization.id, t.id, t.slug.clone()))
                .collect(),
        })
    }

    async fn get_paginated<T: DeserializeOwned>(
        &self,
        path: &str,
        access_token: &SecretString,
        endpoint: &'static str,
    ) -> Result<Vec<T>, GithubError> {
        let mut out = Vec::new();
        for page in 1..=MAX_PAGES {
            let mut url = Url::parse(&format!("{}{}", self.api_base, path))
                .map_err(|_| GithubError::Api { endpoint, status: 0 })?;
            url.query_pairs_mut()
                .append_pair("per_page", &PER_PAGE.to_string())
                .append_pair("page", &page.to_string());
            let response = self
                .http
                .get(url)
                .header(AUTHORIZATION, format!("Bearer {}", access_token.expose()))
                .header(ACCEPT, "application/vnd.github+json")
                .header(USER_AGENT, "PlainTranslation/0.1")
                .header("X-GitHub-Api-Version", API_VERSION)
                .send()
                .await?;
            if !response.status().is_success() {
                return Err(GithubError::Api {
                    endpoint,
                    status: response.status().as_u16(),
                });
            }
            let batch: Vec<T> = response.json().await?;
            let count = batch.len();
            out.extend(batch);
            if count < PER_PAGE {
                break;
            }
        }
        Ok(out)
    }

    async fn get_api_json<T: DeserializeOwned>(
        &self,
        path: &str,
        access_token: &SecretString,
        endpoint: &'static str,
    ) -> Result<T, GithubError> {
        let url = format!("{}{}", self.api_base, path);
        let response = self
            .http
            .get(url)
            .header(AUTHORIZATION, format!("Bearer {}", access_token.expose()))
            .header(ACCEPT, "application/vnd.github+json")
            .header(USER_AGENT, "PlainTranslation/0.1")
            .header("X-GitHub-Api-Version", API_VERSION)
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(GithubError::Api {
                endpoint,
                status: response.status().as_u16(),
            });
        }
        response.json::<T>().await.map_err(|e| GithubError::Parse {
            endpoint,
            message: e.to_string(),
        })
    }
}

fn form_body(pairs: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (index, (key, value)) in pairs.iter().enumerate() {
        if index > 0 {
            out.push('&');
        }
        for byte in url::form_urlencoded::byte_serialize(key.as_bytes()) {
            out.push_str(&byte);
        }
        out.push('=');
        for byte in url::form_urlencoded::byte_serialize(value.as_bytes()) {
            out.push_str(&byte);
        }
    }
    out
}

pub fn build_http_client(egress_proxy: Option<&str>) -> Result<reqwest::Client, GithubError> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    let tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|e| GithubError::OAuth(format!("TLS configuration failed: {e}")))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let mut builder = reqwest::Client::builder()
        .use_preconfigured_tls(tls)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(8))
        .user_agent("PlainTranslation/0.1");
    if let Some(proxy) = egress_proxy.filter(|v| !v.trim().is_empty()) {
        let trimmed = proxy.trim();
        let url = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            trimmed.to_string()
        } else {
            format!("http://{trimmed}")
        };
        builder = builder.proxy(
            reqwest::Proxy::all(url)
                .map_err(|e| GithubError::OAuth(format!("invalid egress proxy: {e}")))?,
        );
    } else {
        builder = builder.no_proxy();
    }
    builder.build().map_err(GithubError::Http)
}
