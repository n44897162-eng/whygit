pub mod error;
pub mod lint;
pub mod model;
pub mod query;
pub mod store;

pub use error::{CoreError, Result};
pub use lint::{LintFinding, LintReport, lint_records};
pub use model::{
    Decision, IntentRecord, IntentStatus, Invariant, InvariantRule, PatternScope, RepoConfig,
    SCHEMA_VERSION, Severity, SymbolAnchor, format_unix_utc, normalize_rel_path, now_utc_iso8601,
};
pub use query::{IntentQuery, filter_records};
pub use store::IntentStore;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("whygit-core-{label}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn roundtrip_store_and_query() {
        let dir = temp_dir("roundtrip");
        let store = IntentStore::new(&dir);
        store.init().unwrap();
        assert_eq!(store.next_id().unwrap(), "INT-0001");

        let rec = IntentRecord {
            id: "INT-0001".to_string(),
            title: "Webhook idempotency".to_string(),
            status: IntentStatus::Active,
            created_at: format_unix_utc(1_767_000_000),
            updated_at: format_unix_utc(1_767_000_000),
            author: "tester".to_string(),
            tags: vec!["billing".to_string()],
            why: "Prevent double charges on retries".to_string(),
            context: "Incident 2026-01".to_string(),
            anchors: vec![SymbolAnchor {
                file: "src/billing.rs".to_string(),
                symbol: Some("handle_webhook".to_string()),
                kind: Some("function".to_string()),
                fingerprint: None,
                body_fingerprint: None,
            }],
            invariants: vec![Invariant {
                id: "INV-01".to_string(),
                description: "Must check idempotency key".to_string(),
                severity: Severity::Error,
                rule: InvariantRule::RequiredPattern {
                    pattern: "idempotency_key".to_string(),
                    scope: PatternScope::File,
                },
            }],
            decisions: vec![Decision {
                chosen: "Database unique constraint".to_string(),
                rejected: "In-memory TTL cache".to_string(),
                rationale: "Survives process restarts".to_string(),
            }],
            supersedes: vec![],
            commits: vec![],
        };

        store.save_record(&rec).unwrap();
        assert_eq!(store.next_id().unwrap(), "INT-0002");

        let loaded = store.load_record("INT-0001").unwrap();
        assert_eq!(loaded, rec);

        let all = store.list_records().unwrap();
        let hits = filter_records(
            &all,
            &IntentQuery {
                file: Some("src/billing.rs".to_string()),
                symbol: Some("handle_webhook".to_string()),
                ..Default::default()
            },
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "INT-0001");

        // Lifecycle transitions: draft -> active -> superseded, and active -> deprecated
        let mut draft = rec.clone();
        draft.id = "INT-0002".to_string();
        draft.status = IntentStatus::Draft;
        store.save_record(&draft).unwrap();
        let activated = store.activate_record("INT-0002").unwrap();
        assert_eq!(activated.status, IntentStatus::Active);

        let (old_r, new_r) = store.supersede_record("INT-0001", "INT-0002").unwrap();
        assert_eq!(old_r.status, IntentStatus::Superseded);
        assert!(new_r.supersedes.contains(&"INT-0001".to_string()));
        assert!(store.activate_record("INT-0001").is_err());

        let dep = store.deprecate_record("INT-0002", "Retired").unwrap();
        assert_eq!(dep.status, IntentStatus::Deprecated);
        assert!(store.deprecate_record("INT-0002", "Again").is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
