use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::{Host, Url};

const RESERVED_BRANCH_CHARS: &[char] = &['~', '^', ':', '?', '*', '[', '\\'];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ValidationError {
    #[error("invalid git remote URL")]
    InvalidRemote,
    #[error("only https and ssh remotes are allowed")]
    UnsupportedScheme,
    #[error("remote URLs must not contain embedded credentials")]
    CredentialsInUrl,
    #[error("invalid git branch name")]
    InvalidBranch,
    #[error("invalid repository-relative file path")]
    InvalidPath,
    #[error("invalid locale tag")]
    InvalidLocale,
    #[error("invalid rule condition: {0}")]
    InvalidRule(String),
    #[error("invalid text: {0}")]
    InvalidText(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitRemoteSpec {
    pub scheme: String,
    pub host: String,
    pub port: i32,
    pub path: String,
    pub ssh_user: Option<String>,
}

impl GitRemoteSpec {
    pub fn canonical_url(&self) -> String {
        if self.port == default_port(&self.scheme) {
            format!("{}://{}{}", self.scheme, self.authority(), self.path)
        } else {
            format!("{}://{}:{}{}", self.scheme, self.authority(), self.port, self.path)
        }
    }

    pub fn origin(&self) -> String {
        if self.port == default_port(&self.scheme) {
            format!("{}://{}", self.scheme, self.authority())
        } else {
            format!("{}://{}:{}", self.scheme, self.authority(), self.port)
        }
    }

    fn authority(&self) -> String {
        match self.scheme.as_str() {
            "ssh" => format!("{}@{}", self.ssh_user.as_deref().unwrap_or("git"), self.host),
            _ => self.host.clone(),
        }
    }

    pub fn known_host_name(&self) -> String {
        if self.port == 22 {
            self.host.clone()
        } else {
            format!("[{}]:{}", self.host, self.port)
        }
    }
}

fn default_port(scheme: &str) -> i32 {
    if scheme == "https" { 443 } else { 22 }
}

pub fn parse_git_remote(input: &str) -> Result<GitRemoteSpec, ValidationError> {    let raw = input.trim();
    if raw.is_empty() || raw.len() > 2048 || raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(ValidationError::InvalidRemote);
    }

    if let Some((user_host, path_part)) = parse_scp_like(raw) {
        if path_part.is_empty() {
            return Err(ValidationError::InvalidRemote);
        }
        let (user, host) = user_host.split_once('@').ok_or(ValidationError::InvalidRemote)?;
        let host = validate_host(host)?;
        validate_ssh_user(user)?;
        let path = normalize_repo_path(path_part)?;
        return Ok(GitRemoteSpec {
            scheme: "ssh".into(),
            host,
            port: 22,
            path,
            ssh_user: Some(user.to_string()),
        });
    }

    if raw.starts_with('-') {
        return Err(ValidationError::InvalidRemote);
    }

    if raw.contains("://")
        && (raw.contains("/../")
            || raw.contains("/./")
            || raw.ends_with("/..")
            || raw.ends_with("/."))
    {
        return Err(ValidationError::InvalidRemote);
    }

    let url = Url::parse(raw).map_err(|_| ValidationError::InvalidRemote)?;
    if url.password().is_some() {
        return Err(ValidationError::CredentialsInUrl);
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(ValidationError::InvalidRemote);
    }

    let scheme = url.scheme();
    if scheme != "https" && scheme != "ssh" {
        return Err(ValidationError::UnsupportedScheme);
    }

    let host = match url.host() {
        Some(Host::Domain(domain)) => validate_host(domain)?,
        _ => return Err(ValidationError::InvalidRemote),
    };

    let path = normalize_repo_path(url.path())?;
    match scheme {
        "https" => {
            if !url.username().is_empty() {
                return Err(ValidationError::CredentialsInUrl);
            }
            let port = url.port().unwrap_or(443);
            if port != 443 {
                return Err(ValidationError::InvalidRemote);
            }
            Ok(GitRemoteSpec {
                scheme: "https".into(),
                host,
                port: i32::from(port),
                path,
                ssh_user: None,
            })
        }
        "ssh" => {
            validate_ssh_user(url.username())?;
            let port = url.port().unwrap_or(22);
            if port != 22 && port != 443 {
                return Err(ValidationError::InvalidRemote);
            }
            Ok(GitRemoteSpec {
                scheme: "ssh".into(),
                host,
                port: i32::from(port),
                path,
                ssh_user: Some(url.username().to_string()),
            })
        }
        _ => Err(ValidationError::UnsupportedScheme),
    }
}

fn parse_scp_like(raw: &str) -> Option<(&str, &str)> {
    if raw.contains("://") {
        return None;
    }
    let at = raw.find('@')?;
    let rest = &raw[at + 1..];
    let colon = rest.find(':')?;
    if rest[..colon].contains('/') {
        return None;
    }
    let host_end = at + 1 + colon;
    Some((&raw[..host_end], &rest[colon + 1..]))
}

fn validate_ssh_user(user: &str) -> Result<(), ValidationError> {
    if user.is_empty()
        || user.len() > 32
        || !user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        || user.starts_with('-')
    {
        return Err(ValidationError::InvalidRemote);
    }
    Ok(())
}

fn validate_host(host: &str) -> Result<String, ValidationError> {
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    if lower.is_empty() || lower.len() > 253 || lower == "localhost" {
        return Err(ValidationError::InvalidRemote);
    }
    let labels: Vec<&str> = lower.split('.').collect();
    if labels.len() < 2 {
        return Err(ValidationError::InvalidRemote);
    }
    for label in &labels {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(ValidationError::InvalidRemote);
        }
    }
    if labels.iter().all(|label| label.chars().all(|c| c.is_ascii_digit())) {
        return Err(ValidationError::InvalidRemote);
    }
    Ok(lower)
}

