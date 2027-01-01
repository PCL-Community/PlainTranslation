use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use crate::types::*;

pub(crate) fn write_private_file(path: &Path, content: &[u8]) -> Result<(), GitError> {
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(content)?;
    file.sync_all()?;
    Ok(())
}

pub(crate) fn parse_proxy_endpoint(proxy: &str) -> Result<String, GitError> {
    let trimmed = proxy.trim().trim_end_matches('/');
    let host_port = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .unwrap_or(trimmed);
    if host_port.is_empty()
        || host_port.contains('/')
        || host_port.contains('@')
        || host_port.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(GitError::InvalidRemote);
    }
    let (host, port) = host_port
        .rsplit_once(':')
        .ok_or(GitError::InvalidRemote)?;
    let port: u16 = port.parse().map_err(|_| GitError::InvalidRemote)?;
    if port == 0
        || host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(GitError::InvalidRemote);
    }
    Ok(format!("{host}:{port}"))
}

pub(crate) fn validate_oid(oid: &str) -> Result<(), GitError> {
    let valid_len = oid.len() == 40 || oid.len() == 64;
    if !valid_len || !oid.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(GitError::InvalidOutput(format!(
            "invalid object id `{oid}`"
        )));
    }
    Ok(())
}

pub(crate) fn path_str(path: &Path) -> Result<&str, GitError> {
    path.to_str().ok_or(GitError::InvalidUtf8)
}

pub(crate) fn shell_quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    for ch in value.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

pub(crate) fn sanitize_output(text: &str, credential: Option<&GitCredential>) -> String {
    let mut text = text.to_string();
    if let Some(GitCredential::Https { password, .. }) = credential {
        let secret = password.expose();
        if !secret.is_empty() {
            text = text.replace(secret, "[REDACTED]");
        }
    }
    text = redact_url_userinfo(&text);
    text = text
        .chars()
        .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
        .collect();
    let trimmed = text.trim();
    if trimmed.chars().count() > MAX_ERROR_OUTPUT {
        let mut cut: String = trimmed.chars().take(MAX_ERROR_OUTPUT).collect();
        cut.push('…');
        cut
    } else {
        trimmed.to_string()
    }
}

pub(crate) fn redact_url_userinfo(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = rest.find("://") {
        out.push_str(&rest[..idx + 3]);
        let after = &rest[idx + 3..];
        let end = after
            .find(|c: char| c == '/' || c.is_whitespace() || c == '\'' || c == '"')
            .unwrap_or(after.len());
        let authority = &after[..end];
        if let Some(at) = authority.rfind('@') {
            out.push_str("[REDACTED]");
            out.push_str(&after[at..end]);
        } else {
            out.push_str(authority);
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}
