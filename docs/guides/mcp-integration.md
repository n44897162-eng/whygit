# whygit MCP Integration

`whygit mcp` runs a JSON-RPC 2.0 Model Context Protocol (MCP) server over stdio using protocol version `2024-11-05`. It gives AI coding agents direct access to your repository's intent records and `DriftEngine`, so an agent can read the *why* before editing and verify its diff before finishing.

## Prerequisites

- `whygit` built and available on your `PATH` (`cargo build --release`, then add `target/release` to `PATH`), or an absolute path to the binary.
- A repository initialized with `whygit init` and at least one record created with `whygit add` (or `why_record_intent`).
- An MCP-capable client such as Claude Code or Cursor.

## Configure your MCP client

`whygit mcp` uses the standard MCP stdio transport: the client launches the server process and exchanges JSON-RPC 2.0 messages over stdin/stdout. The server descriptor is the same across clients:

- `command`: `whygit`
- `args`: `["mcp", "--repo", "/path/to/repo"]`

Pass `--repo` explicitly so the server always targets the intended repository, regardless of the directory the client launches it from. Replace `/path/to/repo` with the absolute path to your repository.

### Claude Code

Add the server to `.mcp.json` in your project root:

```json
{
  "mcpServers": {
    "whygit": {
      "command": "whygit",
      "args": ["mcp", "--repo", "/path/to/repo"]
    }
  }
}
```

### Cursor

Add the server to `.cursor/mcp.json` in your project (or `~/.cursor/mcp.json` for all projects):

```json
{
  "mcpServers": {
    "whygit": {
      "command": "whygit",
      "args": ["mcp", "--repo", "/path/to/repo"]
    }
  }
}
```

### Generic MCP client

Any client that accepts a stdio server descriptor can use the same block:

```json
{
  "mcpServers": {
    "whygit": {
      "command": "whygit",
      "args": ["mcp", "--repo", "/path/to/repo"]
    }
  }
}
```

Notes:

- If `whygit` is not on `PATH`, set `command` to the absolute path of the binary, for example `/home/you/whygit/target/release/whygit`.
- On Windows, use forward slashes (`C:/work/my-repo`) or escape backslashes (`C:\\work\\my-repo`) inside JSON strings.
- Restart or reload the MCP server in your client after changing the configuration.

## Tools

`whygit mcp` exposes four tools.

### Tool overview

| Tool | Purpose | Required parameters | Optional parameters | Behavior |
| --- | --- | --- | --- | --- |
| `why_lookup` | Find the intent behind a file or symbol | `file` | `symbol` | Returns active intent records, invariants, and rejected decisions for the file or symbol. |
| `why_list_invariants` | Survey active invariants | none | `tag` | Returns all active invariants in `.intent/records/`, optionally filtered by tag. |
| `why_check_diff` | Verify a change against recorded intent | none | `staged` | Runs `DriftEngine` against the repository and the Git diff. |
| `why_record_intent` | Persist new intent | `title`, `why`, `file` | `symbol`, `tags`, `invariant_description`, `required_pattern`, `forbidden_pattern` | Writes a new `.intent/records/INT-XXXX.toml` record. |

### Parameter reference

| Tool | Parameter | Type | Required | Description |
| --- | --- | --- | --- | --- |
| `why_lookup` | `file` | string | Yes | Repository-relative path to look up, for example `src/auth.rs`. |
| `why_lookup` | `symbol` | string | No | Symbol name to narrow the lookup, for example `verify_session`. |
| `why_list_invariants` | `tag` | string | No | Return only invariants from records carrying this tag. |
| `why_check_diff` | `staged` | boolean | No | When `true`, check staged changes (the index), matching the pre-commit hook. When omitted or `false`, check the current Git diff. |
| `why_record_intent` | `title` | string | Yes | Short summary of the intent. |
| `why_record_intent` | `why` | string | Yes | The rationale for the decision. |
| `why_record_intent` | `file` | string | Yes | Repository-relative file to anchor the record to. |
| `why_record_intent` | `symbol` | string | No | Symbol within the file to anchor the record to. |
| `why_record_intent` | `tags` | string[] | No | Tags for filtering with `why_list_invariants` and `whygit list --tag`. |
| `why_record_intent` | `invariant_description` | string | No | Human-readable description of the invariant to enforce. |
| `why_record_intent` | `required_pattern` | string | No | Regex that must match within the anchored scope. |
| `why_record_intent` | `forbidden_pattern` | string | No | Regex that must not match within the anchored scope. |

### Behavior notes

