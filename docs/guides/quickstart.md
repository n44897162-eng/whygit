# whygit Quickstart

`whygit` is an intent-native version control layer that sits alongside Git. It records *why* code exists as TOML records under `.intent/records/`, anchors each record to files and symbols, and uses `DriftEngine` to catch changes that violate recorded invariants.

This walkthrough takes you from a fresh build to a working pre-commit hook in about five minutes.

## Prerequisites

- Rust 1.85 or newer (the workspace uses Edition 2024)
- Git
- A Git repository to experiment in (the examples use a small Rust project)

## 1. Build `whygit`

From a checkout of the whygit repository:

```bash
cargo build --release
```

The binary is written to `target/release/whygit` (`target\release\whygit.exe` on Windows). Add that directory to your `PATH`, or invoke the binary by its full path. During development you can also run it from source:

```bash
cargo run -p whygit-cli -- <subcommand> [flags]
```

Every subcommand accepts the global `--repo <PATH>` flag, which points whygit at a repository other than the current directory.

## 2. Prepare a sample repository

Create a Git repository with one Rust file, `src/auth.rs`:

```rust
pub fn verify_session(token: &str, expected_token: &str) -> bool {
    constant_time_eq(token.as_bytes(), expected_token.as_bytes())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
```

Commit it so Git has a baseline to diff against:

```bash
git init
git add src/auth.rs
git commit -m "Add session verification"
```

## 3. Initialize intent tracking

```bash
whygit init
```

`whygit init` creates `.intent/config.toml` and the `.intent/records/` directory:

```text
.intent/
  config.toml
  records/
```

Commit `.intent/` with your code so intent travels with the repository.

## 4. Record an intent

Suppose the constant-time comparison is a security requirement. Record it with `whygit add`:

```bash
whygit add \
  --title "Verify session tokens in constant time" \
  --why "Timing side channels in token comparison can leak valid session prefixes to remote attackers." \
  --context "Runs on every authenticated request; the comparison must not short-circuit on the first mismatched byte." \
  --file src/auth.rs \
  --symbol verify_session \
  --tag security \
  --invariant "Session token comparison uses constant-time equality" \
  --required-pattern 'constant_time_eq\(' \
  --forbidden-pattern '==\s*expected_token'
```

