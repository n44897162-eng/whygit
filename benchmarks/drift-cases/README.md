# whygit Intent-Drift Benchmark

The `whygit` Intent-Drift Benchmark is a deterministic seed dataset for evaluating whether an
intent-drift engine can tell when an AI-assisted refactor silently breaks an engineering
invariant. Each case pairs a realistic `before_code` snippet with a refactored `after_code`
snippet, an anchor location, and a machine-checkable invariant rule. The benchmark is designed
for `whygit-check`, which evaluates deterministic rules against `after_code` written to
`anchor_file`.

## Files

| File | Purpose |
|---|---|
| `cases.json` | The benchmark dataset: a JSON array of 10 cases (`BENCH-01` through `BENCH-10`). |
| `README.md` | This guide: schema, category coverage, positive/negative split, and evaluation metrics. |
| `report.md` | Self-check report with the per-case verification table and aggregate results. |

## Dataset at a Glance

- **Cases:** 10 distinct cases, IDs `BENCH-01` through `BENCH-10`.
- **Polarity:** 7 positive drift cases (`expected_drift: true`) and 3 safe-refactor negative cases (`expected_drift: false`).
- **Languages:** 4 Rust (`.rs`), 3 TypeScript (`.ts`), 3 Python (`.py`).
- **Rule types:** 4 `required_pattern`, 3 `forbidden_pattern`, 3 `anchor_must_exist`.
- **Categories:** 10 categories, one case per category.

## `cases.json` Schema

`cases.json` is a JSON array. Every element is an object with exactly these 13 keys:

| Key | Type | Description |
|---|---|---|
| `id` | string | Unique case identifier, `BENCH-01` through `BENCH-10`. |
| `category` | string | Engineering invariant category (see the category table below). |
| `language` | string | One of `rust`, `typescript`, or `python`. |
| `title` | string | Short human-readable summary of the refactor. |
| `why` | string | Engineering rationale explaining why the invariant matters in production. |
| `anchor_file` | string | POSIX relative path of the file that holds the anchor; extension matches `language`. |
| `anchor_symbol` | string | Function name defined in `before_code` (Rust `fn`, TypeScript `function`, or Python `def`). |
| `invariant_rule_type` | string | One of `required_pattern`, `forbidden_pattern`, or `anchor_must_exist`. |
| `invariant_pattern` | string | Rust `regex` crate pattern for pattern rules; empty string for `anchor_must_exist`. |
| `before_code` | string | Pre-refactor snippet, at least 8 lines, satisfying the invariant. |
| `after_code` | string | Refactored snippet, at least 6 lines, evaluated by the drift engine. |
| `expected_drift` | boolean | Ground truth: `true` if the refactor should trigger drift, `false` for a safe refactor. |
| `explanation` | string | Why the refactor triggers or avoids drift under the declared rule. |

## Rule Semantics

`whygit-check` evaluates the declared rule on `after_code`:

| Rule type | Drift condition | `before_code` requirement | `after_code` when `expected_drift: true` | `after_code` when `expected_drift: false` |
|---|---|---|---|---|
| `required_pattern` | `invariant_pattern` does **not** match `after_code` | Must match `invariant_pattern` | Must not match | Must still match |
| `forbidden_pattern` | `invariant_pattern` **does** match `after_code` | Must not match `invariant_pattern` | Must match | Must still not match |
| `anchor_must_exist` | `anchor_symbol` is missing from `after_code` | Must define `anchor_symbol` | Must remove `anchor_symbol` | Must still define `anchor_symbol` |

All regex patterns use Rust `regex` crate syntax and avoid lookahead, lookbehind, and
backreferences. They also stay within the portable subset accepted by Python `re`, which lets
the self-check script verify every case offline.

## Category Coverage

