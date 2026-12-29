# whygit v0.5.0

**Release date:** 2026-12-29

> Git tracks *what* changed in code. `whygit` tracks *why* it exists — and guards your engineering intent against AI drift.

`whygit` v0.5.0 is the largest release so far. It expands language coverage to 8 languages (19 extensions), completes the `.intent/` v1 record lifecycle, adds rename-aware re-anchoring, ships a reproducible 60-case benchmark harness, and exposes 6 tools through the native MCP server so AI coding agents can ask "why" before they change code.

## Highlights

### 8 languages, 19 extensions

Structural symbol anchoring now covers Rust, TypeScript/JavaScript, Python, Go, Java, C#, C/C++, and Kotlin. Anchors use deterministic FNV-1a fingerprints, so they stay stable across edits and can be checked without any external toolchain.

### Complete `.intent/` v1 lifecycle

Every record now moves through a full lifecycle with dedicated commands: `init`, `add`, `activate`, `deprecate`, `supersede`, `list`, `show`, `blame`, `status`, `anchor`, and `reanchor`.

- `whygit status` gives a quick health overview of the ledger and its anchors.
- `whygit reanchor` detects rename-drift candidates, and `whygit reanchor --apply` updates affected anchors in one pass.

### Drift detection you can wire into CI

`whygit check --diff` evaluates five invariant rule types — `anchor_must_exist`, `required_pattern`, `forbidden_pattern`, `require_review_on_touch`, and `semantic` (via `WHYGIT_SEMANTIC_CMD`, with semantic evaluator scripts included). Findings can be emitted as `text`, `json`, `markdown` (GitHub PR comment), or `sarif` (SARIF 2.1.0 for GitHub Code Scanning).

### `whygit bench`: 60 cases, 8 languages

The built-in benchmark harness validates 60 curated cross-language Intent-Drift Benchmark cases across all 8 supported languages:

| Metric | Result |
| --- | --- |
| Curated cases | 60 |
| Languages covered | 8 |
| Precision (deterministic rules) | 1.00 |
| Recall (deterministic rules) | 1.00 |

Run it yourself with `whygit bench`; the harness is fully reproducible and ships with the CLI.

### Native MCP server with 6 tools

`whygit mcp` speaks JSON-RPC 2.0 over stdio (protocol `2024-11-05`) and exposes six tools to AI coding assistants:

- `why_lookup`
- `why_list_invariants`
- `why_check_diff`
- `why_record_intent`
- `why_blame_impact`
- `why_reanchor_check`

### From history to graph

- `whygit bootstrap` mines Git commit history for high-signal rationale commits and drafts `.intent/` records automatically.
- `whygit graph` exports a zero-dependency, single-file interactive HTML/SVG Intent-Code Evolution Graph.
- `examples/go-gateway` joins `examples/fintech-ledger` as a runnable showcase repository (Go).

## Quickstart

```bash
# Build from source (Rust 2024; no C toolchain required)
cargo build --release

# Initialize the .intent/ ledger
whygit init

# Draft records from your Git history
whygit bootstrap

# Check the current diff for intent drift
whygit check --diff

# Fix anchors after a rename
whygit reanchor --apply

# Explore intent-code evolution in a single HTML file
whygit graph

# Reproduce the benchmark
whygit bench

# Start the MCP stdio server
whygit mcp
```

## Install and upgrade

- **Requirements:** a Rust toolchain with Rust 2024 Edition support. There are no C toolchain build dependencies.
- **Install from source:** clone the repository, check out `v0.5.0`, and run `cargo build --release`. The binary is written to `target/release/` (`target\release\whygit.exe` on Windows).
- **Upgrade:** fetch the `v0.5.0` tag (or pull the latest `main`) and rebuild with `cargo build --release`. The ledger format remains `.intent/` v1; run `whygit status` and `whygit reanchor` after upgrading to review anchor health.

## Documentation

- [README (Chinese)](README.zh-CN.md)
- [`.intent/` v1 specification](docs/SPEC-v1.md)
- [Quickstart guide](docs/guides/quickstart.md)
- [MCP integration guide](docs/guides/mcp-integration.md)
- [fintech-ledger example](examples/fintech-ledger/README.md)
- [go-gateway example](examples/go-gateway/README.md)

`whygit` is MIT-licensed and tracks its own core invariants in `.intent/records/`.
