# whygit Intent Record Protocol — v1 Specification

**Status:** Normative v1  
**Date:** 2026-12-29  
**Schema:** `intent.v1.schema.json` (JSON Schema Draft 2020-12)  
**Sample record:** `sample_valid.json`

## 1. Scope and Conformance

This document specifies version 1 of the `whygit` intent record protocol. It defines the `.intent/` repository layout, the `config.toml` configuration model, identifier allocation, record lifecycle, symbol anchors, invariants, decisions, and validation behavior. The companion JSON Schema `intent.v1.schema.json` is the normative structural model for the JSON representation of an `IntentRecord`; TOML records under `.intent/records/` carry the same field names, enum values, and nesting.

The key words MUST, MUST NOT, REQUIRED, SHALL, SHALL NOT, SHOULD, SHOULD NOT, MAY, and OPTIONAL are to be interpreted as described in RFC 2119 and RFC 8174. A conforming producer emits records that satisfy this specification and the JSON Schema. A conforming validator enforces the structural and semantic rules defined here.

## 2. Directory Layout

Every v1 repository that uses `whygit` stores its intent data in a top-level `.intent/` directory:

```text
<repo>/
  .intent/
    config.toml
    records/
      INT-0001.toml
      INT-0002.toml
      INT-0003.toml
```

- `.intent/` MUST be located at the repository root and SHOULD be committed to Git with the rest of the project.
- `.intent/config.toml` is the repository-level configuration file. It is REQUIRED for a v1 repository.
- `.intent/records/` contains one TOML file per intent record. The filename MUST be `<id>.toml`, where `<id>` is the record's `id` field, for example `INT-0001.toml`.
- Record identifiers are unique within a repository. Two files MUST NOT declare the same `id`.
- Files in `.intent/records/` whose names do not match `INT-<digits>.toml` are not v1 records and MUST be ignored by v1 readers.
- All text files in `.intent/` MUST be UTF-8. TOML files SHOULD use LF line endings and SHOULD NOT contain a byte-order mark.

## 3. Repository Configuration: `.intent/config.toml`

`config.toml` is a TOML document with three v1 fields:

| Field | Type | Required | Default | Meaning |
| --- | --- | --- | --- | --- |
| `version` | string | yes | none | Protocol version. MUST be `"1"` for this specification. |
| `default_severity` | string enum | no | `"error"` | Severity applied to an invariant when its `severity` field is omitted. Allowed values: `"info"`, `"warning"`, `"error"`. |
| `ignore_paths` | array of strings | no | `[]` | Repository-relative POSIX path prefixes excluded from automatic anchor existence and pattern checks. |

