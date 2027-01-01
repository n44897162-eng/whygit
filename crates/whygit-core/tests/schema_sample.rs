use std::fs;
use std::path::PathBuf;
use whygit_core::{IntentRecord, InvariantRule, PatternScope};

#[test]
fn sample_valid_json_deserializes_into_intent_record() {
    let sample_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/schema/sample_valid.json");
    let raw = fs::read_to_string(&sample_path).expect("sample_valid.json must exist");
    let record: IntentRecord =
        serde_json::from_str(&raw).expect("sample_valid.json must deserialize into IntentRecord");
    record
        .validate()
        .expect("sample_valid.json must pass IntentRecord::validate");
    assert_eq!(record.id, "INT-0001");
    assert_eq!(record.anchors.len(), 3);
    assert_eq!(record.invariants.len(), 3);
    assert_eq!(record.decisions.len(), 1);
}

#[test]
fn sample_v1_1_valid_json_deserializes_with_scope_and_body_fingerprint() {
    let sample_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/schema/sample_v1_1_valid.json");
    let raw = fs::read_to_string(&sample_path).expect("sample_v1_1_valid.json must exist");
    let record: IntentRecord = serde_json::from_str(&raw)
        .expect("sample_v1_1_valid.json must deserialize into IntentRecord");
    record
        .validate()
        .expect("sample_v1_1_valid.json must pass IntentRecord::validate");
    assert!(record.anchors.iter().any(|a| {
        a.body_fingerprint
            .as_deref()
            .is_some_and(|fp| fp.starts_with("fnv1a64:"))
    }));
    assert!(record.invariants.iter().any(|inv| matches!(
        inv.rule,
        InvariantRule::ForbiddenPattern {
            scope: PatternScope::Symbol,
            ..
        } | InvariantRule::RequiredPattern {
            scope: PatternScope::Symbol,
            ..
        }
    )));
}
