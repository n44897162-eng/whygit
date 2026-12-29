# whygit Intent Record Protocol Specification v1.1

| Field | Value |
| --- | --- |
| Protocol version | 1.1 |
| Implementation baseline | whygit v0.7.0, whygit-core v0.7.0 |
| Status | Normative |
| Companion schema | `intent.v1.1.schema.json` |
| Predecessor | v1 (backward compatible) |

## 1. Purpose and Conformance

This document defines version 1.1 of the whygit intent record protocol. It is a backward-compatible minor revision of v1. Every valid v1 record is a valid v1.1 record. v1.1 adds two optional capabilities: `SymbolAnchor.body_fingerprint` and `scope` on pattern invariants.

The key words MUST, MUST NOT, REQUIRED, SHALL, SHALL NOT, SHOULD, SHOULD NOT, RECOMMENDED, MAY, and OPTIONAL are to be interpreted as described in RFC 2119 and RFC 8174.

A conforming implementation:

- MUST parse and validate every v1 record without requiring migration.
- MUST accept records that omit `body_fingerprint` and `scope`.
- MUST apply the defaults defined in this document when optional fields are absent.
- MUST reject records that violate the structural constraints in `intent.v1.1.schema.json`.
- MUST enforce the semantic constraints in `IntentRecord::validate()` and the repository rules in `whygit lint`.

## 2. Versioning and Backward Compatibility with v1

v1.1 is additive. It does not remove, rename, or change the type of any v1 field. The only schema additions are:

1. `SymbolAnchor.body_fingerprint`: optional string.
2. `ForbiddenPatternRule.scope`: optional enum `"file" | "symbol"`, default `"file"`.
3. `RequiredPatternRule.scope`: optional enum `"file" | "symbol"`, default `"file"`.

A v1 record that contains no v1.1 fields MUST validate against `intent.v1.1.schema.json` and MUST produce the same check results under v1.1 as under v1. In particular, a pattern invariant without `scope` MUST be evaluated with `scope = "file"`, which is the v1 behavior.

A v1.1 reader MUST accept v1 records. A v1 reader that ignores unknown fields can parse a v1.1 record, but it cannot enforce v1.1 semantics; such a reader MUST NOT be treated as a conforming v1.1 checker. Writers SHOULD emit v1.1 fields only when the record uses the corresponding capability, so records that do not need v1.1 features remain readable by older tooling.

No `schema_version` field is added to `IntentRecord`. The protocol version is selected by the schema used to validate the record and by the whygit implementation version.

## 3. Data Model

### 3.1 IntentRecord

`IntentRecord` is a JSON object with the following fields. Field names are case-sensitive and match the Rust serde model exactly.

| Field | Type | Required | Default | Notes |
| --- | --- | --- | --- | --- |
| `id` | string | yes | none | Matches `^INT-[0-9]{4,}$`. |
| `title` | string | yes | none | Short human-readable title. |
| `status` | enum | yes | none | `active`, `superseded`, `deprecated`, or `draft`. |
| `created_at` | string | yes | none | RFC 3339 timestamp in UTC. |
| `updated_at` | string | yes | none | RFC 3339 timestamp in UTC. |
| `author` | string | yes | none | Record author. |
| `tags` | array of strings | no | `[]` | Free-form tags. |
| `why` | string | yes | none | Motivation for the intent. |
| `context` | string | no | `""` | Additional context. |
| `anchors` | array of `SymbolAnchor` | yes | none | Code locations governed by the intent. |
| `invariants` | array of `Invariant` | yes | none | Rules checked by whygit. |
| `decisions` | array of `Decision` | yes | none | Chosen and rejected alternatives. |
| `supersedes` | array of strings | yes | none | Intent IDs superseded by this record. |
| `commits` | array of strings | yes | none | Commit identifiers associated with the intent. |

Unknown top-level fields are rejected by the v1.1 schema. Implementations MUST NOT silently reinterpret a field with a different type.

### 3.2 SymbolAnchor