`ignore_paths` entries MUST be repository-relative POSIX paths using forward slashes. They MUST NOT start with `/`, MUST NOT contain `\`, and MUST NOT contain `.` or `..` segments. A repository path is ignored when it equals an entry or begins with `<entry>/`. For example, an entry `"vendor"` ignores `vendor/lib.rs` and `vendor/nested/mod.rs`, but does not ignore `vendor_tools/lib.rs`.

Automatic validators MUST skip anchor existence checks and regex pattern scans for anchors whose `file` is ignored. Review-oriented and semantic rules MAY still report findings for ignored paths. Unknown keys in `config.toml` are reserved for future versions; v1 writers MUST NOT emit them, and v1 readers MAY ignore them.

Example `.intent/config.toml`:

```toml
version = "1"
default_severity = "error"
ignore_paths = ["target", "vendor", "crates/whygit-core/src/generated"]
```

A reader that encounters a `version` other than `1` MUST reject the repository configuration with a clear version error. It MUST NOT silently interpret a newer configuration as v1.

## 4. Record Model

An intent record is a TOML document whose top-level keys map to the `IntentRecord` structure. The JSON representation uses the same field names and enum values. The complete structural model is defined by `intent.v1.schema.json`.

| Field | Type | Required | Default | Constraints |
| --- | --- | --- | --- | --- |
| `id` | string | yes | none | Matches `^INT-[0-9]{4,}$`, for example `INT-0001`. |
| `title` | string | yes | none | Non-empty summary of the intent. |
| `status` | string enum | yes | none | One of `"active"`, `"superseded"`, `"deprecated"`, `"draft"`. |
| `created_at` | string | yes | none | RFC 3339 UTC timestamp, for example `2026-12-29T10:30:00Z`. |
| `updated_at` | string | yes | none | RFC 3339 UTC timestamp; MUST NOT precede `created_at`. |
| `author` | string | yes | none | Non-empty author identifier or display name. |
| `tags` | array of strings | no | `[]` | Free-form labels for grouping and search. |
| `why` | string | yes | none | Non-empty rationale explaining why the intent exists. |
| `context` | string | no | `""` | Background, constraints, and supporting detail. |
| `anchors` | array of `SymbolAnchor` | yes | none | Code locations that embody or constrain the intent. |
| `invariants` | array of `Invariant` | yes | none | Rules that protect the intent. |
| `decisions` | array of `Decision` | yes | none | Recorded choices with rejected alternatives and rationale. |
| `supersedes` | array of strings | yes | none | Earlier `INT-XXXX` identifiers replaced by this record. |
| `commits` | array of strings | yes | none | Git commit SHAs associated with the intent. |

At the record top level, all fields except `tags` and `context` are required. `tags` defaults to an empty array and `context` defaults to an empty string when omitted. Unknown fields MUST be rejected by the v1 schema. Collection fields MUST be emitted explicitly by canonical producers, using empty arrays when there are no entries.

Timestamps use the canonical UTC form `YYYY-MM-DDTHH:MM:SSZ` or `YYYY-MM-DDTHH:MM:SS.<fraction>Z`. The trailing `Z` is required. A validator MUST verify that the value is a real calendar date and time, and that `updated_at` is greater than or equal to `created_at`. `created_at` is immutable after creation; every write that changes a record MUST advance `updated_at`.

`commits` entries are Git object names: 7 to 64 lowercase hexadecimal characters. Full 40-character SHA-1 values are canonical; abbreviated SHA-1 values and 64-character SHA-256 values are accepted. A validator SHOULD warn when a listed commit cannot be resolved in the repository.

In TOML, scalar values and arrays of scalars MUST appear before the first array-of-tables section. In particular, `supersedes` and `commits` MUST be placed before `[[anchors]]`, `[[invariants]]`, or `[[decisions]]`; otherwise TOML would attach them to the preceding table rather than to the record root. The worked example in Section 12 follows this ordering.

## 5. Identifier Allocation (`INT-0001`)

Intent identifiers are strings of the form `INT-` followed by four or more decimal digits. `INT-0001` is the first record in a repository. Identifiers are allocated monotonically and are never reused, even after a record becomes `superseded` or `deprecated`.

Allocation procedure for a new record:

1. Read all filenames in `.intent/records/` that match `^INT-([0-9]{4,})\.toml$`.
2. Parse the numeric suffix of each matching filename and compute the maximum value `N`. If no records exist, treat `N` as `0`.
3. Allocate `N + 1`, formatted with at least four digits and zero-padded on the left. For example, after `INT-0009` the next identifier is `INT-0010`; after `INT-9999` the next identifier is `INT-10000`.
4. Create `.intent/records/<id>.toml` atomically. If a concurrent writer creates the same file first, re-read the directory and retry with the next value.

`INT-0000` is not allocated. The numeric suffix is an opaque allocation counter, not a priority or ordering guarantee beyond creation order. The filename MUST equal `<id>.toml`; a mismatch between filename and `id` is a validation error.

`supersedes` entries MUST match `^INT-[0-9]{4,}$`, MUST refer to existing records, MUST NOT refer to the record itself, and MUST NOT form a cycle. When record B supersedes record A, B's `supersedes` array contains A's identifier, and A's status is `superseded` once B becomes `active`.

## 6. Lifecycle and State Transitions

A record has one of four statuses: `draft`, `active`, `superseded`, or `deprecated`.

```text
draft --activate--> active --supersede--> superseded
                      |
                      +--deprecate--> deprecated
