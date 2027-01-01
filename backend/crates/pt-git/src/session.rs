use std::fs;
use std::path::{Path, PathBuf};

use pt_domain::git::{validate_branch, validate_repo_file_path};
use tempfile::TempDir;

use crate::types::*;
use crate::util::*;

pub struct GitSession {
    pub(crate) _tempdir: TempDir,
    pub(crate) repo_dir: PathBuf,
    pub(crate) remote_url: String,
    pub(crate) branch: String,
    pub(crate) tip: String,
    pub(crate) credential: Option<GitCredential>,
    pub(crate) config: GitTransportConfig,
    pub(crate) key_path: Option<PathBuf>,
    pub(crate) known_hosts_path: Option<PathBuf>,
}

impl GitSession {
    pub async fn open(
        remote_url: &str,
        branch: &str,
        credential: Option<GitCredential>,
        config: GitTransportConfig,
    ) -> Result<Self, GitError> {
        validate_branch(branch).map_err(|_| GitError::InvalidBranchOrPath)?;
        let allow_local = config.allow_file_for_tests;
        let is_https = remote_url.starts_with("https://");
        let is_ssh = remote_url.starts_with("ssh://");
        let is_local = allow_local
            && (remote_url.starts_with("file://") || Path::new(remote_url).is_absolute());
        if !(is_https || is_ssh || is_local) {
            return Err(GitError::InvalidRemote);
        }
        match (&credential, is_https, is_ssh) {
            (Some(GitCredential::Https { .. }), _, true) => {
                return Err(GitError::CredentialMismatch);
            }
            (Some(GitCredential::Ssh { .. }), true, _) => {
                return Err(GitError::CredentialMismatch);
            }
            _ => {}
        }

        let tempdir = tempfile::Builder::new().prefix("pt-git-").tempdir()?;
        let repo_dir = tempdir.path().join("repo.git");
        fs::create_dir(&repo_dir)?;

        let mut known_hosts_path = None;
        if is_ssh {
            let path = tempdir.path().join("known_hosts");
            write_private_file(&path, config.known_hosts.as_bytes())?;
            known_hosts_path = Some(path);
        }

        let mut key_path = None;
        if is_ssh {
            if let Some(GitCredential::Ssh { private_key }) = &credential {
                let path = tempdir.path().join("id_ed25519");
                write_private_file(&path, private_key.expose().as_bytes())?;
                key_path = Some(path);
            }
        }

        let mut session = Self {
            _tempdir: tempdir,
            repo_dir,
            remote_url: remote_url.to_string(),
            branch: branch.to_string(),
            tip: String::new(),
            credential,
            config,
            key_path,
            known_hosts_path,
        };

        session
            .run_git_checked(
                &["init", "--bare", "--quiet"],
                false,
                None,
                &[],
                GIT_COMMAND_TIMEOUT,
                "init",
            )
            .await?;
        let remote_url_arg = session.remote_url.clone();
        session
            .run_git_checked(
                &["remote", "add", "origin", &remote_url_arg],
                false,
                None,
                &[],
                GIT_COMMAND_TIMEOUT,
                "remote",
            )
            .await?;
        let promisor_key = "remote.origin.promisor";
        session
            .run_git_checked(
                &["config", promisor_key, "true"],
                false,
                None,
                &[],
                GIT_COMMAND_TIMEOUT,
                "config",
            )
            .await?;
        session
            .run_git_checked(
                &["config", "remote.origin.partialclonefilter", "blob:none"],
                false,
                None,
                &[],
                GIT_COMMAND_TIMEOUT,
                "config",
            )
            .await?;

        let refspec = format!(
            "+refs/heads/{branch}:refs/remotes/origin/{branch}"
        );
        let filter_allowed = session.config.allow_file_for_tests;
        let fetch_args = [
            "fetch",
            "--depth=1",
            "--filter=blob:none",
            "--no-tags",
            "origin",
            refspec.as_str(),
        ];
        let fetch = session
            .run_git_output(
                &fetch_args,
                true,
                None,
                &[],
                NETWORK_TIMEOUT,
                "fetch",
            )
            .await?;
        if !fetch.status.success() {
            let message = sanitize_output(
                &String::from_utf8_lossy(&fetch.stderr),
                session.credential.as_ref(),
            );
            if !filter_allowed
                && (message.to_ascii_lowercase().contains("filtering not recognized")
                    || message.to_ascii_lowercase().contains("filtering not supported"))
            {
                return Err(GitError::Command {
                    stage: "fetch",
                    message: "server does not support partial clone (blob filtering); refusing an unbounded fetch"
                        .into(),
                });
            }
            return Err(GitError::Command {
                stage: "fetch",
                message,
            });
        }

        let refname = format!("refs/remotes/origin/{branch}");
        let rev = session
            .run_git_checked(
                &["rev-parse", "--verify", &format!("{refname}^{{commit}}")],
                false,
                None,
                &[],
                GIT_COMMAND_TIMEOUT,
                "rev-parse",
            )
            .await?;
        let tip = String::from_utf8(rev)
            .map_err(|_| GitError::InvalidUtf8)?
            .trim()
            .to_string();
        validate_oid(&tip)?;
        session.tip = tip;
        Ok(session)
    }

