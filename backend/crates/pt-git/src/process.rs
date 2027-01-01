use std::process::Stdio;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::askpass::*;
use crate::session::GitSession;
use crate::types::*;
use crate::util::*;

impl GitSession {
    pub(crate) async fn run_git_checked(
        &self,
        args: &[&str],
        use_auth: bool,
        stdin: Option<Vec<u8>>,
        extra_env: &[(&str, &str)],
        timeout: Duration,
        stage: &'static str,
    ) -> Result<Vec<u8>, GitError> {
        let out = self
            .run_git_output(args, use_auth, stdin, extra_env, timeout, stage)
            .await?;
        if !out.status.success() {
            return Err(GitError::Command {
                stage,
                message: sanitize_output(
                    &String::from_utf8_lossy(&out.stderr),
                    self.credential.as_ref(),
                ),
            });
        }
        Ok(out.stdout)
    }

    pub(crate) async fn run_git_output(
        &self,
        args: &[&str],
        use_auth: bool,
        stdin: Option<Vec<u8>>,
        extra_env: &[(&str, &str)],
        timeout: Duration,
        stage: &'static str,
    ) -> Result<std::process::Output, GitError> {
        let mut cmd = self.build_base_command();
        cmd.args(self.base_git_args()).args(args);

        if self.remote_url.starts_with("ssh://") {
            let ssh_command = self.build_ssh_command()?;
            cmd.env("GIT_SSH_COMMAND", ssh_command);
        } else if self.remote_url.starts_with("https://") {
            if let Some(proxy) = &self.config.egress_proxy {
                let endpoint = parse_proxy_endpoint(proxy)?;
                let proxy_url = format!("http://{endpoint}");
                cmd.env("https_proxy", &proxy_url)
                    .env("HTTPS_PROXY", &proxy_url)
                    .env("all_proxy", &proxy_url)
                    .env("ALL_PROXY", &proxy_url);
            }
        }

        let _askpass = if use_auth {
            match &self.credential {
                Some(GitCredential::Https { username, password })
                    if self.remote_url.starts_with("https://") =>
                {
                    let exe = self
                        .config
                        .askpass_exe
                        .as_ref()
                        .ok_or(GitError::MissingAskpass)?;
                    let sock = self._tempdir.path().join(format!(
                        "ask-{}-{}.sock",
                        std::process::id(),
                        ASKPASS_COUNTER.fetch_add(1, Ordering::Relaxed)
                    ));
                    let handle = spawn_askpass_server(&sock, username.clone(), Arc::clone(password))?;
                    cmd.env("GIT_ASKPASS", exe);
                    cmd.env("PT_ASKPASS_SOCKET", &sock);
                    Some(AskpassGuard { handle, _sock: sock })
                }
                _ => None,
            }
        } else {
            None
        };

        for (k, v) in extra_env {
            cmd.env(k, v);
        }
        cmd.stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        cmd.kill_on_drop(true);

        let mut child = cmd.spawn().map_err(GitError::Io)?;
        if let Some(data) = stdin {
            if let Some(mut pipe) = child.stdin.take() {
                pipe.write_all(&data).await?;
                drop(pipe);
            }
        }
        let fut = child.wait_with_output();
        match tokio::time::timeout(timeout, fut).await {
            Ok(result) => result.map_err(GitError::Io),
            Err(_) => Err(GitError::Timeout { stage }),
        }
    }

    pub(crate) fn build_base_command(&self) -> Command {
        let mut cmd = Command::new("git");
        cmd.env_clear();
        let path = std::env::var("PATH").unwrap_or_else(|_| {
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".into()
        });
        cmd.env("PATH", path);
        cmd.env("LC_ALL", "C");
        cmd.env("LANG", "C");
        cmd.env("HOME", self._tempdir.path());
        cmd.env("TMPDIR", self._tempdir.path());
        cmd.env("GIT_CONFIG_NOSYSTEM", "1");
        cmd.env("GIT_CONFIG_GLOBAL", "/dev/null");
        cmd.env("GIT_TERMINAL_PROMPT", "0");
        cmd.env("GIT_LITERAL_PATHSPECS", "1");
        let protocols = if self.config.allow_file_for_tests {
            "https:ssh:file"
        } else {
            "https:ssh"
        };
        cmd.env("GIT_ALLOW_PROTOCOL", protocols);
        cmd.env("GIT_AUTHOR_NAME", &self.config.bot_name);
        cmd.env("GIT_AUTHOR_EMAIL", &self.config.bot_email);
        cmd.env("GIT_COMMITTER_NAME", &self.config.bot_name);
        cmd.env("GIT_COMMITTER_EMAIL", &self.config.bot_email);
        for key in [
            "SSL_CERT_FILE",
            "SSL_CERT_DIR",
            "CURL_CA_BUNDLE",
        ] {
            if let Ok(value) = std::env::var(key) {
                cmd.env(key, value);
            }
        }
        cmd.current_dir(self._tempdir.path());
        cmd
    }

    pub(crate) fn base_git_args(&self) -> Vec<String> {
        let mut args = vec![
            "-C".to_string(),
            self.repo_dir.to_string_lossy().into_owned(),
            "-c".into(),
            "protocol.allow=never".into(),
            "-c".into(),
            "protocol.https.allow=always".into(),
            "-c".into(),
            "protocol.ssh.allow=always".into(),
            "-c".into(),
            "core.hooksPath=/dev/null".into(),
            "-c".into(),
            "core.fsmonitor=false".into(),
            "-c".into(),
            "credential.helper=".into(),
            "-c".into(),
            "core.autocrlf=false".into(),
            "-c".into(),
            "core.quotePath=false".into(),
            "-c".into(),
            "http.followRedirects=false".into(),
            "-c".into(),
            "commit.gpgsign=false".into(),
            "-c".into(),
            "tag.gpgsign=false".into(),
            "-c".into(),
            "push.gpgSign=false".into(),
        ];
        if self.config.allow_file_for_tests {
            args.extend(["-c".into(), "protocol.file.allow=always".into()]);
        }
        args
    }

    pub(crate) fn build_ssh_command(&self) -> Result<String, GitError> {
        let mut parts = vec!["ssh".to_string()];
        if let Some(key_path) = &self.key_path {
            parts.push(format!("-i {}", shell_quote(path_str(key_path)?)));
        }
        let mut options = vec![
            "IdentitiesOnly=yes".to_string(),
            "BatchMode=yes".to_string(),
            "StrictHostKeyChecking=yes".to_string(),
            "UpdateHostKeys=no".to_string(),
            "PreferredAuthentications=publickey".to_string(),
            "PasswordAuthentication=no".to_string(),
            "KbdInteractiveAuthentication=no".to_string(),
            "ConnectTimeout=15".to_string(),
            "ServerAliveInterval=15".to_string(),
            "ServerAliveCountMax=3".to_string(),
            "GlobalKnownHostsFile=/dev/null".to_string(),
        ];
        if let Some(known_hosts) = &self.known_hosts_path {
            options.push(format!(
                "UserKnownHostsFile={}",
                path_str(known_hosts)?
            ));
        }
        if self.config.require_pq_kex {
            options.push("KexAlgorithms=mlkem768x25519-sha256,sntrup761x25519-sha512".into());
        }
        if let Some(proxy) = &self.config.egress_proxy {
            let endpoint = parse_proxy_endpoint(proxy)?;
            options.push(format!("ProxyCommand=nc -X connect -x {endpoint} %h %p"));
        }
        for option in options {
            parts.push(format!("-o {}", shell_quote(&option)));
        }
        Ok(parts.join(" "))
    }
}
