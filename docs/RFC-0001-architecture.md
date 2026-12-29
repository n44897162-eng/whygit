# RFC-0001: `whygit` — Intent-Native Version Control System

- **Status**: Accepted (v0.1 Foundation)
- **Date**: 2026-12-29
- **Edition**: Rust 2024 Workspace

## 1. Problem Statement

Traditional version control systems (Git) track *syntactic mutations* (`diff` of lines over time). They do not preserve **semantic intent**, **non-negotiable invariants**, or **rejected alternatives** as first-class, machine-enforceable artifacts.

As AI coding agents take over routine implementation and large-scale refactoring, three failure modes dominate:
1. **Silent Invariant Erosion**: An agent simplifies a function and accidentally removes a subtle security, concurrency, or billing guard.
2. **Cyclical Regressions**: An agent repeatedly refactors code toward an "idiomatic" alternative that was already tried and rejected for production reasons.
3. **Context Amnesia**: Rationale decays in PR threads and chat logs disconnected from the repository's evolving symbol graph.

## 2. Design Principles

1. **Git-Native & Local-First**: All state lives in `.intent/` as plain, deterministic, Git-diffable TOML files. No mandatory cloud service or binary lock-in.
2. **Symbol-Anchored, Not Line-Anchored**: Intents bind to `(file, symbol, kind, fingerprint)` so normal code edits and line shifts never break traceability.
3. **Deterministic Core + Pluggable Semantic Layer**: Fast, offline, deterministic checks run in milliseconds (`whygit check`); LLM-backed semantic checks plug into the same `DriftFinding` pipeline.
4. **AI-Agent First (MCP Native)**: Every AI coding tool can query `why` and verify `invariants` before/after editing code via standard Model Context Protocol (`whygit mcp`).
5. **Single Static Binary**: Pure-Rust core with zero C toolchain build requirements for maximum portability across Linux, macOS, and Windows.

## 3. Repository Layout (`.intent/`)

```text
<repo-root>/
└── .intent/
    ├── config.toml            # Schema version, default severity, ignore globs
    └── records/
        ├── INT-0001.toml      # Atomic intent record
        └── INT-0002.toml
```

### 3.1 `IntentRecord` Schema (v1)

| Field | Type | Description |
| :--- | :--- | :--- |
| `id` | `string` | Monotonic identifier (`INT-0001`) |
| `title` | `string` | Concise imperative summary |
| `status` | `enum` | `active` \| `superseded` \| `deprecated` \| `draft` |
| `created_at` | `string` | RFC 3339 UTC timestamp |
| `updated_at` | `string` | RFC 3339 UTC timestamp |
| `author` | `string` | Author or agent identifier |
| `tags` | `string[]` | Domain tags (`security`, `perf`, `billing`, etc.) |
| `why` | `string` | Core rationale explaining *why* this exists |
| `context` | `string` | Optional background or incident reference |
| `anchors` | `SymbolAnchor[]` | Code files/symbols guarded by this intent |
| `invariants` | `Invariant[]` | Enforceable rules checked during drift analysis |
| `decisions` | `Decision[]` | Chosen vs. rejected approaches with rationale |
| `supersedes` | `string[]` | Prior intent IDs replaced by this record |
| `commits` | `string[]` | Linked Git commit SHAs |

### 3.2 Invariant Rule Types (v1)

- `anchor_must_exist`: Fails if an anchored file or symbol disappears or is silently deleted.
- `forbidden_pattern`: Fails if the anchored file matches a prohibited regex (e.g., `unwrap\(\)` in hot path, raw SQL concat).
- `required_pattern`: Fails if the anchored file no longer matches a required safeguard regex.
- `require_review_on_touch`: Emits a finding whenever a Git diff modifies an anchored file/symbol without an accompanying intent update.
- `semantic`: Natural-language invariant delegated to external/LLM semantic evaluators.

## 4. Crate Architecture

```text
                ┌──────────────────────────────┐
                │          whygit-cli          │
                │  init|add|list|show|blame|   │
                │  check|anchor|hook|mcp       │
                └──────┬───────┬───────┬───────┘
                       │       │       │
          ┌────────────▼─┐   ┌─▼───────▼───┐   ┌──────────────┐
          │  whygit-mcp  │   │ whygit-check│   │  whygit-git  │
          │ JSON-RPC 2.0 │   │ DriftEngine │   │ git CLI/hooks│
          └──────┬───────┘   └──┬──────┬───┘   └──────┬───────┘
                 │              │      │              │
                 │       ┌──────▼──┐   │              │
                 │       │whygit-  │   │              │
                 │       │anchor   │   │              │
                 │       │RS/TS/PY │   │              │
                 │       └────┬────┘   │              │
                 │            │        │              │
                 └────────────▼────────▼──────────────┘
                        ┌──────────────────┐
                        │   whygit-core    │
                        │ Model/Store/Query│
                        └──────────────────┘
```

## 5. MCP Protocol Surface (`whygit-mcp`)

Transport: Newline-delimited JSON-RPC 2.0 over `stdin`/`stdout` (MCP spec `2024-11-05`).

Exposed Tools:
1. `why_lookup`: Given a `file` path and optional `symbol`, returns all active `IntentRecord`s, invariants, and rejected decisions affecting that code.
2. `why_list_invariants`: Lists all active invariants across the repository (optionally filtered by `tag` or `severity`).
3. `why_check_diff`: Runs `DriftEngine` against the repository and current Git diff, returning structured findings.
4. `why_record_intent`: Creates and persists a new `.intent/records/INT-XXXX.toml` record after validating schema constraints.

## 6. Long-Horizon Roadmap

- **M1 (v0.1 — Today)**: Workspace architecture, `.intent/` TOML store, Git integration, multi-language symbol extractors (Rust, TS/JS, Python), deterministic drift engine, CLI, MCP server, JSON Schema, seed drift benchmark.
- **M2 (v0.2)**: Optional Tree-sitter AST backend, cross-commit symbol rename tracking, fuzzy fingerprint re-anchoring.
- **M3 (v0.3)**: Pluggable LLM semantic drift evaluator + GitHub Action PR reviewer bot.
- **M4 (v0.4)**: Automated `whygit bootstrap` mining historical intent from Git commit logs & PR descriptions.
- **M5 (v1.0)**: Local interactive Intent-Code Evolution Graph Web UI + public Intent-Drift Benchmark leaderboard.