    pub fn tip_sha(&self) -> &str {
        &self.tip
    }

    pub fn branch(&self) -> &str {
        &self.branch
    }

    pub async fn list_file(
        &self,
        path: &str,
        max_bytes: u64,
    ) -> Result<Option<TreeFile>, GitError> {
        validate_repo_file_path(path).map_err(|_| GitError::InvalidBranchOrPath)?;
        let out = self
            .run_git_output(
                &["ls-tree", "-l", "-z", &self.tip, "--", path],
                false,
                None,
                &[],
                GIT_COMMAND_TIMEOUT,
                "ls-tree",
            )
            .await?;
        if !out.status.success() {
            return Err(GitError::Command {
                stage: "ls-tree",
                message: sanitize_output(&String::from_utf8_lossy(&out.stderr), self.credential.as_ref()),
            });
        }
        let text = String::from_utf8(out.stdout).map_err(|_| GitError::InvalidUtf8)?;
        for record in text.split('\0') {
            if record.is_empty() {
                continue;
            }
            let Some((meta, found_path)) = record.split_once('\t') else {
                return Err(GitError::InvalidOutput("unexpected ls-tree record".into()));
            };
            if found_path != path {
                continue;
            }
            let fields: Vec<&str> = meta.split_whitespace().collect();
            if fields.len() != 4 {
                return Err(GitError::InvalidOutput("unexpected ls-tree fields".into()));
            }
            let (mode, kind, oid, size) = (fields[0], fields[1], fields[2], fields[3]);
            if kind != "blob" || mode != "100644" {
                return Err(GitError::UnsafeEntry {
                    path: path.to_string(),
                    reason: format!("mode {mode} type {kind} is not a regular file"),
                });
            }
            validate_oid(oid)?;
            let size: u64 = size
                .parse()
                .map_err(|_| GitError::InvalidOutput("invalid blob size".into()))?;
            if size > max_bytes {
                return Err(GitError::FileTooLarge);
            }
            return Ok(Some(TreeFile {
                path: path.to_string(),
                oid: oid.to_string(),
                size,
            }));
        }
        Ok(None)
    }

    pub async fn read_blob(&self, file: &TreeFile, max_bytes: usize) -> Result<Vec<u8>, GitError> {
        validate_oid(&file.oid)?;
        if file.size > max_bytes as u64 {
            return Err(GitError::FileTooLarge);
        }
        let out = self
            .run_git_output(
                &["cat-file", "blob", &file.oid],
                true,
                None,
                &[],
                NETWORK_TIMEOUT,
                "cat-file",
            )
            .await?;
        if !out.status.success() {
            return Err(GitError::Command {
                stage: "cat-file",
                message: sanitize_output(&String::from_utf8_lossy(&out.stderr), self.credential.as_ref()),
            });
        }
        if out.stdout.len() > max_bytes {
            return Err(GitError::FileTooLarge);
        }
        Ok(out.stdout)
    }

    pub async fn write_blob(&self, content: &[u8]) -> Result<String, GitError> {
        let out = self
            .run_git_output(
                &["hash-object", "-w", "--stdin"],
                false,
                Some(content.to_vec()),
                &[],
                GIT_COMMAND_TIMEOUT,
                "hash-object",
            )
            .await?;
        if !out.status.success() {
            return Err(GitError::Command {
                stage: "hash-object",
                message: sanitize_output(&String::from_utf8_lossy(&out.stderr), None),
            });
        }
        let oid = String::from_utf8(out.stdout)
            .map_err(|_| GitError::InvalidUtf8)?
            .trim()
            .to_string();
        validate_oid(&oid)?;
        Ok(oid)
    }
}
