use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use thiserror::Error;
use whygit_core::normalize_rel_path;

#[derive(Debug, Error)]
pub enum GitError {
    #[error("failed to execute git: {0}")]
    Exec(#[from] std::io::Error),
    #[error("git command failed: {0}")]
    CommandFailed(String),
    #[error("not a git repository: {0}")]
    NotAGitRepo(PathBuf),
}

pub type Result<T> = std::result::Result<T, GitError>;

/// Parsed commit metadata used by `whygit bootstrap` for historical intent mining.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCommit {
    pub sha: String,
    pub author: String,
    pub date_iso: String,
    pub subject: String,
    pub body: String,
    pub files: Vec<String>,
}

/// Lightweight zero-C-dependency Git wrapper backed by the system `git` binary.
#[derive(Debug, Clone)]
pub struct GitRepo {
    root: PathBuf,
}

impl GitRepo {
    pub fn open(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn is_git_repo(&self) -> bool {
        self.root.join(".git").exists()
    }

    fn run_git(&self, args: &[&str]) -> Result<String> {
        let output = Command::new("git")
            .args(args)
            .current_dir(&self.root)
            .output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(GitError::CommandFailed(stderr));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    /// Return current HEAD commit SHA if available.
    pub fn head_commit(&self) -> Option<String> {
        self.run_git(&["rev-parse", "HEAD"])
            .ok()
            .filter(|s| !s.is_empty())
    }

    /// Return configured git user.name if available.
    pub fn user_name(&self) -> Option<String> {
        self.run_git(&["config", "user.name"])
            .ok()
            .filter(|s| !s.is_empty())
    }

    /// Return repository-relative POSIX paths of modified files.
    /// When `staged_only` is true, inspects staged index (`--cached`);
    /// otherwise combines staged, unstaged, and untracked changes.
    pub fn changed_files(&self, staged_only: bool) -> Result<Vec<String>> {
        if !self.is_git_repo() {
            return Err(GitError::NotAGitRepo(self.root.clone()));
        }

        let mut files = Vec::new();
        if staged_only {
            let out = self.run_git(&["diff", "--cached", "--name-only"])?;
            for line in out.lines().filter(|l| !l.trim().is_empty()) {
                files.push(normalize_rel_path(line.trim()));
            }
        } else {
            let out = self.run_git(&["status", "--porcelain"])?;
            for line in out.lines() {
                if line.len() < 4 {
                    continue;
                }
                let path_part = line[3..].trim();
                // Handle rename syntax "old -> new"
                let final_path = path_part
                    .rsplit(" -> ")
                    .next()
                    .unwrap_or(path_part)
                    .trim_matches('"');
                if !final_path.is_empty() {
                    files.push(normalize_rel_path(final_path));
                }
            }
        }

        files.sort();
        files.dedup();
        Ok(files)
    }

    /// Install a non-destructive pre-commit hook that invokes `whygit check --diff --staged`.
    pub fn install_pre_commit_hook(&self) -> Result<PathBuf> {
        if !self.is_git_repo() {
            return Err(GitError::NotAGitRepo(self.root.clone()));
        }
        let hooks_dir = self.root.join(".git").join("hooks");
        fs::create_dir_all(&hooks_dir)?;
        let hook_path = hooks_dir.join("pre-commit");

        let snippet = "\n# >>> whygit intent guard >>>\nif command -v whygit >/dev/null 2>&1; then\n  whygit check --diff --staged || exit 1\nfi\n# <<< whygit intent guard <<<\n";

        if hook_path.exists() {
            let existing = fs::read_to_string(&hook_path)?;
            if !existing.contains("whygit intent guard") {
                fs::write(&hook_path, format!("{existing}{snippet}"))?;
            }
        } else {
            fs::write(&hook_path, format!("#!/bin/sh\n{snippet}"))?;
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&hook_path)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&hook_path, perms)?;
        }

        Ok(hook_path)
    }

