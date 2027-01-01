use std::io::{Read, Write};
use std::os::unix::net::UnixStream as StdUnixStream;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use pt_domain::crypto::SecretString;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixListener;
use zeroize::Zeroize;

use crate::types::*;

pub(crate) struct AskpassGuard {
    pub(crate) handle: tokio::task::JoinHandle<()>,
    pub(crate) _sock: PathBuf,
}

impl Drop for AskpassGuard {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

pub(crate) fn spawn_askpass_server(
    path: &Path,
    username: String,
    password: Arc<SecretString>,
) -> Result<tokio::task::JoinHandle<()>, GitError> {
    let listener = UnixListener::bind(path)?;
    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let username = username.clone();
            let password = Arc::clone(&password);
            tokio::spawn(async move {
                let mut prompt = Vec::new();
                let mut buf = [0u8; 1024];
                loop {
                    match stream.read(&mut buf).await {
                        Ok(0) => break,
                        Ok(n) => {
                            prompt.extend_from_slice(&buf[..n]);
                            if prompt.contains(&b'\n') || prompt.len() > 4096 {
                                break;
                            }
                        }
                        Err(_) => return,
                    }
                }
                let lower = String::from_utf8_lossy(&prompt).to_ascii_lowercase();
                let response = if lower.contains("username") || lower.contains("user") {
                    username
                } else {
                    password.expose().to_string()
                };
                let mut bytes = response.into_bytes();
                bytes.push(b'\n');
                let _ = stream.write_all(&bytes).await;
                bytes.zeroize();
                let _ = stream.shutdown().await;
            });
        }
    });
    Ok(handle)
}

pub fn is_askpass_invocation() -> bool {
    std::env::var_os("PT_ASKPASS_SOCKET").is_some()
}

pub fn run_askpass_helper() -> ExitCode {
    let socket = match std::env::var("PT_ASKPASS_SOCKET") {
        Ok(v) => v,
        Err(_) => return ExitCode::from(2),
    };
    let prompt = std::env::args().nth(1).unwrap_or_default();
    match askpass_exchange(&socket, &prompt) {
        Ok(response) => {
            print!("{response}");
            let _ = std::io::stdout().flush();
            ExitCode::SUCCESS
        }
        Err(_) => ExitCode::FAILURE,
    }
}

pub(crate) fn askpass_exchange(socket: &str, prompt: &str) -> Result<String, std::io::Error> {
    let mut stream = StdUnixStream::connect(socket)?;
    stream.write_all(prompt.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.shutdown(std::net::Shutdown::Write)?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    Ok(response)
}
