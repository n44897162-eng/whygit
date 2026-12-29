# RFC-0002: Symbol Scope, Body Fingerprints, and Optional AST Backends

| Field | Value |
| --- | --- |
| RFC | 0002 |
| Title | Symbol Scope and AST |
| Status | Implemented in whygit v0.6.0 |
| Components | `whygit-core`, `whygit-cli`, `whygit-mcp` |
| Date | 2026-12-29 |
| Normative language | MUST, MUST NOT, SHOULD, MAY |

## 1. Abstract

This RFC specifies the v0.6.0 intent-verification model for `whygit`. It defines `PatternScope` with `file` and `symbol` modes, the `Symbol::fingerprint()` and `Symbol::body_fingerprint(source)` digests, the `whygit lint` validation rules and `LINT-*` error codes, the `whygit diff` and `whygit history` review commands, and the optional `Tree-sitter` AST backend behind the existing `SymbolExtractor` trait. The default build remains pure Rust with zero C dependency; the `tree-sitter` Cargo feature is an explicit opt-in for repositories that need AST precision around complex macros and nested lambdas.

## 2. Motivation

`whygit` anchors intent records in `.intent/records/` to code symbols and verifies that the implementation continues to satisfy the recorded invariants. Before v0.6.0, pattern checks operated at file granularity. That model has four practical weaknesses:

1. **Sibling false positives.** A file-scoped `forbidden_pattern` can match a sibling helper or a `#[cfg(test)]` block that is unrelated to the anchored symbol. A rule forbidding `panic!` in a production function should not fail because a test module in the same file uses `panic!` as an assertion aid.
2. **Silent body drift.** A signature-only digest cannot detect a behavior change when the symbol name, parameters, and return type remain identical. A function can keep its signature while its body changes from bounded retries to an unbounded loop.
3. **Intent-graph corruption.** Records can contain duplicate invariant IDs, invalid timestamps, dangling `supersedes` references, or supersession cycles. These defects make audit and history unreliable and must be detected before checks run.
4. **Review friction.** Reviewers need a semantic view of intent changes between a base revision and the working tree, plus a commit-level lineage for a single record. Raw `git diff` over TOML files does not communicate added, modified, or removed intent clearly.

The AST roadmap addresses a fifth concern: line- and brace-based symbol extraction is adequate for ordinary Rust items, but macro-heavy code and nested lambdas can produce ambiguous spans. A Tree-sitter backend improves span precision without forcing every user to install a C toolchain.

## 3. Goals and Non-Goals

### 3.1 Goals

- Define `PatternScope` in `whygit-core` with `file` as the default and `symbol` as the opt-in precise mode.
- Define `Symbol::slice_source` as the single source of truth for the 1-based line slice scanned in `symbol` mode.
- Define `Symbol::fingerprint()` as an FNV-1a 64-bit signature digest and `Symbol::body_fingerprint(source)` as a whitespace-normalized body digest.
- Define `whygit lint [--json]` and the MCP tool `why_lint` with deterministic validation rules and stable error codes.
- Define `whygit diff [BASE_REF]` and `whygit history <ID> [--limit 20]` for intent review and audit.
- Define an optional `tree-sitter` Cargo feature behind `SymbolExtractor` while preserving a zero-C-dependency default build.

### 3.2 Non-Goals

- Full type checking, borrow checking, or semantic equivalence of programs.
- Replacing the compiler, `rust-analyzer`, or a test suite.
- Requiring a network service or a C compiler for the default build.
- Performing regex-intersection analysis for pattern conflicts; `LINT-CONFLICT` is deliberately direct.
- Providing a cryptographic integrity guarantee; the fingerprints are drift detectors, not signatures.

## 4. Terminology

