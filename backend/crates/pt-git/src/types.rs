use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use std::time::Duration;

use pt_domain::crypto::SecretString;
use thiserror::Error;

pub(crate) const GIT_COMMAND_TIMEOUT: Duration = Duration::from_secs(120);
pub(crate) const NETWORK_TIMEOUT: Duration = Duration::from_secs(180);
pub(crate) const MAX_ERROR_OUTPUT: usize = 2000;
pub(crate) static ASKPASS_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Error)]
pub enum GitError {
    #[error("invalid remote URL")]
    InvalidRemote,
    #[error("invalid branch or path")]
    InvalidBranchOrPath,
    #[error("credential type does not match remote scheme")]
    CredentialMismatch,
    #[error("askpass helper is not configured for HTTPS credentials")]
    MissingAskpass,
    #[error("git {stage} failed: {message}")]
    Command { stage: &'static str, message: String },
    #[error("git {stage} timed out")]
    Timeout { stage: &'static str },
    #[error("remote rejected the push as non-fast-forward")]
    NonFastForward,
    #[error("remote rejected the push: {0}")]
    PushRejected(String),
    #[error("remote branch is protected: {0}")]
    ProtectedBranch(String),
    #[error("unsafe repository entry `{path}`: {reason}")]
    UnsafeEntry { path: String, reason: String },
    #[error("file exceeds the allowed size limit")]
    FileTooLarge,
    #[error("repository output is invalid: {0}")]
    InvalidOutput(String),
    #[error("filesystem or process error: {0}")]
    Io(#[from] std::io::Error),
    #[error("git output could not be decoded")]
    InvalidUtf8,
}

#[derive(Clone)]
pub enum GitCredential {
    Https {
        username: String,
        password: Arc<SecretString>,
    },
    Ssh {
        private_key: Arc<SecretString>,
    },
}

#[derive(Clone)]
pub struct GitTransportConfig {
    pub known_hosts: String,
    pub egress_proxy: Option<String>,
    pub askpass_exe: Option<PathBuf>,
    pub require_pq_kex: bool,
    pub allow_file_for_tests: bool,
    pub bot_name: String,
    pub bot_email: String,
}

impl Default for GitTransportConfig {
    fn default() -> Self {
        Self {
            known_hosts: String::new(),
            egress_proxy: None,
            askpass_exe: None,
            require_pq_kex: true,
            allow_file_for_tests: false,
            bot_name: "PlainTranslation Bot".into(),
            bot_email: "plaintranslation-bot@users.noreply.github.com".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TreeFile {
    pub path: String,
    pub oid: String,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct CommitChange {
    pub path: String,
    pub oid: String,
}

#[derive(Debug, Clone)]
pub struct PushResult {
    pub commit_sha: String,
    pub summary: String,
}
