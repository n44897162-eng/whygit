use std::path::PathBuf;

use whygit_anchor::AnchorRegistry;
use whygit_check::DriftEngine;
use whygit_core::{IntentStore, lint_records};

fn assert_showcase_clean(rel_dir: &str, expected_intents: usize) {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel_dir);
    let store = IntentStore::new(&repo_root);
    let records = store
        .list_records()
        .unwrap_or_else(|e| panic!("{rel_dir}/.intent must load cleanly: {e}"));
    assert_eq!(
        records.len(),
        expected_intents,
        "expected {expected_intents} active intent records in {rel_dir}"
    );

    let lint = lint_records(&records);
    assert!(
        !lint.has_errors(),
        "{rel_dir} failed whygit lint: {:?}",
        lint.findings
    );

    let engine = DriftEngine::new(AnchorRegistry::default());
    let report = engine.check(&repo_root, &records, None);
    assert!(
        report.findings.is_empty(),
        "{rel_dir} showcase should have 0 drift findings, got: {:?}",
        report.findings
    );
    assert_eq!(report.checked_intents, expected_intents);
}

#[test]
fn fintech_ledger_showcase_passes_zero_drift() {
    assert_showcase_clean("../../examples/fintech-ledger", 4);
}

#[test]
fn go_gateway_showcase_passes_zero_drift() {
    assert_showcase_clean("../../examples/go-gateway", 4);
}

#[test]
fn java_payments_showcase_passes_zero_drift() {
    assert_showcase_clean("../../examples/java-payments", 4);
}

#[test]
fn cpp_firmware_showcase_passes_zero_drift() {
    assert_showcase_clean("../../examples/cpp-firmware", 4);
}