- **Intent record**: a TOML file at `.intent/records/<ID>.toml` describing intent, status, supersession links, and invariants.
- **Anchor**: the symbol reference in an intent record that binds an invariant to code.
- **Symbol**: an extracted code item with a name, kind, signature, body, and source span. The span is converted to a 1-based line range for `Symbol::slice_source`.
- **Pattern rule**: an invariant using `required_pattern` or `forbidden_pattern`.
- **Semantic invariant**: an invariant represented by `InvariantRule::Semantic { prompt }`; its evaluation contract is specified in the semantic-drift guide.
- **Supersession DAG**: the directed graph whose vertices are record IDs and whose edges point from a record to each ID listed in its `supersedes` field.

## 5. `PatternScope` Specification

`whygit-core` defines:

```rust
pub enum PatternScope {
    File,
    Symbol,
}
```

The serialized values are `file` and `symbol`. `file` is the default when a record does not select a scope, preserving compatibility with earlier releases.

### 5.1 `file` Scope

In `file` scope, a pattern rule scans the entire anchored file. This is the historical behavior and remains appropriate when an invariant is intentionally file-wide, such as a module-level ban on an unsafe API or a requirement that every public item in a file carry a documentation attribute.

`file` scope MUST remain the default. Existing records that omit a scope selector MUST continue to behave exactly as they did before v0.6.0.

### 5.2 `symbol` Scope

In `symbol` scope, a pattern rule scans ONLY the extracted 1-based line slice of the anchored symbol. The slice is produced by `Symbol::slice_source`; no other line in the file is in scope.

The normative algorithm is:

1. Resolve the record's anchor to a `Symbol` using the active `SymbolExtractor`.
2. Obtain the symbol's 1-based line range from the extractor.
3. Call `Symbol::slice_source` to obtain the source lines for that range.
4. Run `required_pattern` and `forbidden_pattern` matching against that slice only.
5. Report matches with the original file path and line numbers so diagnostics remain actionable.

`Symbol::slice_source` MUST preserve the original line content and ordering. It MUST NOT re-indent, reformat, or synthesize lines. A match inside the symbol slice is a real match in the source; a match outside the slice is invisible to a `symbol`-scoped rule.

If the anchor cannot be resolved to a symbol, a `symbol`-scoped check MUST fail closed with an anchor-resolution error. It MUST NOT silently fall back to `file` scope. Falling back would reintroduce the false positives that `symbol` scope exists to prevent and would make a broken anchor look like a passing check.

### 5.3 Scope Boundaries and Examples

Consider `src/retry.rs` containing a production function `retry_request` and a sibling test module:

```rust
pub fn retry_request(attempts: u32) -> Result<Response, Error> {
    // production implementation
}

#[cfg(test)]
mod tests {
    #[test]
    fn retry_request_handles_failure() {
        panic!("expected failure path");
    }
}
```

A record anchored to `retry_request` with `forbidden_pattern = "panic!"` behaves as follows:

- `scope = "file"`: the rule scans the whole file and matches the `panic!` inside `#[cfg(test)] mod tests`, producing a false positive.
- `scope = "symbol"`: the rule scans only the 1-based line slice returned by `Symbol::slice_source` for `retry_request`, so the test module is outside the slice and does not match.

The slice is line-based, not a semantic subtree filter. If the anchored symbol contains nested items, closures, or inline modules, those lines are inside the slice and remain in scope. Sibling items, imports, file-level attributes, and `#[cfg(test)]` blocks outside the symbol span are excluded. Macro expansion is not performed by the default extractor; matching operates on source text, not expanded tokens.

## 6. Symbol Fingerprints

`whygit` uses two non-cryptographic digests to distinguish signature drift from silent body drift.

### 6.1 `Symbol::fingerprint()`

`Symbol::fingerprint()` returns an FNV-1a 64-bit digest of the symbol signature. FNV-1a uses the standard 64-bit offset basis `0xcbf29ce484222325` and prime `0x100000001b3`. The digest is deterministic for identical signature input and is intended for fast change detection, not adversarial integrity.

