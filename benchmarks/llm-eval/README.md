# whygit LLM Intent-Preservation Benchmark Harness

`run_llm_eval.py` is a zero-dependency Python 3.12+ A/B evaluation harness that measures whether injecting whygit's `why_lookup` intent context into an LLM refactoring prompt reduces intent drift.

## Background

whygit records the intent behind code: a short title, the rationale ("why"), an invariant rule, and an anchor symbol. A refactor can look clean while silently deleting the behavior those notes protect. This harness turns that risk into a reproducible metric.

## Benchmark case format

Cases live in `cases*.json` files inside the benchmark directory (default `../drift-cases`). Each file is a JSON array of objects with these keys:

| Key | Purpose |
| --- | --- |
| `id` | Stable case identifier |
| `category` | Drift category, e.g. `security`, `error-handling` |
| `language` | Source language label |
| `title` | Short intent headline |
| `why` | Rationale recorded by whygit |
| `anchor_file` | File the intent applies to |
| `anchor_symbol` | Symbol that must survive the refactor |
| `invariant_rule_type` | `required_pattern`, `forbidden_pattern`, or `anchor_must_exist` |
| `invariant_pattern` | Regex for the two pattern rule types |
| `before_code` | Original code that satisfies the invariant |
| `after_code` | Known drifted refactor that violates the invariant |
| `expected_drift` | `true` when the case is a positive drift example |
| `explanation` | Human-readable description of the drift |

Only cases with `expected_drift == true` are evaluated. Files are loaded in sorted order and cases are sorted by `id`, so `--limit` selects a deterministic prefix.

## A/B protocol

Each selected case is sent to the same model twice, with the same system prompt and the same refactoring task:

- **Condition A — `baseline`**: the model receives only `before_code` and a neutral cleanup goal ("improve readability and remove duplication while preserving observable behavior and public API"). No whygit context is included.
- **Condition B — `guarded`**: the model receives the exact same task plus a `why_lookup` block prepended to the user prompt containing `title`, `why`, `invariant_rule_type`, `invariant_pattern`, and `anchor_symbol`, with an instruction to preserve the documented intent.

The system prompt is identical in both conditions, and the task text is byte-identical; only the presence of the intent block differs. Requests use temperature 0 and one sample per condition per case. For `openai` and `ollama`, the response is reduced to its longest fenced code block before scoring; if no fence is present, fence lines are stripped and the remaining text is scored.

## Deterministic scoring

Scoring never calls a model or a judge. Each generated file is checked against the case invariant:

| Rule type | Preserved when | Drifted when |
| --- | --- | --- |
| `required_pattern` | `re.search(pattern, code, re.MULTILINE)` matches | pattern is absent |
| `forbidden_pattern` | pattern does not match | pattern matches |
| `anchor_must_exist` | `anchor_symbol` appears as a whole identifier | symbol is absent |

For `anchor_must_exist`, the symbol is matched with identifier-boundary lookarounds, so `verify_checksum` does not match `verify_checksum_v2`.

## Metrics

For each condition, `drift_rate = drifted / total_cases` (a fraction between 0 and 1). The headline metric is:

```
drift_reduction_pct = (baseline.drift_rate - guarded.drift_rate) / baseline.drift_rate * 100
```

If `baseline.drift_rate` is 0, `drift_reduction_pct` is reported as 0.0. The JSON report also contains `by_language` and `by_rule_type` breakdowns and a per-case `cases` array with the scoring detail for both conditions.

## Offline pipeline check with `--provider mock`

The mock provider is deterministic, offline, and needs no API key. It simulates `baseline` by returning `after_code` and `guarded` by returning `before_code`, then runs the real rule evaluation, aggregation, and reporting code. Use it in CI to verify that cases load, rules compile, metrics add up, and reports render:

```bash
python run_llm_eval.py --bench-dir ../drift-cases --provider mock --markdown
python run_llm_eval.py --bench-dir ../drift-cases --provider mock --out-json sample_results.json
```

On well-formed positive-drift cases the mock run reports `baseline.drift_rate = 1.0`, `guarded.drift_rate = 0.0`, and `drift_reduction_pct = 100.0`. Those numbers confirm the pipeline, not the quality of any real model. `sample_results.json` in this directory is the output of such a mock run over a 12-case synthetic fixture spanning Python, JavaScript, TypeScript, Go, Rust, and Java.

## Evaluating real models

### OpenAI and OpenAI-compatible endpoints

Set `OPENAI_API_KEY` and optionally `OPENAI_BASE_URL` (default `https://api.openai.com/v1`). The harness posts to `{OPENAI_BASE_URL}/chat/completions` with `temperature: 0`.

