#!/usr/bin/env python3
"""Ollama semantic evaluator adapter for whygit.

Reads the whygit semantic evaluation payload from stdin, calls a local Ollama
server's /api/generate endpoint with JSON output enabled, and writes exactly
one JSON verdict object to stdout. Uses only the Python standard library.
"""

import json
import os
import sys
import urllib.error
import urllib.request

DEFAULT_HOST = "http://127.0.0.1:11434"
DEFAULT_MODEL = "qwen2.5-coder:7b"
DEFAULT_TIMEOUT_SECONDS = 120

SYSTEM_PROMPT = (
    "You are a strict semantic code evaluator. "
    "Respond with ONLY a single JSON object and no surrounding text or markdown. "
    'The object must have exactly two keys: "pass" (a JSON boolean) and "reason" '
    "(a concise string). Set pass to true only when the provided file content "
    "satisfies the invariant prompt in light of the stated why. Otherwise set "
    "pass to false and explain the concrete violation in reason."
)


def emit(passed, reason):
    verdict = {"pass": bool(passed), "reason": str(reason)}
    encoded = (json.dumps(verdict, ensure_ascii=False) + "\n").encode("utf-8")
    stream = getattr(sys.stdout, "buffer", None)
    if stream is not None:
        stream.write(encoded)
        stream.flush()
    else:
        sys.stdout.write(encoded.decode("utf-8"))
        sys.stdout.flush()


def read_payload():
    stream = getattr(sys.stdin, "buffer", None)
    raw = stream.read().decode("utf-8") if stream is not None else sys.stdin.read()
    if not raw.strip():
        raise ValueError("stdin is empty")
    payload = json.loads(raw)
    if not isinstance(payload, dict):
        raise ValueError("stdin payload must be a JSON object")
    prompt = payload.get("prompt")
    content = payload.get("content")
    if not isinstance(prompt, str) or not isinstance(content, str):
        raise ValueError("stdin payload must contain string fields 'prompt' and 'content'")
    return payload


def build_prompt(payload):
    fields = [
        ("Intent ID", payload.get("intent_id", "")),
        ("Intent title", payload.get("intent_title", "")),
        ("Why", payload.get("why", "")),
        ("Invariant ID", payload.get("invariant_id", "")),
        ("Invariant prompt", payload.get("prompt", "")),
        ("File", payload.get("file", "")),
    ]
    lines = [f"{label}: {value}" for label, value in fields]
    lines.append("")
    lines.append("File content:")
    lines.append("<<<WHYGIT_FILE_CONTENT")
    lines.append(payload.get("content", ""))
    lines.append("WHYGIT_FILE_CONTENT>>>")
    lines.append("")
    lines.append(
        'Return only the JSON verdict object: {"pass": true|false, "reason": "..."}'
    )
    return "\n".join(lines)


def strip_code_fences(text):
    cleaned = text.strip()
    if not cleaned.startswith("```"):
        return cleaned
    newline_index = cleaned.find("\n")
    if newline_index == -1:
        cleaned = cleaned[3:]
    else:
        cleaned = cleaned[newline_index + 1 :]
    cleaned = cleaned.rstrip()
    if cleaned.endswith("```"):
        cleaned = cleaned[:-3]
    return cleaned.strip()


def parse_verdict(text):
    if not isinstance(text, str) or not text.strip():
        raise ValueError("model returned an empty response")
    cleaned = strip_code_fences(text)
    try:
        verdict = json.loads(cleaned)
    except json.JSONDecodeError:
        start = cleaned.find("{")
        end = cleaned.rfind("}")
        if start == -1 or end <= start:
            raise ValueError("model response did not contain a JSON object")
        verdict = json.loads(cleaned[start : end + 1])
    if not isinstance(verdict, dict):
        raise ValueError("model verdict must be a JSON object")
    if "pass" not in verdict or "reason" not in verdict:
        raise ValueError("model verdict must contain 'pass' and 'reason'")
    passed = verdict["pass"]
    if not isinstance(passed, bool):
        raise ValueError("model verdict 'pass' must be a boolean")
    reason = verdict["reason"]
    if not isinstance(reason, str):
        raise ValueError("model verdict 'reason' must be a string")
    reason = reason.strip()
    if not reason:
        reason = "Semantic check passed" if passed else "Semantic check failed"
    return passed, reason


def extract_content(response):
    if not isinstance(response, dict):
        raise ValueError("Ollama response must be a JSON object")
    content = response.get("response")
    if isinstance(content, str):
        return content
    message = response.get("message")
    if isinstance(message, dict) and isinstance(message.get("content"), str):
        return message["content"]
    raise ValueError("Ollama response did not include a response string")


def evaluate(payload, host, model):
    base = host.rstrip("/")
    endpoint = base if base.endswith("/api/generate") else base + "/api/generate"
    body = {
        "model": model,
        "prompt": build_prompt(payload),
        "system": SYSTEM_PROMPT,
        "stream": False,
        "format": "json",
        "options": {"temperature": 0},
    }
    request = urllib.request.Request(
        endpoint,
        data=json.dumps(body).encode("utf-8"),
        headers={
            "Content-Type": "application/json",
            "Accept": "application/json",
            "User-Agent": "whygit-semantic-eval/1.0",
        },
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=DEFAULT_TIMEOUT_SECONDS) as response:
        raw = response.read().decode("utf-8", errors="replace")
    try:
        response_json = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise ValueError(f"Ollama returned invalid JSON: {exc}") from exc
    return parse_verdict(extract_content(response_json))


def main():
    host = os.environ.get("OLLAMA_HOST", "").strip() or DEFAULT_HOST
    if not host.startswith(("http://", "https://")):
        host = "http://" + host
    model = os.environ.get("OLLAMA_MODEL", "").strip() or DEFAULT_MODEL

    try:
        payload = read_payload()
    except (json.JSONDecodeError, ValueError) as exc:
        emit(False, f"Invalid stdin payload: {exc}")
        return 0

    try:
        passed, reason = evaluate(payload, host, model)
    except urllib.error.HTTPError as exc:
        detail = ""
        try:
            detail = exc.read().decode("utf-8", errors="replace").strip()
        except Exception:
            detail = ""
        if len(detail) > 300:
            detail = detail[:300] + "..."
        message = f"Ollama returned HTTP {exc.code}"
        if detail:
            message += f": {detail}"
        emit(False, message)
        return 0
    except urllib.error.URLError as exc:
        emit(False, f"Ollama request failed: {exc.reason}")
        return 0
    except Exception as exc:
        emit(False, f"Ollama evaluation failed: {exc}")
        return 0

    emit(passed, reason)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