fn normalize_repo_path(path: &str) -> Result<String, ValidationError> {
    let trimmed = path.trim_matches('/');
    if trimmed.is_empty() || trimmed.len() > 1000 {
        return Err(ValidationError::InvalidRemote);
    }
    let mut segments = Vec::new();
    for seg in trimmed.split('/') {
        if seg.is_empty()
            || seg == "."
            || seg == ".."
            || seg.len() > 255
            || !seg
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '~'))
        {
            return Err(ValidationError::InvalidRemote);
        }
        segments.push(seg);
    }
    Ok(format!("/{}", segments.join("/")))
}

pub fn validate_branch(branch: &str) -> Result<(), ValidationError> {
    if branch.is_empty()
        || branch.len() > 255
        || branch == "@"
        || branch == "HEAD"
        || branch.starts_with('-')
        || branch.starts_with('/')
        || branch.ends_with('/')
        || branch.ends_with('.')
        || branch.contains("..")
        || branch.contains("//")
        || branch.contains("@{")
        || branch.chars().any(|c| {
            c.is_ascii_control()
                || c.is_whitespace()
                || RESERVED_BRANCH_CHARS.contains(&c)
        })
    {
        return Err(ValidationError::InvalidBranch);
    }
    for component in branch.split('/') {
        if component.is_empty()
            || component.starts_with('.')
            || component.ends_with(".lock")
            || component.ends_with('.')
        {
            return Err(ValidationError::InvalidBranch);
        }
    }
    Ok(())
}

pub fn validate_repo_file_path(path: &str) -> Result<(), ValidationError> {
    if path.len() < 3
        || path.len() > 1024
        || path.starts_with('/')
        || path.ends_with('/')
        || path.contains('\\')
        || path.chars().any(|c| c.is_control())
    {
        return Err(ValidationError::InvalidPath);
    }
    let mut segment_count = 0usize;
    for segment in path.split('/') {
        segment_count += 1;
        if segment.is_empty()
            || segment == "."
            || segment == ".."
            || segment.len() > 255
            || segment.eq_ignore_ascii_case(".git")
            || segment.ends_with(' ')
            || segment.ends_with('.')
            || segment.contains(':')
            || segment.contains('*')
            || segment.contains('?')
            || segment.contains('"')
            || segment.contains('<')
            || segment.contains('>')
            || segment.contains('|')
        {
            return Err(ValidationError::InvalidPath);
        }
    }
    if segment_count == 0 {
        return Err(ValidationError::InvalidPath);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_remotes() {
        let https = parse_git_remote("https://github.com/owner/repo.git").unwrap();
        assert_eq!(https.scheme, "https");
        assert_eq!(https.host, "github.com");
        assert_eq!(https.port, 443);
        assert_eq!(https.path, "/owner/repo.git");
        assert_eq!(https.canonical_url(), "https://github.com/owner/repo.git");
        assert_eq!(https.origin(), "https://github.com");

        let scp = parse_git_remote("git@github.com:owner/repo.git").unwrap();
        assert_eq!(scp.scheme, "ssh");
        assert_eq!(scp.port, 22);
        assert_eq!(scp.ssh_user.as_deref(), Some("git"));
        assert_eq!(scp.canonical_url(), "ssh://git@github.com/owner/repo.git");
        assert_eq!(scp.origin(), "ssh://git@github.com");

        let ssh443 = parse_git_remote("ssh://git@ssh.github.com:443/owner/repo.git").unwrap();
        assert_eq!(ssh443.port, 443);
        assert_eq!(ssh443.known_host_name(), "[ssh.github.com]:443");
        assert_eq!(ssh443.origin(), "ssh://git@ssh.github.com:443");
    }

    #[test]
    fn rejects_unsafe_remotes() {
        for bad in [
            "http://github.com/o/r.git",
            "file:///tmp/repo",
            "ext::sh -c id",
            "https://user:pass@github.com/o/r.git",
            "https://github.com/o/r.git?x=1",
            "https://localhost/o/r.git",
            "https://127.0.0.1/o/r.git",
            "https://github.com:8443/o/r.git",
            "https://github.com/o/../r.git",
            "ssh://git@github.com:2222/o/r.git",
            "git@-oops:repo.git",
            "-oProxyCommand=sh",
        ] {
            assert!(parse_git_remote(bad).is_err(), "should reject {bad}");
        }
    }

    #[test]
    fn validates_branches_and_paths() {
        for ok in ["main", "release/1.0", "i18n/sync"] {
            assert!(validate_branch(ok).is_ok(), "{ok}");
        }
        for bad in ["", "-main", "a..b", "a//b", "a.lock", "@{x}", "a b", ".hidden"] {
            assert!(validate_branch(bad).is_err(), "{bad}");
        }
        for ok in ["Resources/Strings.xaml", "src/App/Strings.zh-CN.axaml"] {
            assert!(validate_repo_file_path(ok).is_ok(), "{ok}");
        }
        for bad in ["../x.xaml", "/etc/passwd", "a/./b.xaml", "a\\b.xaml", "a/.git/x", "a//b", "a/b/C:"] {
            assert!(validate_repo_file_path(bad).is_err(), "{bad}");
        }
    }
}