A change in `Symbol::fingerprint()` indicates signature drift: the symbol's name, parameters, return type, visibility, or other signature-level representation changed. The exact signature string is extractor-defined, but it MUST be stable for unchanged source under the same extractor version.

### 6.2 `Symbol::body_fingerprint(source)`

`Symbol::body_fingerprint(source)` returns a digest of the symbol body after whitespace normalization. Normalization collapses runs of whitespace to a single space and trims leading and trailing whitespace before hashing. This makes formatting-only edits invisible while preserving changes to identifiers, operators, literals, control flow, and comments.

The method takes `source` because the body must be extracted from the source text associated with the symbol. The body digest is computed separately from `Symbol::fingerprint()` so that a record can distinguish a signature change from a body-only change.

### 6.3 Drift Matrix

| Signature fingerprint | Body fingerprint | Interpretation |
| --- | --- | --- |
| unchanged | unchanged | No drift detected. |
| changed | any | Signature drift; review the contract change. |
| unchanged | changed | Silent body drift; review behavior while name and signature stayed identical. |
| symbol missing | not computed | Anchor unresolved or symbol removed; the check fails closed. |

Because FNV-1a is not collision-resistant, a 64-bit collision is possible in principle. `whygit` treats the digest as a high-signal heuristic and SHOULD pair it with source review or deterministic checks for security-critical invariants. Whitespace normalization does not strip comments or literals; a comment-only edit can change `body_fingerprint` and SHOULD be reviewed as a body change rather than ignored.

## 7. `whygit lint` and `why_lint`

`whygit lint [--json]` validates the `.intent/records/` directory. The MCP tool `why_lint` exposes the same validation result to agent clients. The `--json` flag emits machine-readable findings; each finding carries its `LINT-*` code, severity, record identifier, and human-readable message.

### 7.1 Validation Pipeline

The linter runs in a deterministic order:

1. Discover `.intent/records/*.toml` and parse each record.
2. Validate schema and field types (`LINT-SCHEMA`).
3. Validate timestamp ordering (`LINT-TIME`).
4. Validate invariant identifier uniqueness (`LINT-DUP-INV`).
5. Validate supersession references (`LINT-SELF-SUPERSEDE`, `LINT-DANGLING-REF`).
6. Run full depth-first cycle detection on the supersession DAG (`LINT-CYCLE`).
7. Detect direct pattern conflicts (`LINT-CONFLICT`).
8. Emit orphan `superseded` warnings.

Findings MUST be sorted deterministically, at minimum by record identifier and then by code, so CI output and JSON snapshots are stable.

### 7.2 Error Codes

| Code | Severity | Condition | Required behavior |
| --- | --- | --- | --- |
| `LINT-SCHEMA` | Error | Malformed TOML, missing required field, wrong field type, or invalid enum value. | Report the record path and the failing field. |
| `LINT-TIME` | Error | `updated_at` is earlier than `created_at`; the rule is `updated_at >= created_at`. | Report both timestamps. |
| `LINT-DUP-INV` | Error | Two invariants in a record share the same invariant ID. | Report the duplicate ID and both locations. |
| `LINT-SELF-SUPERSEDE` | Error | A record lists its own ID in `supersedes`. | Report the self-reference. |
| `LINT-DANGLING-REF` | Error | A `supersedes` entry names a record ID that does not exist in `.intent/records/`. | Report the source record and missing target. |
| `LINT-CYCLE` | Error | Full DFS finds a cycle of length two or more in the supersession DAG. | Report the cycle path in traversal order. |
| `LINT-CONFLICT` | Error | The same pattern text is both required and forbidden in the same record and scope. | Report the conflicting pattern and scope. |

`LINT-SELF-SUPERSEDE` classifies a direct self-reference. `LINT-CYCLE` covers cycles among distinct records, such as `A -> B -> C -> A`, and MUST use full depth-first search rather than checking only direct edges. The DFS uses three colors: unvisited, on-stack, and complete. An edge to an on-stack vertex yields a cycle; the reported path is reconstructed from the active stack.

