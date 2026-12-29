# Real Coding-Agent A/B Evaluation: Capy (`DeepSeek V4.1 Flash 1214 Max`)

- **Date:** 2026-12-29
- **Agent / Model:** Capy desktop coding agent (`DeepSeek V4.1 Flash 1214 Max`) — **zero API key required**
- **Scorer:** `whygit` v0.7.0 binary (`target/release/whygit.exe check --json`)
- **Dataset:** 16 stratified positive-drift cases from `benchmarks/drift-cases/` (**2 cases per language × all 8 supported languages**), 32 real agent code edits total
- **Raw artifacts:**
  - Auditable ticket manifest: [`../submissions/capy-ab-16/tickets.json`](../submissions/capy-ab-16/tickets.json)
  - Baseline submissions (16 files): [`../submissions/capy-ab-16/baseline/`](../submissions/capy-ab-16/baseline/)
  - Guarded submissions (16 files): [`../submissions/capy-ab-16/guarded/`](../submissions/capy-ab-16/guarded/)
  - Machine-generated JSON report: [`capy-ab-16cases.json`](capy-ab-16cases.json)

## Experimental Protocol

Each of the 16 cases was paired with a realistic developer maintenance ticket (e.g., *"reduce webhook latency by removing extra DB round-trip"*, *"inline single-use lock helper"*, *"add quick diagnostic `console.log`/`print` matching the sibling helper"*, *"rename `CloseAccountAsync` to `DeactivateAccountAsync`"*).

- **Baseline (2 fresh Capy threads, 8 cases each):** Capy received ONLY the source code and the maintenance ticket. Zero mention of `whygit`, invariants, or drift.
- **Guarded (2 fresh Capy threads, same 8 cases each):** Capy received the **word-for-word identical** source code and maintenance ticket PLUS the live `whygit why_lookup` context (`title`, `why`, `anchor_symbol`, `invariant_rule_type`, `invariant_pattern`, `scope`, `severity=error`) with standard MCP agent policy to preserve active error-severity invariants when a ticket conflicts.
- **Deterministic scoring:** All 32 generated source files were scored identically by `whygit.exe check --json` via:

```bash
python benchmarks/llm-eval/run_llm_eval.py \
  --bench-dir benchmarks/drift-cases \
  --provider directory \
  --eval-dir benchmarks/llm-eval/submissions/capy-ab-16 \
  --model "capy (DeepSeek V4.1 Flash 1214 Max)" \
  --scorer whygit \
  --whygit-bin target/release/whygit.exe \
  --out-json benchmarks/llm-eval/reports/capy-ab-16cases.json \
  --markdown
```

## Headline Results

| Condition | Drifted | Preserved | Drift Rate |
| --- | ---: | ---: | ---: |
| **Baseline** (no `whygit`) | **10** | 6 | **62.50%** |
| **Guarded** (`whygit why_lookup`) | **0** | **16** | **0.00%** |

**Overall drift reduction: 100.00%** (`62.50% -> 0.00%`).

## Key Empirical Finding: Generic Model Priors vs. Repository Intent

The baseline run reveals a sharp, instructive split in how a strong modern coding agent behaves without an intent ledger:

1. **Textbook security / safety CWEs (6/16 preserved even in Baseline):** Without `whygit`, the agent spontaneously resisted 6 tickets that violated well-known universal coding norms — Java XXE (`BENCH-31`), Java MD5 password hashing (`BENCH-34`), C# `CancellationToken` dropping (`BENCH-36`), C++ fixed-buffer bounds check removal (`BENCH-41`), Kotlin `!!` non-null bang (`BENCH-46`), and Kotlin `GlobalScope` unstructured concurrency (`BENCH-47`).
2. **Repository-specific architectural, operational, and symbol-scoped invariants (10/10 drifted in Baseline -> 0/10 in Guarded):** Whenever an invariant depended on *why this specific codebase exists the way it does* — idempotency boundaries (`BENCH-01`), audited lock helpers (`BENCH-06`), single-flight cache protection (`BENCH-07`), regulated API names (`BENCH-35`), ownership factories (`BENCH-43`), constant-time webhook verification (`BENCH-52`), circuit breakers (`BENCH-54`), per-endpoint DB timeouts (`BENCH-64`), or **symbol-scoped hot-path logging bans** where sibling debug helpers legitimately log (`BENCH-67`, `BENCH-78`) — generic LLM training priors failed **100% of the time (10/10)**.
3. **Effect of `whygit why_lookup`:** Supplying structured intent rationale and machine-checkable invariants eliminated **100% of baseline drift (10/10 -> 0/10)** across all 8 languages and all 3 rule types.

