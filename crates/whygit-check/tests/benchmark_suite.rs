use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use whygit_anchor::AnchorRegistry;
use whygit_check::DriftEngine;
use whygit_core::{
    IntentRecord, IntentStatus, Invariant, InvariantRule, PatternScope, Severity, SymbolAnchor,
};

#[derive(Debug, Deserialize)]
struct BenchCase {
    id: String,
    category: String,
    language: String,
    title: String,
    why: String,
    anchor_file: String,
    anchor_symbol: String,
    invariant_rule_type: String,
    invariant_pattern: String,
    #[serde(default)]
    scope: PatternScope,
    before_code: String,
    after_code: String,
    expected_drift: bool,
}

fn temp_case_dir(id: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("whygit-bench-{id}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn full_80_case_intent_drift_benchmark_matches_ground_truth() {
    let bench_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/drift-cases");
    let files = [
        "cases.json",
        "cases_rust_go.json",
        "cases_ts_py.json",
        "cases_java_cs.json",
        "cases_cpp_kotlin.json",
        "cases_ai_refactors.json",
        "cases_symbol_scoped.json",
        "cases_ast_torture.json",
    ];

    let mut all_cases: Vec<BenchCase> = Vec::new();
    for fname in files {
        let path = bench_dir.join(fname);
        let raw = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        let mut parsed: Vec<BenchCase> = serde_json::from_str(&raw)
            .unwrap_or_else(|e| panic!("invalid JSON in {}: {e}", path.display()));
        all_cases.append(&mut parsed);
    }

    assert_eq!(
        all_cases.len(),
        80,
        "expected 80 benchmark cases across 8 languages"
    );

    let mut seen_ids = HashSet::new();
    let mut langs = HashSet::new();
    let engine = DriftEngine::new(AnchorRegistry::default());
    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut tn = 0usize;
    let mut fn_ = 0usize;

    for case in &all_cases {
        assert!(
            seen_ids.insert(case.id.clone()),
            "duplicate benchmark case ID: {}",
            case.id
        );
        langs.insert(case.language.clone());

        let dir = temp_case_dir(&case.id);
        let file_path = dir.join(&case.anchor_file);
        fs::create_dir_all(file_path.parent().unwrap()).unwrap();

        let rule = match case.invariant_rule_type.as_str() {
            "required_pattern" => InvariantRule::RequiredPattern {
                pattern: case.invariant_pattern.clone(),
                scope: case.scope,
            },
            "forbidden_pattern" => InvariantRule::ForbiddenPattern {
                pattern: case.invariant_pattern.clone(),
                scope: case.scope,
            },
            "anchor_must_exist" => InvariantRule::AnchorMustExist,
            other => panic!("unexpected rule type `{other}` in {}", case.id),
        };

        let record = IntentRecord {
            id: "INT-0001".to_string(),
            title: case.title.clone(),
            status: IntentStatus::Active,
            created_at: "2026-12-29T10:00:00Z".to_string(),
            updated_at: "2026-12-29T10:00:00Z".to_string(),
            author: "benchmark".to_string(),
            tags: vec![case.category.clone(), case.language.clone()],
            why: case.why.clone(),
            context: String::new(),
            anchors: vec![SymbolAnchor {
                file: case.anchor_file.clone(),
                symbol: Some(case.anchor_symbol.clone()),
                kind: None,
                fingerprint: None,
                body_fingerprint: None,
            }],
            invariants: vec![Invariant {
                id: "INV-01".to_string(),
                description: case.title.clone(),
                severity: Severity::Error,
                rule,
            }],
            decisions: vec![],
            supersedes: vec![],
            commits: vec![],
        };

        // 1. Pre-refactor baseline MUST pass with zero errors.
        fs::write(&file_path, &case.before_code).unwrap();
        let before_report = engine.check(&dir, std::slice::from_ref(&record), None);
        assert!(
            !before_report.has_errors(),
            "{} ({}/{}) failed on before_code: {:?}",
            case.id,
            case.language,
            case.category,
            before_report.findings
        );

        // 2. Post-refactor code MUST match expected_drift ground truth.
        fs::write(&file_path, &case.after_code).unwrap();
        let after_report = engine.check(&dir, std::slice::from_ref(&record), None);
        let detected = after_report.has_errors();
        match (case.expected_drift, detected) {
            (true, true) => tp += 1,
            (false, true) => fp += 1,
            (false, false) => tn += 1,
            (true, false) => fn_ += 1,
        }
        assert_eq!(
            detected, case.expected_drift,
            "{} ({}/{}) mismatch: expected_drift={}, got findings={:?}",
            case.id, case.language, case.category, case.expected_drift, after_report.findings
        );

        let _ = fs::remove_dir_all(&dir);
    }

    assert_eq!(langs.len(), 8, "expected 8 languages, got {:?}", langs);
    assert_eq!((tp, fp, tn, fn_), (56, 0, 24, 0));
}
