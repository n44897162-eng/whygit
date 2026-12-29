#!/usr/bin/env python3
"""Deterministic offline semantic evaluator adapter for whygit tests.

Reads the whygit semantic evaluation payload from stdin and writes exactly one
JSON verdict object to stdout. Uses only the Python standard library.
"""

import json
import os
import sys

VIOLATION_MARKER = "SEMANTIC_VIOLATION"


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


def main():
    stream = getattr(sys.stdin, "buffer", None)
    raw = stream.read().decode("utf-8") if stream is not None else sys.stdin.read()
    try:
        payload = json.loads(raw)
        if not isinstance(payload, dict):
            raise ValueError("stdin payload must be a JSON object")
    except (json.JSONDecodeError, ValueError) as exc:
        emit(False, f"Mock evaluator received invalid stdin JSON: {exc}")
        return 0

    content = payload.get("content", "")
    if not isinstance(content, str):
        content = str(content)

    force_fail = os.environ.get("WHYGIT_MOCK_FORCE_FAIL") == "1"
    if force_fail or VIOLATION_MARKER in content:
        emit(False, "Mock evaluator detected SEMANTIC_VIOLATION marker")
    else:
        emit(True, "Mock semantic check passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