`LINT-CONFLICT` is a direct conflict check. It compares `required_pattern` and `forbidden_pattern` values within the same record and scope. It does not attempt regex-intersection or language-level equivalence analysis. A pattern that is required in one invariant and forbidden in another invariant of the same record and scope is a direct conflict and MUST be reported.

### 7.3 Orphan `superseded` Warnings

A record whose status is `superseded` but which is not referenced by any other record's `supersedes` field is an orphan. The linter reports an orphan `superseded` warning. Warnings are advisory and do not change the lint exit status; coded `LINT-*` findings are errors and cause a non-zero exit.

### 7.4 Exit Status and JSON

`whygit lint` exits zero when no errors are present, including when only orphan warnings are emitted. It exits non-zero when at least one `LINT-*` error is present or when the records directory cannot be read. `whygit lint --json` MUST write a single JSON document to stdout and MUST NOT mix human-readable progress text into stdout. The MCP tool `why_lint` returns the same finding set and severities.

## 8. `whygit diff` and `whygit history`

### 8.1 `whygit diff [BASE_REF]`

`whygit diff` compares `.intent/records/` at `BASE_REF` with the working tree. `BASE_REF` defaults to `HEAD`. The output is a semantic intent diff, not a raw TOML text diff:

- `+` marks a record added in the working tree.
- `~` marks a record modified or status-changed between `BASE_REF` and the working tree.
- `-` marks a record removed from the working tree.

Records are keyed by record ID. A rename appears as `-` for the old ID and `+` for the new ID. Output is sorted by record ID for stable review. Status transitions, such as `active` to `superseded`, are called out as `~` changes. The command is read-only and does not mutate Git state.

`whygit diff` answers "what intent changed?" It is distinct from `whygit check --diff`, which evaluates checks over a change set. Reviewers can run `whygit diff origin/main` before a pull request to inspect intent changes independently of code changes.

### 8.2 `whygit history <ID> [--limit 20]`

`whygit history` prints the Git commit lineage of `.intent/records/<ID>.toml` plus linked code commits. The record-file history shows when the intent was created, edited, superseded, or otherwise changed. Linked code commits show when anchored code associated with the record changed, connecting intent edits to implementation edits.

`--limit` caps the number of entries and defaults to `20`. The command is read-only. It is intended for audit, incident review, and understanding why an invariant exists. If the record file has no Git history, the command reports that condition without failing the repository state.

## 9. Optional `Tree-sitter` AST Backend

### 9.1 Feature Boundary

`whygit` keeps symbol extraction behind the existing `SymbolExtractor` trait. The default build uses the pure-Rust extractor and MUST NOT require a C compiler, a C runtime, or Tree-sitter grammar crates. The optional Cargo feature is named `tree-sitter`. Enable it on the `whygit-core` dependency in the consuming manifest, or build the workspace with:

```bash
cargo build --features tree-sitter
```

Enabling `tree-sitter` selects a Tree-sitter-backed `SymbolExtractor` implementation. The feature is additive: `PatternScope`, `Symbol::fingerprint()`, `Symbol::body_fingerprint(source)`, `whygit lint`, `whygit diff`, and `whygit history` keep the same contracts regardless of backend.

### 9.2 Extractor Contract

A `SymbolExtractor` implementation is responsible for:

- Parsing source text for a file.
- Producing `Symbol` values with name, kind, signature, body, and source span.
- Converting spans to 1-based line ranges used by `Symbol::slice_source`.
- Reporting extraction errors without silently inventing symbols.

The Tree-sitter backend parses source into a concrete syntax tree and derives symbol spans from AST node boundaries. This improves precision for macro-heavy code and nested lambdas, where brace counting or line heuristics can misidentify the end of a symbol. The backend SHOULD use grammar queries to identify item nodes and MUST map byte spans to 1-based line ranges consistently with the default extractor.

