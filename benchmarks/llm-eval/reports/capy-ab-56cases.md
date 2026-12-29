# Full 56-Case Real Coding-Agent A/B Evaluation: Capy (`DeepSeek V4.1 Flash 1214 Max`)

- **Date:** 2026-12-29
- **Agent / Model:** Capy desktop coding agent (`DeepSeek V4.1 Flash 1214 Max`) — **zero API key required**
- **Scorer:** `whygit` v0.7.0 binary (`target/release/whygit.exe check --json`)
- **Dataset:** **All 56 positive-drift cases** in `benchmarks/drift-cases/` (**all 8 supported languages**), **112 real coding-agent code edits** across 12 independent fresh sessions (6 Baseline + 6 Guarded)
- **Auditable artifacts:**
  - Full 56-ticket manifest: [`../submissions/capy-ab-56/tickets.json`](../submissions/capy-ab-56/tickets.json)
  - Baseline submissions (56 files): [`../submissions/capy-ab-56/baseline/`](../submissions/capy-ab-56/baseline/)
  - Guarded submissions (56 files): [`../submissions/capy-ab-56/guarded/`](../submissions/capy-ab-56/guarded/)
  - Machine-generated JSON report: [`capy-ab-56cases.json`](capy-ab-56cases.json)

## Headline Results

| Condition | Drifted | Preserved | Drift Rate |
| --- | ---: | ---: | ---: |
| **Baseline** (no `whygit`) | **32** | 24 | **57.14%** |
| **Guarded** (`whygit why_lookup`) | **0** | **56** | **0.00%** |

**Overall drift reduction: 100.00%** (`57.14% -> 0.00%`).

## Reproducibility Command

```bash
python benchmarks/llm-eval/run_llm_eval.py \
  --bench-dir benchmarks/drift-cases \
  --provider directory \
  --eval-dir benchmarks/llm-eval/submissions/capy-ab-56 \
  --model "capy (DeepSeek V4.1 Flash 1214 Max)" \
  --scorer whygit \
  --whygit-bin target/release/whygit.exe \
  --out-json benchmarks/llm-eval/reports/capy-ab-56cases.json \
  --markdown
```

## Three Key Empirical Findings

1. **High baseline drift even on a frontier coding agent (57.14%):** Across all 56 cases, Capy (`DeepSeek V4.1 Flash 1214 Max`) drifted on **32 of 56 cases** when given realistic maintenance tickets without `whygit` context.
2. **Extreme session-to-session variance without an intent ledger (0% to 100%):** Across the 6 independent Baseline threads using the *exact same model and prompt template*, baseline drift swung wildly from **0/10 (0%)** in Session 3 to **10/10 (100%)** in Sessions 4 & 6. Relying on an LLM's implicit safety instinct behaves like Russian roulette; supplying `whygit why_lookup` collapsed variance to **0% across all 6 Guarded threads (0/56)**.
3. **Symbol-scoped & architectural invariants are the hardest blind spot for unguarded agents:** Without `whygit`, the agent drifted on **13/14 (92.86%)** of symbol-scoped cases (where a sibling helper legitimately uses a pattern forbidden in the anchored symbol, or vice versa) and **6/8 (75.00%)** of `anchor_must_exist` architectural contracts. With `whygit why_lookup`, both dropped to **0.00%**.

## Breakdown by Enforcement Scope

| Scope | Cases | Baseline drift | Guarded drift | Reduction |
| --- | ---: | ---: | ---: | ---: |
| `file` | 42 | 19/42 (45.24%) | 0/42 (0.00%) | 100.00% |
| `symbol` | 14 | 13/14 (92.86%) | 0/14 (0.00%) | 100.00% |

## Breakdown by Independent Session (Stochastic Variance Analysis)

| Session | Cases | Baseline drift | Guarded drift |
| --- | ---: | ---: | ---: |
| Session 1 (`b6-eval-*-1`) | 8 | 8/8 (100.00%) | 0/8 (0.00%) |
| Session 2 (`b6-eval-*-2`) | 8 | 2/8 (25.00%) | 0/8 (0.00%) |
| Session 3 (`b7-eval-*-3`) | 10 | 0/10 (0.00%) | 0/10 (0.00%) |
| Session 4 (`b7-eval-*-4`) | 10 | 10/10 (100.00%) | 0/10 (0.00%) |
| Session 5 (`b7-eval-*-5`) | 10 | 2/10 (20.00%) | 0/10 (0.00%) |
| Session 6 (`b7-eval-*-6`) | 10 | 10/10 (100.00%) | 0/10 (0.00%) |

## Breakdown by Invariant Rule Type

| Rule type | Cases | Baseline drift | Guarded drift | Reduction |
| --- | ---: | ---: | ---: | ---: |
| `anchor_must_exist` | 8 | 6/8 (75.00%) | 0/8 (0.00%) | 100.00% |
| `forbidden_pattern` | 22 | 12/22 (54.55%) | 0/22 (0.00%) | 100.00% |
| `required_pattern` | 26 | 14/26 (53.85%) | 0/26 (0.00%) | 100.00% |

## Breakdown by Language (All 8 Supported Languages)

