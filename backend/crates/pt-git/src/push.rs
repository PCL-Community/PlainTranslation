use std::sync::atomic::Ordering;

use pt_domain::git::validate_repo_file_path;

use crate::session::GitSession;
use crate::types::*;
use crate::util::*;

impl GitSession {
    pub async fn commit_and_push(
        &self,
        changes: &[CommitChange],
        message: &str,
    ) -> Result<PushResult, GitError> {
        if changes.is_empty() {
            return Err(GitError::InvalidOutput("no changes to commit".into()));
        }
        if message.is_empty() || message.len() > 32_000 || message.contains('\0') {
            return Err(GitError::InvalidOutput("invalid commit message".into()));
        }
        for change in changes {
            validate_repo_file_path(&change.path).map_err(|_| GitError::InvalidBranchOrPath)?;
            validate_oid(&change.oid)?;
        }

        let index_path = self
            ._tempdir
            .path()
            .join(format!("index-{}-{}", std::process::id(), ASKPASS_COUNTER.fetch_add(1, Ordering::Relaxed)));
        let index_str = index_path.to_str().ok_or(GitError::InvalidUtf8)?;
        let index_env = [("GIT_INDEX_FILE", index_str)];

        self.run_git_checked(
            &["read-tree", &self.tip],
            false,
            None,
            &index_env,
            GIT_COMMAND_TIMEOUT,
            "read-tree",
        )
        .await?;
        for change in changes {
            self.run_git_checked(
                &[
                    "update-index",
                    "--add",
                    "--cacheinfo",
                    "100644",
                    &change.oid,
                    &change.path,
                ],
                false,
                None,
                &index_env,
                GIT_COMMAND_TIMEOUT,
                "update-index",
            )
            .await?;
        }
        let tree_raw = self
            .run_git_checked(
                &["write-tree"],
                false,
                None,
                &index_env,
                GIT_COMMAND_TIMEOUT,
                "write-tree",
            )
            .await?;
        let tree = String::from_utf8(tree_raw)
            .map_err(|_| GitError::InvalidUtf8)?
            .trim()
            .to_string();
        validate_oid(&tree)?;

        let mut message_bytes = message.as_bytes().to_vec();
        if !message_bytes.ends_with(b"\n") {
            message_bytes.push(b'\n');
        }
        let commit_raw = self
            .run_git_checked(
                &["commit-tree", &tree, "-p", &self.tip, "-F", "-"],
                false,
                Some(message_bytes),
                &[],
                GIT_COMMAND_TIMEOUT,
                "commit-tree",
            )
            .await?;
        let commit = String::from_utf8(commit_raw)
            .map_err(|_| GitError::InvalidUtf8)?
            .trim()
            .to_string();
        validate_oid(&commit)?;

        let refspec = format!("{commit}:refs/heads/{}", self.branch);
        let push = self
            .run_git_output(
                &["push", "--porcelain", "origin", &refspec],
                true,
                None,
                &[],
                NETWORK_TIMEOUT,
                "push",
            )
            .await?;
        if !push.status.success() {
            let stderr = sanitize_output(
                &String::from_utf8_lossy(&push.stderr),
                self.credential.as_ref(),
            );
            let stdout = sanitize_output(
                &String::from_utf8_lossy(&push.stdout),
                self.credential.as_ref(),
            );
            let combined = format!("{stderr}\n{stdout}");
            let lower = combined.to_ascii_lowercase();
            if lower.contains("protected branch")
                || lower.contains("gh006")
                || lower.contains("branch protection")
            {
                return Err(GitError::ProtectedBranch(combined));
            }
            if lower.contains("non-fast-forward")
                || lower.contains("fetch first")
                || lower.contains("[rejected]")
                || lower.contains("failed to push some refs")
            {
                return Err(GitError::NonFastForward);
            }
            return Err(GitError::PushRejected(combined));
        }
        let summary = sanitize_output(
            &String::from_utf8_lossy(&push.stdout),
            self.credential.as_ref(),
        );
        Ok(PushResult {
            commit_sha: commit,
            summary,
        })
    }
}
