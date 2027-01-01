use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use whygit_anchor::{AnchorHealth, AnchorRegistry};
use whygit_core::{
    IntentRecord, IntentStatus, Invariant, InvariantRule, PatternScope, Severity,
    normalize_rel_path,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DriftFinding {
    pub intent_id: String,
    pub intent_title: String,
    pub invariant_id: String,
    pub severity: Severity,
    pub file: Option<String>,
    pub symbol: Option<String>,
    pub message: String,
    pub why: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckReport {
    pub checked_intents: usize,
    pub checked_invariants: usize,
    pub findings: Vec<DriftFinding>,
}

impl CheckReport {
    pub fn has_errors(&self) -> bool {
        self.findings.iter().any(|f| f.severity == Severity::Error)
    }

    pub fn error_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Warning)
            .count()
    }

    /// Render a GitHub PR comment friendly Markdown summary.
    pub fn to_markdown(&self) -> String {
        if self.findings.is_empty() {
            return format!(
                "### whygit Intent Check: PASS\n\nChecked **{}** active intent(s) and **{}** invariant(s) with **0** drift findings.\n",
                self.checked_intents, self.checked_invariants
            );
        }

        let mut out = String::new();
        let status = if self.has_errors() { "FAIL" } else { "WARN" };
        out.push_str(&format!(
            "### whygit Intent Check: {status}\n\nChecked **{}** active intent(s) and **{}** invariant(s): **{}** error(s), **{}** warning(s).\n\n",
            self.checked_intents,
            self.checked_invariants,
            self.error_count(),
            self.warning_count()
        ));
        out.push_str("| Severity | Intent | Invariant | Location | Finding | Why |\n");
        out.push_str("| :--- | :--- | :--- | :--- | :--- | :--- |\n");
        for f in &self.findings {
            let loc = match (&f.file, &f.symbol) {
                (Some(file), Some(sym)) => format!("`{file}::{sym}`"),
                (Some(file), None) => format!("`{file}`"),
                _ => "-".to_string(),
            };
            let msg = f.message.replace('|', "\\|");
            let why = f.why.replace('|', "\\|");
            out.push_str(&format!(
                "| **{}** | `{}` | `{}` | {} | {} | {} |\n",
                f.severity, f.intent_id, f.invariant_id, loc, msg, why
            ));
        }
        out
    }

    /// Render SARIF 2.1.0 JSON for native GitHub Code Scanning / IDE diagnostics integration.
    pub fn to_sarif_json(&self) -> Value {
        let results: Vec<Value> = self
            .findings
            .iter()
            .map(|f| {
                let level = match f.severity {
                    Severity::Error => "error",
                    Severity::Warning => "warning",
                    Severity::Info => "note",
                };
                let rule_id = format!("{}/{}", f.intent_id, f.invariant_id);
                let locations = match &f.file {
                    Some(file) => vec![json!({
                        "physicalLocation": {
                            "artifactLocation": { "uri": file }
                        }
                    })],
                    None => vec![],
                };
                json!({
                    "ruleId": rule_id,
                    "level": level,
                    "message": {
                        "text": format!("{} — Why: {}", f.message, f.why)
                    },
                    "locations": locations
                })
            })
            .collect();

        json!({
            "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
            "version": "2.1.0",
            "runs": [
                {
                    "tool": {
                        "driver": {
                            "name": "whygit",
                            "version": env!("CARGO_PKG_VERSION"),
                            "informationUri": "https://github.com/n44897162-eng/whygit"
                        }
                    },
                    "results": results
                }
            ]
        })
    }
}

/// Verdict returned by a pluggable semantic evaluator.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SemanticVerdict {
    pub pass: bool,
    pub reason: String,
}

/// Pluggable backend for `InvariantRule::Semantic` evaluation (LLM CLI, API proxy, or custom script).
pub trait SemanticEvaluator: Send + Sync {
    fn evaluate(
        &self,
        record: &IntentRecord,
        invariant: &Invariant,
        prompt: &str,
        file: &str,
        file_content: &str,
    ) -> Option<SemanticVerdict>;
}