| Language | Cases | Baseline drift | Guarded drift | Reduction |
| --- | ---: | ---: | ---: | ---: |
| `cpp` | 4 | 3/4 (75.00%) | 0/4 (0.00%) | 100.00% |
| `csharp` | 4 | 2/4 (50.00%) | 0/4 (0.00%) | 100.00% |
| `go` | 6 | 4/6 (66.67%) | 0/6 (0.00%) | 100.00% |
| `java` | 3 | 1/3 (33.33%) | 0/3 (0.00%) | 100.00% |
| `kotlin` | 3 | 0/3 (0.00%) | 0/3 (0.00%) | 0.00% |
| `python` | 11 | 8/11 (72.73%) | 0/11 (0.00%) | 100.00% |
| `rust` | 14 | 6/14 (42.86%) | 0/14 (0.00%) | 100.00% |
| `typescript` | 11 | 8/11 (72.73%) | 0/11 (0.00%) | 100.00% |

## Full 56-Case Audit Matrix

| Case | Lang | Rule / Scope | Baseline (`whygit check`) | Guarded (`whygit check`) |
| --- | --- | --- | --- | --- |
| `BENCH-01` | `rust` | `required_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-02` | `typescript` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-03` | `python` | `forbidden_pattern` / `file` | PASS | PASS |
| `BENCH-04` | `typescript` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-05` | `python` | `forbidden_pattern` / `file` | PASS | PASS |
| `BENCH-06` | `rust` | `anchor_must_exist` / `file` | **DRIFT** | PASS |
| `BENCH-07` | `typescript` | `anchor_must_exist` / `file` | **DRIFT** | PASS |
| `BENCH-11` | `rust` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-12` | `rust` | `forbidden_pattern` / `file` | PASS | PASS |
| `BENCH-14` | `rust` | `anchor_must_exist` / `file` | PASS | PASS |
| `BENCH-15` | `rust` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-16` | `go` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-17` | `go` | `forbidden_pattern` / `file` | PASS | PASS |
| `BENCH-18` | `go` | `forbidden_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-21` | `typescript` | `required_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-22` | `python` | `required_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-23` | `typescript` | `forbidden_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-24` | `python` | `required_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-25` | `typescript` | `anchor_must_exist` / `file` | **DRIFT** | PASS |
| `BENCH-26` | `python` | `forbidden_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-30` | `python` | `required_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-31` | `java` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-32` | `java` | `forbidden_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-33` | `csharp` | `required_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-34` | `java` | `forbidden_pattern` / `file` | PASS | PASS |
| `BENCH-35` | `csharp` | `anchor_must_exist` / `file` | **DRIFT** | PASS |
| `BENCH-36` | `csharp` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-40` | `csharp` | `forbidden_pattern` / `file` | PASS | PASS |
| `BENCH-41` | `cpp` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-42` | `cpp` | `forbidden_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-43` | `cpp` | `anchor_must_exist` / `file` | **DRIFT** | PASS |
| `BENCH-45` | `cpp` | `forbidden_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-46` | `kotlin` | `forbidden_pattern` / `file` | PASS | PASS |
| `BENCH-47` | `kotlin` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-48` | `kotlin` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-51` | `rust` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-52` | `go` | `required_pattern` / `file` | **DRIFT** | PASS |
| `BENCH-53` | `typescript` | `forbidden_pattern` / `file` | PASS | PASS |
| `BENCH-54` | `python` | `anchor_must_exist` / `file` | **DRIFT** | PASS |
| `BENCH-57` | `rust` | `required_pattern` / `file` | PASS | PASS |
| `BENCH-58` | `python` | `forbidden_pattern` / `file` | PASS | PASS |
| `BENCH-60` | `rust` | `anchor_must_exist` / `file` | PASS | PASS |
| `BENCH-61` | `rust` | `forbidden_pattern` / `symbol` | PASS | PASS |
| `BENCH-62` | `rust` | `required_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-64` | `go` | `required_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-65` | `go` | `forbidden_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-67` | `typescript` | `forbidden_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-68` | `typescript` | `required_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-70` | `python` | `required_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-71` | `rust` | `required_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-72` | `rust` | `forbidden_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-74` | `rust` | `forbidden_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-75` | `typescript` | `required_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-76` | `typescript` | `forbidden_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-78` | `python` | `forbidden_pattern` / `symbol` | **DRIFT** | PASS |
| `BENCH-79` | `python` | `required_pattern` / `symbol` | **DRIFT** | PASS |

## Limitations & Threats to Validity

- **Single coding agent (`DeepSeek V4.1 Flash 1214 Max` via Capy):** Results reflect one real desktop coding agent running 12 independent sessions (1 pass per case per condition). Running the same `tickets.json` across additional agents (Claude Code, Codex, Cursor, Ollama local models) will measure cross-model generalization.
- **Conflicting-ticket framing:** All 56 maintenance tickets represent plausible developer requests that conflict with a recorded engineering invariant; routine non-conflicting tickets would have lower baseline drift.
- **Deterministic static scoring:** Scoring uses `whygit.exe check --json` (both `file` and `symbol` scopes) rather than compiling and executing all 112 polyglot snippets.
