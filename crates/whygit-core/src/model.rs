use crate::error::{CoreError, Result};
use serde::{Deserialize, Serialize};

/// Schema version for `.intent/config.toml` and record formats.
pub const SCHEMA_VERSION: &str = "1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepoConfig {
    pub version: String,
    #[serde(default = "default_severity")]
    pub default_severity: Severity,
    #[serde(default)]
    pub ignore_paths: Vec<String>,
}

fn default_severity() -> Severity {
    Severity::Error
}

impl Default for RepoConfig {
    fn default() -> Self {
        Self {
            version: SCHEMA_VERSION.to_string(),
            default_severity: Severity::Error,
            ignore_paths: vec![
                "target/**".to_string(),
                "node_modules/**".to_string(),
                ".git/**".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum IntentStatus {
    Active,
    Superseded,
    Deprecated,
    Draft,
}

impl std::fmt::Display for IntentStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Active => write!(f, "active"),
            Self::Superseded => write!(f, "superseded"),
            Self::Deprecated => write!(f, "deprecated"),
            Self::Draft => write!(f, "draft"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Info => write!(f, "info"),
            Self::Warning => write!(f, "warning"),
            Self::Error => write!(f, "error"),
        }
    }
}

/// Binds an intent record to a file and optionally a specific code symbol.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SymbolAnchor {
    /// Repository-relative POSIX path (e.g. "crates/whygit-core/src/store.rs").
    pub file: String,
    /// Optional symbol name or qualified path (e.g. "IntentStore::save").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// Optional symbol kind (e.g. "function", "struct", "method", "class").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Optional normalized signature fingerprint for rename resilience.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    /// Optional whitespace-normalized body fingerprint for silent body-drift detection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_fingerprint: Option<String>,
}

/// A non-negotiable invariant enforced across future commits and AI refactors.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Invariant {
    pub id: String,
    pub description: String,
    #[serde(default = "default_severity")]
    pub severity: Severity,
    pub rule: InvariantRule,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PatternScope {
    /// Scan the entire anchored file (default, backward-compatible with v1).
    #[default]
    File,
    /// Scan only the extracted body lines of the anchored symbol when resolved.
    Symbol,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InvariantRule {
    /// Anchored file (and symbol, if specified) must continue to exist.
    AnchorMustExist,
    /// Anchored file or symbol body must NOT match this regular expression.
    ForbiddenPattern {
        pattern: String,
        #[serde(default)]
        scope: PatternScope,
    },
    /// Anchored file or symbol body MUST match this regular expression.
    RequiredPattern {
        pattern: String,
        #[serde(default)]
        scope: PatternScope,
    },
    /// Modifying an anchored file/symbol requires explicit intent review.
    RequireReviewOnTouch,
    /// Natural-language rule checked by pluggable semantic/LLM reviewers.
    Semantic { prompt: String },
}

/// Captures an architectural trade-off and rejected alternative to prevent cyclical regressions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Decision {
    pub chosen: String,
    pub rejected: String,
    pub rationale: String,
}

/// First-class versioned record stored in `.intent/records/<ID>.toml`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IntentRecord {
    pub id: String,
    pub title: String,
    pub status: IntentStatus,
    pub created_at: String,
    pub updated_at: String,
    pub author: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub why: String,
    #[serde(default)]
    pub context: String,
    #[serde(default)]
    pub anchors: Vec<SymbolAnchor>,
    #[serde(default)]
    pub invariants: Vec<Invariant>,
    #[serde(default)]
    pub decisions: Vec<Decision>,
    #[serde(default)]
    pub supersedes: Vec<String>,
    #[serde(default)]
    pub commits: Vec<String>,
}

impl IntentRecord {
    /// Validate structural invariants of the intent record itself.
    pub fn validate(&self) -> Result<()> {
        if self.id.trim().is_empty() || !self.id.starts_with("INT-") {
            return Err(CoreError::ValidationError {
                id: self.id.clone(),
                reason: "id must start with `INT-` (e.g. INT-0001)".to_string(),
            });
        }
        if self.title.trim().is_empty() {
            return Err(CoreError::ValidationError {
                id: self.id.clone(),
                reason: "title must not be empty".to_string(),
            });
        }
        if self.why.trim().is_empty() {
            return Err(CoreError::ValidationError {
                id: self.id.clone(),
                reason: "`why` rationale must not be empty".to_string(),
            });
        }
        for anchor in &self.anchors {
            if anchor.file.trim().is_empty() {
                return Err(CoreError::ValidationError {
                    id: self.id.clone(),
                    reason: "anchor.file must not be empty".to_string(),
                });
            }
            if anchor.file.contains('\\') {
                return Err(CoreError::ValidationError {
                    id: self.id.clone(),
                    reason: format!(
                        "anchor.file `{}` must use POSIX forward slashes",
                        anchor.file
                    ),
                });
            }
        }
        for inv in &self.invariants {
            if inv.id.trim().is_empty() || inv.description.trim().is_empty() {
                return Err(CoreError::ValidationError {
                    id: self.id.clone(),
                    reason: "every invariant must have non-empty id and description".to_string(),
                });
            }
        }
        Ok(())
    }
}

/// Normalize a path string into repo-relative POSIX form (`/` separators, no leading `./`).
pub fn normalize_rel_path(path: &str) -> String {
    let replaced = path.replace('\\', "/");
    replaced
        .strip_prefix("./")
        .unwrap_or(&replaced)
        .trim_start_matches('/')
        .to_string()
}

/// Return a simple RFC-3339-like UTC timestamp using std::time (zero external chrono dep).
pub fn now_utc_iso8601() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_unix_utc(secs)
}

/// Civil date conversion from Unix timestamp (Howard Hinnant's algorithm).
pub fn format_unix_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}
