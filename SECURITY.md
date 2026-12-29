# Security Policy

whygit handles repository metadata, intent specifications, and model-facing tooling, so we take security reports seriously. Please give us a chance to fix a vulnerability before disclosing it publicly.

## Supported Versions

Security fixes are provided for the latest released version of whygit. The previous minor release receives security fixes on a best-effort basis. Older releases are not supported.

| Version | Supported |
| ------- | --------- |
| Latest release | Yes |
| Previous minor release | Security fixes only |
| Older releases | No |

The `main` branch is used for development and may contain unreleased fixes. If you are testing `main`, include the commit SHA in your report.

## Reporting a Vulnerability

Do not open a public GitHub issue, discussion, or pull request for a suspected vulnerability.

Use GitHub's private vulnerability reporting:

1. Open the repository's **Security** tab.
2. Select **Advisories** and click **Report a vulnerability**.
3. Include:
   - A clear description of the issue and its security impact.
   - The affected whygit version, commit SHA, operating system, and Rust toolchain.
   - Minimal reproduction steps, proof-of-concept input, or a failing test.
   - Any suggested fix or mitigation.
   - Whether you plan to publish a write-up and your preferred disclosure date.

Please avoid including real secrets, private repository contents, or personal data in the report. Use synthetic fixtures where possible.

## Response Timeline

We aim to follow this response timeline for good-faith reports:

- **Acknowledgement:** within 3 business days.
- **Initial triage and severity assessment:** within 7 business days.
- **Status updates:** at least every 7 business days while the report is open.
- **Fix or mitigation:** within 30 days for critical and high severity issues, and within 90 days for medium and low severity issues.
- **Coordinated disclosure:** we publish a GitHub Security Advisory after a fix is available, or after 90 days from the initial report, whichever comes first, unless we agree on a different schedule with the reporter.

If a report is out of scope or we cannot reproduce it, we will explain why and share any relevant findings.

## Scope

The following areas are in scope for security reports, including `.intent/` parsing, regex safety, and MCP stdio isolation:

- **`.intent/` parsing:** malformed, deeply nested, or adversarial intent files that cause panics, unbounded memory or CPU use, path traversal, arbitrary file reads or writes, code execution, or silent suppression of drift findings.
- **Regex safety:** user-controlled or intent-controlled regex patterns that cause catastrophic backtracking, stack overflow, excessive compilation time, or bypass of anchor and intent checks.
- **MCP stdio isolation:** malformed or hostile JSON-RPC messages sent to `whygit-mcp` over stdio that cause request smuggling, command injection, workspace boundary escape, secret or cross-repository data leakage, unbounded resource consumption, or a crash that takes down the server.
- **CLI and Git integration:** unsafe handling of diffs, paths, symlinks, submodules, or repository-controlled configuration that leads to code execution, data exposure, or writes outside the workspace.
- **Report rendering:** injection or unsafe rendering in Markdown, SARIF, or terminal output that could execute code or mislead users in CI.

Issues in third-party dependencies are in scope when they can be triggered through whygit in a realistic deployment. General hardening suggestions, missing security headers on documentation sites, and reports requiring physical access to a developer's machine are out of scope.

## Safe Harbor

We will not pursue legal action or ask GitHub to penalize researchers who make a good-faith effort to follow this policy, avoid privacy violations and service disruption, and give us reasonable time to fix the issue before disclosure. If you are unsure whether an action is allowed, ask us privately before testing.
