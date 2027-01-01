use std::path::PathBuf;

use whygit_anchor::AnchorRegistry;
use whygit_core::IntentStore;

pub(crate) mod bench;
pub(crate) mod check;
pub(crate) mod graph;
pub(crate) mod init;
pub(crate) mod integrations;
pub(crate) mod reanchor;
pub(crate) mod records;

pub(crate) fn resolve_repo_root(
    explicit: Option<PathBuf>,
    require_init: bool,
) -> Result<PathBuf, String> {
    if let Some(p) = explicit {
        return Ok(p);
    }
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    if require_init {
        IntentStore::discover(&cwd)
            .map(|s| s.repo_root().to_path_buf())
            .map_err(|e| e.to_string())
    } else {
        Ok(cwd)
    }
}

pub(crate) fn default_registry() -> AnchorRegistry {
    AnchorRegistry::default()
}
