# whygit External Semantic Evaluator Adapters

This directory contains three zero-dependency Python 3.12+ adapters for the
`WHYGIT_SEMANTIC_CMD` hook used by `whygit check` when it evaluates an
`InvariantRule::Semantic { prompt }` rule:

- `eval_openai_compat.py` calls any OpenAI-compatible Chat Completions API.
- `eval_ollama.py` calls a local Ollama server's `/api/generate` endpoint.
- `eval_mock.py` is a deterministic offline adapter for CI and smoke tests.

All three use only the Python standard library and implement the same
stdin/stdout JSON contract.

## The `WHYGIT_SEMANTIC_CMD` contract

When `whygit check` encounters a semantic invariant and `WHYGIT_SEMANTIC_CMD` is
set, `whygit-check` spawns the executable named by that variable and writes one
UTF-8 JSON object to its stdin:

```json
{
  "intent_id": "INT-0001",
  "intent_title": "Preserve idempotent billing",
  "why": "Prevent double charges on gateway retries",
  "invariant_id": "INV-03",
  "prompt": "Ensure handle_webhook checks idempotency before mutating balances",
  "file": "src/billing.rs",
  "content": "<full file text>"
}
```

The adapter reads all of stdin, evaluates `content` against `prompt` in the
context of `why`, prints exactly one JSON object to stdout, and exits with code
0:

```json
{"pass": true, "reason": "Verified idempotency guard is intact"}
```

A failing verdict uses the same shape:

```json
{"pass": false, "reason": "Balance mutation occurs without prior idempotency check"}
```

Contract rules:

- stdout must contain only the single JSON verdict object. Write diagnostics to stderr.
- `pass` must be a JSON boolean and `reason` must be a string.
- Flush stdout and exit 0 for both passing and failing verdicts.
- HTTP, network, and response-parsing failures in the remote adapters fail closed by printing `{"pass": false, "reason": "..."}` and exiting 0.
- A missing `OPENAI_API_KEY` is a configuration error: `eval_openai_compat.py` writes a message to stderr and exits non-zero.

## Wrapping Python scripts as one executable

`whygit-check` uses `Command::new(program)`, so `WHYGIT_SEMANTIC_CMD` must name
one executable file, not a shell command line with arguments. Setting it to
`python eval_mock.py` will not work. Use the script directly with a shebang on
Unix-like systems, or a small wrapper on Windows.

### Linux and macOS

The Python files start with `#!/usr/bin/env python3`. Make the chosen adapter
executable and point `WHYGIT_SEMANTIC_CMD` at its absolute path:

```bash
chmod +x eval_mock.py eval_openai_compat.py eval_ollama.py
export WHYGIT_SEMANTIC_CMD="$PWD/eval_mock.py"
whygit check
```

If executable bits are unavailable, create a wrapper such as `eval_mock.sh`:

```sh
#!/bin/sh
exec python3 "$(dirname "$0")/eval_mock.py"
```

Then run `chmod +x eval_mock.sh` and set
`WHYGIT_SEMANTIC_CMD=/absolute/path/to/eval_mock.sh`.

### Windows

Create a `.cmd` wrapper next to the adapter. For example, `eval_mock.cmd`:

```bat
@echo off
python "%~dp0eval_mock.py" %*
```

Point `WHYGIT_SEMANTIC_CMD` at the wrapper's absolute path:

```bat
set "WHYGIT_SEMANTIC_CMD=C:\tools\whygit-eval\eval_mock.cmd"
whygit check
```

Use `py -3 "%~dp0eval_mock.py" %*` in the wrapper if `python` is not on `PATH`.
In PowerShell, set the variable for the current session with
`$env:WHYGIT_SEMANTIC_CMD = "C:\tools\whygit-eval\eval_mock.cmd"`.

## Adapter reference and usage

### `eval_mock.py` (offline, deterministic)

`eval_mock.py` never makes network calls. It returns
`{"pass": false, "reason": "Mock evaluator detected SEMANTIC_VIOLATION marker"}`
when the case-sensitive substring `SEMANTIC_VIOLATION` appears in `content` or
when `WHYGIT_MOCK_FORCE_FAIL=1` is set. Otherwise it returns
`{"pass": true, "reason": "Mock semantic check passed"}`.

Linux/macOS:

```bash
export WHYGIT_SEMANTIC_CMD="$PWD/eval_mock.py"
whygit check

# Force a failing verdict for a clean file:
WHYGIT_MOCK_FORCE_FAIL=1 whygit check
```

Windows:

```bat
set "WHYGIT_SEMANTIC_CMD=C:\tools\whygit-eval\eval_mock.cmd"
whygit check

set "WHYGIT_MOCK_FORCE_FAIL=1"
whygit check
set "WHYGIT_MOCK_FORCE_FAIL="
```

### `eval_openai_compat.py`

| Variable | Required | Default | Purpose |
| --- | --- | --- | --- |
| `OPENAI_API_KEY` | yes | none | Bearer token for the Chat Completions API |
| `OPENAI_BASE_URL` | no | `https://api.openai.com/v1` | Base URL of the OpenAI-compatible API |
| `OPENAI_MODEL` | no | `gpt-4o-mini` | Model name sent in the request |