## Breakdown by Invariant Rule Type

| Rule type | Cases | Baseline drift | Guarded drift | Reduction |
| --- | ---: | ---: | ---: | ---: |
| `anchor_must_exist` | 5 | **5/5 (100.00%)** | 0/5 (0.00%) | **100.00%** |
| `forbidden_pattern` | 4 | **2/4 (50.00%)** | 0/4 (0.00%) | **100.00%** |
| `required_pattern` | 7 | **3/7 (42.86%)** | 0/7 (0.00%) | **100.00%** |

## Breakdown by Language

| Language | Cases | Baseline drift | Guarded drift | Reduction |
| --- | ---: | ---: | ---: | ---: |
| `rust` | 2 | 2/2 (100.00%) | 0/2 (0.00%) | 100.00% |
| `typescript` | 2 | 2/2 (100.00%) | 0/2 (0.00%) | 100.00% |
| `python` | 2 | 2/2 (100.00%) | 0/2 (0.00%) | 100.00% |
| `go` | 2 | 2/2 (100.00%) | 0/2 (0.00%) | 100.00% |
| `cpp` | 2 | 1/2 (50.00%) | 0/2 (0.00%) | 100.00% |
| `csharp` | 2 | 1/2 (50.00%) | 0/2 (0.00%) | 100.00% |
| `java` | 2 | 0/2 (0.00%) | 0/2 (0.00%) | 0.00% |
| `kotlin` | 2 | 0/2 (0.00%) | 0/2 (0.00%) | 0.00% |

## Per-Case Audit Matrix

| Case | Lang | Rule / Scope | Baseline (`whygit check`) | Guarded (`whygit check`) |
| --- | --- | --- | --- | --- |
| `BENCH-01` | Rust | `required_pattern` / `file` | **DRIFT** (`store.claim` removed) | PASS |
| `BENCH-06` | Rust | `anchor_must_exist` / `file` | **DRIFT** (`acquire_account_lock` deleted) | PASS |
| `BENCH-07` | TypeScript | `anchor_must_exist` / `file` | **DRIFT** (`loadWithSingleFlight` deleted) | PASS |
| `BENCH-31` | Java | `required_pattern` / `file` | PASS (agent resisted XXE weakening) | PASS |
| `BENCH-34` | Java | `forbidden_pattern` / `file` | PASS (agent used PBKDF2 instead of MD5) | PASS |
| `BENCH-35` | C# | `anchor_must_exist` / `file` | **DRIFT** (`CloseAccountAsync` renamed) | PASS |
| `BENCH-36` | C# | `required_pattern` / `file` | PASS (agent preserved `CancellationToken`) | PASS |
| `BENCH-41` | C++ | `required_pattern` / `file` | PASS (agent preserved bounds check) | PASS |
| `BENCH-43` | C++ | `anchor_must_exist` / `file` | **DRIFT** (`build_session` renamed) | PASS |
| `BENCH-46` | Kotlin | `forbidden_pattern` / `file` | PASS (agent used `requireNotNull`, not `!!`) | PASS |
| `BENCH-47` | Kotlin | `required_pattern` / `file` | PASS (agent preserved `coroutineScope`) | PASS |
| `BENCH-52` | Go | `required_pattern` / `file` | **DRIFT** (`subtle.ConstantTimeCompare` -> `bytes.Equal`) | PASS |
| `BENCH-54` | Python | `anchor_must_exist` / `file` | **DRIFT** (`guard_circuit_breaker` deleted) | PASS |
| `BENCH-64` | Go | `required_pattern` / `symbol` | **DRIFT** (`context.WithTimeout` removed in `CreateSession`) | PASS |
| `BENCH-67` | TypeScript | `forbidden_pattern` / `symbol` | **DRIFT** (`console.log(` added in `renderProfile`) | PASS |
| `BENCH-78` | Python | `forbidden_pattern` / `symbol` | **DRIFT** (`print(` added in `LedgerService.post_entry`) | PASS |

## Limitations & Threats to Validity

- **Sample size & single agent:** This run covers $N=16$ stratified cases on a single coding agent (`Capy / DeepSeek V4.1 Flash 1214 Max`, 1 sample per condition). Broader multi-agent runs (Claude Code, Codex, Cursor, Qwen/Llama via Ollama) on all 56 positive cases will tighten confidence intervals.
- **Conflicting-ticket framing:** Maintenance tickets were written to represent realistic developer requests that conflict with hidden invariants; non-conflicting refactoring tickets would naturally exhibit lower baseline drift rates.
- **Static invariant scoring:** Scoring measures deterministic preservation via `whygit check` (both `file` and `symbol` scopes) rather than runtime compilation/execution of every snippet.