```

| From | To | Trigger | Requirements |
| --- | --- | --- | --- |
| `draft` | `active` | Review and acceptance | Record validates structurally; all `error` invariants pass; anchors resolve. |
| `active` | `superseded` | A successor replaces this intent | Successor is `active` and lists this record's `id` in its `supersedes` array. |
| `active` | `deprecated` | Retirement without a successor | Record remains readable; rationale is recorded in `why`, `context`, or the transition commit message. |
| `draft` | `draft` | Editing a draft | `updated_at` advances; validation is rerun. |
| `active` | `active` | Editing an active record | `updated_at` advances; validation is rerun; decisions and invariants remain consistent. |

`superseded` and `deprecated` are terminal states. A v1 record MUST NOT transition out of either state. Direct transitions from `draft` to `superseded` or `deprecated` are not part of v1; a draft is either activated first or removed before activation. Active records MUST NOT be deleted; they are retired by transitioning to `superseded` or `deprecated`. Draft records MAY be deleted before activation.

A record in `superseded` status MUST be referenced by at least one `active` record's `supersedes` array. A record in `deprecated` status MUST NOT be the target of a new active supersession. Status changes are recorded in Git history; v1 does not maintain a separate transition log inside the record.

## 7. Symbol Anchors

`anchors` is an array of `SymbolAnchor` objects. Each anchor identifies a code location that embodies, constrains, or explains the intent.

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `file` | string | yes | Repository-relative POSIX path using forward slashes only. |
| `symbol` | string | no | Symbol name, for example `IntentStore::save` or `handle_webhook`. |
| `kind` | string enum | no | Symbol kind: `function`, `method`, `struct`, `enum`, `trait`, `impl`, `interface`, `class`, `type_alias`, `const`, or `module`. |
| `fingerprint` | string | no | Opaque fingerprint used to detect symbol drift. |

The `file` value MUST be non-empty and MUST satisfy all of the following:

- It is relative to the repository root; it MUST NOT start with `/`.
- It uses `/` as the only path separator; it MUST NOT contain `\`.
- It MUST NOT contain empty segments (`//`), a `.` segment, or a `..` segment.
- It MUST NOT end with `/`.
- It MUST NOT start with a Windows drive prefix such as `C:/`.

Valid examples include `crates/whygit-core/src/intent/store.rs`, `src/lib.rs`, and `.intent/config.toml`. Invalid examples include `/etc/passwd`, `src\lib.rs`, `src//lib.rs`, `src/./lib.rs`, `src/../lib.rs`, `src/lib.rs/`, and `C:/repo/src/lib.rs`.

`symbol` is optional. When present, it MUST be non-empty. A qualified name such as `IntentStore::save` identifies an associated item; a plain name such as `handle_webhook` identifies a free item. `kind` is optional and, when present, MUST be one of the eleven values listed above. `fingerprint` is optional and, when present, MUST be non-empty. Version 1 does not prescribe a fingerprint algorithm; producers SHOULD use a stable algorithm-prefixed digest such as `sha256:<hex>` so that drift checks are reproducible.

Anchors are declarative. Their order is preserved for display but is not semantically significant. Duplicate anchors SHOULD be avoided. An anchor whose `file` matches `ignore_paths` remains in the record, but automatic anchor existence and pattern checks skip it.

JSON representation of one anchor:

```json
{
  "file": "crates/whygit-core/src/intent/store.rs",
  "symbol": "IntentStore::save",
  "kind": "method",
  "fingerprint": "sha256:9f2c1a7e4b6d8f0a3c5e7b9d1f2a4c6e8b0d2f4a6c8e0b2d4f6a8c0e2b4d6f8a"
}
```

TOML representation:

```toml
[[anchors]]
file = "crates/whygit-core/src/intent/store.rs"
symbol = "IntentStore::save"
kind = "method"
fingerprint = "sha256:9f2c1a7e4b6d8f0a3c5e7b9d1f2a4c6e8b0d2f4a6c8e0b2d4f6a8c0e2b4d6f8a"
```

## 8. Invariants and Rule Types

`invariants` is an array of `Invariant` objects. Each invariant states a rule that protects the intent and carries a severity.

| Field | Type | Required | Default | Meaning |
| --- | --- | --- | --- | --- |
| `id` | string | yes | none | Local identifier matching `^INV-[0-9]+$`; canonical form is `INV-01`. |
| `description` | string | yes | none | Non-empty human-readable statement of the invariant. |
| `severity` | string enum | no | `"error"` | One of `"info"`, `"warning"`, `"error"`. |
| `rule` | tagged union | yes | none | One of the five rule variants defined below. |

Severity controls how a failed check is reported:

- `error`: the record or repository fails validation.
- `warning`: the finding is reported; default validation succeeds, while strict validation fails.
- `info`: the finding is advisory and does not fail validation.

At evaluation time, an invariant's effective severity is its explicit `severity` when present; otherwise it is the repository's `default_severity` from `config.toml`, which itself defaults to `"error"`. The JSON Schema annotates the field default as `"error"` for standalone structural validation.

The `rule` object is a tagged union discriminated by its `type` property. Exactly one variant MUST match. Unknown `type` values and extra fields in a variant are invalid. The five variants are:

