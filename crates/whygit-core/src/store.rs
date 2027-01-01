use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{CoreError, Result};
use crate::model::{IntentRecord, RepoConfig};

pub const INTENT_DIR: &str = ".intent";
pub const CONFIG_FILE: &str = "config.toml";
pub const RECORDS_DIR: &str = "records";

/// Filesystem-backed ledger operating on `<repo>/.intent/`.
#[derive(Debug, Clone)]
pub struct IntentStore {
    root: PathBuf,
}

impl IntentStore {
    pub fn new(repo_root: impl Into<PathBuf>) -> Self {
        Self {
            root: repo_root.into(),
        }
    }

    /// Walk upwards from `start` until a `.intent` directory is located.
    pub fn discover(start: impl AsRef<Path>) -> Result<Self> {
        let mut current = start.as_ref().to_path_buf();
        loop {
            if current.join(INTENT_DIR).is_dir() {
                return Ok(Self::new(current));
            }
            if !current.pop() {
                return Err(CoreError::NotInitialized(start.as_ref().to_path_buf()));
            }
        }
    }

    pub fn repo_root(&self) -> &Path {
        &self.root
    }

    pub fn intent_dir(&self) -> PathBuf {
        self.root.join(INTENT_DIR)
    }

    pub fn config_path(&self) -> PathBuf {
        self.intent_dir().join(CONFIG_FILE)
    }

    pub fn records_dir(&self) -> PathBuf {
        self.intent_dir().join(RECORDS_DIR)
    }

    pub fn is_initialized(&self) -> bool {
        self.intent_dir().is_dir() && self.config_path().is_file()
    }

    /// Initialize `.intent/config.toml` and `.intent/records/`.
    pub fn init(&self) -> Result<RepoConfig> {
        let records = self.records_dir();
        fs::create_dir_all(&records).map_err(|e| CoreError::Io {
            path: records.clone(),
            source: e,
        })?;

        let cfg_path = self.config_path();
        if cfg_path.exists() {
            return self.load_config();
        }

        let cfg = RepoConfig::default();
        let text = toml::to_string_pretty(&cfg)?;
        fs::write(&cfg_path, text).map_err(|e| CoreError::Io {
            path: cfg_path,
            source: e,
        })?;
        Ok(cfg)
    }

    pub fn load_config(&self) -> Result<RepoConfig> {
        if !self.is_initialized() {
            return Err(CoreError::NotInitialized(self.root.clone()));
        }
        let path = self.config_path();
        let text = fs::read_to_string(&path).map_err(|e| CoreError::Io {
            path: path.clone(),
            source: e,
        })?;
        toml::from_str(&text).map_err(|e| CoreError::TomlDeserialize {
            path,
            source: Box::new(e),
        })
    }

