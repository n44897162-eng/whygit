# whygit FAQ and Comparisons

`whygit` v0.7.0 is an intent layer for source code. It records durable invariants and decisions in `.intent/` TOML files, binds them to code with anchors and fingerprints, and checks for drift across the CLI, editor, MCP agents, and CI. It is deliberately not a replacement for version control, architecture docs, static analysis, or agent instruction files. The useful question is not "which one wins?" but "which job does each tool do, and where does whygit fit?"

| Tool | Primary job | Unit of record | Enforcement | Relationship to whygit |
| --- | --- | --- | --- | --- |
| Git | History of changes | Commit and diff | Review and policy | whygit stores the durable "why" that commits often lose; Git stores how the tree changed |
| ADR | Long-form architecture decision | Document | Human review | ADRs explain broad choices; whygit binds enforceable invariants to code |
| Semgrep / ESLint / Clippy | Pattern and rule detection | Rule and finding | Static analysis | Linters find known bad patterns; whygit checks whether recorded intent still matches the code |
| CLAUDE.md / .cursorrules | Agent guidance | Prompt context | Model compliance | Instruction files tell agents how to work; whygit gives them structured intent and deterministic checks |
| whygit | Intent and drift tracking | Intent record in `.intent/` | CLI, editor, MCP, CI | The repo-local source of truth for "what must remain true, and where" |

## 1. How is `whygit` different from Git commit messages and `git blame`?

Git answers "what changed, who changed it, and when?" Commit messages are free-form prose attached to a commit, and `git blame` attributes lines to the commit that last touched them. Both are essential, but neither is a reliable invariant store. Messages go stale, squash and rebase rewrite history, a line's last commit rarely explains the business or safety reason behind it, and nothing checks whether a later edit violated that reason.

`whygit` records the intent itself: a stable ID, rationale, scope, lifecycle state, anchors, and fingerprints in `.intent/` TOML. It can show related history with `whygit history`, inspect intent attribution with `whygit blame`, compare intent changes with `whygit diff`, and detect drift with `whygit check` and `whygit check --check-body`. Those checks run in the CLI, in `vscode-whygit`, through MCP tools, and in CI.

Use both. Keep Git for change history and review. Use `whygit` for the durable constraints that should survive a refactor, a squash merge, or a new team member. Honest caveat: `whygit` cannot recover intent that nobody recorded. It makes intent explicit and testable; it does not make commit hygiene unnecessary.

## 2. How is `whygit` different from ADRs (`docs/adr/`)?

Architecture Decision Records are excellent for narrative decisions: context, alternatives, consequences, and the reasoning behind a broad choice. They are usually prose documents reviewed by humans. They are poor at answering "is this specific function still consistent with the decision?" and they tend to rot because nothing connects the document to the lines it governs.

`whygit` is structured and machine-checkable. An intent record has a scope, lifecycle (`activate`, `deprecate`, `supersede`), anchors, and fingerprints. `whygit lint` checks the intent graph for cycles and conflicts, `whygit diff` shows what changed, and CI can fail a pull request when code drifts from an active invariant. The optional `scope = "symbol"` setting lets an invariant target a function or method body instead of an entire file.

Use ADRs for the long story and `whygit` for the enforceable constraints that come out of it. Link the two in prose when it helps: an ADR can explain why a policy exists, while a `whygit` record states the invariant and where it applies. Honest caveat: `whygit` is not a document management system. If you need a multi-page alternatives analysis, write an ADR.

## 3. How is `whygit` different from Semgrep, ESLint, and Clippy?

Semgrep, ESLint, and Clippy are static analysis tools. They match syntax or semantic patterns and report findings against general rules: unsafe calls, style violations, suspicious constructs, and known bug patterns. They are very good at "this code shape is usually wrong." They do not know that a particular function must keep a specific rounding rule because of a ledger requirement, or that a deliberate change requires a human to revisit the recorded rationale.

`whygit` is an intent and drift tool. It stores project-specific invariants and checks whether the code still matches the recorded anchors and fingerprints. `whygit check --check-body` uses `body_fingerprint` to detect changes inside a bound symbol body. `scope = "symbol"` keeps the check surgical so edits to tests, imports, or sibling helpers do not create noise. `whygit lint` checks the intent graph itself for cycles and conflicts.

The tools compose. Run Semgrep, ESLint, and Clippy for general correctness and style. Run `whygit` for "this must remain true, and here is why." Honest caveat: `whygit` is not a general-purpose SAST engine. It will not find SQL injection or formatting issues, and it should not be sold as a replacement for your existing analyzers.

## 4. How is `whygit` different from `CLAUDE.md` and `.cursorrules`?

`CLAUDE.md` and `.cursorrules` are agent instruction files. They put broad guidance into a model's context: coding conventions, commands, architecture notes, and "please do not do X." They are useful, but they are prompt-level, usually global, hard to scope to one function, and dependent on the model choosing to follow them. They have no lifecycle, no deterministic diff check, and no built-in way to fail CI when an invariant is violated.

`whygit` is a structured, versioned intent store with deterministic tooling. Agents can call tools exposed by `whygit mcp`, such as `why_lookup`, `why_list_invariants`, `why_check_diff`, `why_record_intent`, `why_blame_impact`, `why_reanchor_check`, and `why_lint`, to fetch the relevant invariants before editing and verify their changes afterward. Humans get the same checks in `vscode-whygit` and CI, with SARIF output for code scanning.

