use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use whygit_git::GitRepo;
use whygit_mcp::McpServer;

use super::{default_registry, resolve_repo_root};

pub(crate) fn cmd_hook_install(repo: Option<PathBuf>) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, false)?;
    let git = GitRepo::open(&root);
    let path = git.install_pre_commit_hook().map_err(|e| e.to_string())?;
    println!("Installed whygit pre-commit hook at {}", path.display());
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn cmd_mcp(repo: Option<PathBuf>) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, false)?;
    let server = McpServer::new(root, default_registry());
    let stdin = io::stdin();
    let stdout = io::stdout();
    server
        .serve(stdin.lock(), stdout.lock())
        .map_err(|e| e.to_string())?;
    Ok(ExitCode::SUCCESS)
}