    /// Compute the next monotonic intent ID (e.g. `INT-0001`, `INT-0002`).
    pub fn next_id(&self) -> Result<String> {
        let records = self.list_records()?;
        let max_num = records
            .iter()
            .filter_map(|r| r.id.strip_prefix("INT-"))
            .filter_map(|num| num.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        Ok(format!("INT-{:04}", max_num + 1))
    }

    pub fn record_path(&self, id: &str) -> PathBuf {
        self.records_dir().join(format!("{id}.toml"))
    }

    /// Validate and persist an `IntentRecord` to `.intent/records/<ID>.toml`.
    pub fn save_record(&self, record: &IntentRecord) -> Result<PathBuf> {
        if !self.is_initialized() {
            return Err(CoreError::NotInitialized(self.root.clone()));
        }
        record.validate()?;
        let path = self.record_path(&record.id);
        let text = toml::to_string_pretty(record)?;
        fs::write(&path, text).map_err(|e| CoreError::Io {
            path: path.clone(),
            source: e,
        })?;
        Ok(path)
    }

    pub fn load_record(&self, id: &str) -> Result<IntentRecord> {
        let path = self.record_path(id);
        if !path.is_file() {
            return Err(CoreError::RecordNotFound(id.to_string()));
        }
        let text = fs::read_to_string(&path).map_err(|e| CoreError::Io {
            path: path.clone(),
            source: e,
        })?;
        toml::from_str(&text).map_err(|e| CoreError::TomlDeserialize {
            path,
            source: Box::new(e),
        })
    }

    /// Load all intent records sorted deterministically by ID.
    pub fn list_records(&self) -> Result<Vec<IntentRecord>> {
        if !self.is_initialized() {
            return Err(CoreError::NotInitialized(self.root.clone()));
        }
        let dir = self.records_dir();
        if !dir.is_dir() {
            return Ok(Vec::new());
        }

        let mut records = Vec::new();
        let entries = fs::read_dir(&dir).map_err(|e| CoreError::Io {
            path: dir.clone(),
            source: e,
        })?;

        for entry in entries {
            let entry = entry.map_err(|e| CoreError::Io {
                path: dir.clone(),
                source: e,
            })?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("toml") {
                continue;
            }
            let text = fs::read_to_string(&path).map_err(|e| CoreError::Io {
                path: path.clone(),
                source: e,
            })?;
            let record: IntentRecord =
                toml::from_str(&text).map_err(|e| CoreError::TomlDeserialize {
                    path,
                    source: Box::new(e),
                })?;
            records.push(record);
        }

        records.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(records)
    }

    /// Transition a `draft` intent record to `active` per SPEC-v1 lifecycle rules.
    pub fn activate_record(&self, id: &str) -> Result<IntentRecord> {
        let mut rec = self.load_record(id)?;
        match rec.status {
            crate::model::IntentStatus::Draft | crate::model::IntentStatus::Active => {
                rec.status = crate::model::IntentStatus::Active;
                rec.updated_at = crate::model::now_utc_iso8601();
                self.save_record(&rec)?;
                Ok(rec)
            }
            other => Err(CoreError::ValidationError {
                id: rec.id,
                reason: format!("cannot activate terminal status `{other}`"),
            }),
        }
    }

    /// Transition an `active` record to terminal `deprecated` status with an appended rationale.
    pub fn deprecate_record(&self, id: &str, reason: &str) -> Result<IntentRecord> {
        let mut rec = self.load_record(id)?;
        match rec.status {
            crate::model::IntentStatus::Active => {
                rec.status = crate::model::IntentStatus::Deprecated;
                rec.updated_at = crate::model::now_utc_iso8601();
                if !reason.trim().is_empty() {
                    if rec.context.is_empty() {
                        rec.context = format!("Deprecated: {}", reason.trim());
                    } else {
                        rec.context = format!("{}\nDeprecated: {}", rec.context, reason.trim());
                    }
                }
                self.save_record(&rec)?;
                Ok(rec)
            }
            other => Err(CoreError::ValidationError {
                id: rec.id,
                reason: format!("only `active` records can be deprecated (found `{other}`)"),
            }),
        }
    }

    /// Mark `old_id` as `superseded` and link it from `new_id.supersedes` (rejecting self-loops & cycles).
    pub fn supersede_record(
        &self,
        old_id: &str,
        new_id: &str,
    ) -> Result<(IntentRecord, IntentRecord)> {
        if old_id == new_id {
            return Err(CoreError::ValidationError {
                id: new_id.to_string(),
                reason: "an intent cannot supersede itself".to_string(),
            });
        }
        let mut old_rec = self.load_record(old_id)?;
        let mut new_rec = self.load_record(new_id)?;
        if old_rec.status != crate::model::IntentStatus::Active {
            return Err(CoreError::ValidationError {
                id: old_rec.id,
                reason: format!(
                    "only `active` records can be superseded (found `{}`)",
                    old_rec.status
                ),
            });
        }
        if new_rec.status != crate::model::IntentStatus::Active {
            return Err(CoreError::ValidationError {
                id: new_rec.id,
                reason: format!(
                    "successor `{new_id}` must be `active` (found `{}`)",
                    new_rec.status
                ),
            });
        }
        if old_rec.supersedes.iter().any(|s| s == new_id) {
            return Err(CoreError::ValidationError {
                id: new_id.to_string(),
                reason: format!("supersession cycle detected between `{old_id}` and `{new_id}`"),
            });
        }
        let now = crate::model::now_utc_iso8601();
        old_rec.status = crate::model::IntentStatus::Superseded;
        old_rec.updated_at = now.clone();
        if !new_rec.supersedes.iter().any(|s| s == old_id) {
            new_rec.supersedes.push(old_id.to_string());
        }
        new_rec.updated_at = now;
        self.save_record(&old_rec)?;
        self.save_record(&new_rec)?;
        Ok((old_rec, new_rec))
    }
}