### 8.1 `anchor_must_exist`

```json
{ "type": "anchor_must_exist" }
```

Required fields: `type` only. Semantics: every anchor in the record's `anchors` array MUST resolve to an existing file in the repository at validation time, and when `symbol` is present, the symbol SHOULD resolve within that file. Anchors whose `file` matches `ignore_paths` are skipped. If the record has no anchors, the rule passes vacuously.

### 8.2 `forbidden_pattern`

```json
{ "type": "forbidden_pattern", "pattern": "File::create\\s*\\(" }
```

Required fields: `type` and non-empty `pattern`. Semantics: for each non-ignored anchor, the validator extracts the anchored symbol body when `symbol` is present, or the entire file when `symbol` is absent. The pattern MUST NOT match that content. A match is a finding at the invariant's severity. If the record has no non-ignored anchors, the rule passes vacuously.

### 8.3 `required_pattern`

```json
{ "type": "required_pattern", "pattern": "atomic_write\\(" }
```

Required fields: `type` and non-empty `pattern`. Semantics: for each non-ignored anchor, the extracted content (symbol body when `symbol` is present, otherwise the whole file) MUST contain at least one match of the pattern. A missing match is a finding at the invariant's severity. If the record has no non-ignored anchors, the rule passes vacuously; pair it with `anchor_must_exist` when anchors are mandatory.

### 8.4 `require_review_on_touch`

```json
{ "type": "require_review_on_touch" }
```

Required fields: `type` only. Semantics: any change that touches an anchored file or symbol requires human review before merge. A touch is detected when the anchor's `file` appears in the change set, when the anchored symbol's current fingerprint differs from the recorded `fingerprint`, or when the symbol can no longer be resolved. The validator emits a review-required finding at the invariant's severity; it does not automatically approve the change. If the record has no anchors, no review is required by this rule.

### 8.5 `semantic`

```json
{
  "type": "semantic",
  "prompt": "When IntentStore::save updates a record, the why field must remain byte-for-byte identical to the stored value unless the caller explicitly supplies a new rationale."
}
```

Required fields: `type` and non-empty `prompt`. Semantics: the prompt states a natural-language condition that a human reviewer or semantic checker must evaluate against the anchored code and the change. Structural validators MUST NOT silently pass or fail a semantic rule; they MUST report it as requiring semantic evaluation. The finding carries the invariant's severity.

### 8.6 Pattern Dialect and Evaluation

`pattern` values use the Rust `regex` crate syntax. Matching is unanchored search semantics; use `^`, `$`, `\A`, or `\z` when a full-string match is required. A pattern that fails to compile is a validation error attributed to the invariant. All invariants in a record are evaluated; an `error` finding fails validation, a `warning` finding is reported and fails only strict validation, and an `info` finding is advisory.

## 9. Decisions

`decisions` is an array of `Decision` objects. Each decision records one chosen option, one rejected alternative, and the rationale that justifies the choice.

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `chosen` | string | yes | Non-empty description of the selected option. |
| `rejected` | string | yes | Non-empty description of the rejected alternative. |
| `rationale` | string | yes | Non-empty explanation of why the chosen option wins. |

A decision has no identifier or timestamp in v1; Git history supplies provenance. When several alternatives were rejected, either create one decision entry per alternative or enumerate the alternatives inside the `rejected` string. Decisions are append-only in spirit: do not rewrite a recorded rationale silently. If a decision is reversed, add a new decision entry or supersede the record with a new intent that explains the change.

JSON representation:

```json
{
  "chosen": "Store each intent as an individual TOML file under .intent/records/.",
  "rejected": "Store all intents in a single SQLite database or monolithic JSON file.",
  "rationale": "Per-record TOML files keep diffs reviewable in Git, avoid binary merge conflicts, and let anchors and invariants evolve alongside code."
}
```

TOML representation:

```toml
[[decisions]]
chosen = "Store each intent as an individual TOML file under .intent/records/."
rejected = "Store all intents in a single SQLite database or monolithic JSON file."
rationale = "Per-record TOML files keep diffs reviewable in Git, avoid binary merge conflicts, and let anchors and invariants evolve alongside code."
```

## 10. Supersession, Commits, Tags, and Context