- `why_lookup` is the fastest way for an agent to learn why a file or symbol exists. It returns active intent records, their invariants, and any rejected decisions attached to that scope.
- `why_list_invariants` scans `.intent/records/` and returns every active invariant. Use the optional `tag` filter to focus on one area, such as `security`.
- `why_check_diff` invokes `DriftEngine` against the repository and the current Git diff. Set `staged: true` to evaluate the index, which is the same scope used by the pre-commit hook installed with `whygit hook install`.
- `why_record_intent` writes a new `.intent/records/INT-XXXX.toml` file. The MCP schema does not include a review-gating parameter; use `whygit add --require-review` from the CLI when a record must require review.

## Recommended AI agent loop

Use this three-step loop for every code change:

1. **Look up** - call `why_lookup` with the target `file` and, when known, `symbol`. Read the active records, invariants, and rejected decisions before forming a plan. For repo-wide work, call `why_list_invariants` with a `tag` to see related constraints.
2. **Edit** - make the change while preserving every invariant: keep required patterns present, keep forbidden patterns absent, and do not reintroduce a rejected decision.
3. **Verify** - call `why_check_diff` to run `DriftEngine` against the diff. If drift is reported, fix the code and call `why_check_diff` again. If the intent itself has legitimately changed, call `why_record_intent` to capture the new rationale, then verify again.

`why_record_intent` closes the loop: when an edit establishes a new invariant or decision that future agents must respect, persist it so the next `why_lookup` returns it.

## Raw JSON-RPC 2.0 examples

MCP clients perform the standard `initialize` handshake first (protocol version `2024-11-05`), then exchange newline-delimited JSON-RPC 2.0 messages over stdio. The examples below show the tool-discovery and tool-call messages directly.

### `tools/list`

Request:

```json
{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}
```

Response:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "tools": [
      {
        "name": "why_lookup",
        "description": "Return active intent records, invariants, and rejected decisions for a file or symbol.",
        "inputSchema": {
          "type": "object",
          "properties": {
            "file": { "type": "string" },
            "symbol": { "type": "string" }
          },
          "required": ["file"]
        }
      },
      {
        "name": "why_list_invariants",
        "description": "Return all active invariants in .intent/records/, optionally filtered by tag.",
        "inputSchema": {
          "type": "object",
          "properties": {
            "tag": { "type": "string" }
          }
        }
      },
      {
        "name": "why_check_diff",
        "description": "Run DriftEngine against the repository and the Git diff.",
        "inputSchema": {
          "type": "object",
          "properties": {
            "staged": { "type": "boolean" }
          }
        }
      },
      {
        "name": "why_record_intent",
        "description": "Write a new intent record to .intent/records/INT-XXXX.toml.",
        "inputSchema": {
          "type": "object",
          "properties": {
            "title": { "type": "string" },
            "why": { "type": "string" },
            "file": { "type": "string" },
            "symbol": { "type": "string" },
            "tags": { "type": "array", "items": { "type": "string" } },
            "invariant_description": { "type": "string" },
            "required_pattern": { "type": "string" },
            "forbidden_pattern": { "type": "string" }
          },
          "required": ["title", "why", "file"]
        }
      }
    ]
  }
}
```

### `tools/call`

Request for `why_lookup`:

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "tools/call",
  "params": {
    "name": "why_lookup",
    "arguments": {
      "file": "src/auth.rs",
      "symbol": "verify_session"
    }
  }
}
```

Response:

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "result": {
    "content": [
      {
        "type": "text",
        "text": "INT-0001  Verify session tokens in constant time  [active]\n  Why: Timing side channels in token comparison can leak valid session prefixes to remote attackers.\n  Invariant: Session token comparison uses constant-time equality (required: constant_time_eq\\(, forbidden: ==\\s*expected_token)\n  Rejected decisions: none"
      }
    ],
    "isError": false
  }
}
```

Request for `why_check_diff`:

```json
{
  "jsonrpc": "2.0",
  "id": 3,
  "method": "tools/call",
  "params": {
    "name": "why_check_diff",
    "arguments": {
      "staged": false
    }
  }
}
```

Response:

```json
{
  "jsonrpc": "2.0",
  "id": 3,
  "result": {
    "content": [
      {
        "type": "text",
        "text": "PASS  INT-0001  src/auth.rs::verify_session  Session token comparison uses constant-time equality\nChecked 1 changed file, 1 active invariant: no drift detected."
      }
    ],
    "isError": false
  }
}
```

The text payloads above are representative; the records and findings come from your repository.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| Client cannot start the server | Confirm `whygit` is on `PATH` or set `command` to the absolute binary path. |
| Lookup returns nothing | Check that `file` is repository-relative and matches the anchor in `.intent/records/`; run `whygit list` to inspect records. |
| Check reports drift after an intentional change | Update the code to satisfy the invariant, or call `why_record_intent` to record the new intent and explain why the old invariant no longer applies. |
| Server targets the wrong repository | Pass an absolute path to `--repo` in the client configuration. |