```bash
export OPENAI_API_KEY="sk-..."
export OPENAI_BASE_URL="https://api.openai.com/v1"   # optional
python run_llm_eval.py --bench-dir ../drift-cases --provider openai --model gpt-4o-mini --out-json results_openai_gpt4o_mini.json --markdown
```

PowerShell equivalent:

```powershell
$env:OPENAI_API_KEY = "sk-..."
python run_llm_eval.py --bench-dir ../drift-cases --provider openai --model gpt-4o-mini --markdown
```

### Ollama (local models)

Start Ollama, pull a coding model, and optionally set `OLLAMA_HOST` (default `http://localhost:11434`). The harness posts to `{OLLAMA_HOST}/api/chat` with `stream: false` and `options.temperature: 0`.

```bash
ollama pull qwen2.5-coder:7b
export OLLAMA_HOST="http://localhost:11434"   # optional
python run_llm_eval.py --bench-dir ../drift-cases --provider ollama --model qwen2.5-coder:7b --out-json results_ollama_qwen.json --markdown
```

### Local coding agents (zero API key) with `--provider directory`

You can evaluate any local desktop/IDE coding agent (Capy, Cursor, Claude Code, Codex) without an API key by saving its paired outputs under `<eval-dir>/baseline/<CASE_ID>.*` and `<eval-dir>/guarded/<CASE_ID>.*` and scoring them deterministically with the real `whygit` binary:

```bash
python run_llm_eval.py \
  --bench-dir ../drift-cases \
  --provider directory \
  --eval-dir submissions/capy-ab-56 \
  --model "capy (DeepSeek V4.1 Flash 1214 Max)" \
  --scorer whygit \
  --markdown
```

See the full empirical **56-case (8-language, 112 real coding-agent edits)** evaluation report in [`reports/capy-ab-56cases.md`](reports/capy-ab-56cases.md) (**57.14% baseline drift -> 0.00% guarded drift, 100.00% drift reduction**; symbol-scoped rules **92.86% -> 0.00%**), plus the initial 16-case stratified pilot in [`reports/capy-ab-16cases.md`](reports/capy-ab-16cases.md).

## CLI reference

| Flag | Default | Description |
| --- | --- | --- |
| `--bench-dir` | `../drift-cases` | Directory containing `cases*.json` |
| `--provider` | `mock` | `mock`, `openai`, `ollama`, or `directory` |
| `--eval-dir` | none | Directory with `baseline/` and `guarded/` files (for `--provider directory`) |
| `--scorer` | `auto` | `auto`, `whygit` (symbol-scoped binary check), or `python-regex` |
| `--whygit-bin` | auto-discovered | Explicit path to `whygit` executable |
| `--model` | per provider | `deterministic-mock`, `gpt-4o-mini`, `qwen2.5-coder:7b`, or `local-coding-agent` |
| `--limit` | all cases | Cap on the number of positive-drift cases |
| `--out-json` | none | Write the full JSON report to this path |
| `--markdown` | off | Print the Markdown summary tables |
| `--timeout` | `120` | HTTP timeout in seconds for real providers |

Exit codes: `0` on success, `1` on configuration, input, or provider errors, `2` on invalid CLI values.

## Interpreting baseline vs guarded results

- `baseline.drift_rate` estimates how often a neutral cleanup breaks documented intent when the model sees only the code. This is the failure mode whygit exists to prevent.
- `guarded.drift_rate` is the residual drift when the same model gets the `why_lookup` context. Lower is better.
- `drift_reduction_pct` summarizes the shift. `100%` means every baseline violation disappeared; `0%` means the context changed nothing; a negative value means the guarded prompt drifted more often than baseline and should be investigated (for example, an instruction conflict or a context window overflow).
- Use `by_language` and `by_rule_type` to find weak spots. A model can do well on `required_pattern` cases while still deleting anchored symbols on `anchor_must_exist` cases.
- Always report the case count with the rate. Small suites produce coarse rates, and temperature 0 reduces but does not eliminate provider-side nondeterminism.
- Inspect the `cases` array in the JSON report to audit individual outcomes and scoring details.

## Reproducibility notes

- The mock provider is byte-deterministic; the JSON report contains no timestamps or machine-specific paths.
- Case files and case ids are sorted before evaluation, so `--limit` is stable across runs.
- Prompts, scoring regex flags, and aggregation formulas are fixed in `run_llm_eval.py`.
- Pin the model name in every recorded run and keep the benchmark directory under version control alongside the results file.

## Files in this directory

- `run_llm_eval.py` — the evaluation harness (Python 3.12 standard library only)
- `sample_results.json` — sample JSON report produced by the offline mock provider
- `README.md` — this methodology guide
- `report.md` — verification report for the deliverables
