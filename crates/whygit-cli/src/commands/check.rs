use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use whygit_anchor::{AnchorHealth, AnchorRegistry};
use whygit_check::DriftEngine;
use whygit_core::{IntentRecord, IntentStatus, IntentStore, lint_records};
use whygit_git::GitRepo;

use crate::CheckFormat;

use super::{default_registry, resolve_repo_root};

pub(crate) fn cmd_check(
    repo: Option<PathBuf>,
    diff: bool,
    staged: bool,
    json: bool,
    check_body: bool,
    format: CheckFormat,
) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let records = store.list_records().map_err(|e| e.to_string())?;
    let changed = if diff || staged {
        let git = GitRepo::open(&root);
        Some(git.changed_files(staged).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let engine = DriftEngine::new(default_registry()).with_body_drift(check_body);
    let report = engine.check(&root, &records, changed.as_deref());

    let effective_format = if json { CheckFormat::Json } else { format };
    match effective_format {
        CheckFormat::Json => {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
            );
        }
        CheckFormat::Markdown => {
            print!("{}", report.to_markdown());
        }
        CheckFormat::Sarif => {
            println!(
                "{}",
                serde_json::to_string_pretty(&report.to_sarif_json()).map_err(|e| e.to_string())?
            );
        }
        CheckFormat::Text => {
            if report.findings.is_empty() {
                println!(
                    "OK: checked {} active intent(s) and {} invariant(s) — 0 drift findings.",
                    report.checked_intents, report.checked_invariants
                );
            } else {
                for f in &report.findings {
                    println!(
                        "[{}] {} ({}): {}",
                        f.severity, f.intent_id, f.invariant_id, f.message
                    );
                    println!("    Why: {}", f.why);
                }
                println!(
                    "Summary: {} error(s), {} warning(s) across {} intent(s).",
                    report.error_count(),
                    report.warning_count(),
                    report.checked_intents
                );
            }
        }
    }

    if report.has_errors() {
        Ok(ExitCode::from(1))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

pub(crate) fn cmd_anchor(file: PathBuf, json: bool) -> Result<ExitCode, String> {
    let registry = default_registry();
    let symbols = registry
        .extract_file(&file)
        .ok_or_else(|| format!("No symbol extractor available for {}", file.display()))?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&symbols).map_err(|e| e.to_string())?
        );
    } else {
        for sym in symbols {
            println!(
                "{:?} {} (L{}-L{}) [{}] {}",
                sym.kind,
                sym.name,
                sym.start_line,
                sym.end_line,
                sym.fingerprint(),
                sym.signature
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn cmd_status(repo: Option<PathBuf>) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let registry = default_registry();
    let records = store.list_records().map_err(|e| e.to_string())?;
    let active = records
        .iter()
        .filter(|r| r.status == IntentStatus::Active)
        .count();
    let draft = records
        .iter()
        .filter(|r| r.status == IntentStatus::Draft)
        .count();
    let superseded = records
        .iter()
        .filter(|r| r.status == IntentStatus::Superseded)
        .count();
    let deprecated = records
        .iter()
        .filter(|r| r.status == IntentStatus::Deprecated)
        .count();
    let total_invariants: usize = records
        .iter()
        .filter(|r| r.status == IntentStatus::Active)
        .map(|r| r.invariants.len())
        .sum();
    let total_decisions: usize = records.iter().map(|r| r.decisions.len()).sum();
    let mut valid_anchors = 0usize;
    let mut broken_anchors = 0usize;
    for rec in records.iter().filter(|r| r.status == IntentStatus::Active) {
        for a in &rec.anchors {
            match registry.verify_anchor(&root, a).health {
                AnchorHealth::Valid | AnchorHealth::UnsupportedLanguage => valid_anchors += 1,
                _ => broken_anchors += 1,
            }
        }
    }
    let hook_installed = root.join(".git/hooks/pre-commit").is_file();
    println!("whygit status — {}", root.display());
    println!(
        "  Intents   : {} total ({active} active, {draft} draft, {superseded} superseded, {deprecated} deprecated)",
        records.len()
    );
    println!("  Invariants: {total_invariants} active | Decisions recorded: {total_decisions}");
    println!("  Anchors   : {valid_anchors} healthy, {broken_anchors} broken/drifted");
    println!(
        "  Git hook  : {}",
        if hook_installed {
            "installed"
        } else {
            "not installed (run `whygit hook install`)"
        }
    );
    println!("  Backend   : {}", AnchorRegistry::backend_name());
    println!(
        "  Languages : {}",
        registry.supported_extensions().join(", ")
    );
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn cmd_lint(repo: Option<PathBuf>, json: bool) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let records = store.list_records().map_err(|e| e.to_string())?;
    let report = lint_records(&records);
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
        );
    } else if report.findings.is_empty() {
        println!(
            "OK: linted {} intent record(s) — 0 DAG, schema, or conflict issues.",
            report.checked_records
        );
    } else {
        for f in &report.findings {
            println!(
                "[{}] {} ({}): {}",
                f.severity, f.record_id, f.code, f.message
            );
        }
    }
    Ok(if report.has_errors() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

pub(crate) fn cmd_diff(repo: Option<PathBuf>, base: String) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let git = GitRepo::open(&root);
    let current_list = store.list_records().map_err(|e| e.to_string())?;
    let current: BTreeMap<String, IntentRecord> = current_list
        .into_iter()
        .map(|r| (r.id.clone(), r))
        .collect();

    let mut baseline: BTreeMap<String, IntentRecord> = BTreeMap::new();
    for rel in git
        .list_tree_files(&base, ".intent/records")
        .unwrap_or_default()
    {
        if rel.ends_with(".toml")
            && let Some(raw) = git.show_file_at(&base, &rel)
            && let Ok(rec) = toml::from_str::<IntentRecord>(&raw)
        {
            baseline.insert(rec.id.clone(), rec);
        }
    }

    let mut changes = 0usize;
    for (id, cur) in &current {
        match baseline.get(id) {
            None => {
                println!(
                    "+ {id} [{}] {} (anchors: {}, invariants: {})",
                    cur.status,
                    cur.title,
                    cur.anchors.len(),
                    cur.invariants.len()
                );
                changes += 1;
            }
            Some(old) if old != cur => {
                println!("~ {id} [{} -> {}] {}", old.status, cur.status, cur.title);
                if old.why != cur.why {
                    println!("    why changed");
                }
                if old.invariants.len() != cur.invariants.len() {
                    println!(
                        "    invariants: {} -> {}",
                        old.invariants.len(),
                        cur.invariants.len()
                    );
                }
                changes += 1;
            }
            _ => {}
        }
    }
    for (id, old) in &baseline {
        if !current.contains_key(id) {
            println!("- {id} [{}] {}", old.status, old.title);
            changes += 1;
        }
    }
    if changes == 0 {
        println!("No intent changes relative to `{base}`.");
    }
    Ok(ExitCode::SUCCESS)
}
