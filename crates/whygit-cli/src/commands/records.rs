use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use whygit_core::{
    IntentQuery, IntentRecord, IntentStatus, IntentStore, Invariant, InvariantRule, PatternScope,
    Severity, SymbolAnchor, filter_records, normalize_rel_path, now_utc_iso8601,
};
use whygit_git::GitRepo;

use crate::CliScope;

use super::{default_registry, resolve_repo_root};

pub(crate) struct AddArgs {
    pub(crate) title: String,
    pub(crate) why: String,
    pub(crate) context: String,
    pub(crate) file: Option<String>,
    pub(crate) symbol: Option<String>,
    pub(crate) tags: Vec<String>,
    pub(crate) invariant: Option<String>,
    pub(crate) required_pattern: Option<String>,
    pub(crate) forbidden_pattern: Option<String>,
    pub(crate) scope: CliScope,
    pub(crate) require_review: bool,
}

pub(crate) fn cmd_add(repo: Option<PathBuf>, args: AddArgs) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let git = GitRepo::open(&root);
    let registry = default_registry();
    let id = store.next_id().map_err(|e| e.to_string())?;
    let now = now_utc_iso8601();

    let anchors = match args.file {
        Some(f) => {
            let rel = normalize_rel_path(&f);
            let mut anchor = SymbolAnchor {
                file: rel,
                symbol: args.symbol,
                kind: None,
                fingerprint: None,
                body_fingerprint: None,
            };
            let check = registry.verify_anchor(&root, &anchor);
            if let Some(matched) = check.matched_symbol {
                anchor.fingerprint = Some(matched.fingerprint());
                if let Ok(content) = fs::read_to_string(root.join(&anchor.file)) {
                    anchor.body_fingerprint = Some(matched.body_fingerprint(&content));
                }
                anchor.kind = Some(format!("{:?}", matched.kind).to_ascii_lowercase());
            }
            vec![anchor]
        }
        None => vec![],
    };

    let mut invariants = Vec::new();
    let desc = args
        .invariant
        .unwrap_or_else(|| "Guard recorded engineering intent".to_string());

    let rule_scope: PatternScope = args.scope.into();
    if let Some(pat) = args.required_pattern {
        invariants.push(Invariant {
            id: format!("INV-{:02}", invariants.len() + 1),
            description: desc.clone(),
            severity: Severity::Error,
            rule: InvariantRule::RequiredPattern {
                pattern: pat,
                scope: rule_scope,
            },
        });
    }
    if let Some(pat) = args.forbidden_pattern {
        invariants.push(Invariant {
            id: format!("INV-{:02}", invariants.len() + 1),
            description: desc.clone(),
            severity: Severity::Error,
            rule: InvariantRule::ForbiddenPattern {
                pattern: pat,
                scope: rule_scope,
            },
        });
    }
    if args.require_review {
        invariants.push(Invariant {
            id: format!("INV-{:02}", invariants.len() + 1),
            description: desc,
            severity: Severity::Warning,
            rule: InvariantRule::RequireReviewOnTouch,
        });
    }

    let record = IntentRecord {
        id: id.clone(),
        title: args.title,
        status: IntentStatus::Active,
        created_at: now.clone(),
        updated_at: now,
        author: git.user_name().unwrap_or_else(|| "unknown".to_string()),
        tags: args.tags,
        why: args.why,
        context: args.context,
        anchors,
        invariants,
        decisions: vec![],
        supersedes: vec![],
        commits: git.head_commit().into_iter().collect(),
    };

    let path = store.save_record(&record).map_err(|e| e.to_string())?;
    println!("Created {id} at {}", path.display());
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn cmd_list(
    repo: Option<PathBuf>,
    tag: Option<String>,
    json: bool,
) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let records = store.list_records().map_err(|e| e.to_string())?;
    let matches = filter_records(
        &records,
        &IntentQuery {
            tag,
            ..Default::default()
        },
    );
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&matches).map_err(|e| e.to_string())?
        );
    } else if matches.is_empty() {
        println!("No intent records found.");
    } else {
        for rec in matches {
            println!(
                "{} [{}] {} (anchors: {}, invariants: {})",
                rec.id,
                rec.status,
                rec.title,
                rec.anchors.len(),
                rec.invariants.len()
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn cmd_show(repo: Option<PathBuf>, id: String, json: bool) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let rec = store.load_record(&id).map_err(|e| e.to_string())?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&rec).map_err(|e| e.to_string())?
        );
    } else {
        println!("{} — {} [{}]", rec.id, rec.title, rec.status);
        println!("Author: {} | Updated: {}", rec.author, rec.updated_at);
        println!("Why: {}", rec.why);
        if !rec.context.is_empty() {
            println!("Context: {}", rec.context);
        }
        if !rec.anchors.is_empty() {
            println!("Anchors:");
            for a in &rec.anchors {
                match &a.symbol {
                    Some(sym) => println!("  - {}::{}", a.file, sym),
                    None => println!("  - {}", a.file),
                }
            }
        }
        if !rec.invariants.is_empty() {
            println!("Invariants:");
            for inv in &rec.invariants {
                println!("  - {} [{}]: {}", inv.id, inv.severity, inv.description);
            }
        }
        if !rec.decisions.is_empty() {
            println!("Decisions:");
            for d in &rec.decisions {
                println!(
                    "  - Chose `{}` over `{}`: {}",
                    d.chosen, d.rejected, d.rationale
                );
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn cmd_blame(
    repo: Option<PathBuf>,
    file: String,
    symbol: Option<String>,
    json: bool,
) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let records = store.list_records().map_err(|e| e.to_string())?;
    let matches = filter_records(
        &records,
        &IntentQuery {
            file: Some(file.clone()),
            symbol,
            status: Some(IntentStatus::Active),
            ..Default::default()
        },
    );
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&matches).map_err(|e| e.to_string())?
        );
    } else if matches.is_empty() {
        println!("No active intents anchored to `{file}`.");
    } else {
        for rec in matches {
            println!("{} — {}", rec.id, rec.title);
            println!("  Why: {}", rec.why);
            for inv in &rec.invariants {
                println!("  Invariant [{}]: {}", inv.severity, inv.description);
            }
            for d in &rec.decisions {
                println!("  Rejected `{}`: {}", d.rejected, d.rationale);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn cmd_activate(repo: Option<PathBuf>, id: String) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let rec = store.activate_record(&id).map_err(|e| e.to_string())?;
    println!("Activated {} ({})", rec.id, rec.title);
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn cmd_deprecate(
    repo: Option<PathBuf>,
    id: String,
    reason: String,
) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let rec = store
        .deprecate_record(&id, &reason)
        .map_err(|e| e.to_string())?;
    println!("Deprecated {} ({})", rec.id, rec.title);
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn cmd_supersede(
    repo: Option<PathBuf>,
    old_id: String,
    by: String,
) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let (old_r, new_r) = store
        .supersede_record(&old_id, &by)
        .map_err(|e| e.to_string())?;
    println!("Marked {} as superseded by {}", old_r.id, new_r.id);
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn cmd_history(
    repo: Option<PathBuf>,
    id: String,
    limit: usize,
) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, true)?;
    let store = IntentStore::new(&root);
    let rec = store.load_record(&id).map_err(|e| e.to_string())?;
    let git = GitRepo::open(&root);
    let rel = format!(".intent/records/{id}.toml");
    let commits = git.file_history(&rel, limit).unwrap_or_default();
    println!("{} — {} [{}]", rec.id, rec.title, rec.status);
    if commits.is_empty() {
        println!("  No Git commits found yet for `{rel}` (uncommitted record).");
    } else {
        for c in commits {
            let short = &c.sha[..c.sha.len().min(8)];
            println!("  [{short}] {} ({}, {})", c.subject, c.author, c.date_iso);
        }
    }
    if !rec.commits.is_empty() {
        println!("  Linked code commits: {}", rec.commits.join(", "));
    }
    Ok(ExitCode::SUCCESS)
}
