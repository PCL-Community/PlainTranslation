use std::sync::Arc;

use pt_domain::crypto::{SecretString, open, password_aad};
use pt_domain::git::GitRemoteSpec;
use pt_git::{GitCredential, GitError, GitSession, GitTransportConfig};
use pt_store::sqlx::Row;

use super::config::{ComponentConfig, known_hosts_has, load_known_hosts};
use crate::Worker;

pub async fn load_credential(
    worker: &Worker,
    component: &ComponentConfig,
) -> Result<Option<GitCredential>, String> {
    let row = sqlx::query(
        r#"
        SELECT cc.credential_type, cc.credential_username, cc.bound_origin, cs.ciphertext,
               cs.key_id, cs.updated_at
        FROM component_credentials cc
        JOIN component_credential_secrets cs ON cs.component_id = cc.component_id
        WHERE cc.component_id = $1
        "#,
    )
    .bind(component.id)
    .fetch_optional(&worker.pool)
    .await
    .map_err(|e| format!("credential lookup failed: {e}"))?;
    let Some(row) = row else {
        return Ok(None);
    };
    let credential_type: String = row
        .try_get("credential_type")
        .map_err(|e| format!("credential read failed: {e}"))?;
    let credential_username: Option<String> = row
        .try_get("credential_username")
        .map_err(|e| format!("credential read failed: {e}"))?;
    let bound_origin: String = row
        .try_get("bound_origin")
        .map_err(|e| format!("credential read failed: {e}"))?;
    let current_remote = GitRemoteSpec {
        scheme: component.git_scheme.clone(),
        host: component.git_host.clone(),
        port: component.git_port,
        path: component.git_path.clone(),
        ssh_user: component.ssh_user.clone(),
    }
    .canonical_url();
    if bound_origin != current_remote {
        return Err(
            "stored credential is bound to a different remote repository; re-enter the credential"
                .into(),
        );
    }
    let ciphertext: Vec<u8> = row
        .try_get("ciphertext")
        .map_err(|e| format!("credential read failed: {e}"))?;
    let key_id: String = row
        .try_get("key_id")
        .map_err(|e| format!("credential read failed: {e}"))?;
    if key_id != "v1" {
        return Err("credential uses an unsupported key version".into());
    }
    if credential_type == "https_token" && component.git_scheme != "https" {
        return Err("component has an HTTPS credential for an SSH remote".into());
    }
    if credential_type == "ssh_key" && component.git_scheme != "ssh" {
        return Err("component has an SSH key credential for an HTTPS remote".into());
    }
    let aad = password_aad("git_credential", &component.id.to_string());
    let secret = open(&worker.credential_key, &aad, &ciphertext)
        .map_err(|_| "credential decryption failed".to_string())?;
    let text = std::str::from_utf8(secret.expose())
        .map_err(|_| "credential is not valid UTF-8".to_string())?
        .to_string();
    let secret_string = SecretString::new(text);
    drop(secret);
    let _ = sqlx::query("UPDATE component_credentials SET last_used_at = now() WHERE component_id = $1")
        .bind(component.id)
        .execute(&worker.pool)
        .await;
    match credential_type.as_str() {
        "https_token" => Ok(Some(GitCredential::Https {
            username: credential_username.unwrap_or_else(|| "x-access-token".into()),
            password: Arc::new(secret_string),
        })),
        "ssh_key" => Ok(Some(GitCredential::Ssh {
            private_key: Arc::new(secret_string),
        })),
        other => Err(format!("unsupported credential type: {other}")),
    }
}

pub async fn open_git_session(
    worker: &Worker,
    component: &ComponentConfig,
    credential: Option<GitCredential>,
    allow_local_override: bool,
) -> Result<GitSession, GitError> {
    let (remote_url, credential, allow_file) = if allow_local_override {
        if let Some(local) = &worker.local_remote_override {
            if worker.allow_local_for_tests {
                (local.clone(), None, true)
            } else {
                return Err(GitError::InvalidRemote);
            }
        } else {
            (
                GitRemoteSpec {
                    scheme: component.git_scheme.clone(),
                    host: component.git_host.clone(),
                    port: component.git_port,
                    path: component.git_path.clone(),
                    ssh_user: component.ssh_user.clone(),
                }
                .canonical_url(),
                credential,
                worker.allow_local_for_tests,
            )
        }
    } else {
        (
            GitRemoteSpec {
                scheme: component.git_scheme.clone(),
                host: component.git_host.clone(),
                port: component.git_port,
                path: component.git_path.clone(),
                ssh_user: component.ssh_user.clone(),
            }
            .canonical_url(),
            credential,
            false,
        )
    };

    let known_hosts = if component.git_scheme == "ssh" && remote_url.starts_with("ssh://") {
        let content = load_known_hosts(worker, &component.git_host, component.git_port)
            .await
            .map_err(|_| GitError::InvalidRemote)?;
        if !known_hosts_has(&component.git_host, component.git_port, &content) {
            return Err(GitError::InvalidRemote);
        }
        content
    } else {
        String::new()
    };

    let config = GitTransportConfig {
        known_hosts,
        egress_proxy: worker.egress_proxy.clone(),
        askpass_exe: Some(worker.askpass_exe.clone()),
        require_pq_kex: worker.require_pq_kex,
        allow_file_for_tests: allow_file,
        ..GitTransportConfig::default()
    };
    GitSession::open(&remote_url, &component.branch, credential, config).await
}