On Windows PowerShell, put the command on a single line or use a backtick (`` ` ``) for line continuation.

Example output:

```text
Created .intent/records/INT-0001.toml
```

The flags map directly to the record:

- `--title` and `--why` capture the decision and its rationale.
- `--context` adds background an agent or reviewer needs before changing the code.
- `--file` and `--symbol` anchor the record to a concrete symbol.
- `--tag` labels the record for filtering.
- `--invariant` describes the rule; `--required-pattern` and `--forbidden-pattern` make it machine-checkable.
- `--require-review` marks a record as requiring review (not used in this example).

## 5. Inspect `.intent/records/INT-0001.toml`

Open the generated record:

```toml
id = "INT-0001"
title = "Verify session tokens in constant time"
status = "active"
created_at = "2026-12-29T10:30:00Z"
updated_at = "2026-12-29T10:30:00Z"
author = "developer"
tags = ["security"]
why = "Timing side channels in token comparison can leak valid session prefixes to remote attackers."
context = "Runs on every authenticated request; the comparison must not short-circuit on the first mismatched byte."
supersedes = []
commits = []

[[anchors]]
file = "src/auth.rs"
symbol = "verify_session"

[[invariants]]
id = "INV-01"
description = "Session token comparison uses constant-time equality"
severity = "error"

[invariants.rule]
type = "required_pattern"
pattern = 'constant_time_eq\('

[[invariants]]
id = "INV-02"
description = "Session token comparison uses constant-time equality"
severity = "error"

[invariants.rule]
type = "forbidden_pattern"
pattern = '==\s*expected_token'
```

The record is plain TOML, so it reviews and merges like code. You can also inspect records through the CLI:

```bash
whygit list --tag security
whygit show INT-0001
```

Example output from `whygit list --tag security`:

```text
INT-0001  [active]  Verify session tokens in constant time  (src/auth.rs::verify_session)
```

Add `--json` to either command for machine-readable output. Commit the record so the baseline stays clean:

```bash
git add .intent
git commit -m "Record intent INT-0001"
```

## 6. Ask whygit why: `whygit blame`

`whygit blame` shows the intent attached to a file or symbol:

```bash
whygit blame src/auth.rs --symbol verify_session
```

Example output:

```text
INT-0001  Verify session tokens in constant time  [active]
  Why: Timing side channels in token comparison can leak valid session prefixes to remote attackers.
  Invariant: Session token comparison uses constant-time equality
```

Omit `--symbol` to see every record anchored to `src/auth.rs`. Add `--json` for structured output.

## 7. See what whygit can anchor to: `whygit anchor`

`whygit anchor` lists the symbols that `whygit-anchor` extracts from a file:

```bash
whygit anchor src/auth.rs
```

Example output:

```text
src/auth.rs
  fn verify_session (lines 1-3)
  fn constant_time_eq (lines 5-14)
```

These extracted symbols are what `--symbol` resolves against in `whygit add`, `whygit blame`, and the MCP `why_lookup` tool. Add `--json` for machine-readable output.

## 8. Check for drift: `whygit check --diff`

`whygit check --diff` runs `DriftEngine` against the repository and the current Git diff.

### Passing check

Make a compliant edit to `src/auth.rs`, for example add a doc comment above `verify_session`:

```rust
/// Verifies a session token without leaking timing information.
pub fn verify_session(token: &str, expected_token: &str) -> bool {
    constant_time_eq(token.as_bytes(), expected_token.as_bytes())
}
```

Run the check:

```bash
whygit check --diff
```

Example output:

```text
PASS  INT-0001  src/auth.rs::verify_session  Session token comparison uses constant-time equality
Checked 1 changed file, 1 active invariant: no drift detected.
```

The required pattern `constant_time_eq\(` is present and the forbidden pattern `==\s*expected_token` is absent, so the invariant holds.

### Drift-caught check

Now replace the body of `verify_session` with a direct comparison:

```rust
pub fn verify_session(token: &str, expected_token: &str) -> bool {
    token == expected_token
}
```

Run the check again:

```bash
whygit check --diff
```

Example output:

```text
FAIL  INT-0001  src/auth.rs::verify_session  Session token comparison uses constant-time equality
  missing required pattern: constant_time_eq\(
  matched forbidden pattern: ==\s*expected_token
Checked 1 changed file, 1 active invariant: 1 drift finding.
```

`DriftEngine` caught the drift: the required pattern disappeared and the forbidden pattern appeared. The command exits non-zero, so CI and Git hooks can block the change. Restore the constant-time implementation and re-run `whygit check --diff` to confirm the pass.

Useful variations:

- `whygit check --diff --staged` checks only staged changes.
- `whygit check --diff --json` prints machine-readable results.
- `whygit check --diff --repo /path/to/repo` checks another repository.

## 9. Enforce intent at commit time: `whygit hook install`

Install the Git pre-commit hook:

```bash
whygit hook install
```

Example output:

```text
Installed pre-commit hook: .git/hooks/pre-commit
  runs: whygit check --diff --staged
```

From now on, every `git commit` runs `whygit check --diff --staged` against the staged changes. If a staged change violates an active invariant, the commit is blocked until the code is fixed or the intent record is updated.

## Command reference

| Command | What it does |
| --- | --- |
| `whygit init` | Initializes `.intent/config.toml` and `.intent/records/` |
| `whygit add --title <T> --why <W> [--context <C>] [--file <PATH>] [--symbol <SYM>] [--tag <TAG>] [--invariant <DESC>] [--required-pattern <REGEX>] [--forbidden-pattern <REGEX>] [--require-review]` | Creates a new intent record |
| `whygit list [--tag <TAG>] [--json]` | Lists records, optionally filtered by tag |
| `whygit show <ID> [--json]` | Shows one record by ID |
| `whygit blame <FILE> [--symbol <SYM>] [--json]` | Shows intent attached to a file or symbol |
| `whygit check [--diff] [--staged] [--json]` | Evaluates invariants and reports drift |
| `whygit anchor <FILE> [--json]` | Lists symbol anchors extracted from a file |
| `whygit hook install` | Installs the Git pre-commit hook running `whygit check --diff --staged` |
| `whygit mcp` | Runs the JSON-RPC 2.0 MCP server over stdio (protocol version `2024-11-05`) |
| `--repo <PATH>` | Global flag: targets a repository other than the current directory |

## Next steps

- Wire `whygit mcp` into your AI coding agent: see [mcp-integration.md](mcp-integration.md).
- Contribute extractors, checks, or docs: see [CONTRIBUTING.md](CONTRIBUTING.md).
