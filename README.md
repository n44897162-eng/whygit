# whygit

> **Git tracks *what* changed in code. `whygit` tracks *why* it exists — and guards your engineering intent against AI drift.**

[![Rust 2024](https://img.shields.io/badge/Rust-2024%20Edition-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![简体中文](https://img.shields.io/badge/README-简体中文-green.svg)](README.zh-CN.md)

In the era of AI-assisted engineering, code is generated and refactored 10x faster than ever — but **engineering rationale, business invariants, and hard-won trade-offs** still live in ephemeral chat histories, stale wikis, or developers' heads. When an AI coding agent refactors a module three weeks later, it sees *what* the code does, not *why* a critical safeguard was placed there — silently introducing **Intent Drift**.

`whygit` is a **local-first, Git-native Intent Version Control System** written in Rust. It stores structured, human-readable intent records in `.intent/`, anchors them to code symbols rather than brittle line numbers, checks diffs against invariants in CI or pre-commit hooks, and exposes a native **MCP (Model Context Protocol)** server so every AI coding agent can read your repo's `Why` before touching a single line.

## Key Capabilities

- **`.intent/` Ledger (Git-Native & Diff-Friendly)**: Plain TOML records versioned right alongside your source code — no external database, no vendor lock-in.
- **8-Language Dual-Backend Symbol Anchoring (`whygit-anchor`)**: Default zero-C-dependency pure-Rust extractors across **Rust, TypeScript/JS, Python, Go, Java, C#, C/C++, and Kotlin**, PLUS an optional **`--features tree-sitter`** real Tree-sitter CST backend (Rust/TS/Python), signature + `body_fingerprint` drift detection (`whygit check --check-body`), rename auto-healing (`whygit reanchor --apply`), and surgical **`scope = "symbol"`** checking.
- **Full `.intent/` v1.1 Lifecycle, DAG Linter & Evolution Diff**: `init`, `add`, `activate`, `deprecate`, `supersede`, `reanchor`, `status`, `lint` (DFS supersession cycle & conflicting-rule detector), `diff` (semantic intent diff vs Git ref), `history`, `list`, `show`, `blame`, `anchor`.
- **Intent Drift Detection + SARIF/PR Reports (`whygit-check`)**: Validate working tree diffs or full repositories against deterministic invariants (`anchor_must_exist`, `forbidden_pattern`, `required_pattern`, `require_review_on_touch`) and pluggable semantic reviewers (`WHYGIT_SEMANTIC_CMD`). Export native **Markdown PR comments** (`--format markdown`) and **SARIF 2.1.0** (`--format sarif`) for GitHub Code Scanning.
- **Built-in 80-Case Benchmark & `whygit`-Scored A/B LLM Harness**: Run `whygit bench` across 80 curated cases (60 file-level + 20 symbol-scoped & AST-torture cases across 8 languages) and measure real LLM drift reduction via `benchmarks/llm-eval/run_llm_eval.py --scorer whygit`.
- **VS Code Extension (`editors/vscode-whygit`)**: Live Diagnostics squiggles, Hover intent blame, interactive graph viewer, and status commands inside VS Code.
- **Git History Miner (`whygit bootstrap`) & Interactive Graph (`whygit graph`)**: Mine legacy Git history into draft intents and export zero-dependency single-file HTML/SVG graphs.
- **Native MCP Server (`whygit mcp`)**: Exposes 7 tools (`why_lookup`, `why_list_invariants`, `why_check_diff`, `why_record_intent`, `why_blame_impact`, `why_reanchor_check`, `why_lint`) over JSON-RPC stdio.
- **Zero-Friction Git Hooks**: Install a pre-commit guard in one command (`whygit hook install`).

## Quickstart

```bash
# Build from source
cargo build --release

# Initialize .intent/ in your Git repository
whygit init

# Record a new engineering intent with an invariant
whygit add \
  --title "Payment webhook must remain idempotent" \
  --why "Duplicate gateway retries caused double charges in Q1" \
  --file src/billing/webhook.rs \
  --symbol handle_webhook \
  --invariant "Must deduplicate by idempotency_key" \
  --required-pattern "idempotency_key"

# Inspect why a file or symbol exists
whygit blame src/billing/webhook.rs

# Check current repository and Git diff for intent drift
whygit check --diff

# Start the MCP server for AI coding agents
whygit mcp
```

## Workspace Architecture

| Crate | Responsibility |
| :--- | :--- |
| `whygit-core` | Domain model (`IntentRecord`, `Invariant`, `Decision`, `SymbolAnchor`), `.intent/` storage, query engine |
| `whygit-git` | Zero-C-dependency Git CLI bridge (diffs, commit metadata, hook installation) |
| `whygit-anchor` | Multi-language symbol extraction (Rust, TypeScript/JS, Python) & anchor health resolution |
| `whygit-check` | Deterministic & extensible intent drift detection engine |
| `whygit-mcp` | Model Context Protocol (MCP) JSON-RPC 2.0 stdio server for AI agents |
| `whygit-cli` | Unified `whygit` binary CLI |

## Documentation, Editors, Examples & Benchmarks

- **Architecture RFCs**: [RFC-0001 (Core Architecture)](docs/RFC-0001-architecture.md) · [RFC-0002 (Symbol Scope, Body Fingerprints & AST)](docs/RFC-0002-symbol-scope-and-ast.md)
- **Protocol Specifications**: [SPEC v1.1](docs/SPEC-v1.1.md) ([JSON Schema v1.1](docs/schema/intent.v1.1.schema.json)) · [SPEC v1](docs/SPEC-v1.md) ([JSON Schema v1](docs/schema/intent.v1.schema.json))
- **Guides**: [Installation](docs/guides/installation.md) · [Quickstart](docs/guides/quickstart.md) · [MCP Integration](docs/guides/mcp-integration.md) · [VS Code & Agents](docs/guides/vscode-and-agents.md) · [CI & SARIF](docs/guides/ci-and-sarif.md) · [Semantic Drift](docs/guides/semantic-drift.md) · [FAQ & Comparisons](docs/guides/faq-and-comparisons.md)
- **VS Code Extension**: [editors/vscode-whygit](editors/vscode-whygit/README.md)
- **Runnable Enterprise Showcases**: [fintech-ledger (Rust/TS/Python)](examples/fintech-ledger/README.md) · [go-gateway (Go)](examples/go-gateway/README.md) · [java-payments (Java)](examples/java-payments/README.md) · [cpp-firmware (C++)](examples/cpp-firmware/README.md)
- **Pluggable Semantic Evaluators**: [examples/semantic-evaluators](examples/semantic-evaluators/README.md) (OpenAI-compatible / Ollama / Mock)
- **Benchmarks**: [80-Case Intent-Drift Benchmark](benchmarks/drift-cases/README.md) · [A/B LLM Intent-Preservation Harness](benchmarks/llm-eval/README.md) · [Full 56-Case Real Capy Agent A/B Report (57.14% → 0.00% drift; 92.86% → 0.00% on symbol-scoped rules)](benchmarks/llm-eval/reports/capy-ab-56cases.md)
- **Changelog & Launch Docs**: [CHANGELOG.md](CHANGELOG.md) · [docs/launch/release-notes-v0.5.0.md](docs/launch/release-notes-v0.5.0.md) · [README.zh-CN.md](README.zh-CN.md)
- **Contributing & Security**: [CONTRIBUTING.md](CONTRIBUTING.md) · [SECURITY.md](SECURITY.md) · [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

## Dogfooding

`whygit` uses itself from v0.1 onward: our own architectural invariants live in `.intent/records/` and are validated on every build.
