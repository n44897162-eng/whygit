# Contributing to whygit

`whygit` is an open-source Rust Intent-Native Version Control System. It stores the rationale behind code in `.intent/records/`, anchors intent to files and symbols, and uses `DriftEngine` to detect when a change violates a recorded invariant.

Contributions of all sizes are welcome: bug fixes, new language extractors, drift checks, MCP improvements, and documentation.

## Prerequisites

- Rust 1.85 or newer. The workspace uses Edition 2024, which requires Rust 1.85+.
- Git.
- A checkout of the whygit Cargo workspace.

## Workspace architecture

The repository is a Cargo workspace with six crates:

| Crate | Path | Responsibility |
| --- | --- | --- |
| `whygit-core` | `crates/whygit-core` | Domain model (`IntentRecord`, `Invariant`, `Decision`, `SymbolAnchor`), the `.intent/` TOML store, and the query engine. |
| `whygit-git` | `crates/whygit-git` | Git CLI bridge and hook installer. |
| `whygit-anchor` | `crates/whygit-anchor` | `SymbolExtractor` trait, `AnchorRegistry`, and language extractors (`lang_rust.rs`, `lang_ts.rs`, `lang_py.rs`). |
| `whygit-check` | `crates/whygit-check` | `DriftEngine`, the deterministic invariant evaluator. |
| `whygit-mcp` | `crates/whygit-mcp` | stdio JSON-RPC 2.0 MCP server. |
| `whygit-cli` | `crates/whygit-cli` | The `whygit` binary. |

## Build and test

Build the release binary:

```bash
cargo build --release
```

Run the CLI from source:

```bash
cargo run -p whygit-cli -- <subcommand> [flags]
```

Run the full workspace test suite:

```bash
cargo test --workspace
```

Before opening a pull request, make sure `cargo test --workspace` passes and `whygit check --diff` reports no drift.

## Adding a new language

Language support lives in `crates/whygit-anchor`. The crate defines the `SymbolExtractor` trait, an `AnchorRegistry`, and the existing extractors `lang_rust.rs`, `lang_ts.rs`, and `lang_py.rs`. Adding a language means implementing `SymbolExtractor` and registering the implementation with `AnchorRegistry`.

1. **Read the existing extractors.** Open `crates/whygit-anchor` and study the `SymbolExtractor` trait, `AnchorRegistry`, and `lang_rust.rs`, `lang_ts.rs`, and `lang_py.rs`. Match their structure and error handling.
2. **Create the new extractor module.** Add a module such as `crates/whygit-anchor/src/lang_<language>.rs` (for example, `lang_go.rs` for Go) and implement `SymbolExtractor` for the new language. The extractor should recognize the language's file extensions and emit `SymbolAnchor` values for the symbols whygit should anchor intent to, such as functions, methods, and types.
3. **Register the extractor.** Wire the new implementation into `AnchorRegistry` so `whygit anchor` and `whygit blame --symbol` can resolve symbols in the new language. Follow the registration pattern used by `lang_rust.rs`, `lang_ts.rs`, and `lang_py.rs`.
4. **Add tests and fixtures.** Cover representative symbols and edge cases: multiple symbols per file, nested items, and files with no extractable symbols. Run `cargo test --workspace`.
5. **Verify end to end.** Create a sample file in the new language and run:

   ```bash
   whygit anchor <FILE>
   whygit add --title "Anchor Go symbols" --why "Go files need symbol-level intent lookup" --file <FILE> --symbol <SYMBOL>
   whygit blame <FILE> --symbol <SYMBOL>
   ```

   Confirm that `whygit anchor` lists the expected symbols and that `whygit blame` returns the new record.
6. **Update documentation.** If the new language changes user-facing behavior, update `quickstart.md`, `mcp-integration.md`, or this guide.

## Dogfooding rules

whygit tracks its own intent. When you change core architecture, update the `.intent/` records in the same pull request so the repository's intent stays in sync with its code.

Core architecture changes include:

- Domain model changes in `whygit-core` (`IntentRecord`, `Invariant`, `Decision`, `SymbolAnchor`).
- Changes to the `.intent/` TOML store or query engine.
- Changes to `DriftEngine` evaluation semantics in `whygit-check`.
- Changes to the Git bridge or hook installer in `whygit-git`.
- Changes to the `SymbolExtractor` or `AnchorRegistry` contracts in `whygit-anchor`.
- Changes to the MCP server, protocol behavior, or tool schemas in `whygit-mcp`.
- Changes to CLI subcommands, flags, or output contracts in `whygit-cli`.

When you make one of these changes:

1. **Record the intent.** Use `whygit add` (or the MCP `why_record_intent` tool) to create a record that explains the change and why it is needed.
2. **Anchor it.** Point `--file` and `--symbol` at the code you changed so `whygit blame` and `why_lookup` surface the record.
3. **Make it checkable.** Add `--invariant`, `--required-pattern`, and `--forbidden-pattern` when the rule can be expressed as a regex.
4. **Run the check.** Run `whygit check --diff` before pushing. Install the pre-commit hook with `whygit hook install` so `whygit check --diff --staged` runs on every commit.
5. **Commit `.intent/` with the code.** The record and the implementation belong in the same pull request.
6. **Explain rejected alternatives.** If an earlier approach was rejected, say so in the record's `why` or `context` so future contributors and agents understand why it was not chosen.

## Pull request checklist

- [ ] `cargo test --workspace` passes.
- [ ] `whygit check --diff` reports no drift.
- [ ] New behavior is covered by tests.
- [ ] Core architecture changes include updated `.intent/` records.
- [ ] Documentation is updated when CLI flags, MCP tools, or language support change.