    /// Read up to `limit` recent Git commits along with their modified file paths.
    pub fn recent_commits(&self, limit: usize) -> Result<Vec<GitCommit>> {
        if !self.is_git_repo() {
            return Err(GitError::NotAGitRepo(self.root.clone()));
        }
        let max_arg = format!("-n{limit}");
        let fmt = "--pretty=format:===WHYGIT_COMMIT===%n%H%n%an%n%aI%n%s%n%b%n===WHYGIT_FILES===";
        let out = match self.run_git(&["log", &max_arg, "--name-only", fmt]) {
            Ok(s) => s,
            Err(_) => return Ok(Vec::new()), // Empty repo with no commits yet
        };

        let mut commits = Vec::new();
        for chunk in out.split("===WHYGIT_COMMIT===") {
            let chunk = chunk.trim();
            if chunk.is_empty() {
                continue;
            }
            let Some((meta_part, files_part)) = chunk.split_once("===WHYGIT_FILES===") else {
                continue;
            };
            let mut lines = meta_part.lines();
            let sha = lines.next().unwrap_or_default().trim().to_string();
            let author = lines.next().unwrap_or_default().trim().to_string();
            let date_iso = lines.next().unwrap_or_default().trim().to_string();
            let subject = lines.next().unwrap_or_default().trim().to_string();
            let body = lines.collect::<Vec<_>>().join("\n").trim().to_string();
            if sha.is_empty() {
                continue;
            }
            let files: Vec<String> = files_part
                .lines()
                .map(|l| l.trim())
                .filter(|l| !l.is_empty())
                .map(normalize_rel_path)
                .collect();
            commits.push(GitCommit {
                sha,
                author,
                date_iso,
                subject,
                body,
                files,
            });
        }

        Ok(commits)
    }

    /// Return recent Git commits touching `rel_path` (POSIX relative path).
    pub fn file_history(&self, rel_path: &str, limit: usize) -> Result<Vec<GitCommit>> {
        if !self.is_git_repo() {
            return Err(GitError::NotAGitRepo(self.root.clone()));
        }
        let max_arg = format!("-n{limit}");
        let fmt = "--pretty=format:===WHYGIT_COMMIT===%n%H%n%an%n%aI%n%s%n%b";
        let out = match self.run_git(&["log", &max_arg, fmt, "--", rel_path]) {
            Ok(s) => s,
            Err(_) => return Ok(Vec::new()),
        };
        let mut commits = Vec::new();
        for chunk in out.split("===WHYGIT_COMMIT===") {
            let chunk = chunk.trim();
            if chunk.is_empty() {
                continue;
            }
            let mut lines = chunk.lines();
            let sha = lines.next().unwrap_or_default().trim().to_string();
            let author = lines.next().unwrap_or_default().trim().to_string();
            let date_iso = lines.next().unwrap_or_default().trim().to_string();
            let subject = lines.next().unwrap_or_default().trim().to_string();
            let body = lines.collect::<Vec<_>>().join("\n").trim().to_string();
            if !sha.is_empty() {
                commits.push(GitCommit {
                    sha,
                    author,
                    date_iso,
                    subject,
                    body,
                    files: vec![normalize_rel_path(rel_path)],
                });
            }
        }
        Ok(commits)
    }

    /// List files under a repo-relative directory (e.g. `.intent/records`) at a given Git revision.
    pub fn list_tree_files(&self, rev: &str, dir: &str) -> Result<Vec<String>> {
        if !self.is_git_repo() {
            return Err(GitError::NotAGitRepo(self.root.clone()));
        }
        let out = match self.run_git(&["ls-tree", "-r", "--name-only", rev, "--", dir]) {
            Ok(s) => s,
            Err(_) => return Ok(Vec::new()),
        };
        Ok(out
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .map(normalize_rel_path)
            .collect())
    }

    /// Read a file's UTF-8 content at a specific Git revision (`git show <rev>:<rel_path>`).
    pub fn show_file_at(&self, rev: &str, rel_path: &str) -> Option<String> {
        let spec = format!("{rev}:{}", normalize_rel_path(rel_path));
        self.run_git(&["show", &spec]).ok()
    }
}
