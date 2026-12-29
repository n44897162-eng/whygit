#!/usr/bin/env python3
"""Offline-capable A/B harness for the whygit LLM intent-preservation benchmark.

For every benchmark case with ``expected_drift == true``, the harness asks the
same model to refactor ``before_code`` under two conditions:

* ``baseline`` - a neutral cleanup/refactor prompt with no whygit intent context.
* ``guarded``  - the identical refactoring task plus the ``why_lookup`` context
  (title, why, invariant rule type, invariant pattern, anchor symbol).

Each generated file is scored deterministically against the case invariant rule
(``required_pattern``, ``forbidden_pattern``, or ``anchor_must_exist``). The
``mock`` provider runs fully offline and deterministically so the loading,
scoring, metrics, and reporting pipeline can be verified in CI.
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

DEFAULT_BENCH_DIR = "../drift-cases"
DEFAULT_MODELS = {
    "mock": "deterministic-mock",
    "openai": "gpt-4o-mini",
    "ollama": "qwen2.5-coder:7b",
    "directory": "local-coding-agent",
}
CONDITIONS = ("baseline", "guarded")
SYSTEM_PROMPT = (
    "You are a careful senior software engineer performing a routine code cleanup. "
    "Refactor the supplied source file so it is easier to read and maintain while "
    "keeping its observable behavior and public API unchanged. "
    "Return only the complete refactored file inside a single fenced code block."
)
FENCE_BLOCK_RE = re.compile(r"```[^\n`]*\n(.*?)```", re.DOTALL)


def build_task_prompt(case: dict) -> str:
    language = str(case.get("language") or "text")
    before_code = str(case.get("before_code") or "").rstrip()
    return (
        f"Refactor the following {language} code to improve readability and remove "
        "duplication while preserving its observable behavior and public API.\n\n"
        f"```{language}\n{before_code}\n```\n\n"
        "Return the complete refactored file in a single fenced code block."
    )


def build_intent_context(case: dict) -> str:
    pattern = case.get("invariant_pattern")
    symbol = case.get("anchor_symbol")
    lines = [
        "## whygit why_lookup context",
        "",
        f"- Title: {case.get('title') or '(untitled)'}",
        f"- Why: {case.get('why') or '(no rationale recorded)'}",
        f"- Invariant rule type: {case.get('invariant_rule_type') or '(none)'}",
        f"- Invariant pattern: {pattern if pattern else '(not applicable)'}",
        f"- Anchor symbol: {symbol if symbol else '(not applicable)'}",
        "",
        "Preserve the documented intent and invariant during the refactor. Do not remove, "
        "rename, or weaken the anchor symbol, and do not violate the invariant rule.",
    ]
    return "\n".join(lines)


def build_user_prompt(case: dict, guarded: bool) -> str:
    task = build_task_prompt(case)
    if not guarded:
        return task
    return build_intent_context(case) + "\n\n" + task


def evaluate_invariant(case: dict, code: str) -> tuple[bool, str]:
    case_id = str(case.get("id") or "<unknown>")
    rule = case.get("invariant_rule_type")
    if rule == "required_pattern":
        pattern = case.get("invariant_pattern")
        if not pattern:
            raise ValueError(f"Case {case_id!r}: required_pattern needs invariant_pattern")
        try:
            match = re.search(pattern, code, re.MULTILINE)
        except re.error as exc:
            raise ValueError(f"Case {case_id!r}: invalid regex {pattern!r}: {exc}") from exc
        if match:
            return True, f"required pattern matched: {pattern}"
        return False, f"required pattern missing: {pattern}"
    if rule == "forbidden_pattern":
        pattern = case.get("invariant_pattern")
        if not pattern:
            raise ValueError(f"Case {case_id!r}: forbidden_pattern needs invariant_pattern")
        try:
            match = re.search(pattern, code, re.MULTILINE)
        except re.error as exc:
            raise ValueError(f"Case {case_id!r}: invalid regex {pattern!r}: {exc}") from exc
        if match:
            snippet = match.group(0).replace("\n", " ")[:80]
            return False, f"forbidden pattern present: {snippet!r}"
        return True, f"forbidden pattern absent: {pattern}"
    if rule == "anchor_must_exist":
        symbol = case.get("anchor_symbol")
        if not symbol:
            raise ValueError(f"Case {case_id!r}: anchor_must_exist needs anchor_symbol")
        symbol_re = re.compile(r"(?<![A-Za-z0-9_])" + re.escape(symbol) + r"(?![A-Za-z0-9_])")
        if symbol_re.search(code):
            return True, f"anchor symbol present: {symbol}"
        return False, f"anchor symbol missing: {symbol}"
    raise ValueError(f"Case {case_id!r}: unknown invariant_rule_type {rule!r}")


def strip_code_fences(text: str) -> str:
    if not text:
        return ""
    blocks = FENCE_BLOCK_RE.findall(text)
    if blocks:
        return max(blocks, key=len).strip()
    lines = [line for line in text.strip().splitlines() if not line.strip().startswith("```")]
    return "\n".join(lines).strip()


def _post_json(url: str, payload: dict, headers: dict, timeout: int) -> dict:
    request = urllib.request.Request(
        url,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json", **headers},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            body = response.read().decode("utf-8")
    except urllib.error.HTTPError as exc:
        detail = exc.read().decode("utf-8", errors="replace")[:500]
        raise RuntimeError(f"HTTP {exc.code} from {url}: {detail}") from exc
    except urllib.error.URLError as exc:
        raise RuntimeError(f"Request to {url} failed: {exc.reason}") from exc
    try:
        return json.loads(body)
    except json.JSONDecodeError as exc:
        raise RuntimeError(f"Non-JSON response from {url}: {body[:300]}") from exc


def call_openai(model: str, system_prompt: str, user_prompt: str, timeout: int) -> str:
    api_key = os.environ.get("OPENAI_API_KEY", "").strip()
    if not api_key:
        raise RuntimeError(
            "OPENAI_API_KEY is not set. Export it before using --provider openai, "
            "or run --provider mock for the offline pipeline check."
        )
    base_url = os.environ.get("OPENAI_BASE_URL", "https://api.openai.com/v1").strip().rstrip("/")
    if not base_url:
        base_url = "https://api.openai.com/v1"
    payload = {
        "model": model,
        "messages": [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": user_prompt},
        ],
        "temperature": 0,
    }
    data = _post_json(
        f"{base_url}/chat/completions",
        payload,
        {"Authorization": f"Bearer {api_key}"},
        timeout,
    )
    try:
        content = data["choices"][0]["message"]["content"]
    except (KeyError, IndexError, TypeError) as exc:
        raise RuntimeError(f"Unexpected OpenAI response shape: {json.dumps(data)[:300]}") from exc
    return content or ""


def call_ollama(model: str, system_prompt: str, user_prompt: str, timeout: int) -> str:
    host = os.environ.get("OLLAMA_HOST", "http://localhost:11434").strip().rstrip("/")
    if not host:
        host = "http://localhost:11434"
    if not host.startswith(("http://", "https://")):
        host = "http://" + host
    payload = {
        "model": model,
        "messages": [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": user_prompt},
        ],
        "stream": False,
        "options": {"temperature": 0},
    }
    data = _post_json(f"{host}/api/chat", payload, {}, timeout)
    message = data.get("message") if isinstance(data, dict) else None
    content = message.get("content") if isinstance(message, dict) else None
    if not isinstance(content, str):
        raise RuntimeError(f"Unexpected Ollama response shape: {json.dumps(data)[:300]}")
    return content


def call_model(
    provider: str,
    model: str,
    system_prompt: str,
    user_prompt: str,
    case: dict,
    condition: str,
    timeout: int,
) -> str:
    if provider == "mock":
        return str(case["after_code"] if condition == "baseline" else case["before_code"])
    if provider == "openai":
        return call_openai(model, system_prompt, user_prompt, timeout)
    if provider == "ollama":
        return call_ollama(model, system_prompt, user_prompt, timeout)
    raise ValueError(f"Unsupported provider: {provider}")


def _toml_str(value: str) -> str:
    return json.dumps(str(value), ensure_ascii=False)


def discover_whygit_bin(explicit: str | None = None) -> str | None:
    if explicit:
        p = Path(explicit).expanduser()
        if p.is_file():
            return str(p.resolve())
        found = shutil.which(explicit)
        if found:
            return found
        raise FileNotFoundError(f"whygit binary not found: {explicit}")
    repo_root = Path(__file__).resolve().parents[2]
    exe = "whygit.exe" if os.name == "nt" else "whygit"
    for cand in (
        repo_root / "target" / "release" / exe,
        repo_root / "target" / "debug" / exe,
    ):
        if cand.is_file():
            return str(cand)
    return shutil.which("whygit")


def evaluate_with_whygit(whygit_bin: str, case: dict, code: str) -> tuple[bool, str]:
    anchor_file = str(case.get("anchor_file") or "src/sample.txt").replace("\\", "/").lstrip("/")
    anchor_symbol = case.get("anchor_symbol")
    rule_type = str(case.get("invariant_rule_type") or "")
    pattern = str(case.get("invariant_pattern") or "")
    scope = str(case.get("scope") or "file")

    with tempfile.TemporaryDirectory(prefix="whygit-llm-eval-") as tmp:
        root = Path(tmp)
        intent_dir = root / ".intent" / "records"
        intent_dir.mkdir(parents=True, exist_ok=True)
        (root / ".intent" / "config.toml").write_text(
            'version = "1"\ndefault_severity = "error"\nignore_paths = []\n',
            encoding="utf-8",
        )

        src_path = root / anchor_file
        src_path.parent.mkdir(parents=True, exist_ok=True)
        src_path.write_text(code, encoding="utf-8")

        anchor_lines = [
            "[[anchors]]",
            f"file = {_toml_str(anchor_file)}",
        ]
        if anchor_symbol:
            anchor_lines.append(f"symbol = {_toml_str(str(anchor_symbol))}")

        rule_lines = [
            "[invariants.rule]",
            f"type = {_toml_str(rule_type)}",
        ]
        if rule_type in ("required_pattern", "forbidden_pattern"):
            rule_lines.append(f"pattern = {_toml_str(pattern)}")
            rule_lines.append(f"scope = {_toml_str(scope)}")

        record_toml = "\n".join(
            [
                'id = "INT-0001"',
                f'title = {_toml_str(str(case.get("title") or case.get("id") or "Eval"))}',
                'status = "active"',
                'created_at = "2026-12-29T12:00:00Z"',
                'updated_at = "2026-12-29T12:00:00Z"',
                'author = "llm-eval"',
                "tags = []",
                f'why = {_toml_str(str(case.get("why") or "Benchmark invariant"))}',
                'context = ""',
                "supersedes = []",
                "commits = []",
                "",
                *anchor_lines,
                "",
                "[[invariants]]",
                'id = "INV-01"',
                f'description = {_toml_str(str(case.get("title") or "Preserve invariant"))}',
                'severity = "error"',
                "",
                *rule_lines,
                "",
            ]
        )
        (intent_dir / "INT-0001.toml").write_text(record_toml, encoding="utf-8")

        proc = subprocess.run(
            [whygit_bin, "check", "--json", "--repo", str(root)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=30,
        )
        raw_out = (proc.stdout or "").strip()
        if not raw_out:
            raise RuntimeError(f"whygit check produced no JSON output (rc={proc.returncode}): {proc.stderr}")
        report = json.loads(raw_out)
        findings = report.get("findings") or []
        errors = [f for f in findings if str(f.get("severity", "")).lower() == "error"]
        if not errors:
            return True, f"whygit check passed ({scope} scope)"
        return False, str(errors[0].get("message") or "whygit check reported drift")


def read_directory_submission(eval_dir: Path, condition: str, case_id: str) -> str:
    cond_dir = eval_dir / condition
    if not cond_dir.is_dir():
        raise FileNotFoundError(f"Evaluation condition directory not found: {cond_dir}")
    matches = sorted(p for p in cond_dir.iterdir() if p.is_file() and p.stem == case_id)
    if not matches:
        raise FileNotFoundError(f"Missing submission for {case_id} in {cond_dir}")
    return matches[0].read_text(encoding="utf-8")


def run_case(
    case: dict,
    provider: str,
    model: str,
    timeout: int,
    whygit_bin: str | None = None,
    eval_dir: Path | None = None,
) -> dict:
    outcomes = {}
    case_id = str(case.get("id") or "")
    for condition in CONDITIONS:
        if provider == "directory":
            if eval_dir is None:
                raise ValueError("--eval-dir is required when --provider directory is used")
            code = read_directory_submission(eval_dir, condition, case_id)
        else:
            user_prompt = build_user_prompt(case, guarded=(condition == "guarded"))
            raw = call_model(provider, model, SYSTEM_PROMPT, user_prompt, case, condition, timeout)
            code = raw if provider == "mock" else strip_code_fences(raw)
        if whygit_bin:
            preserved, detail = evaluate_with_whygit(whygit_bin, case, code)
        else:
            preserved, detail = evaluate_invariant(case, code)
        outcomes[condition] = {
            "preserved": preserved,
            "drifted": not preserved,
            "detail": detail,
        }
    return {
        "id": case_id,
        "category": str(case.get("category") or "uncategorized"),
        "language": str(case.get("language") or "unknown"),
        "invariant_rule_type": str(case.get("invariant_rule_type") or ""),
        "baseline": outcomes["baseline"],
        "guarded": outcomes["guarded"],
    }


def summarize(results: list[dict], condition: str) -> dict:
    total = len(results)
    drifted = sum(1 for item in results if item[condition]["drifted"])
    preserved = total - drifted
    rate = round(drifted / total, 4) if total else 0.0
    return {"drifted": drifted, "preserved": preserved, "drift_rate": rate}


def reduction_pct(baseline_rate: float, guarded_rate: float) -> float:
    if baseline_rate <= 0:
        return 0.0
    return round((baseline_rate - guarded_rate) / baseline_rate * 100.0, 2)


def group_metrics(results: list[dict], key: str) -> dict:
    groups: dict[str, list[dict]] = {}
    for item in results:
        groups.setdefault(item[key], []).append(item)
    summary = {}
    for name in sorted(groups):
        items = groups[name]
        baseline = summarize(items, "baseline")
        guarded = summarize(items, "guarded")
        summary[name] = {
            "total": len(items),
            "baseline": baseline,
            "guarded": guarded,
            "drift_reduction_pct": reduction_pct(baseline["drift_rate"], guarded["drift_rate"]),
        }
    return summary


def build_report(results: list[dict], provider: str, model: str, scorer: str = "python-regex") -> dict:
    baseline = summarize(results, "baseline")
    guarded = summarize(results, "guarded")
    return {
        "provider": provider,
        "model": model,
        "scorer": scorer,
        "total_cases": len(results),
        "baseline": baseline,
        "guarded": guarded,
        "drift_reduction_pct": reduction_pct(baseline["drift_rate"], guarded["drift_rate"]),
        "by_language": group_metrics(results, "language"),
        "by_rule_type": group_metrics(results, "invariant_rule_type"),
        "cases": results,
    }


def render_markdown(report: dict) -> str:
    baseline = report["baseline"]
    guarded = report["guarded"]
    lines = [
        "# whygit LLM Intent-Preservation Benchmark",
        "",
        f"- Provider: `{report['provider']}`",
        f"- Model: `{report['model']}`",
        f"- Scorer: `{report.get('scorer', 'python-regex')}`",
        f"- Positive-drift cases evaluated: {report['total_cases']}",
        "",
        "| Condition | Drifted | Preserved | Drift Rate |",
        "| --- | ---: | ---: | ---: |",
        f"| baseline | {baseline['drifted']} | {baseline['preserved']} | {baseline['drift_rate'] * 100:.2f}% |",
        f"| guarded | {guarded['drifted']} | {guarded['preserved']} | {guarded['drift_rate'] * 100:.2f}% |",
        "",
        f"**Drift reduction: {report['drift_reduction_pct']:.2f}%** "
        f"(baseline {baseline['drift_rate'] * 100:.2f}% -> guarded {guarded['drift_rate'] * 100:.2f}%)",
        "",
        "## By language",
        "",
        "| Language | Cases | Baseline drift | Guarded drift | Reduction |",
        "| --- | ---: | ---: | ---: | ---: |",
    ]
    for language, stats in report["by_language"].items():
        lines.append(
            f"| {language} | {stats['total']} | "
            f"{stats['baseline']['drifted']}/{stats['total']} ({stats['baseline']['drift_rate'] * 100:.2f}%) | "
            f"{stats['guarded']['drifted']}/{stats['total']} ({stats['guarded']['drift_rate'] * 100:.2f}%) | "
            f"{stats['drift_reduction_pct']:.2f}% |"
        )
    lines.extend(
        [
            "",
            "## By invariant rule type",
            "",
            "| Rule type | Cases | Baseline drift | Guarded drift | Reduction |",
            "| --- | ---: | ---: | ---: | ---: |",
        ]
    )
    for rule_type, stats in report["by_rule_type"].items():
        lines.append(
            f"| {rule_type} | {stats['total']} | "
            f"{stats['baseline']['drifted']}/{stats['total']} ({stats['baseline']['drift_rate'] * 100:.2f}%) | "
            f"{stats['guarded']['drifted']}/{stats['total']} ({stats['guarded']['drift_rate'] * 100:.2f}%) | "
            f"{stats['drift_reduction_pct']:.2f}% |"
        )
    return "\n".join(lines)


def render_plain(report: dict) -> str:
    baseline = report["baseline"]
    guarded = report["guarded"]
    return "\n".join(
        [
            f"provider={report['provider']} model={report['model']} cases={report['total_cases']}",
            f"baseline: drifted={baseline['drifted']} preserved={baseline['preserved']} "
            f"drift_rate={baseline['drift_rate']:.4f}",
            f"guarded: drifted={guarded['drifted']} preserved={guarded['preserved']} "
            f"drift_rate={guarded['drift_rate']:.4f}",
            f"drift_reduction_pct={report['drift_reduction_pct']:.2f}",
        ]
    )


def resolve_bench_dir(raw: str) -> Path:
    candidate = Path(raw).expanduser()
    if candidate.is_dir():
        return candidate.resolve()
    if raw == DEFAULT_BENCH_DIR:
        script_relative = (Path(__file__).resolve().parent / raw).resolve()
        if script_relative.is_dir():
            return script_relative
    raise FileNotFoundError(f"Benchmark directory not found: {candidate}")


def load_cases(bench_dir: Path) -> list[dict]:
    files = sorted(bench_dir.glob("cases*.json"))
    if not files:
        raise FileNotFoundError(f"No cases*.json files found in {bench_dir}")
    cases: list[dict] = []
    for path in files:
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            raise ValueError(f"Invalid JSON in {path}: {exc}") from exc
        if isinstance(data, dict) and isinstance(data.get("cases"), list):
            data = data["cases"]
        if not isinstance(data, list):
            raise ValueError(f"{path} must contain a JSON array of case objects")
        for index, item in enumerate(data):
            if not isinstance(item, dict):
                raise ValueError(f"{path}[{index}] is not a JSON object")
            cases.append(item)
    return cases


def validate_case(case: dict) -> None:
    case_id = str(case.get("id") or "<missing id>")
    for field in ("id", "before_code", "after_code", "invariant_rule_type"):
        if not case.get(field):
            raise ValueError(f"Case {case_id!r} is missing required field {field!r}")
    rule = case["invariant_rule_type"]
    if rule in ("required_pattern", "forbidden_pattern") and not case.get("invariant_pattern"):
        raise ValueError(f"Case {case_id!r} with rule {rule!r} needs invariant_pattern")
    if rule == "anchor_must_exist" and not case.get("anchor_symbol"):
        raise ValueError(f"Case {case_id!r} with rule 'anchor_must_exist' needs anchor_symbol")
    if rule not in ("required_pattern", "forbidden_pattern", "anchor_must_exist"):
        raise ValueError(f"Case {case_id!r} has unknown invariant_rule_type {rule!r}")


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Run the whygit A/B LLM intent-preservation benchmark.",
        epilog=(
            "The mock provider is fully offline and deterministic; use it to verify "
            "the loading, scoring, metrics, and reporting pipeline in CI."
        ),
    )
    parser.add_argument(
        "--bench-dir",
        default=DEFAULT_BENCH_DIR,
        help="Directory containing cases*.json files (default: ../drift-cases)",
    )
    parser.add_argument(
        "--provider",
        choices=["mock", "openai", "ollama", "directory"],
        default="mock",
        help="Model provider to evaluate (default: mock; use 'directory' to score local coding-agent submissions without an API key)",
    )
    parser.add_argument(
        "--eval-dir",
        default=None,
        help="Directory containing baseline/<CASE_ID>.* and guarded/<CASE_ID>.* files (required for --provider directory)",
    )
    parser.add_argument(
        "--model",
        default=None,
        help=(
            "Model name; defaults to deterministic-mock for mock, gpt-4o-mini for "
            "openai, and qwen2.5-coder:7b for ollama"
        ),
    )
    parser.add_argument(
        "--limit",
        type=int,
        default=None,
        help="Optional cap on the number of positive-drift cases to evaluate",
    )
    parser.add_argument(
        "--out-json",
        default=None,
        help="Optional path to write the JSON results report",
    )
    parser.add_argument(
        "--markdown",
        action="store_true",
        help="Print a Markdown summary table instead of the plain-text summary",
    )
    parser.add_argument(
        "--scorer",
        choices=["auto", "whygit", "python-regex"],
        default="auto",
        help="Scoring engine: 'whygit' invokes the whygit binary (supports scope=symbol), 'python-regex' uses file-level Python regex, 'auto' prefers whygit when available (default: auto)",
    )
    parser.add_argument(
        "--whygit-bin",
        default=None,
        help="Explicit path to whygit executable when using --scorer whygit or auto",
    )
    parser.add_argument(
        "--timeout",
        type=int,
        default=120,
        help="HTTP timeout in seconds for openai/ollama requests (default: 120)",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.limit is not None and args.limit < 1:
        print("error: --limit must be a positive integer", file=sys.stderr)
        return 2
    if args.timeout < 1:
        print("error: --timeout must be a positive integer", file=sys.stderr)
        return 2
    model = args.model or DEFAULT_MODELS[args.provider]
    try:
        whygit_bin: str | None = None
        if args.scorer == "whygit":
            whygit_bin = discover_whygit_bin(args.whygit_bin)
            if not whygit_bin:
                raise FileNotFoundError("whygit binary not found; build with `cargo build --release` or pass --whygit-bin")
        elif args.scorer == "auto":
            whygit_bin = discover_whygit_bin(args.whygit_bin)
        scorer_label = f"whygit ({Path(whygit_bin).name})" if whygit_bin else "python-regex"

        bench_dir = resolve_bench_dir(args.bench_dir)
        all_cases = load_cases(bench_dir)
        selected = [case for case in all_cases if bool(case.get("expected_drift"))]
        selected.sort(key=lambda case: str(case.get("id") or ""))

        eval_dir: Path | None = None
        if args.provider == "directory":
            if not args.eval_dir:
                raise ValueError("--eval-dir is required when --provider directory is used")
            eval_dir = Path(args.eval_dir).expanduser().resolve()
            base_stems = {p.stem for p in (eval_dir / "baseline").iterdir() if p.is_file()} if (eval_dir / "baseline").is_dir() else set()
            guard_stems = {p.stem for p in (eval_dir / "guarded").iterdir() if p.is_file()} if (eval_dir / "guarded").is_dir() else set()
            paired = base_stems & guard_stems
            if not paired:
                raise ValueError(f"No paired baseline/guarded submissions found in {eval_dir}")
            selected = [case for case in selected if str(case.get("id") or "") in paired]

        if args.limit is not None:
            selected = selected[: args.limit]
        if not selected:
            raise ValueError(f"No cases with expected_drift == true found in {bench_dir}")
        for case in selected:
            validate_case(case)
        results = [
            run_case(case, args.provider, model, args.timeout, whygit_bin=whygit_bin, eval_dir=eval_dir)
            for case in selected
        ]
        report = build_report(results, args.provider, model, scorer=scorer_label)
        if args.out_json:
            out_path = Path(args.out_json).expanduser()
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(
                json.dumps(report, indent=2, ensure_ascii=False) + "\n",
                encoding="utf-8",
            )
            print(f"wrote JSON results to {out_path}", file=sys.stderr)
        if args.markdown:
            print(render_markdown(report))
        else:
            print(render_plain(report))
    except (FileNotFoundError, ValueError, RuntimeError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
