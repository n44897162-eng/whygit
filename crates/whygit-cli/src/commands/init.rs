use std::path::PathBuf;
use std::process::ExitCode;

use whygit_core::{
    IntentRecord, IntentStatus, IntentStore, Invariant, InvariantRule, Severity, SymbolAnchor,
    now_utc_iso8601,
};
use whygit_git::GitRepo;

use super::resolve_repo_root;

pub(crate) fn cmd_init(repo: Option<PathBuf>) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, false)?;
    let store = IntentStore::new(&root);
    store.init().map_err(|e| e.to_string())?;
    println!(
        "Initialized whygit ledger in {}",
        store.intent_dir().display()
    );
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn cmd_bootstrap(
    repo: Option<PathBuf>,
    limit: usize,
    dry_run: bool,
) -> Result<ExitCode, String> {
    let root = resolve_repo_root(repo, false)?;
    let store = IntentStore::new(&root);
    let git = GitRepo::open(&root);
    let commits = git.recent_commits(limit).map_err(|e| e.to_string())?;
    const SIGNALS: &[&str] = &[
        "fix",
        "security",
        "prevent",
        "avoid",
        "never",
        "must",
        "because",
        "invariant",
        "idempotent",
        "workaround",
        "race",
        "deadlock",
        "regression",
        "cve",
        "incident",
        "guard",
        "compat",
    ];

    let existing_commits: Vec<String> = if store.is_initialized() {
        store
            .list_records()
            .unwrap_or_default()
            .into_iter()
            .flat_map(|r| r.commits)
            .collect()
    } else {
        vec![]
    };

    const NOISE_SUBJECTS: &[&str] = &[
        "typo",
        "grammar",
        "spelling",
        "docs:",
        "docs(",
        "chore: release",
        "bump version",
        "changelog",
        "readme",
        "formatting",
    ];
    let is_doc_only = |f: &str| {
        let lower = f.to_ascii_lowercase();
        lower.starts_with(".intent/")
            || lower.ends_with(".md")
            || lower.ends_with(".txt")
            || lower.ends_with(".rst")
            || lower.ends_with(".adoc")
    };

    let mut candidates = Vec::new();
    for mut c in commits {
        if existing_commits.iter().any(|s| s == &c.sha) {
            continue;
        }
        let code_files: Vec<String> = c.files.into_iter().filter(|f| !is_doc_only(f)).collect();
        if code_files.is_empty() {
            continue;
        }
        let subj_lower = c.subject.to_ascii_lowercase();
        if NOISE_SUBJECTS.iter().any(|n| subj_lower.contains(n)) {
            continue;
        }
        let combined = format!("{} {}", c.subject, c.body).to_ascii_lowercase();
        if SIGNALS.iter().any(|kw| combined.contains(kw)) {
            c.files = code_files;
            candidates.push(c);
        }
    }

    if candidates.is_empty() {
        println!("No new high-signal rationale commits found in the last {limit} commits.");
        return Ok(ExitCode::SUCCESS);
    }

    if dry_run {
        println!(
            "Found {} candidate intent(s) from Git history (dry-run):",
            candidates.len()
        );
        for c in &candidates {
            let short = &c.sha[..c.sha.len().min(8)];
            println!("  - [{short}] {} (files: {})", c.subject, c.files.len());
        }
        return Ok(ExitCode::SUCCESS);
    }

    if !store.is_initialized() {
        store.init().map_err(|e| e.to_string())?;
    }
    let now = now_utc_iso8601();
    let mut created = 0usize;
    for c in candidates {
        let id = store.next_id().map_err(|e| e.to_string())?;
        let why = if c.body.is_empty() {
            format!(
                "Mined from commit {}: {}",
                &c.sha[..c.sha.len().min(8)],
                c.subject
            )
        } else {
            c.body.clone()
        };
        let anchors: Vec<SymbolAnchor> = c
            .files
            .into_iter()
            .filter(|f| !f.starts_with(".intent/"))
            .take(5)
            .map(|file| SymbolAnchor {
                file,
                symbol: None,
                kind: None,
                fingerprint: None,
                body_fingerprint: None,
            })
            .collect();
        let record = IntentRecord {
            id: id.clone(),
            title: c.subject,
            status: IntentStatus::Draft,
            created_at: now.clone(),
            updated_at: now.clone(),
            author: if c.author.is_empty() {
                "git-bootstrap".to_string()
            } else {
                c.author
            },
            tags: vec!["bootstrapped".to_string()],
            why,
            context: format!("Bootstrapped from Git commit {} ({})", c.sha, c.date_iso),
            anchors,
            invariants: vec![Invariant {
                id: "INV-01".to_string(),
                description: "Review bootstrapped intent before activating".to_string(),
                severity: Severity::Warning,
                rule: InvariantRule::RequireReviewOnTouch,
            }],
            decisions: vec![],
            supersedes: vec![],
            commits: vec![c.sha],
        };
        let path = store.save_record(&record).map_err(|e| e.to_string())?;
        println!("Drafted {id} -> {}", path.display());
        created += 1;
    }
    println!(
        "Bootstrapped {created} draft intent record(s). Review and switch status to `active`."
    );
    Ok(ExitCode::SUCCESS)
}
