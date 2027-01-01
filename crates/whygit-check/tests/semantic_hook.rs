use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use whygit_anchor::AnchorRegistry;
use whygit_check::{DriftEngine, SemanticEvaluator, SemanticVerdict};
use whygit_core::{IntentRecord, IntentStatus, Invariant, InvariantRule, Severity, SymbolAnchor};

struct PythonScriptEvaluator {
    script: PathBuf,
}

impl SemanticEvaluator for PythonScriptEvaluator {
    fn evaluate(
        &self,
        record: &IntentRecord,
        invariant: &Invariant,
        prompt: &str,
        file: &str,
        file_content: &str,
    ) -> Option<SemanticVerdict> {
        let mut child = Command::new("python")
            .arg(&self.script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;

        let payload = serde_json::json!({
            "intent_id": record.id,
            "intent_title": record.title,
            "why": record.why,
            "invariant_id": invariant.id,
            "prompt": prompt,
            "file": file,
            "content": file_content,
        });
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(payload.to_string().as_bytes());
        }
        let output = child.wait_with_output().ok()?;
        if !output.status.success() {
            return None;
        }
        serde_json::from_slice(&output.stdout).ok()
    }
}

#[test]
fn eval_mock_script_passes_clean_code_and_catches_semantic_violation() {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/semantic-evaluators/eval_mock.py");
    assert!(script.is_file(), "eval_mock.py must exist");

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("whygit-semantic-e2e-{nanos}"));
    fs::create_dir_all(dir.join("src")).unwrap();

    let rec = IntentRecord {
        id: "INT-0001".to_string(),
        title: "Preserve semantic safety".to_string(),
        status: IntentStatus::Active,
        created_at: "2026-12-29T12:00:00Z".to_string(),
        updated_at: "2026-12-29T12:00:00Z".to_string(),
        author: "tester".to_string(),
        tags: vec!["semantic".to_string()],
        why: "Validate pluggable semantic hook end to end".to_string(),
        context: String::new(),
        anchors: vec![SymbolAnchor {
            file: "src/service.rs".to_string(),
            symbol: Some("run_job".to_string()),
            kind: Some("function".to_string()),
            fingerprint: None,
            body_fingerprint: None,
        }],
        invariants: vec![Invariant {
            id: "INV-01".to_string(),
            description: "No semantic violation".to_string(),
            severity: Severity::Error,
            rule: InvariantRule::Semantic {
                prompt: "Ensure run_job does not bypass authorization".to_string(),
            },
        }],
        decisions: vec![],
        supersedes: vec![],
        commits: vec![],
    };

    let engine = DriftEngine::new(AnchorRegistry::default())
        .with_semantic(Box::new(PythonScriptEvaluator { script }));

    fs::write(
        dir.join("src/service.rs"),
        "pub fn run_job() -> bool { true }\n",
    )
    .unwrap();
    let pass_report = engine.check(&dir, std::slice::from_ref(&rec), None);
    assert!(
        !pass_report.has_errors(),
        "expected clean code to pass semantic check, got {:?}",
        pass_report.findings
    );

    fs::write(
        dir.join("src/service.rs"),
        "pub fn run_job() -> bool { /* SEMANTIC_VIOLATION */ false }\n",
    )
    .unwrap();
    let fail_report = engine.check(&dir, std::slice::from_ref(&rec), None);
    assert!(
        fail_report.has_errors(),
        "expected SEMANTIC_VIOLATION to fail semantic check"
    );
    assert_eq!(fail_report.findings[0].invariant_id, "INV-01");

    let _ = fs::remove_dir_all(&dir);
}