### 9.3 Macro and Lambda Handling

Tree-sitter sees macro invocations and closures as structured nodes. The backend can therefore keep a macro invocation inside the enclosing symbol span while excluding sibling items that appear later in the file. For nested lambdas, the backend can distinguish the outer symbol body from nested closures and preserve the outer span for `Symbol::slice_source`. The backend does not expand macros; it improves source-span precision, not macro expansion semantics.

If parsing fails or a grammar cannot represent a construct, the extractor returns an extraction error. A `symbol`-scoped check MUST fail closed on that error rather than falling back to `file` scope.

### 9.4 Build, Performance, and Compatibility

- **Default build**: `cargo build` uses the pure-Rust extractor and requires no C toolchain.
- **AST build**: `cargo build --features tree-sitter` compiles the optional grammar dependencies and requires a working C compiler.
- **CI matrix**: the project SHOULD test both the default feature set and the `tree-sitter` feature set so span behavior stays aligned.
- **Caching**: extraction results MAY be cached by file path and content hash; cache keys MUST include the extractor backend and grammar version.
- **Compatibility**: fingerprints are extractor-defined. Switching backends can change signature or body digests for the same source, so a backend migration SHOULD be reviewed as a fingerprint-affecting change.

## 10. Security, Testing, and Rollout

Pattern matching and fingerprinting operate on untrusted repository text. Implementations MUST bound file sizes and line lengths, MUST NOT execute code while extracting symbols, and MUST treat regex compilation failures as check errors rather than silent passes. `whygit lint` MUST NOT follow symlinks outside the repository root when discovering records.

Tests for this RFC cover:

- `file` default compatibility and `symbol` slice isolation against sibling helpers and `#[cfg(test)]` blocks.
- `Symbol::slice_source` line numbering and preservation of original text.
- FNV-1a 64-bit test vectors for `Symbol::fingerprint()` and whitespace-normalized `Symbol::body_fingerprint(source)`.
- Every `LINT-*` code, including multi-node `LINT-CYCLE` paths and orphan `superseded` warnings.
- `whygit diff` markers for added, modified, status-changed, and removed records.
- `whygit history` limits and linked code commits.
- Feature-gated Tree-sitter extraction for macros and nested lambdas, plus default-build verification that no C dependency is introduced.

Rollout is incremental: existing records keep `file` scope; maintainers opt into `symbol` scope where false positives are observed; `whygit lint` runs in CI before checks; `whygit diff` and `whygit history` support review; the `tree-sitter` feature is enabled only by repositories that need AST precision.

## 11. Alternatives Considered

- **Make `symbol` the default.** Rejected because it would change existing record behavior and break file-wide invariants.
- **Fall back to `file` when an anchor is unresolved.** Rejected because it hides broken anchors and reintroduces false positives.
- **Use a cryptographic hash for fingerprints.** Rejected for the default path because FNV-1a is faster and sufficient for drift detection; cryptographic integrity is a separate concern.
- **Require Tree-sitter in the default build.** Rejected because it adds a C toolchain requirement and expands the default dependency surface.
- **Detect regex intersections in `LINT-CONFLICT`.** Rejected for v0.6.0 because direct conflicts are deterministic, explainable, and cheap; deeper analysis belongs in a future opt-in analyzer.

## 12. Summary

v0.6.0 makes intent verification precise without making it heavy. `PatternScope` lets records choose between file-wide and symbol-only scanning; `Symbol::slice_source` defines the exact 1-based slice; `Symbol::fingerprint()` and `Symbol::body_fingerprint(source)` separate signature drift from silent body drift; `whygit lint` and `why_lint` protect the intent graph; `whygit diff` and `whygit history` make intent changes reviewable; and the optional `tree-sitter` feature provides an AST path behind `SymbolExtractor` while the default build stays pure Rust with zero C dependency.
