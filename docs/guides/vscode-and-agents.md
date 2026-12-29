# whygit in VS Code and with AI Coding Agents: An End-to-End Team Workflow

`whygit` v0.7.0 works best when four feedback loops reinforce each other: editor diagnostics, an agent MCP loop, a local commit guard, and a pull request CI gate. Human engineers and AI coding agents read and write the same `.intent/` records, so the goal is not to add process for its own sake. The goal is to catch intent drift at the cheapest possible moment: while typing, before an agent finishes a task, before a commit lands, and finally in review.

The workflow below assumes a repository that already has a small, curated set of active intents. If you are starting from a legacy codebase, run `whygit bootstrap`, review the output, and keep only invariants you can explain before turning on strict gates.

```mermaid
flowchart LR
    A[Engineer edits in VS Code] --> B[vscode-whygit Diagnostics and Hover blame]
    C[AI agent plans edit] --> D[why_lookup and why_blame_impact]
    D --> E[Agent edits code]
    E --> F[why_check_diff and why_lint]
    B --> G[whygit hook install]
    F --> G
    G --> H[Pull request CI: whygit lint and whygit diff]
    H --> I[SARIF Code Scanning and Markdown PR Bot]
    I --> J[Human review and merge]
```

## 1. What each layer contributes

| Layer | What the human sees | What the agent can use | What it catches |
| --- | --- | --- | --- |
| `vscode-whygit` | Diagnostics, Hover blame, Graph viewer, Status | Editor diagnostics when the agent runs in VS Code | Drift and intent conflicts while editing |
| `whygit mcp` | Tool calls in the agent transcript | Structured intent lookup and checks | Missing context before an edit and unverified changes after it |
| `whygit hook install` | Commit-time failure with a clear message | Same CLI checks the agent can run | Drift that would otherwise enter local history |
| Pull request CI | Required checks, SARIF findings, Markdown summary | CI status and review feedback | Drift or intent-graph problems before merge |

No single layer is sufficient. Editor diagnostics are easy to ignore. Agent tool calls depend on the agent choosing to use them. Hooks can be bypassed locally. CI is authoritative, but it runs too late to give the fastest feedback. Together they form a defense in depth that keeps the cost of compliance low.

## 2. One-time setup for the repository

1. **Install the CLI and extension.** Install `whygit` v0.7.0 and the `vscode-whygit` extension from `editors/vscode-whygit`. The extension provides Diagnostics, Hover blame, a Graph viewer, and a Status view.
2. **Initialize and curate intent.** Run `whygit init`. For an existing repository, run `whygit bootstrap` and review the generated `.intent/` TOML files. Keep the active set small and scoped. Run `whygit lint` to catch cycles and conflicts before sharing the repository.
3. **Expose the MCP server.** Start the server with `whygit mcp` and register it in your coding agent's MCP configuration. The server exposes seven tools: `why_lookup`, `why_list_invariants`, `why_check_diff`, `why_record_intent`, `why_blame_impact`, `why_reanchor_check`, and `why_lint`.
4. **Install the local guard.** Run `whygit hook install` in the repository. The hook runs the local checks before a commit is created.
5. **Add the CI gate.** In the pull request pipeline, run `whygit lint` and `whygit diff`, emit SARIF 2.1.0 for code scanning, and publish the Markdown PR Bot summary. Make the checks required for protected branches.

If your team uses semantic review, configure `WHYGIT_SEMANTIC_CMD` to call one of the provided evaluators: `eval_openai_compat.py`, `eval_ollama.py`, or `eval_mock.py`. Treat semantic evaluation as an additional review signal. Keep the deterministic `whygit lint` and `whygit diff` checks as the required gate.

## 3. Human engineer loop in VS Code

Open a file that has related intent records. `vscode-whygit` surfaces Diagnostics inline when code no longer matches an active intent or when the intent graph has a problem. Hover over a marked line to see Hover blame: the intent ID, rationale, scope, lifecycle state, and anchor context. Use the Graph viewer to understand which intents depend on the area you are changing, and the Status view to check the repository's overall intent health.

When you make an intentional change, do not simply silence the warning. Inspect the hover, decide whether the invariant still holds, and update the record in the same change:

- If the invariant remains valid and only its anchor moved, use `whygit reanchor --apply` after reviewing the proposed update.
- If the rule changed, update the rationale and scope, or use `activate`, `deprecate`, or `supersede` to reflect the lifecycle transition.
- If the invariant is local to a function or method, keep `scope = "symbol"` so edits to tests, imports, or sibling helpers do not create noise.
- Run `whygit check` and `whygit check --check-body` locally, then `whygit lint` before pushing.

A good habit is to treat `.intent/` changes as part of the feature change, not as cleanup for later. Reviewers can then see the code change and the intent change together.

## 4. AI coding agent pre-edit and post-edit MCP loop

The MCP server gives an agent a repeatable protocol. The exact prompt depends on the agent, but the tool sequence should be stable.

### Before editing

1. **`why_lookup`** for the target file, symbol, or intent ID. The agent should read the active invariants that apply before proposing a patch.
2. **`why_blame_impact`** to understand what depends on the code it is about to change. This is especially important for shared helpers, payment calculations, and public APIs.
3. **`why_lint`** to establish a baseline. If the repository already has intent-graph problems, the agent should not confuse pre-existing issues with regressions it introduced.

