use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::{Parser, Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};
use whygit_anchor::{AnchorHealth, AnchorRegistry};
use whygit_check::DriftEngine;
use whygit_core::{
    IntentQuery, IntentRecord, IntentStatus, IntentStore, Invariant, InvariantRule, PatternScope,
    Severity, SymbolAnchor, filter_records, lint_records, normalize_rel_path, now_utc_iso8601,
};
use whygit_git::GitRepo;
use whygit_mcp::McpServer;

#[derive(Parser)]
#[command(
    name = "whygit",
    version,
    about = "Intent-Native Version Control: track WHY code exists and guard against AI drift"
)]
struct Cli {
    /// Repository root directory (defaults to current directory or nearest .intent ancestor).
    #[arg(long, global = true)]
    repo: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CheckFormat {
    Text,
    Json,
    Markdown,
    Sarif,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliScope {
    File,
    Symbol,
}

impl From<CliScope> for PatternScope {
    fn from(s: CliScope) -> Self {
        match s {
            CliScope::File => PatternScope::File,
            CliScope::Symbol => PatternScope::Symbol,
        }
    }
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize `.intent/` ledger in the repository.
    Init,

    /// Record a new engineering intent with optional anchors and invariants.
    Add {
        #[arg(long)]
        title: String,
        #[arg(long)]
        why: String,
        #[arg(long, default_value = "")]
        context: String,
        #[arg(long)]
        file: Option<String>,
        #[arg(long)]
        symbol: Option<String>,
        #[arg(long = "tag")]
        tags: Vec<String>,
        #[arg(long)]
        invariant: Option<String>,
        #[arg(long)]
        required_pattern: Option<String>,
        #[arg(long)]
        forbidden_pattern: Option<String>,
        #[arg(long, value_enum, default_value = "file")]
        scope: CliScope,
        #[arg(long)]
        require_review: bool,
    },

    /// List recorded intents.
    List {
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        json: bool,
    },

    /// Show full details of a specific intent record.
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },

    /// Show why a file or symbol exists (active intents, invariants, and decisions).
    Blame {
        file: String,
        #[arg(long)]
        symbol: Option<String>,
        #[arg(long)]
        json: bool,
    },

    /// Validate all active intents and invariants against code and optional Git diff.
    Check {
        #[arg(long)]
        diff: bool,
        #[arg(long)]
        staged: bool,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        check_body: bool,
        #[arg(long, value_enum, default_value = "text")]
        format: CheckFormat,
    },

    /// Inspect extracted code symbols and structural fingerprints for a source file.
    Anchor {
        file: PathBuf,
        #[arg(long)]
        json: bool,
    },

    /// Mine Git commit history for high-signal rationale commits and draft `.intent/` records.
    Bootstrap {
        /// Maximum number of recent Git commits to inspect.
        #[arg(long, default_value_t = 50)]
        limit: usize,
        /// Print candidate intents without writing files to `.intent/records/`.
        #[arg(long)]
        dry_run: bool,
    },

    /// Export a self-contained interactive HTML Intent-Code Evolution Graph.
    Graph {
        /// Output HTML file path.
        #[arg(long, default_value = "whygit-graph.html")]
        out: PathBuf,
    },

    /// Transition a draft intent record to `active`.
    Activate { id: String },

    /// Retire an active intent record as `deprecated`.
    Deprecate {
        id: String,
        #[arg(long, default_value = "")]
        reason: String,
    },

    /// Mark an active intent record as `superseded` by a newer active intent.
    Supersede {
        old_id: String,
        #[arg(long)]
        by: String,
    },

    /// Audit anchor health, refresh fingerprints, and optionally auto-heal unambiguous renames.
    Reanchor {
        /// Persist refreshed fingerprints and unambiguous rename updates back into `.intent/records/`.
        #[arg(long)]
        apply: bool,
    },

    /// Display a repository-wide whygit health and coverage dashboard.
    Status,

    /// Lint `.intent/records/` for schema errors, DAG supersession cycles, and conflicting invariants.
    Lint {
        #[arg(long)]
        json: bool,
    },

    /// Show Git commit history for a specific intent record.
    History {
        id: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },

    /// Show a semantic diff of `.intent/records/` between a Git revision (default HEAD) and working tree.
    Diff {
        #[arg(default_value = "HEAD")]
        base: String,
    },

    /// Run a reproducible Intent-Drift Benchmark directory (`cases*.json`) and report metrics.
    Bench {
        /// Directory containing `cases*.json` benchmark files.
        dir: PathBuf,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        markdown: bool,
    },

    /// Manage Git hooks for automatic intent checks.
    Hook {
        #[command(subcommand)]
        action: HookCommands,
    },

    /// Run the Model Context Protocol (MCP) JSON-RPC 2.0 server on stdio.
    Mcp,
}

#[derive(Subcommand)]
enum HookCommands {
    /// Install a Git pre-commit hook that runs `whygit check --diff --staged`.
    Install,
}

fn resolve_repo_root(explicit: Option<PathBuf>, require_init: bool) -> Result<PathBuf, String> {
    if let Some(p) = explicit {
        return Ok(p);
    }
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    if require_init {
        IntentStore::discover(&cwd)
            .map(|s| s.repo_root().to_path_buf())
            .map_err(|e| e.to_string())
    } else {
        Ok(cwd)
    }
}

fn default_registry() -> AnchorRegistry {
    AnchorRegistry::default()
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("whygit error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    match cli.command {
        Commands::Init => {
            let root = resolve_repo_root(cli.repo, false)?;
            let store = IntentStore::new(&root);
            store.init().map_err(|e| e.to_string())?;
            println!("Initialized whygit ledger in {}", store.intent_dir().display());
            Ok(ExitCode::SUCCESS)
        }
        Commands::Add {
            title,
            why,
            context,
            file,
            symbol,
            tags,
            invariant,
            required_pattern,
            forbidden_pattern,
            scope,
            require_review,
        } => {
            let root = resolve_repo_root(cli.repo, true)?;
            let store = IntentStore::new(&root);
            let git = GitRepo::open(&root);
            let registry = default_registry();
            let id = store.next_id().map_err(|e| e.to_string())?;
            let now = now_utc_iso8601();

            let anchors = match file {
                Some(f) => {
                    let rel = normalize_rel_path(&f);
                    let mut anchor = SymbolAnchor {
                        file: rel,
                        symbol,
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
            let desc = invariant
                .clone()
                .unwrap_or_else(|| "Guard recorded engineering intent".to_string());

            let rule_scope: PatternScope = scope.into();
            if let Some(pat) = required_pattern {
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
            if let Some(pat) = forbidden_pattern {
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
            if require_review {
                invariants.push(Invariant {
                    id: format!("INV-{:02}", invariants.len() + 1),
                    description: desc,
                    severity: Severity::Warning,
                    rule: InvariantRule::RequireReviewOnTouch,
                });
            }

            let record = IntentRecord {
                id: id.clone(),
                title,
                status: IntentStatus::Active,
                created_at: now.clone(),
                updated_at: now,
                author: git.user_name().unwrap_or_else(|| "unknown".to_string()),
                tags,
                why,
                context,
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
        Commands::List { tag, json } => {
            let root = resolve_repo_root(cli.repo, true)?;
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
        Commands::Show { id, json } => {
            let root = resolve_repo_root(cli.repo, true)?;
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
        Commands::Blame { file, symbol, json } => {
            let root = resolve_repo_root(cli.repo, true)?;
            let store = IntentStore::new(&root);
            let records = store.list_records().map_err(|e| e.to_string())?;
            let matches = filter_records(
                &records,
                &IntentQuery {
                    file: Some(file.clone()),
                    symbol: symbol.clone(),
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
        Commands::Check {
            diff,
            staged,
            json,
            check_body,
            format,
        } => {
            let root = resolve_repo_root(cli.repo, true)?;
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
                        serde_json::to_string_pretty(&report.to_sarif_json())
                            .map_err(|e| e.to_string())?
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
        Commands::Anchor { file, json } => {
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
        Commands::Bootstrap { limit, dry_run } => {
            let root = resolve_repo_root(cli.repo, false)?;
            let store = IntentStore::new(&root);
            let git = GitRepo::open(&root);
            let commits = git.recent_commits(limit).map_err(|e| e.to_string())?;
            const SIGNALS: &[&str] = &[
                "fix", "security", "prevent", "avoid", "never", "must", "because", "invariant",
                "idempotent", "workaround", "race", "deadlock", "regression", "cve", "incident",
                "guard", "compat",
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
                let code_files: Vec<String> = c
                    .files
                    .into_iter()
                    .filter(|f| !is_doc_only(f))
                    .collect();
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
                    println!(
                        "  - [{short}] {} (files: {})",
                        c.subject,
                        c.files.len()
                    );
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
                    format!("Mined from commit {}: {}", &c.sha[..c.sha.len().min(8)], c.subject)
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
            println!("Bootstrapped {created} draft intent record(s). Review and switch status to `active`.");
            Ok(ExitCode::SUCCESS)
        }
        Commands::Graph { out } => {
            let root = resolve_repo_root(cli.repo, true)?;
            let store = IntentStore::new(&root);
            let records = store.list_records().map_err(|e| e.to_string())?;
            let html = render_graph_html(&records)?;
            fs::write(&out, html).map_err(|e| e.to_string())?;
            println!(
                "Exported interactive intent graph ({} records) to {}",
                records.len(),
                out.display()
            );
            Ok(ExitCode::SUCCESS)
        }
        Commands::Activate { id } => {
            let root = resolve_repo_root(cli.repo, true)?;
            let store = IntentStore::new(&root);
            let rec = store.activate_record(&id).map_err(|e| e.to_string())?;
            println!("Activated {} ({})", rec.id, rec.title);
            Ok(ExitCode::SUCCESS)
        }
        Commands::Deprecate { id, reason } => {
            let root = resolve_repo_root(cli.repo, true)?;
            let store = IntentStore::new(&root);
            let rec = store
                .deprecate_record(&id, &reason)
                .map_err(|e| e.to_string())?;
            println!("Deprecated {} ({})", rec.id, rec.title);
            Ok(ExitCode::SUCCESS)
        }
        Commands::Supersede { old_id, by } => {
            let root = resolve_repo_root(cli.repo, true)?;
            let store = IntentStore::new(&root);
            let (old_r, new_r) = store
                .supersede_record(&old_id, &by)
                .map_err(|e| e.to_string())?;
            println!("Marked {} as superseded by {}", old_r.id, new_r.id);
            Ok(ExitCode::SUCCESS)
        }
        Commands::Reanchor { apply } => {
            let root = resolve_repo_root(cli.repo, true)?;
            let store = IntentStore::new(&root);
            let registry = default_registry();
            let records = store.list_records().map_err(|e| e.to_string())?;
            let mut updated_records = 0usize;
            let mut unresolved = 0usize;

            for mut rec in records.into_iter().filter(|r| r.status == IntentStatus::Active) {
                let mut dirty = false;
                for anchor in &mut rec.anchors {
                    let check = registry.verify_anchor(&root, anchor);
                    match check.health {
                        AnchorHealth::Valid => {
                            if let Some(sym) = check.matched_symbol {
                                let fp = sym.fingerprint();
                                let body_fp = fs::read_to_string(root.join(&anchor.file))
                                    .ok()
                                    .map(|c| sym.body_fingerprint(&c));
                                if anchor.fingerprint.as_deref() != Some(fp.as_str())
                                    || (body_fp.is_some() && anchor.body_fingerprint != body_fp)
                                {
                                    println!(
                                        "[REFRESH] {} {}::{} -> sig={} body={}",
                                        rec.id,
                                        anchor.file,
                                        anchor.symbol.as_deref().unwrap_or("*"),
                                        fp,
                                        body_fp.as_deref().unwrap_or("-")
                                    );
                                    anchor.fingerprint = Some(fp);
                                    anchor.body_fingerprint = body_fp;
                                    dirty = true;
                                }
                            }
                        }
                        AnchorHealth::SymbolDrifted { candidates } => {
                            if candidates.len() == 1 {
                                let new_sym = candidates[0].clone();
                                println!(
                                    "[DRIFT->HEAL] {} {}: `{}` -> `{}`",
                                    rec.id,
                                    anchor.file,
                                    anchor.symbol.as_deref().unwrap_or("?"),
                                    new_sym
                                );
                                if apply {
                                    anchor.symbol = Some(new_sym);
                                    let recheck = registry.verify_anchor(&root, anchor);
                                    if let Some(sym) = recheck.matched_symbol {
                                        anchor.fingerprint = Some(sym.fingerprint());
                                    }
                                    dirty = true;
                                } else {
                                    unresolved += 1;
                                }
                            } else {
                                println!(
                                    "[DRIFT-AMBIGUOUS] {} {}: `{}` candidates: {}",
                                    rec.id,
                                    anchor.file,
                                    anchor.symbol.as_deref().unwrap_or("?"),
                                    candidates.join(", ")
                                );
                                unresolved += 1;
                            }
                        }
                        AnchorHealth::FileMissing | AnchorHealth::SymbolMissing => {
                            println!(
                                "[BROKEN] {} {}::{} ({:?})",
                                rec.id,
                                anchor.file,
                                anchor.symbol.as_deref().unwrap_or("*"),
                                check.health
                            );
                            unresolved += 1;
                        }
                        AnchorHealth::UnsupportedLanguage => {}
                    }
                }
                if dirty && apply {
                    rec.updated_at = now_utc_iso8601();
                    store.save_record(&rec).map_err(|e| e.to_string())?;
                    updated_records += 1;
                }
            }
            if apply {
                println!(
                    "Reanchor complete: updated {updated_records} record(s), {unresolved} unresolved anchor(s)."
                );
            } else {
                println!(
                    "Reanchor dry-run complete: {unresolved} unresolved/drifted anchor(s). Pass `--apply` to persist updates."
                );
            }
            Ok(if unresolved > 0 {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            })
        }
        Commands::Status => {
            let root = resolve_repo_root(cli.repo, true)?;
            let store = IntentStore::new(&root);
            let registry = default_registry();
            let records = store.list_records().map_err(|e| e.to_string())?;
            let active = records.iter().filter(|r| r.status == IntentStatus::Active).count();
            let draft = records.iter().filter(|r| r.status == IntentStatus::Draft).count();
            let superseded = records.iter().filter(|r| r.status == IntentStatus::Superseded).count();
            let deprecated = records.iter().filter(|r| r.status == IntentStatus::Deprecated).count();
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
            let hook_installed = root
                .join(".git/hooks/pre-commit")
                .is_file();
            println!("whygit status — {}", root.display());
            println!("  Intents   : {} total ({active} active, {draft} draft, {superseded} superseded, {deprecated} deprecated)", records.len());
            println!("  Invariants: {total_invariants} active | Decisions recorded: {total_decisions}");
            println!("  Anchors   : {valid_anchors} healthy, {broken_anchors} broken/drifted");
            println!("  Git hook  : {}", if hook_installed { "installed" } else { "not installed (run `whygit hook install`)" });
            println!("  Backend   : {}", AnchorRegistry::backend_name());
            println!("  Languages : {}", registry.supported_extensions().join(", "));
            Ok(ExitCode::SUCCESS)
        }
        Commands::Lint { json } => {
            let root = resolve_repo_root(cli.repo, true)?;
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
                    println!("[{}] {} ({}): {}", f.severity, f.record_id, f.code, f.message);
                }
            }
            Ok(if report.has_errors() {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            })
        }
        Commands::History { id, limit } => {
            let root = resolve_repo_root(cli.repo, true)?;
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
        Commands::Diff { base } => {
            let root = resolve_repo_root(cli.repo, true)?;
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
                        println!("+ {id} [{}] {} (anchors: {}, invariants: {})", cur.status, cur.title, cur.anchors.len(), cur.invariants.len());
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
        Commands::Bench {
            dir,
            json,
            markdown,
        } => run_benchmark_cli(&dir, json, markdown),
        Commands::Hook { action } => match action {
            HookCommands::Install => {
                let root = resolve_repo_root(cli.repo, false)?;
                let git = GitRepo::open(&root);
                let path = git.install_pre_commit_hook().map_err(|e| e.to_string())?;
                println!("Installed whygit pre-commit hook at {}", path.display());
                Ok(ExitCode::SUCCESS)
            }
        },
        Commands::Mcp => {
            let root = resolve_repo_root(cli.repo, false)?;
            let server = McpServer::new(root, default_registry());
            let stdin = io::stdin();
            let stdout = io::stdout();
            server
                .serve(stdin.lock(), stdout.lock())
                .map_err(|e| e.to_string())?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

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

fn run_benchmark_cli(dir: &PathBuf, as_json: bool, as_markdown: bool) -> Result<ExitCode, String> {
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

fn render_graph_html(records: &[IntentRecord]) -> Result<String, String> {
    let data_json = serde_json::to_string(records)
        .map_err(|e| e.to_string())?
        .replace("</", "<\\/");
    Ok(format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>whygit — Intent-Code Evolution Graph</title>
<style>
  :root {{ --bg:#0d1117; --card:#161b22; --border:#30363d; --fg:#e6edf3; --muted:#8b949e; --accent:#58a6ff; --ok:#3fb950; --warn:#d29922; --err:#f85149; }}
  * {{ box-sizing:border-box; }}
  body {{ margin:0; font-family:ui-sans-serif,system-ui,-apple-system,Segoe UI,Roboto,sans-serif; background:var(--bg); color:var(--fg); display:grid; grid-template-columns:340px 1fr; height:100vh; }}
  aside {{ border-right:1px solid var(--border); padding:16px; overflow:auto; background:#0b0f14; }}
  main {{ padding:20px; overflow:auto; }}
  h1 {{ font-size:18px; margin:0 0 8px; display:flex; align-items:center; gap:8px; }}
  .pill {{ font-size:11px; padding:2px 8px; border-radius:999px; border:1px solid var(--border); color:var(--muted); }}
  .pill.active {{ border-color:var(--ok); color:var(--ok); }}
  .pill.draft {{ border-color:var(--warn); color:var(--warn); }}
  input {{ width:100%; padding:8px 10px; border-radius:6px; border:1px solid var(--border); background:var(--card); color:var(--fg); margin:8px 0 12px; }}
  .item {{ padding:10px; border:1px solid var(--border); border-radius:8px; margin-bottom:8px; cursor:pointer; background:var(--card); }}
  .item:hover, .item.sel {{ border-color:var(--accent); }}
  .card {{ background:var(--card); border:1px solid var(--border); border-radius:10px; padding:16px; margin-bottom:16px; }}
  code {{ background:#21262d; padding:2px 6px; border-radius:4px; font-size:12px; }}
  svg {{ width:100%; min-height:280px; background:#0b0f14; border:1px solid var(--border); border-radius:10px; }}
  .muted {{ color:var(--muted); font-size:13px; }}
</style>
</head>
<body>
<aside>
  <h1>whygit <span class="pill">Intent Graph</span></h1>
  <div class="muted" id="stats"></div>
  <input id="search" placeholder="Filter by ID, tag, file, symbol, or rationale..."/>
  <div id="list"></div>
</aside>
<main>
  <svg id="graph" viewBox="0 0 900 320"></svg>
  <div id="detail" style="margin-top:16px"></div>
</main>
<script>
const RECORDS = {data_json};
let selected = RECORDS[0]?.id || null;
const listEl = document.getElementById('list');
const detailEl = document.getElementById('detail');
const svgEl = document.getElementById('graph');
const searchEl = document.getElementById('search');
const statsEl = document.getElementById('stats');

function esc(s) {{ return String(s||'').replace(/[&<>"]/g, c => ({{'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}}[c])); }}

function filtered() {{
  const q = searchEl.value.trim().toLowerCase();
  if (!q) return RECORDS;
  return RECORDS.filter(r => JSON.stringify(r).toLowerCase().includes(q));
}}

function renderGraph(items) {{
  const files = [...new Set(items.flatMap(r => (r.anchors||[]).map(a => a.file)))];
  const h = Math.max(280, Math.max(items.length, files.length) * 56 + 40);
  svgEl.setAttribute('viewBox', `0 0 900 ${{h}}`);
  let out = '';
  const intentPos = new Map();
  const filePos = new Map();
  items.forEach((r, i) => intentPos.set(r.id, {{ x: 180, y: 40 + i * 54 }}));
  files.forEach((f, i) => filePos.set(f, {{ x: 660, y: 40 + i * 54 }}));

  items.forEach(r => {{
    const p1 = intentPos.get(r.id);
    (r.anchors||[]).forEach(a => {{
      const p2 = filePos.get(a.file);
      if (!p2) return;
      const hi = r.id === selected;
      out += `<path d="M ${{p1.x+110}} ${{p1.y}} C ${{p1.x+240}} ${{p1.y}}, ${{p2.x-200}} ${{p2.y}}, ${{p2.x-130}} ${{p2.y}}" fill="none" stroke="${{hi ? '#58a6ff' : '#30363d'}}" stroke-width="${{hi ? 2.5 : 1.4}}"/>`;
    }});
  }});

  items.forEach(r => {{
    const p = intentPos.get(r.id);
    const hi = r.id === selected;
    out += `<g style="cursor:pointer" onclick="selectRecord('${{esc(r.id)}}')">
      <rect x="${{p.x-130}}" y="${{p.y-18}}" width="240" height="36" rx="8" fill="#161b22" stroke="${{hi ? '#58a6ff' : '#3fb950'}}" stroke-width="${{hi ? 2 : 1}}"/>
      <text x="${{p.x-118}}" y="${{p.y+4}}" fill="#e6edf3" font-size="12" font-family="monospace">${{esc(r.id)}}: ${{esc(r.title.slice(0,22))}}</text>
    </g>`;
  }});

  files.forEach(f => {{
    const p = filePos.get(f);
    out += `<g>
      <rect x="${{p.x-130}}" y="${{p.y-18}}" width="340" height="36" rx="8" fill="#161b22" stroke="#30363d"/>
      <text x="${{p.x-118}}" y="${{p.y+4}}" fill="#8b949e" font-size="11" font-family="monospace">${{esc(f.slice(-40))}}</text>
    </g>`;
  }});
  svgEl.innerHTML = out;
}}

function renderDetail(r) {{
  if (!r) {{ detailEl.innerHTML = '<div class="card muted">No intent records selected.</div>'; return; }}
  const anchors = (r.anchors||[]).map(a => `<li><code>${{esc(a.file)}}${{a.symbol ? '::'+esc(a.symbol) : ''}}</code> ${{a.fingerprint ? `<span class="pill">${{esc(a.fingerprint)}}</span>` : ''}}</li>`).join('') || '<li class="muted">None</li>';
  const invs = (r.invariants||[]).map(v => `<li><span class="pill">${{esc(v.severity)}}</span> <b>${{esc(v.id)}}</b>: ${{esc(v.description)}} <code>${{esc(v.rule?.type)}}</code></li>`).join('') || '<li class="muted">None</li>';
  const decs = (r.decisions||[]).map(d => `<li>Chose <b>${{esc(d.chosen)}}</b> over <b>${{esc(d.rejected)}}</b> — ${{esc(d.rationale)}}</li>`).join('') || '<li class="muted">None</li>';
  detailEl.innerHTML = `
    <div class="card">
      <h2>${{esc(r.id)}} — ${{esc(r.title)}} <span class="pill ${{esc(r.status)}}">${{esc(r.status)}}</span></h2>
      <p><b>Why:</b> ${{esc(r.why)}}</p>
      ${{r.context ? `<p class="muted"><b>Context:</b> ${{esc(r.context)}}</p>` : ''}}
      <p class="muted">Author: ${{esc(r.author)}} · Updated: ${{esc(r.updated_at)}} · Tags: ${{(r.tags||[]).map(t => `<span class="pill">${{esc(t)}}</span>`).join(' ') || 'none'}}</p>
      <h3>Anchors</h3><ul>${{anchors}}</ul>
      <h3>Invariants</h3><ul>${{invs}}</ul>
      <h3>Decisions</h3><ul>${{decs}}</ul>
    </div>`;
}}

function selectRecord(id) {{ selected = id; render(); }}

function render() {{
  const items = filtered();
  statsEl.textContent = `${{items.length}} / ${{RECORDS.length}} intent records`;
  listEl.innerHTML = items.map(r => `
    <div class="item ${{r.id === selected ? 'sel' : ''}}" onclick="selectRecord('${{esc(r.id)}}')">
      <div><b>${{esc(r.id)}}</b> <span class="pill ${{esc(r.status)}}">${{esc(r.status)}}</span></div>
      <div style="margin-top:4px;font-size:13px">${{esc(r.title)}}</div>
    </div>`).join('');
  renderGraph(items);
  renderDetail(items.find(r => r.id === selected) || items[0]);
}}
searchEl.addEventListener('input', render);
render();
</script>
</body>
</html>"##
    ))
}