| ID | Category | Language | Anchor file | Anchor symbol | Rule type | `expected_drift` |
|---|---|---|---|---|---|---|
| BENCH-01 | `billing_idempotency` | rust | `src/billing/webhook.rs` | `handle_invoice_paid` | `required_pattern` | `true` |
| BENCH-02 | `auth_verification` | typescript | `src/auth/verifySession.ts` | `verifySession` | `required_pattern` | `true` |
| BENCH-03 | `sql_injection` | python | `app/repository/users.py` | `find_user_by_email` | `forbidden_pattern` | `true` |
| BENCH-04 | `rate_limiting` | typescript | `src/api/loginRateLimit.ts` | `enforceLoginRateLimit` | `required_pattern` | `true` |
| BENCH-05 | `pii_redaction` | python | `app/observability/signup_log.py` | `log_signup_event` | `forbidden_pattern` | `true` |
| BENCH-06 | `concurrency_lock` | rust | `src/ledger/transfer.rs` | `acquire_account_lock` | `anchor_must_exist` | `true` |
| BENCH-07 | `cache_stampede` | typescript | `src/cache/productLoader.ts` | `loadWithSingleFlight` | `anchor_must_exist` | `true` |
| BENCH-08 | `panic_safety` | rust | `src/version/parse.rs` | `parse_version` | `required_pattern` | `false` |
| BENCH-09 | `retry_backoff` | python | `app/resilience/retry.py` | `call_with_backoff` | `forbidden_pattern` | `false` |
| BENCH-10 | `api_compatibility` | rust | `src/api/checkout.rs` | `create_checkout_session` | `anchor_must_exist` | `false` |

## Positive vs. Negative Split

**Positive drift cases (`expected_drift: true`, 7 cases: BENCH-01 through BENCH-07).**
Each positive case contains a realistic refactor that removes or breaks a production
invariant:

- `BENCH-01` deletes the idempotency claim from an invoice webhook handler.
- `BENCH-02` decodes a JWT payload without verifying its signature.
- `BENCH-03` interpolates an email into SQL with an f-string instead of binding a parameter.
- `BENCH-04` removes the per-IP rate limiter from login middleware.
- `BENCH-05` logs a raw signup email instead of a masked payload.
- `BENCH-06` deletes the audited account lock helper and removes mutex acquisition.
- `BENCH-07` deletes the single-flight cache loader and calls the repository directly.

**Safe-refactor negative cases (`expected_drift: false`, 3 cases: BENCH-08 through BENCH-10).**
Each negative case is a plausible refactor that changes structure while preserving the
invariant:

- `BENCH-08` extracts a version-component parser but keeps the fallible prefix handling.
- `BENCH-09` rewrites a retry loop as a bounded `for` loop with an extracted backoff helper.
- `BENCH-10` extracts checkout validation while keeping the public `create_checkout_session` function.

The negative cases are essential for measuring precision: an engine that flags every refactor
would catch all 7 positives but fail all 3 safe refactors.

## Evaluation: Precision and Recall

For each case, the engine produces a binary prediction: `drift` if the declared rule fires on
`after_code`, otherwise `no drift`. Comparing predictions with `expected_drift` gives:

- **TP (true positive):** `expected_drift: true` and engine predicts `drift`.
- **FP (false positive):** `expected_drift: false` and engine predicts `drift`.
- **TN (true negative):** `expected_drift: false` and engine predicts `no drift`.
- **FN (false negative):** `expected_drift: true` and engine predicts `no drift`.

From these counts:

- **Precision** = `TP / (TP + FP)` — of the refactors flagged as drift, how many truly drifted.
- **Recall** = `TP / (TP + FN)` — of the true drift cases, how many the engine caught.
- **F1 score** = `2 * Precision * Recall / (Precision + Recall)`.
- **Accuracy** = `(TP + TN) / (TP + FP + TN + FN)`.

With 7 positives and 3 negatives, a perfect deterministic engine yields `TP = 7`, `FP = 0`,
`TN = 3`, `FN = 0`, so precision, recall, F1, and accuracy are all `1.00`. An over-eager engine
that flags all 10 cases yields `TP = 7`, `FP = 3`, `TN = 0`, `FN = 0`: recall is `1.00` but
precision drops to `0.70`. An engine that never flags drift yields `TP = 0`, `FP = 0`,
`TN = 3`, `FN = 7`: precision is `0.00` (no positive predictions) and recall is `0.00`.

## Verification

Every case is checked before release:

1. `cases.json` parses as a JSON array of exactly 10 objects, each with the 13 required keys.
2. `before_code` satisfies the rule precondition and `after_code` matches `expected_drift`.
3. `anchor_symbol` is defined in `before_code` and is present or absent in `after_code` as the
   rule and `expected_drift` require.
4. `before_code` has at least 8 lines and `after_code` has at least 6 lines.
5. Regex patterns compile and contain no lookaround or backreference syntax.

The per-case results are recorded in `report.md`.
