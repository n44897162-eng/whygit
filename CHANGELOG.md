# Changelog

All notable changes to `whygit` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.7.0] - 2026-12-29

### Added

- Optional **Tree-sitter AST backend** behind `--features tree-sitter` (`whygit-anchor` & `whygit-cli`), providing Tree-sitter CST parsing for Rust, TypeScript/JS, and Python while preserving the default zero-C-dependency pure-Rust build.
- **`body_fingerprint`** tracking on `SymbolAnchor` and `whygit check --check-body` to detect silent symbol body drift even when name and signature stay identical.
- **`run_llm_eval.py --scorer whygit`**, invoking the real `whygit` binary for symbol-scoped A/B LLM intent-preservation scoring.
- **80-case cross-8-language Intent-Drift Benchmark** (adding 10 complex AST/method-scoped torture cases `BENCH-71`..`BENCH-80`).
- **`examples/cpp-firmware`**: safety-critical embedded C++ enterprise showcase using `scope = "symbol"`.
- **Protocol v1.1 Schema & Spec**: `docs/schema/intent.v1.1.schema.json`, `docs/schema/sample_v1_1_valid.json`, and `docs/SPEC-v1.1.md`.
- **Cross-platform release & packaging**: `.github/workflows/release.yml` (including `--features tree-sitter` builds & SHA256 checksums), Homebrew formula, Scoop manifest, POSIX `install.sh`, and installation/FAQ guides.

## [0.6.0] - 2026-12-29

### Added

- **`PatternScope` (`scope = "symbol"` vs `"file"`)** for surgical function/method-body invariant checking without false positives from sibling helpers or test blocks.
- **`whygit lint`** full `.intent/` DAG cycle (`LINT-CYCLE`) and conflicting-rule (`LINT-CONFLICT`) linter, plus **`why_lint`** as the 7th MCP tool.
- **`whygit diff [BASE_REF]`** and **`whygit history <ID>`** for semantic intent evolution tracking.
- **VS Code Extension (`editors/vscode-whygit`)** with live Diagnostics, Hover blame, Graph viewer, and Status commands.
- **A/B LLM Intent-Preservation Benchmark Harness** (`benchmarks/llm-eval/run_llm_eval.py`).
- **`examples/java-payments`**: enterprise Java showcase demonstrating `scope = "symbol"`.

## [0.5.0] - 2026-12-29

### Added

- **8-language coverage across 19 file extensions**: Rust, TypeScript/JavaScript, Python, Go, Java, C#, C/C++, and Kotlin. This release adds C/C++ and Kotlin extractors on top of the existing Rust, TypeScript/JavaScript, Python, Go, Java, and C# support.
- **Full `.intent/` v1 record lifecycle**: `init`, `add`, `activate`, `deprecate`, `supersede`, `list`, `show`, `blame`, `status`, `anchor`, and `reanchor`.
- **`whygit reanchor`**: rename-drift candidate detection for structurally anchored symbols, with `whygit reanchor --apply` to update affected anchors in one pass.
- **`whygit status`**: ledger and anchor health overview.
- **`whygit bench`**: built-in reproducible benchmark harness validating 60 curated cross-language Intent-Drift Benchmark cases across all 8 supported languages, reporting 1.00 precision and 1.00 recall on deterministic rules.
- **Native MCP server with 6 tools**: `whygit mcp` (JSON-RPC 2.0 over stdio, protocol `2024-11-05`) exposes `why_lookup`, `why_list_invariants`, `why_check_diff`, `why_record_intent`, `why_blame_impact`, and `why_reanchor_check`.
- **Semantic evaluator scripts** for the `semantic` invariant rule, invoked through `WHYGIT_SEMANTIC_CMD`.
- **`examples/go-gateway`**: runnable Go showcase repository for intent records and drift checks.

### Changed

- `whygit check --diff` covers the full set of five invariant rule types — `anchor_must_exist`, `required_pattern`, `forbidden_pattern`, `require_review_on_touch`, and `semantic` — and emits findings as `text`, `json`, `markdown` (GitHub PR comment), or `sarif` (SARIF 2.1.0 for GitHub Code Scanning).

## [0.4.0]

### Added

- **`whygit graph`**: exports a zero-dependency, single-file interactive HTML/SVG Intent-Code Evolution Graph.
- **`examples/fintech-ledger`**: runnable showcase repository spanning Rust, TypeScript, and Python.

## [0.3.0]

### Added

- **SARIF 2.1.0 output** for drift checks, enabling integration with GitHub Code Scanning.
- **Markdown PR Bot output**: drift findings rendered as GitHub PR comment Markdown.
- **`whygit bootstrap`**: mines Git commit history for high-signal rationale commits and drafts `.intent/` records automatically.

## [0.2.0]

### Added

- **Go, Java, and C# language support** for structural symbol anchoring.
- **Deterministic FNV-1a fingerprints** for stable symbol anchoring across edits.

## [0.1.0]

### Added

- Initial `.intent/` TOML ledger.
- Structural symbol anchors for Rust, TypeScript/JavaScript, and Python.
- `DriftEngine` for detecting intent drift in code changes.
- `whygit` command-line interface.
- Initial MCP server (`whygit mcp`).