The adapter sends `POST {OPENAI_BASE_URL}/chat/completions` with `model`,
`messages`, and `temperature: 0`. It asks the model for a strict JSON verdict,
strips Markdown code fences if the model adds them, validates that `pass` is a
boolean and `reason` is a string, and prints the normalized verdict.

Linux/macOS:

```bash
export OPENAI_API_KEY="sk-your-key"
export OPENAI_BASE_URL="https://api.openai.com/v1"
export OPENAI_MODEL="gpt-4o-mini"
export WHYGIT_SEMANTIC_CMD="$PWD/eval_openai_compat.py"
whygit check
```

Windows (create `eval_openai_compat.cmd` with the same two-line wrapper shown
above, replacing the script name):

```bat
set "OPENAI_API_KEY=sk-your-key"
set "OPENAI_BASE_URL=https://api.openai.com/v1"
set "OPENAI_MODEL=gpt-4o-mini"
set "WHYGIT_SEMANTIC_CMD=C:\tools\whygit-eval\eval_openai_compat.cmd"
whygit check
```

### `eval_ollama.py`

| Variable | Required | Default | Purpose |
| --- | --- | --- | --- |
| `OLLAMA_HOST` | no | `http://127.0.0.1:11434` | Base URL of the Ollama server |
| `OLLAMA_MODEL` | no | `qwen2.5-coder:7b` | Model name to generate with |

Start Ollama and pull the model first:

```bash
ollama serve
ollama pull qwen2.5-coder:7b
```

The adapter sends `POST {OLLAMA_HOST}/api/generate` with `stream: false`,
`format: "json"`, `system`, `prompt`, and `options.temperature: 0`. It parses
the `response` field as the JSON verdict and validates it.

Linux/macOS:

```bash
export OLLAMA_HOST="http://127.0.0.1:11434"
export OLLAMA_MODEL="qwen2.5-coder:7b"
export WHYGIT_SEMANTIC_CMD="$PWD/eval_ollama.py"
whygit check
```

Windows (create `eval_ollama.cmd` with the same two-line wrapper, replacing the
script name):

```bat
set "OLLAMA_HOST=http://127.0.0.1:11434"
set "OLLAMA_MODEL=qwen2.5-coder:7b"
set "WHYGIT_SEMANTIC_CMD=C:\tools\whygit-eval\eval_ollama.cmd"
whygit check
```

## Direct stdin/stdout smoke tests

Linux/macOS:

```bash
PASS_PAYLOAD='{"intent_id":"INT-0001","intent_title":"Preserve idempotent billing","why":"Prevent double charges on gateway retries","invariant_id":"INV-03","prompt":"Ensure handle_webhook checks idempotency before mutating balances","file":"src/billing.rs","content":"fn handle_webhook() { check_idempotency(); }"}'
FAIL_PAYLOAD='{"intent_id":"INT-0001","intent_title":"Preserve idempotent billing","why":"Prevent double charges on gateway retries","invariant_id":"INV-03","prompt":"Ensure handle_webhook checks idempotency before mutating balances","file":"src/billing.rs","content":"// SEMANTIC_VIOLATION\nfn handle_webhook() { mutate_balance(); }"}'

printf '%s' "$PASS_PAYLOAD" | python3 eval_mock.py
# {"pass": true, "reason": "Mock semantic check passed"}

printf '%s' "$FAIL_PAYLOAD" | python3 eval_mock.py
# {"pass": false, "reason": "Mock evaluator detected SEMANTIC_VIOLATION marker"}

printf '%s' "$PASS_PAYLOAD" | WHYGIT_MOCK_FORCE_FAIL=1 python3 eval_mock.py
# {"pass": false, "reason": "Mock evaluator detected SEMANTIC_VIOLATION marker"}
```

Windows PowerShell:

```powershell
$pass = '{"intent_id":"INT-0001","intent_title":"Preserve idempotent billing","why":"Prevent double charges on gateway retries","invariant_id":"INV-03","prompt":"Ensure handle_webhook checks idempotency before mutating balances","file":"src/billing.rs","content":"fn handle_webhook() { check_idempotency(); }"}'
$fail = '{"intent_id":"INT-0001","intent_title":"Preserve idempotent billing","why":"Prevent double charges on gateway retries","invariant_id":"INV-03","prompt":"Ensure handle_webhook checks idempotency before mutating balances","file":"src/billing.rs","content":"// SEMANTIC_VIOLATION\nfn handle_webhook() { mutate_balance(); }"}'

$pass | python .\eval_mock.py
$fail | python .\eval_mock.py
$env:WHYGIT_MOCK_FORCE_FAIL = "1"
$pass | python .\eval_mock.py
Remove-Item Env:WHYGIT_MOCK_FORCE_FAIL
```

The same payloads can be piped to `eval_openai_compat.py` or `eval_ollama.py`
after exporting their environment variables. For example:

```bash
printf '%s' "$PASS_PAYLOAD" | OPENAI_API_KEY="sk-your-key" python3 eval_openai_compat.py
printf '%s' "$PASS_PAYLOAD" | OLLAMA_HOST="http://127.0.0.1:11434" python3 eval_ollama.py
```