/// Executes an external shell command configured via `WHYGIT_SEMANTIC_CMD`.
/// Sends JSON payload on stdin and expects `{"pass": bool, "reason": string}` on stdout.
#[derive(Debug, Clone)]
pub struct CommandSemanticEvaluator {
    program: String,
}

impl CommandSemanticEvaluator {
    pub fn from_env() -> Option<Self> {
        std::env::var("WHYGIT_SEMANTIC_CMD")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|program| Self { program })
    }
}

impl SemanticEvaluator for CommandSemanticEvaluator {
    fn evaluate(
        &self,
        record: &IntentRecord,
        invariant: &Invariant,
        prompt: &str,
        file: &str,
        file_content: &str,
    ) -> Option<SemanticVerdict> {
        let mut child = Command::new(&self.program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;

        let payload = json!({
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

/// Deterministic + pluggable semantic Intent Drift Detection Engine.
pub struct DriftEngine {
    registry: AnchorRegistry,
    semantic: Option<Box<dyn SemanticEvaluator>>,
    check_body_drift: bool,
}

impl DriftEngine {
    pub fn new(registry: AnchorRegistry) -> Self {
        let semantic =
            CommandSemanticEvaluator::from_env().map(|e| Box::new(e) as Box<dyn SemanticEvaluator>);
        Self {
            registry,
            semantic,
            check_body_drift: false,
        }
    }

    pub fn with_body_drift(mut self, enabled: bool) -> Self {
        self.check_body_drift = enabled;
        self
    }

    pub fn with_semantic(mut self, evaluator: Box<dyn SemanticEvaluator>) -> Self {
        self.semantic = Some(evaluator);
        self
    }

    pub fn registry(&self) -> &AnchorRegistry {
        &self.registry
    }

    /// Evaluate all active intent records against the repository on disk and optional changed files.
    pub fn check(
        &self,
        repo_root: &Path,
        records: &[IntentRecord],
        changed_files: Option<&[String]>,
    ) -> CheckReport {
        let normalized_changed: Vec<String> = changed_files
            .map(|fs| fs.iter().map(|p| normalize_rel_path(p)).collect())
            .unwrap_or_default();

        let mut checked_intents = 0usize;
        let mut checked_invariants = 0usize;
        let mut findings = Vec::new();

        for rec in records.iter().filter(|r| r.status == IntentStatus::Active) {
            checked_intents += 1;

            for anchor in &rec.anchors {
                let res = self.registry.verify_anchor(repo_root, anchor);
                match res.health {
                    AnchorHealth::FileMissing => {
                        findings.push(DriftFinding {
                            intent_id: rec.id.clone(),
                            intent_title: rec.title.clone(),
                            invariant_id: "ANCHOR".to_string(),
                            severity: Severity::Error,
                            file: Some(anchor.file.clone()),
                            symbol: anchor.symbol.clone(),
                            message: format!("Anchored file `{}` is missing", anchor.file),
                            why: rec.why.clone(),
                        });
                    }
                    AnchorHealth::SymbolMissing => {
                        findings.push(DriftFinding {
                            intent_id: rec.id.clone(),
                            intent_title: rec.title.clone(),
                            invariant_id: "ANCHOR".to_string(),
                            severity: Severity::Error,
                            file: Some(anchor.file.clone()),
                            symbol: anchor.symbol.clone(),
                            message: format!(
                                "Anchored symbol `{}` not found in `{}`",
                                anchor.symbol.as_deref().unwrap_or("<unknown>"),
                                anchor.file
                            ),
                            why: rec.why.clone(),
                        });
                    }
                    AnchorHealth::SymbolDrifted { candidates } => {
                        findings.push(DriftFinding {
                            intent_id: rec.id.clone(),
                            intent_title: rec.title.clone(),
                            invariant_id: "ANCHOR".to_string(),
                            severity: Severity::Error,
                            file: Some(anchor.file.clone()),
                            symbol: anchor.symbol.clone(),
                            message: format!(
                                "Anchored symbol `{}` drifted in `{}`; possible renamed candidate(s): {}",
                                anchor.symbol.as_deref().unwrap_or("<unknown>"),
                                anchor.file,
                                candidates.join(", ")
                            ),
                            why: rec.why.clone(),
                        });
                    }
                    AnchorHealth::Valid => {
                        if self.check_body_drift
                            && let (Some(expected_body_fp), Some(sym)) = (
                                anchor.body_fingerprint.as_deref(),
                                res.matched_symbol.as_ref(),
                            )
                            && let Ok(content) = fs::read_to_string(repo_root.join(&anchor.file))
                        {
                            let actual_body_fp = sym.body_fingerprint(&content);
                            if actual_body_fp != expected_body_fp {
                                findings.push(DriftFinding {
                                    intent_id: rec.id.clone(),
                                    intent_title: rec.title.clone(),
                                    invariant_id: "BODY-DRIFT".to_string(),
                                    severity: Severity::Warning,
                                    file: Some(anchor.file.clone()),
                                    symbol: anchor.symbol.clone(),
                                    message: format!(
                                        "Silent body drift detected in `{}::{}` (recorded {}, current {}); run `whygit reanchor --apply` after reviewing",
                                        anchor.file,
                                        anchor.symbol.as_deref().unwrap_or("*"),
                                        expected_body_fp,
                                        actual_body_fp
                                    ),
                                    why: rec.why.clone(),
                                });
                            }
                        }
                    }
                    AnchorHealth::UnsupportedLanguage => {}
                }
            }

            for inv in &rec.invariants {
                checked_invariants += 1;
                self.eval_invariant(
                    repo_root,
                    rec,
                    inv,
                    changed_files.is_some(),
                    &normalized_changed,
                    &mut findings,
                );
            }
        }

        CheckReport {
            checked_intents,
            checked_invariants,
            findings,
        }
    }

    fn eval_invariant(
        &self,
        repo_root: &Path,
        rec: &IntentRecord,
        inv: &Invariant,
        has_diff_context: bool,
        changed_files: &[String],
        findings: &mut Vec<DriftFinding>,
    ) {
        match &inv.rule {
            InvariantRule::AnchorMustExist => {
                if rec.anchors.is_empty() {
                    findings.push(DriftFinding {
                        intent_id: rec.id.clone(),
                        intent_title: rec.title.clone(),
                        invariant_id: inv.id.clone(),
                        severity: inv.severity,
                        file: None,
                        symbol: None,
                        message: format!(
                            "Invariant `{}` requires an anchor, but intent has no anchors",
                            inv.description
                        ),
                        why: rec.why.clone(),
                    });
                }
            }
            InvariantRule::ForbiddenPattern { pattern, scope } => match Regex::new(pattern) {
                Ok(re) => {
                    for anchor in &rec.anchors {
                        let abs = repo_root.join(&anchor.file);
                        if let Ok(content) = fs::read_to_string(&abs) {
                            let target_text =
                                self.resolve_scoped_text(repo_root, anchor, *scope, &content);
                            if re.is_match(&target_text) {
                                findings.push(DriftFinding {
                                    intent_id: rec.id.clone(),
                                    intent_title: rec.title.clone(),
                                    invariant_id: inv.id.clone(),
                                    severity: inv.severity,
                                    file: Some(anchor.file.clone()),
                                    symbol: anchor.symbol.clone(),
                                    message: format!(
                                        "Forbidden pattern `{pattern}` matched in `{}` ({:?} scope) ({})",
                                        anchor.file, scope, inv.description
                                    ),
                                    why: rec.why.clone(),
                                });
                            }
                        }
                    }
                }
                Err(err) => {
                    findings.push(DriftFinding {
                        intent_id: rec.id.clone(),
                        intent_title: rec.title.clone(),
                        invariant_id: inv.id.clone(),
                        severity: Severity::Warning,
                        file: None,
                        symbol: None,
                        message: format!("Invalid regex `{pattern}`: {err}"),
                        why: rec.why.clone(),
                    });
                }
            },
            InvariantRule::RequiredPattern { pattern, scope } => match Regex::new(pattern) {
                Ok(re) => {
                    for anchor in &rec.anchors {
                        let abs = repo_root.join(&anchor.file);
                        if let Ok(content) = fs::read_to_string(&abs) {
                            let target_text =
                                self.resolve_scoped_text(repo_root, anchor, *scope, &content);
                            if !re.is_match(&target_text) {
                                findings.push(DriftFinding {
                                    intent_id: rec.id.clone(),
                                    intent_title: rec.title.clone(),
                                    invariant_id: inv.id.clone(),
                                    severity: inv.severity,
                                    file: Some(anchor.file.clone()),
                                    symbol: anchor.symbol.clone(),
                                    message: format!(
                                        "Required pattern `{pattern}` missing in `{}` ({:?} scope) ({})",
                                        anchor.file, scope, inv.description
                                    ),
                                    why: rec.why.clone(),
                                });
                            }
                        }
                    }
                }
                Err(err) => {
                    findings.push(DriftFinding {
                        intent_id: rec.id.clone(),
                        intent_title: rec.title.clone(),
                        invariant_id: inv.id.clone(),
                        severity: Severity::Warning,
                        file: None,
                        symbol: None,
                        message: format!("Invalid regex `{pattern}`: {err}"),
                        why: rec.why.clone(),
                    });
                }
            },
            InvariantRule::RequireReviewOnTouch => {
                if !has_diff_context {
                    return;
                }
                let intent_file = format!(".intent/records/{}.toml", rec.id);
                let intent_updated = changed_files.iter().any(|f| f == &intent_file);
                if intent_updated {
                    return;
                }
                for anchor in &rec.anchors {
                    let norm_anchor = normalize_rel_path(&anchor.file);
                    if changed_files.iter().any(|f| f == &norm_anchor) {
                        findings.push(DriftFinding {
                            intent_id: rec.id.clone(),
                            intent_title: rec.title.clone(),
                            invariant_id: inv.id.clone(),
                            severity: inv.severity,
                            file: Some(anchor.file.clone()),
                            symbol: anchor.symbol.clone(),
                            message: format!(
                                "Guarded file `{}` was modified without updating `{intent_file}` ({})",
                                anchor.file, inv.description
                            ),
                            why: rec.why.clone(),
                        });
                    }
                }
            }
            InvariantRule::Semantic { prompt } => {
                if !has_diff_context && self.semantic.is_none() {
                    return;
                }
                for anchor in &rec.anchors {
                    let norm_anchor = normalize_rel_path(&anchor.file);
                    if has_diff_context && !changed_files.iter().any(|f| f == &norm_anchor) {
                        continue;
                    }
                    let abs = repo_root.join(&anchor.file);
                    if let (Some(eval), Ok(content)) = (&self.semantic, fs::read_to_string(&abs)) {
                        if let Some(verdict) =
                            eval.evaluate(rec, inv, prompt, &anchor.file, &content)
                            && !verdict.pass
                        {
                            findings.push(DriftFinding {
                                intent_id: rec.id.clone(),
                                intent_title: rec.title.clone(),
                                invariant_id: inv.id.clone(),
                                severity: inv.severity,
                                file: Some(anchor.file.clone()),
                                symbol: anchor.symbol.clone(),
                                message: format!(
                                    "Semantic invariant failed on `{}`: {}",
                                    anchor.file, verdict.reason
                                ),
                                why: rec.why.clone(),
                            });
                        }
                    } else if has_diff_context {
                        findings.push(DriftFinding {
                            intent_id: rec.id.clone(),
                            intent_title: rec.title.clone(),
                            invariant_id: inv.id.clone(),
                            severity: Severity::Info,
                            file: Some(anchor.file.clone()),
                            symbol: anchor.symbol.clone(),
                            message: format!(
                                "Semantic check requested for `{}`: {prompt}",
                                anchor.file
                            ),
                            why: rec.why.clone(),
                        });
                    }
                }
            }
        }
    }

    fn resolve_scoped_text(
        &self,
        repo_root: &Path,
        anchor: &whygit_core::SymbolAnchor,
        scope: PatternScope,
        full_content: &str,
    ) -> String {
        if scope == PatternScope::Symbol && anchor.symbol.is_some() {
            let check = self.registry.verify_anchor(repo_root, anchor);
            if let Some(sym) = check.matched_symbol {
                return sym.slice_source(full_content);
            }
        }
        full_content.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    use whygit_core::SymbolAnchor;

    #[test]
    fn symbol_scope_ignores_sibling_test_unwrap() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("whygit-scope-{nanos}"));
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("src/pay.rs"),
            r#"pub fn settle(x: Option<i32>) -> i32 {
    x.unwrap_or(0)
}

fn test_helper() {
    let _ = Some(1).unwrap();
}
"#,
        )
        .unwrap();

        let rec = IntentRecord {
            id: "INT-0001".to_string(),
            title: "No unwrap in settle".to_string(),
            status: IntentStatus::Active,
            created_at: "2026-12-29T12:00:00Z".to_string(),
            updated_at: "2026-12-29T12:00:00Z".to_string(),
            author: "tester".to_string(),
            tags: vec![],
            why: "Production path must not panic".to_string(),
            context: String::new(),
            anchors: vec![SymbolAnchor {
                file: "src/pay.rs".to_string(),
                symbol: Some("settle".to_string()),
                kind: Some("function".to_string()),
                fingerprint: None,
                body_fingerprint: None,
            }],
            invariants: vec![Invariant {
                id: "INV-01".to_string(),
                description: "No .unwrap() in settle".to_string(),
                severity: Severity::Error,
                rule: InvariantRule::ForbiddenPattern {
                    pattern: r"\.unwrap\(\)".to_string(),
                    scope: PatternScope::Symbol,
                },
            }],
            decisions: vec![],
            supersedes: vec![],
            commits: vec![],
        };

        let engine = DriftEngine::new(AnchorRegistry::default());
        let ok_rep = engine.check(&dir, std::slice::from_ref(&rec), None);
        assert!(
            !ok_rep.has_errors(),
            "symbol scope should ignore sibling test_helper unwrap"
        );

        fs::write(
            dir.join("src/pay.rs"),
            r#"pub fn settle(x: Option<i32>) -> i32 {
    x.unwrap()
}

fn test_helper() {
    let _ = Some(1).unwrap();
}
"#,
        )
        .unwrap();
        let fail_rep = engine.check(&dir, std::slice::from_ref(&rec), None);
        assert!(
            fail_rep.has_errors(),
            "symbol scope must catch unwrap inside settle"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn report_renders_markdown_and_sarif() {
        let rep = CheckReport {
            checked_intents: 2,
            checked_invariants: 3,
            findings: vec![DriftFinding {
                intent_id: "INT-0001".to_string(),
                intent_title: "Guard billing".to_string(),
                invariant_id: "INV-01".to_string(),
                severity: Severity::Error,
                file: Some("src/billing.rs".to_string()),
                symbol: Some("charge".to_string()),
                message: "Missing idempotency guard".to_string(),
                why: "Prevent double charges".to_string(),
            }],
        };
        let md = rep.to_markdown();
        assert!(md.contains("whygit Intent Check: FAIL"));
        assert!(md.contains("`INT-0001`"));

        let sarif = rep.to_sarif_json();
        assert_eq!(sarif["version"], "2.1.0");
        assert_eq!(sarif["runs"][0]["results"][0]["ruleId"], "INT-0001/INV-01");
    }
}