- `supersedes` lists earlier intent identifiers replaced by this record. Every entry MUST exist, MUST NOT equal the record's own `id`, and MUST NOT create a cycle. When a new record supersedes an active record, the new record becomes `active` and the old record transitions to `superseded` in the same change set.
- `commits` links the intent to implementation commits. Entries are 7 to 64 lowercase hexadecimal characters. A commit MAY be listed by more than one record when a change serves multiple intents.
- `tags` is a free-form array of strings for grouping and search. Tags have no reserved vocabulary in v1.
- `context` carries background, constraints, and supporting detail that does not belong in the concise `why` rationale. It defaults to an empty string.

## 11. Validation Procedure

A conforming validator performs these steps in order:

1. **Parse:** Read `.intent/config.toml` and every `.intent/records/INT-*.toml` as UTF-8 TOML. Reject syntax errors with the file path and line information.
2. **Structural validation:** Convert each TOML record to the JSON model and validate it against `intent.v1.schema.json`. Check required fields, enum values, patterns, nested anchors, invariants, decisions, and rejection of unknown fields.
3. **Semantic validation:** Verify that the filename matches `id`; that `created_at` and `updated_at` are real UTC timestamps with `updated_at >= created_at`; that `supersedes` targets exist and are acyclic; that status transitions follow Section 6; that anchor paths satisfy Section 7; and that every regex pattern compiles.
4. **Invariant evaluation:** Evaluate each invariant against the record's anchors and the repository, honoring `ignore_paths`, `severity`, and `default_severity`.
5. **Report:** Emit findings with the record identifier, field path or invariant identifier, severity, and message. Exit with status `0` when no `error` findings exist, `1` when validation findings fail the run, and `2` for configuration or usage errors.

The JSON Schema is the canonical structural contract. `sample_valid.json` is a JSON representation of a valid `IntentRecord` and validates against `intent.v1.schema.json`. The TOML worked example in Section 12 parses to the same data model.

## 12. Worked Example: `.intent/records/INT-0001.toml`

The following complete TOML document is a valid v1 record. It corresponds exactly to `sample_valid.json`.

```toml
id = "INT-0001"
title = "Persist intent records atomically in .intent/records"
status = "active"
created_at = "2026-12-29T10:30:00Z"
updated_at = "2026-12-29T11:05:00Z"
author = "Nnm"
tags = ["storage", "persistence", "intent-records"]
why = "Intent records must survive crashes and concurrent writes so every architectural decision remains auditable and reproducible."
context = "The store writes TOML records under .intent/records and validates them against intent.v1.schema.json before updating the index."
supersedes = []
commits = ["3f9a1c7e5b2d4f6a8c0e2b4d6f8a1c3e5b7d9f0a"]

[[anchors]]
file = "crates/whygit-core/src/intent/store.rs"
symbol = "IntentStore::save"
kind = "method"
fingerprint = "sha256:9f2c1a7e4b6d8f0a3c5e7b9d1f2a4c6e8b0d2f4a6c8e0b2d4f6a8c0e2b4d6f8a"

[[anchors]]
file = "crates/whygit-core/src/intent/model.rs"
symbol = "IntentRecord"
kind = "struct"
fingerprint = "sha256:1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f708192a3b4c5d6e7f809"

[[anchors]]
file = "crates/whygit-core/src/intent/validate.rs"
symbol = "validate_record"
kind = "function"
fingerprint = "sha256:abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"

[[invariants]]
id = "INV-01"
description = "Every anchor file must exist in the repository at validation time."
severity = "error"

[invariants.rule]
type = "anchor_must_exist"

[[invariants]]
id = "INV-02"
description = "Intent store code must not bypass the atomic write helper with direct File::create calls."
severity = "error"

[invariants.rule]
type = "forbidden_pattern"
pattern = "File::create\\s*\\("

[[invariants]]
id = "INV-03"
description = "Saving a record must preserve the original why rationale and never rewrite it silently."
severity = "warning"

[invariants.rule]
type = "semantic"
prompt = "When IntentStore::save updates a record, the why field must remain byte-for-byte identical to the stored value unless the caller explicitly supplies a new rationale."

[[decisions]]
chosen = "Store each intent as an individual TOML file under .intent/records/."
rejected = "Store all intents in a single SQLite database or monolithic JSON file."
rationale = "Per-record TOML files keep diffs reviewable in Git, avoid binary merge conflicts, and let anchors and invariants evolve alongside code."
```

This record is `active`, carries three anchors, three invariants using three distinct rule types (`anchor_must_exist`, `forbidden_pattern`, and `semantic`), and one decision. Its `supersedes` array is empty, and its `commits` array links the intent to one implementation commit.