`SymbolAnchor` identifies a file or a symbol within a file.

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `file` | string | yes | Repo-relative POSIX path. It MUST use `/` separators, MUST NOT contain `\`, MUST NOT start with `/` or a drive prefix, and MUST NOT contain empty, `.` or `..` path segments. |
| `symbol` | string | no | Symbol name within `file`. |
| `kind` | enum | no | `function`, `method`, `struct`, `enum`, `trait`, `impl`, `interface`, `class`, `type_alias`, `const`, or `module`. |
| `fingerprint` | string | no | Symbol fingerprint. Canonical producers emit `fnv1a64:` followed by 16 lowercase hexadecimal digits. |
| `body_fingerprint` | string | no | v1.1 body-only fingerprint. Canonical producers emit `fnv1a64:` followed by 16 lowercase hexadecimal digits. |

`fingerprint` identifies the full symbol, including its declaration and body. `body_fingerprint` identifies only the symbol body. A signature-only change therefore changes `fingerprint` while leaving `body_fingerprint` unchanged; a body change changes both. Readers MUST treat both values as opaque strings when comparing them and MUST NOT parse the hash algorithm to decide equality.

### 3.3 Invariant

An `Invariant` has four required fields: `id` (matching `^INV-[0-9]{2,}$`, canonically `INV-01`), `description`, `severity` (`info`, `warning`, or `error`), and `rule`.

`rule` is a tagged union with exactly one of the following shapes:

| `type` | Additional fields | Semantics |
| --- | --- | --- |
| `anchor_must_exist` | none | Every anchor in the record MUST resolve. |
| `forbidden_pattern` | `pattern` (required), `scope` (optional, default `file`) | The regular expression MUST NOT match in the selected scope. |
| `required_pattern` | `pattern` (required), `scope` (optional, default `file`) | The regular expression MUST match in the selected scope. |
| `require_review_on_touch` | none | Touching an anchored location requires review. |
| `semantic` | `prompt` (required) | The prompt is evaluated by a semantic reviewer. |

`scope` is valid only on `forbidden_pattern` and `required_pattern`. It MUST be `"file"` or `"symbol"`. Any other value, or a `scope` on another rule type, is a schema error. Pattern strings MUST compile as regular expressions; an invalid pattern is a validation error.

### 3.4 Decision

A `Decision` has three required string fields: `chosen`, `rejected`, and `rationale`. `chosen` records the selected option, `rejected` records the alternative that was not selected, and `rationale` explains the tradeoff.

## 4. Evaluation Scope: `file` vs `symbol`

`scope` controls the text against which `forbidden_pattern` and `required_pattern` are evaluated.

- `scope: "file"` (the default when `scope` is omitted): the pattern is evaluated against the full UTF-8 contents of each anchored file. If several anchors reference the same file, the file is evaluated once and diagnostics are deduplicated. This is the v1 behavior.
- `scope: "symbol"`: the pattern is evaluated against the normalized source span of the anchored symbol identified by `SymbolAnchor.symbol` (and `kind` when present). The evaluation set is every anchor in the same record that declares a `symbol`. Anchors without `symbol` are not part of a symbol-scoped evaluation.

A symbol-scoped rule MUST have at least one anchor with a `symbol` in the record. If no such anchor exists, evaluation MUST emit a configuration diagnostic and MUST NOT report a pass. If an anchor names a symbol that cannot be resolved, the implementation MUST emit a diagnostic with the invariant's severity and MUST NOT silently skip the anchor.

For `forbidden_pattern`, a match in any evaluated symbol is a violation. For `required_pattern`, every evaluated symbol MUST contain at least one match; a symbol without a match is a violation. Scope matching is case-sensitive and uses the same regex engine and flags in every backend.

## 5. `body_fingerprint` and `whygit check --check-body`

`body_fingerprint` is an optional v1.1 field on `SymbolAnchor`. It enables body-level drift detection without treating unrelated edits in the same file as changes to the anchored symbol.

The canonical digest input is the UTF-8 source slice of the symbol body after normalizing line endings to LF and trimming leading and trailing whitespace. The digest is FNV-1a 64-bit over that byte sequence, formatted as `fnv1a64:` followed by 16 lowercase hexadecimal digits. Implementations MUST use the same normalization and digest input in the default backend and in the optional `tree-sitter` backend.

`whygit check --check-body` enables verification of `body_fingerprint`:

1. For each anchor that declares `body_fingerprint`, resolve the anchor and compute the current body fingerprint.
2. If the computed value differs from the recorded value, report a mismatch with the anchor, expected value, and actual value. A mismatch is a check failure.
3. If the anchor cannot be resolved, report the resolution failure. A missing file or symbol is a check failure.
4. Anchors without `body_fingerprint` are skipped for body verification and MUST NOT fail solely because the field is absent. This preserves compatibility with v1 records.
5. Without `--check-body`, `body_fingerprint` is metadata only and MUST NOT cause a check failure.

`whygit lint` SHOULD report a diagnostic when `body_fingerprint` is present without `symbol`, because a body cannot be isolated without a symbol anchor. `whygit check --check-body` MUST treat that combination as a configuration failure rather than guessing a body span.

## 6. `whygit lint` and DAG Rules

`whygit lint` validates the repository's intent set as a whole. It MUST parse every intent record, validate it against the v1.1 schema, run `IntentRecord::validate()`, and then validate the supersession graph.

The supersession graph has one vertex per intent record and a directed edge `A -> B` for every ID `B` listed in `A.supersedes`. `whygit lint` MUST enforce these rules:

1. **Unique identifiers.** Every `id` MUST be unique across the repository. Duplicate IDs are errors.
2. **Valid references.** Every entry in `supersedes` MUST match `^INT-[0-9]{4,}$` and MUST refer to an existing intent record. A dangling reference is an error.
3. **No self-supersession.** A record MUST NOT list its own `id` in `supersedes`.
4. **Acyclic graph.** The supersession graph MUST be a DAG. Any cycle, including a self-loop, is an error. Diagnostics MUST identify the cycle in deterministic order.
5. **Deterministic traversal.** When reporting graph diagnostics or ordering records, `whygit lint` MUST use a deterministic topological order with superseding records before the records they supersede, breaking ties by `id`.

`whygit lint` also checks record-local rules that JSON Schema cannot express: invariant IDs MUST be unique within a record, pattern strings MUST compile, symbol-scoped invariants MUST have at least one symbol anchor, and `body_fingerprint` MUST be paired with `symbol`. Errors cause a non-zero exit status; warnings are reported without failing the run.

## 7. `whygit diff` and `whygit history`

`whygit diff` compares two snapshots of the intent store, such as the working tree and `HEAD`, or two explicit revisions. It MUST apply v1.1 defaults before comparing, so a v1 record without `scope` and a v1.1 record with `"scope": "file"` are equivalent. The diff MUST report added and removed records, changed scalar fields, and changes to anchors, invariants, decisions, `supersedes`, and `commits`. Anchor changes MUST distinguish `fingerprint` changes from `body_fingerprint` changes. The command exits with status 0 when the snapshots are equivalent, 1 when differences exist, and 2 on usage or parse errors.

`whygit history` reconstructs the evolution of an intent record across git commits. It tracks the record by `id`, not by file path, so a record that moves between files remains one history. The history MUST include status transitions, changes to `supersedes`, and changes to anchor `fingerprint` and `body_fingerprint` values. Both `whygit diff` and `whygit history` are read-only and MUST use the same parser, defaults, and validation rules as `whygit check` and `whygit lint`. Malformed records MUST produce diagnostics rather than being silently omitted.

## 8. `whygit bench`

`whygit bench` runs deterministic benchmarks for anchor resolution, fingerprint computation, invariant evaluation, and body checking. It MUST NOT modify intent records or repository files. Benchmark runs MUST use the same normalization, hash algorithm, and scope semantics as `whygit check`, so a benchmark result is comparable with check behavior. When built with the optional `tree-sitter` backend, `whygit bench` MAY report backend-specific timings, but it MUST NOT change the recorded fingerprint values.

## 9. Optional `tree-sitter` AST Backend Parity

The default build uses the built-in parser. Building whygit with the optional Cargo feature `tree-sitter` (`cargo build --features tree-sitter`) enables the AST backend. The backend is optional, but when it is enabled it MUST satisfy the following parity requirements:

1. **Anchor resolution parity.** For every anchor with `symbol` (using `kind` when present), the `tree-sitter` backend and the default backend MUST resolve the same source span or both report the anchor as unresolved. A one-sided resolution is a parity defect.
2. **Fingerprint parity.** For every supported language, both backends MUST produce byte-identical `fingerprint` and `body_fingerprint` values for the same symbol. This requires identical body extraction, LF normalization, whitespace trimming, and FNV-1a 64-bit hashing.
3. **Scope parity.** For every `forbidden_pattern` and `required_pattern` invariant, both backends MUST produce the same match result and the same diagnostics for `scope: "file"` and `scope: "symbol"`.
4. **Diagnostic parity.** Both backends MUST emit the same diagnostic codes, severities, and deterministic ordering for the same repository state.
5. **Unsupported languages.** If the `tree-sitter` backend cannot parse a file or language, it MUST emit an explicit unsupported-language diagnostic and MUST NOT emit a fingerprint that differs from the default backend. Silent fallback to a different extraction algorithm is forbidden.
6. **No side effects.** Both backends MUST be deterministic and MUST NOT access the network or modify repository files while resolving anchors or computing fingerprints.

`whygit check --check-body` and `whygit bench` MUST exercise the same parity rules. A record produced by one backend MUST validate and check identically under the other backend.

## 10. Worked v1.1 TOML Example

`config.toml` uses the same v1 configuration keys in v1.1. The `version` value is the string `"1"`, not an integer.

```toml
version = "1"
default_severity = "error"
ignore_paths = [
  "target/**",
  "vendor/**",
  "crates/whygit-core/tests/fixtures/**",
]
```

In this example, `version = "1"` selects the v1 configuration format, `default_severity = "error"` makes unspecified invariant failures errors, and `ignore_paths` excludes build output, vendored code, and test fixtures from anchor and pattern evaluation. A v1.1 intent record that uses `body_fingerprint` and `scope = "symbol"` is checked under the same configuration; no v1.1-only configuration key is required.

## 11. Conformance Checklist

A conforming v1.1 implementation MUST:

- Validate records against `intent.v1.1.schema.json`.
- Accept v1 records and apply `scope = "file"` when `scope` is absent.
- Support `body_fingerprint` and `whygit check --check-body` with the skip rule for anchors that omit the field.
- Enforce the `whygit lint` DAG rules and record-local checks.
- Implement `whygit diff`, `whygit history`, and `whygit bench` with the semantics above.
- Satisfy `tree-sitter` backend parity when built with `--features tree-sitter`.