The agent should summarize the relevant invariants and constraints in its plan. If an invariant conflicts with the requested change, the agent should stop and surface the conflict instead of editing around it.

### After editing

1. **`why_check_diff`** on the proposed diff. This is the agent's primary post-edit verification step.
2. **`why_lint`** again to confirm the intent graph remains valid.
3. If the change intentionally alters an invariant, use **`why_record_intent`** to update the record with a clear rationale, or **`why_reanchor_check`** to inspect whether an anchor move is justified. Do not silently reanchor to make a failing check pass.
4. Re-run `why_check_diff` and `why_lint` after any intent update.

A practical agent instruction is: "Before editing, call `why_lookup` and `why_blame_impact` for the target. After editing, call `why_check_diff` and `why_lint`. If drift is intentional, explain why and update the intent with `why_record_intent`; otherwise fix the code. Never hide drift by weakening or deleting an active invariant without human approval."

That instruction is not a substitute for enforcement. Pair it with the commit hook and CI gate so an agent that skips the MCP loop still cannot merge drift silently.

## 5. Local commit guard with `whygit hook install`

`whygit hook install` adds a local commit guard that runs the repository's whygit checks before a commit is created. The hook is the fast, local version of the CI gate. It catches drift while the change is still fresh and gives the engineer or agent a chance to fix the code or update the intent with context.

Keep the hook strict by default. If a team permits bypassing it in an emergency, require the bypass to be explicit and follow up with a pull request that restores a clean state. A bypassed hook should never become the normal path. The hook is also a good place to catch malformed `.intent/` TOML and obvious lifecycle mistakes before they reach review.

## 6. Pull request CI gate: lint, diff, SARIF, and the Markdown PR Bot

The pull request pipeline is the authoritative gate. Run `whygit lint` to validate the intent graph, including cycles and conflicts, and run `whygit diff` to show what changed in intent and code relative to the base branch. Emit SARIF 2.1.0 so findings appear in GitHub Code Scanning alongside your other security and quality tools. The Markdown PR Bot posts a readable summary of intent changes, drift findings, and lint results directly on the pull request.

A typical CI job has four responsibilities:

1. Run `whygit lint` and fail on errors.
2. Run `whygit diff` and publish the intent-aware diff.
3. Upload the SARIF 2.1.0 report to Code Scanning.
4. Post or update the Markdown PR Bot comment so reviewers see the intent impact without digging through logs.

If `WHYGIT_SEMANTIC_CMD` is configured, the semantic evaluator can add an LLM-assisted judgment to the review. Keep the deterministic checks required and treat the semantic result as advisory unless your team has explicitly validated it for its risk profile.

## 7. Worked example: changing a retry policy

Suppose a payments service has an active intent requiring a retry loop to cap attempts at three. The intent uses `scope = "symbol"` and binds to the retry method body.

- **In VS Code:** the engineer opens the retry method. Hover blame shows the active invariant and its rationale. Diagnostics stay quiet when a test in the same file changes, because the test is outside the bound symbol body.
- **Before the agent edits:** the agent calls `why_lookup` for the retry method and `why_blame_impact` to see which callers depend on the cap. It learns that the cap is an active invariant, not an arbitrary constant.
- **After the agent edits:** the agent calls `why_check_diff`. If it changed the cap to five without updating the intent, the check reports drift. If the product decision is genuinely to allow five attempts, the agent updates the intent with `why_record_intent`, explains the rationale, and calls `why_lint` and `why_check_diff` again.
- **At commit time:** the installed hook runs the local guard. A clean change passes; an unexplained drift fails.
- **In the pull request:** CI runs `whygit lint` and `whygit diff`, uploads SARIF 2.1.0, and the Markdown PR Bot summarizes the intent change. A reviewer sees both the code change and the updated rationale before approving.

This is the collaboration pattern: the human owns the decision, the agent gathers context and verifies its work, and the repository enforces the result.

## 8. Team operating rules and rollout checklist

- **Review `.intent/` like code.** Intent changes belong in the same pull request as the code they govern.
- **Do not silently reanchor.** `whygit reanchor --apply` is for moved anchors after review, not for making drift disappear.
- **Prefer `scope = "symbol"` for local invariants.** Keep `scope = "file"` for module-wide rules. This is the main defense against false positives from tests and sibling helpers.
- **Use lifecycle commands.** `activate`, `deprecate`, and `supersede` preserve history and make the intent graph understandable.
- **Keep the active set curated.** A small number of high-value invariants beats a large set of low-confidence records.
- **Measure before expanding.** Use `whygit bench` on representative repositories and `whygit graph` to inspect dependencies.
- **Start advisory, then enforce.** Run the editor extension and Markdown PR Bot first, then make `whygit lint` and `whygit diff` required once the team trusts the signal.

Honest limits: `whygit` does not replace tests, code review, or static analysis. Agents can ignore MCP tools unless the hook and CI gate enforce the outcome. Semantic evaluators are optional and non-deterministic. TOML files in Git can produce merge conflicts when two branches edit the same record, so resolve those conflicts with the same care as code. Within those limits, the four-layer workflow gives human engineers and AI agents a shared, verifiable understanding of what must remain true.
