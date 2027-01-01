use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use whygit_check::DriftEngine;
use whygit_core::{
    IntentRecord, IntentStatus, Invariant, InvariantRule, PatternScope, Severity, SymbolAnchor,
};

use super::default_registry;

#[derive(Debug, Deserialize)]
struct BenchCaseInput {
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

#[derive(Debug, Default, Serialize)]
struct BenchMetrics {
    total: usize,
    tp: usize,
    fp: usize,
    tn: usize,
    fn_: usize,
    baseline_failures: usize,
}

impl BenchMetrics {
    fn precision(&self) -> f64 {
        if self.tp + self.fp == 0 {
            1.0
        } else {
            self.tp as f64 / (self.tp + self.fp) as f64
        }
    }
    fn recall(&self) -> f64 {
        if self.tp + self.fn_ == 0 {
            1.0
        } else {
            self.tp as f64 / (self.tp + self.fn_) as f64
        }
    }
    fn f1(&self) -> f64 {
        let p = self.precision();
        let r = self.recall();
        if p + r == 0.0 {
            0.0
        } else {
            2.0 * p * r / (p + r)
        }
    }
    fn accuracy(&self) -> f64 {
        if self.total == 0 {
            1.0
        } else {
            (self.tp + self.tn) as f64 / self.total as f64
        }
    }
}

pub(crate) fn cmd_bench(dir: &Path, as_json: bool, as_markdown: bool) -> Result<ExitCode, String> {
    let mut json_files: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("failed to read {}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| {
            p.extension().and_then(|s| s.to_str()) == Some("json")
                && p.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n.starts_with("cases"))
        })
        .collect();
    json_files.sort();
    if json_files.is_empty() {
        return Err(format!("no cases*.json files found in {}", dir.display()));
    }

    let mut cases: Vec<BenchCaseInput> = Vec::new();
    for path in &json_files {
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut parsed: Vec<BenchCaseInput> = serde_json::from_str(&raw)
            .map_err(|e| format!("invalid JSON in {}: {e}", path.display()))?;
        cases.append(&mut parsed);
    }

    let engine = DriftEngine::new(default_registry());
    let mut overall = BenchMetrics::default();
    let mut by_lang: BTreeMap<String, BenchMetrics> = BTreeMap::new();
    let mut mismatches = Vec::new();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let scratch_root = std::env::temp_dir().join(format!("whygit-cli-bench-{nanos}"));

    for case in &cases {
        let case_dir = scratch_root.join(&case.id);
        let file_path = case_dir.join(&case.anchor_file);
        if let Some(parent) = file_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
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
            other => return Err(format!("unsupported rule `{other}` in {}", case.id)),
        };

        let record = IntentRecord {
            id: "INT-0001".to_string(),
            title: case.title.clone(),
            status: IntentStatus::Active,
            created_at: "2026-12-29T10:00:00Z".to_string(),
            updated_at: "2026-12-29T10:00:00Z".to_string(),
            author: "bench".to_string(),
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

        let lang_m = by_lang.entry(case.language.clone()).or_default();
        overall.total += 1;
        lang_m.total += 1;

        fs::write(&file_path, &case.before_code).map_err(|e| e.to_string())?;
        if engine
            .check(&case_dir, std::slice::from_ref(&record), None)
            .has_errors()
        {
            overall.baseline_failures += 1;
            lang_m.baseline_failures += 1;
            mismatches.push(format!("{} ({}) baseline failed", case.id, case.language));
        }

        fs::write(&file_path, &case.after_code).map_err(|e| e.to_string())?;
        let detected = engine
            .check(&case_dir, std::slice::from_ref(&record), None)
            .has_errors();
        match (case.expected_drift, detected) {
            (true, true) => {
                overall.tp += 1;
                lang_m.tp += 1;
            }
            (false, true) => {
                overall.fp += 1;
                lang_m.fp += 1;
                mismatches.push(format!("{} ({}) false positive", case.id, case.language));
            }
            (false, false) => {
                overall.tn += 1;
                lang_m.tn += 1;
            }
            (true, false) => {
                overall.fn_ += 1;
                lang_m.fn_ += 1;
                mismatches.push(format!("{} ({}) false negative", case.id, case.language));
            }
        }
    }

    let _ = fs::remove_dir_all(&scratch_root);

    if as_json {
        let payload = serde_json::json!({
            "files": json_files.len(),
            "overall": overall,
            "precision": overall.precision(),
            "recall": overall.recall(),
            "f1": overall.f1(),
            "accuracy": overall.accuracy(),
            "by_language": by_lang,
            "mismatches": mismatches,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?
        );
    } else if as_markdown {
        println!("### whygit Intent-Drift Benchmark Results\n");
        println!("| Language | Cases | TP | FP | TN | FN | Precision | Recall | F1 | Accuracy |");
        println!("| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
        for (lang, m) in &by_lang {
            println!(
                "| `{lang}` | {} | {} | {} | {} | {} | {:.2} | {:.2} | {:.2} | {:.2} |",
                m.total,
                m.tp,
                m.fp,
                m.tn,
                m.fn_,
                m.precision(),
                m.recall(),
                m.f1(),
                m.accuracy()
            );
        }
        println!(
            "| **Total** | **{}** | **{}** | **{}** | **{}** | **{}** | **{:.2}** | **{:.2}** | **{:.2}** | **{:.2}** |",
            overall.total,
            overall.tp,
            overall.fp,
            overall.tn,
            overall.fn_,
            overall.precision(),
            overall.recall(),
            overall.f1(),
            overall.accuracy()
        );
    } else {
        println!(
            "whygit bench: {} cases across {} languages (TP={} FP={} TN={} FN={}) — Precision {:.2} | Recall {:.2} | F1 {:.2} | Accuracy {:.2}",
            overall.total,
            by_lang.len(),
            overall.tp,
            overall.fp,
            overall.tn,
            overall.fn_,
            overall.precision(),
            overall.recall(),
            overall.f1(),
            overall.accuracy()
        );
        for m in &mismatches {
            println!("  MISMATCH: {m}");
        }
    }

    Ok(if mismatches.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}
