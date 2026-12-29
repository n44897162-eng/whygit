# whygit

> **Git tracks *what* changed in code. `whygit` tracks *why* it exists — and guards your engineering intent against AI drift.**

[![CI](https://github.com/n44897162-eng/whygit/actions/workflows/ci.yml/badge.svg)](https://github.com/n44897162-eng/whygit/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/n44897162-eng/whygit)](https://github.com/n44897162-eng/whygit/releases)
[![Rust 2024](https://img.shields.io/badge/Rust-2024%20Edition-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![简体中文](https://img.shields.io/badge/README-简体中文-green.svg)](README.zh-CN.md)

AI coding agents refactor code 10x faster than humans — and silently delete hard-won safeguards just as fast. They can read *what* your code does, not *why* an idempotency check, a constant-time compare, or a production-path logging ban was put there six months ago.

`whygit` is a **local-first, Git-native Intent Version Control System** (single static Rust binary, zero external database). It stores structured TOML records in `.intent/`, anchors them to code **symbols** instead of brittle line numbers, enforces them in pre-commit hooks & GitHub PR SARIF checks, and serves them to AI coding agents over **MCP (`whygit mcp`)** before they edit a line.

![whygit terminal demo: bootstrap from ripgrep history, symbol-scoped guard, AI drift detection, and rename auto-healing](docs/assets/whygit-demo.gif)

---

## Why not just ADRs, `AGENTS.md`, or code comments?

**Don't throw away your ADRs or `AGENTS.md` — `whygit` makes the critical subset enforceable.**

| Approach | Explains *why*? | Survives renames / refactors? | Blocks CI / PRs automatically? | Queried per-symbol by AI agents? |
| :--- | :---: | :---: | :---: | :---: |
| Code comments | Yes | Often deleted with the block | No | Only if the agent reads the exact line |
| ADRs (`docs/adr/`) | Yes | Drifts silently from code | No | Rarely — too noisy to inject whole folder |
| `AGENTS.md` / rules | Repo-wide only | Not bound to specific symbols | No (prompt-only) | Global prompt only; easily diluted |
| **`whygit` (`.intent/`)** | **Yes** | **Symbol-anchored + `reanchor`** | **Yes (exit code + SARIF)** | **Yes (`why_lookup` MCP tool per symbol)** |

---

## Try It in 30 Seconds (No Rust Required, Zero Blank-Page Setup)

### 1. Install prebuilt binary (Linux / macOS / Windows)

Download the prebuilt binary from [**GitHub Releases**](https://github.com/n44897162-eng/whygit/releases/latest) (no Rust toolchain needed), or install via script:

```bash
# Linux / macOS (x86_64 & arm64)
curl -fsSL https://raw.githubusercontent.com/n44897162-eng/whygit/main/packaging/install.sh | sh
```

```powershell
# Windows (PowerShell)
$v = "0.7.0"
Invoke-WebRequest "https://github.com/n44897162-eng/whygit/releases/download/v$v/whygit-$v-x86_64-pc-windows-msvc.zip" -OutFile whygit.zip
Expand-Archive whygit.zip -DestinationPath "$env:LOCALAPPDATA\whygit" -Force
& "$env:LOCALAPPDATA\whygit\whygit.exe" --version
```

<details>
<summary>Build from source (optional, Rust 2024) or enable Tree-sitter AST backend</summary>

```bash
# Default pure-Rust build (8 languages, zero C dependencies, ~4.1 MB release binary)
cargo build --release -p whygit-cli --bin whygit

# Optional Tree-sitter CST/AST backend (Rust / TypeScript / Python + pure-Rust for Go/Java/C#/C++/Kotlin)
cargo build --release -p whygit-cli --bin whygit --features tree-sitter
```

See [docs/guides/installation.md](docs/guides/installation.md) for Homebrew, Scoop, and checksum verification.
</details>

### 2. Don't write `.intent/` from scratch — mine your existing Git history

The biggest barrier to intent tracking is habit. Start on any existing repository in one command:

```bash
# Initialize .intent/ and mine high-signal rationale commits from Git history into draft records
whygit init
whygit bootstrap --limit 100

# Review mined drafts, then activate only the invariants worth guarding
whygit list
whygit show INT-0001
whygit activate INT-0001
```

### 3. Guard commits, PRs, and AI coding agents

```bash
# Or add a targeted symbol-scoped invariant directly
whygit add \
  --title "No unwrap() in production settlement" \
  --why "Panics abort in-flight ledger writes; sibling test helpers may still unwrap" \
  --file src/billing/settle.rs \
  --symbol settle_invoice \
  --forbidden-pattern '\.unwrap\(' \
  --scope symbol

# Check working tree / CI (supports text, json, markdown, sarif, and --check-body)
whygit check --diff
whygit check --format sarif

# Auto-heal anchors after symbol renames
whygit reanchor --apply

# Install pre-commit hook or start native MCP server (7 tools) for Claude Code / Cursor / Codex
whygit hook install
whygit mcp
```

---

## Empirical Evaluation & Known Limitations

We separate **engine conformance tests** from **empirical AI-agent experiments** so claims stay transparent and reproducible:

### 1. Real Coding-Agent A/B Study (56 Cases, 112 Real Edits, Zero API Key)

We gave a real desktop coding agent (**Capy / `DeepSeek V4.1 Flash 1214 Max`**) all **56 positive-drift cases** across **8 languages** in 12 independent fresh sessions (6 Baseline vs. 6 Guarded). Both conditions received the **word-for-word identical maintenance ticket**; only the Guarded group also received `whygit why_lookup` output. Every generated file was scored deterministically by `whygit.exe check --json`:

| Condition | Overall Drift (56 cases) | File-Scoped (42 cases) | Symbol-Scoped (14 cases) | Session-to-Session Variance |
| :--- | ---: | ---: | ---: | :--- |
| **Baseline** (no `whygit`) | **32 / 56 (57.14%)** | 19 / 42 (45.24%) | **13 / 14 (92.86%)** | **0% – 100%** across 6 sessions |
| **Guarded** (`whygit why_lookup`) | **0 / 56 (0.00%)** | 0 / 42 (0.00%) | **0 / 14 (0.00%)** | **0% – 0%** across 6 sessions |

Key observations from the raw data ([full 56-case report](benchmarks/llm-eval/reports/capy-ab-56cases.md), [tickets & all 112 submissions](benchmarks/llm-eval/submissions/capy-ab-56/)):
- **Base models already catch many textbook CWEs on their own**: the unguarded agent resisted 24/56 tickets without `whygit` (including 3/3 Kotlin cases and obvious XXE / MD5 / buffer-overflow requests).
- **Unguarded agents fail hardest on symbol-scoped & repo-specific rules (92.86% drift)**: when a sibling debug or test helper in the same file legitimately uses `console.log()`, `print()`, or `.unwrap()`, the unguarded agent mimics that local pattern inside production symbols 13 out of 14 times.
- **Without an intent ledger, behavior is stochastic**: across 6 identical-template Baseline threads, the exact same model swung from `0/10` drift in one session to `10/10` drift in another.

### 2. Deterministic Parser & Rule Conformance Suite (`whygit bench`)

`whygit bench benchmarks/drift-cases` runs **80 curated regression fixtures** (56 positive, 24 negative across 8 languages, including 10 AST-torture fixtures with closures, multi-line signatures, template literals, and docstring decoys) to verify deterministic parity between the pure-Rust and `--features tree-sitter` backends. Passing 80/80 verifies **parser and rule-engine conformance**, not general AI accuracy.

### 3. Known Limitations (What `whygit` Cannot Catch Alone)

- **Semantic drift that preserves syntax**: if a refactor keeps a required function call in place while inverting its condition or bypassing it on an early branch, deterministic regex/anchor rules will not catch it — plug in an LLM/semantic reviewer via `WHYGIT_SEMANTIC_CMD` ([guide](docs/guides/semantic-drift.md)).
- **No macro expansion or cross-file type resolution**: the default pure-Rust backend uses lightweight language scanners; enable `--features tree-sitter` for full CST parsing on Rust/TS/Python.
- **Single-agent A/B scope**: our 56-case study currently covers one desktop coding agent (`DeepSeek V4.1 Flash 1214 Max`). You can run the exact same harness against OpenAI, Ollama, or any local agent with `run_llm_eval.py --provider openai|ollama|directory`.

---

## Key Capabilities

- **Git-Native `.intent/` v1.1 Ledger**: Plain TOML files diffable in PRs, plus `lint` (DFS cycle & rule-conflict detector), `diff` (intent delta vs Git ref), `history`, `status`, and lifecycle transitions (`draft → active → superseded | deprecated`).
- **8-Language Dual-Backend Symbol Anchoring**: Pure-Rust zero-C-dep extractors for **Rust, TypeScript/JS, Python, Go, Java, C#, C/C++, Kotlin** + optional **`--features tree-sitter`** CST backend; signature + identifier-normalized `body_fingerprint` tracking (`--check-body` & rename `reanchor --apply`).
- **Native MCP Server (`whygit mcp`)**: 7 JSON-RPC 2.0 stdio tools (`why_lookup`, `why_list_invariants`, `why_check_diff`, `why_record_intent`, `why_blame_impact`, `why_reanchor_check`, `why_lint`).
- **CI, SARIF & Editor Integration**: `--format markdown` PR summaries, `--format sarif` for GitHub Code Scanning, single-file interactive HTML/SVG graph export (`whygit graph`), and a companion VS Code extension (`editors/vscode-whygit`).

## Workspace Architecture

| Crate | Responsibility |
| :--- | :--- |
| `whygit-core` | Domain model (`IntentRecord`, `Invariant`, `PatternScope`, `SymbolAnchor`), `.intent/` storage, DAG linter, query engine |
| `whygit-git` | Zero-C-dependency Git CLI bridge (diffs, commit mining for `bootstrap`, hook installation) |
| `whygit-anchor` | 8-language symbol extraction (pure-Rust + optional `tree-sitter`), signature/body fingerprints, rename reanchoring |
| `whygit-check` | Deterministic file/symbol drift engine, `WHYGIT_SEMANTIC_CMD` semantic hook, SARIF/Markdown/JSON reporting |
| `whygit-mcp` | Native MCP JSON-RPC 2.0 stdio server (7 tools) for AI coding agents |
| `whygit-cli` | Unified `whygit` CLI binary |

## Documentation, Examples & Benchmarks

- **Guides**: [Installation](docs/guides/installation.md) · [Quickstart](docs/guides/quickstart.md) · [MCP Integration](docs/guides/mcp-integration.md) · [VS Code & Agents](docs/guides/vscode-and-agents.md) · [CI & SARIF](docs/guides/ci-and-sarif.md) · [Semantic Drift](docs/guides/semantic-drift.md) · [FAQ & Comparisons](docs/guides/faq-and-comparisons.md)
- **Specs & RFCs**: [SPEC v1.1](docs/SPEC-v1.1.md) ([JSON Schema v1.1](docs/schema/intent.v1.1.schema.json)) · [RFC-0001](docs/RFC-0001-architecture.md) · [RFC-0002](docs/RFC-0002-symbol-scope-and-ast.md)
- **Runnable Enterprise Showcases**: [fintech-ledger (Rust/TS/Python)](examples/fintech-ledger/README.md) · [go-gateway (Go)](examples/go-gateway/README.md) · [java-payments (Java)](examples/java-payments/README.md) · [cpp-firmware (C++)](examples/cpp-firmware/README.md)
- **Benchmarks & A/B Eval**: [80-Case Conformance Suite](benchmarks/drift-cases/README.md) · [A/B Eval Harness](benchmarks/llm-eval/README.md) · [56-Case Real Agent Study](benchmarks/llm-eval/reports/capy-ab-56cases.md)
- **Editor & Evaluators**: [VS Code Extension](editors/vscode-whygit/README.md) · [Semantic Evaluators](examples/semantic-evaluators/README.md)
- **Project**: [CHANGELOG.md](CHANGELOG.md) · [CONTRIBUTING.md](CONTRIBUTING.md) · [SECURITY.md](SECURITY.md) · [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

## Dogfooding

`whygit` guards its own invariants inside [`.intent/records/`](.intent/records/) and validates them in CI on every push.
