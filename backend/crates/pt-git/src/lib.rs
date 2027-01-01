mod askpass;
mod process;
mod push;
mod session;
mod types;
mod util;

pub use askpass::{is_askpass_invocation, run_askpass_helper};
pub use session::GitSession;
pub use types::{
    CommitChange, GitCredential, GitError, GitTransportConfig, PushResult, TreeFile,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command as StdCommand;
    use tempfile::TempDir;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = StdCommand::new("git")
            .current_dir(dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .args(args)
            .output()
            .expect("run git");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn setup_remote() -> (TempDir, PathBuf, String) {
        let dir = tempfile::tempdir().unwrap();
        let remote = dir.path().join("remote.git");
        git(dir.path(), &["init", "--bare", "--quiet", remote.to_str().unwrap()]);
        let work = dir.path().join("work");
        git(dir.path(), &["init", "--quiet", work.to_str().unwrap()]);
        fs::create_dir_all(work.join("Resources")).unwrap();
        fs::write(
            work.join("Resources/Strings.xaml"),
            br#"<ResourceDictionary xmlns="https://github.com/avaloniaui" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><x:String x:Key="Hello">Hello</x:String></ResourceDictionary>"#,
        )
        .unwrap();
        git(&work, &["add", "."]);
        git(&work, &["commit", "-m", "initial"]);
        git(&work, &["branch", "-M", "main"]);
        git(&work, &["remote", "add", "origin", remote.to_str().unwrap()]);
        git(&work, &["push", "-u", "origin", "main"]);
        (dir, remote, "main".to_string())
    }

    #[tokio::test]
    async fn partial_fetch_read_commit_and_non_force_push_work() {
        let (_dir, remote, branch) = setup_remote();
        let remote_url = format!("file://{}", remote.display());
        let mut config = GitTransportConfig::default();
        config.allow_file_for_tests = true;
        let session = GitSession::open(&remote_url, &branch, None, config.clone())
            .await
            .unwrap();
        let path = "Resources/Strings.xaml";
        let file = session
            .list_file(path, MAX_TEST_FILE)
            .await
            .unwrap()
            .expect("file exists");
        let bytes = session.read_blob(&file, MAX_TEST_FILE as usize).await.unwrap();
        assert!(String::from_utf8_lossy(&bytes).contains("Hello"));
        assert!(session.list_file("Resources/Missing.xaml", MAX_TEST_FILE).await.unwrap().is_none());

        let new_bytes = String::from_utf8(bytes)
            .unwrap()
            .replace(">Hello<", ">Hola<");
        let oid = session.write_blob(new_bytes.as_bytes()).await.unwrap();
        let result = session
            .commit_and_push(
                &[CommitChange {
                    path: path.into(),
                    oid,
                }],
                "chore(i18n): test direct commit\n\nTranslation-Sync-Id: abc",
            )
            .await
            .unwrap();
        assert_eq!(result.commit_sha.len(), 40);

        let verify = git(&remote, &["show", &format!("{}:{path}", result.commit_sha)]);
        assert!(verify.contains(">Hola<"));
        let log = git(&remote, &["log", "-1", "--pretty=%s", &branch]);
        assert_eq!(log.trim(), "chore(i18n): test direct commit");

        let parent = git(&remote, &["rev-parse", &format!("{}^", result.commit_sha)]);
        assert_eq!(parent.trim().len(), 40);
    }

    #[tokio::test]
    async fn rejects_symlink_configured_path() {
        let (dir, remote, branch) = setup_remote();
        let work = dir.path().join("work");
        std::os::unix::fs::symlink("Strings.xaml", work.join("Resources/Link.xaml")).unwrap();
        git(&work, &["add", "."]);
        git(&work, &["commit", "-m", "symlink"]);
        git(&work, &["push", "origin", "main"]);
        let remote_url = format!("file://{}", remote.display());
        let mut config = GitTransportConfig::default();
        config.allow_file_for_tests = true;
        let session = GitSession::open(&remote_url, &branch, None, config)
            .await
            .unwrap();
        let err = session
            .list_file("Resources/Link.xaml", MAX_TEST_FILE)
            .await
            .unwrap_err();
        assert!(matches!(err, GitError::UnsafeEntry { .. }));
    }

    const MAX_TEST_FILE: u64 = 2 * 1024 * 1024;
}
