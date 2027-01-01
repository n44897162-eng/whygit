use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use whygit_core::PatternScope;

mod commands;

use commands::records::AddArgs;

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
pub(crate) enum CheckFormat {
    Text,
    Json,
    Markdown,
    Sarif,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum CliScope {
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
    let repo = cli.repo;
    match cli.command {
        Commands::Init => commands::init::cmd_init(repo),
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
        } => commands::records::cmd_add(
            repo,
            AddArgs {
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
            },
        ),
        Commands::List { tag, json } => commands::records::cmd_list(repo, tag, json),
        Commands::Show { id, json } => commands::records::cmd_show(repo, id, json),
        Commands::Blame { file, symbol, json } => {
            commands::records::cmd_blame(repo, file, symbol, json)
        }
        Commands::Check {
            diff,
            staged,
            json,
            check_body,
            format,
        } => commands::check::cmd_check(repo, diff, staged, json, check_body, format),
        Commands::Anchor { file, json } => commands::check::cmd_anchor(file, json),
        Commands::Bootstrap { limit, dry_run } => {
            commands::init::cmd_bootstrap(repo, limit, dry_run)
        }
        Commands::Graph { out } => commands::graph::cmd_graph(repo, out),
        Commands::Activate { id } => commands::records::cmd_activate(repo, id),
        Commands::Deprecate { id, reason } => commands::records::cmd_deprecate(repo, id, reason),
        Commands::Supersede { old_id, by } => commands::records::cmd_supersede(repo, old_id, by),
        Commands::Reanchor { apply } => commands::reanchor::cmd_reanchor(repo, apply),
        Commands::Status => commands::check::cmd_status(repo),
        Commands::Lint { json } => commands::check::cmd_lint(repo, json),
        Commands::History { id, limit } => commands::records::cmd_history(repo, id, limit),
        Commands::Diff { base } => commands::check::cmd_diff(repo, base),
        Commands::Bench {
            dir,
            json,
            markdown,
        } => commands::bench::cmd_bench(&dir, json, markdown),
        Commands::Hook { action } => match action {
            HookCommands::Install => commands::integrations::cmd_hook_install(repo),
        },
        Commands::Mcp => commands::integrations::cmd_mcp(repo),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_core_subcommands_and_flags() {
        let parsed = Cli::try_parse_from([
            "whygit",
            "--repo",
            "/tmp/demo",
            "check",
            "--diff",
            "--check-body",
            "--format",
            "sarif",
        ])
        .expect("check command should parse");
        assert_eq!(parsed.repo, Some(PathBuf::from("/tmp/demo")));
        assert!(matches!(
            parsed.command,
            Commands::Check {
                diff: true,
                staged: false,
                json: false,
                check_body: true,
                format: CheckFormat::Sarif,
            }
        ));

        let add = Cli::try_parse_from([
            "whygit", "add", "--title", "Guard", "--why", "Reason", "--scope", "symbol", "--tag",
            "core", "--tag", "security",
        ])
        .expect("add command should parse");
        assert!(matches!(
            add.command,
            Commands::Add {
                scope: CliScope::Symbol,
                ..
            }
        ));
    }
}