Use them together. Instruction files tell an agent how to work in the repository. `whygit` tells the agent what must remain true and gives it a way to check. Honest caveat: `whygit` does not control a model's behavior by itself. Adoption works best when the MCP loop is paired with `whygit hook install` and a CI gate, so an ignored invariant becomes a visible failure rather than a silent regression.

## 5. Why TOML files in `.intent/` instead of SQLite or a SaaS database?

Because intent belongs next to the code and should be reviewed like code. `.intent/` TOML files are human-readable, diffable, and mergeable in Git. They work offline and in air-gapped environments, need no service account or network dependency, survive vendor changes, and show up in the same pull request as the code they govern. Reviewers can inspect an intent change without opening a dashboard, and CI can validate it with the same binary developers run locally. The schema is versioned, currently v1.1.

There are real trade-offs. TOML is not a query engine, large repositories can produce many small files, merge conflicts are possible when two branches edit the same record, and Git becomes the audit and access-control boundary. If you need real-time multi-user editing, complex cross-repo analytics, or centralized RBAC, a database or service may be the better system of record. `whygit` optimizes for repo-local truth, reviewability, and minimal operational overhead. Honest caveat: teams that need dashboards should aggregate CI output or export records; they should not expect `.intent/` to behave like a hosted database.

## 6. How does `scope = "symbol"` prevent false positives from tests or sibling helpers?

By default, an intent uses `scope = "file"`, which is the right choice for file-wide constraints such as "this module must not perform network I/O." File scope is intentionally broad, so any meaningful edit in the file can look like drift.

`scope = "symbol"` narrows the binding to a specific function or method body. The intent tracks that symbol's `body_fingerprint`, and `whygit check --check-body` compares the body rather than the whole file. If a developer adds a test, changes an import, or edits a sibling function without changing the bound body's source, the symbol's body fingerprint does not change, so the intent does not fire. That makes symbol scope a good fit for invariants such as "this fee calculation must keep banker's rounding" or "this retry loop must cap attempts at three."

Use `scope = "symbol"` when the invariant is genuinely local to a function or method. Keep `scope = "file"` for constraints that span a module. The optional `--features tree-sitter` backend provides a Tree-sitter CST for Rust, TypeScript, and Python when deeper syntax-aware parsing is useful. Honest caveat: symbol scope depends on stable symbol identification and anchors. Renaming the symbol itself is a real change and may require `whygit reanchor --apply` or a deliberate intent update; it is not a false positive to hide.

## 7. When should I use the pure-Rust default vs `--features tree-sitter`?

The default build is a zero-C-dependency pure-Rust engine covering all eight supported languages: Rust, TypeScript/JavaScript, Python, Go, Java, C#, C/C++, and Kotlin. It is the right default for most teams because it keeps builds simple, avoids a C toolchain in CI and containers, travels well through cross-platform packaging, and is easy to install on developer machines. If you do not have a specific parsing need, stay on the default.

Build with `--features tree-sitter` when you want the optional AST backend with Tree-sitter CST support for Rust, TypeScript, and Python. That is useful when deeper syntax-aware parsing matters for your invariants, especially around symbol boundaries and complex language constructs. The trade-off is a C dependency and a more involved build and packaging story, including platform-specific binaries and release artifacts.

A practical rule: start with the pure-Rust default, run `whygit bench` on a representative repository, and enable `--features tree-sitter` only where the AST backend measurably improves the checks you rely on. Honest caveat: do not enable the feature everywhere just because it sounds more precise; test your CI images, developer installs, and release packaging first.

## 8. What is the adoption cost on a legacy 500k-LOC repo with `whygit bootstrap`?

The cost is incremental, not a big-bang rewrite. `whygit` does not require you to annotate every function before getting value. Start with `whygit init`, run `whygit bootstrap` to seed `.intent/` from the existing repository, then review the output as a first pass. Bootstrap gives you a starting inventory; it does not replace human judgment about which invariants are authoritative. Expect to deprecate or supersede weak records, tighten scopes, and add rationale for the critical ones.

A pragmatic rollout for a large legacy codebase:

1. **Baseline one critical subsystem.** Pick payments, authentication, data integrity, or another area where drift is expensive. Run `whygit bootstrap`, review the generated records, and keep only invariants you can explain and defend.
2. **Prefer surgical scope.** Use `scope = "symbol"` for function- or method-level rules and keep `scope = "file"` for module-wide constraints. This keeps early noise manageable.
3. **Measure before scaling.** Run `whygit bench` on the repository, inspect dependencies with `whygit graph`, and use `whygit lint` and `whygit status` to find gaps and conflicts.
4. **Add guardrails.** Install the local commit hook with `whygit hook install`, then wire `whygit lint` and `whygit diff` into CI with SARIF output and the Markdown PR Bot.
5. **Maintain deliberately.** Use `whygit reanchor --apply` when anchors move, and use `deprecate` or `supersede` instead of deleting history when a rule changes.

For a 500k-LOC repository, the dominant cost is human review time and choosing the right invariants, not running the binary. Do not try to document every function in week one. A small set of high-value, well-scoped intents on critical paths will produce more signal than thousands of low-confidence records. Honest caveat: bootstrap output will need curation, and legacy code may have unclear or contradictory intent. Treat the first pass as a map to investigate, not as proof that the code is correct.
