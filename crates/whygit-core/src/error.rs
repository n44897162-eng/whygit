use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("whygit repository not initialized in {0} (run `whygit init`)")]
    NotInitialized(PathBuf),

    #[error("intent record not found: {0}")]
    RecordNotFound(String),

    #[error("invalid intent record `{id}`: {reason}")]
    ValidationError { id: String, reason: String },

    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("TOML parse error in {path}: {source}")]
    TomlDeserialize {
        path: PathBuf,
        #[source]
        source: Box<toml::de::Error>,
    },

    #[error("TOML serialize error: {0}")]
    TomlSerialize(#[from] toml::ser::Error),
}

pub type Result<T> = std::result::Result<T, CoreError>;
