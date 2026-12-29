# CI and SARIF Integration Guide for whygit v0.6.0

This guide shows how to run `whygit` v0.6.0 as a local guardrail, a deterministic CI gate, and a GitHub Code Scanning and pull-request feedback pipeline. The three layers have different jobs:

- **Local `pre-commit` hook**: fast feedback before a commit leaves the developer machine.
- **CI gate**: authoritative validation of `.intent/records/` and changed code.
- **SARIF and Markdown reporting**: durable code-scanning alerts and reviewable pull-request comments.

The commands used throughout are the v0.6.0 interfaces: `whygit hook install`, `whygit lint`, `whygit check --diff`, `whygit check --diff --staged`, `whygit check --diff --format sarif`, and `whygit check --diff --format markdown`.

## 1. Prerequisites

- A Git repository containing intent records under `.intent/records/`.
- A `whygit` v0.6.0 binary available on `PATH`.
- For GitHub workflows, a checkout with enough Git history for diff-aware checks; `fetch-depth: 0` is the safe default.
- For SARIF upload, GitHub Code Scanning enabled for the repository and `security-events: write` permission on the workflow job.

A minimal local build from a whygit checkout looks like this:

```bash
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
```

In CI, add the release directory to `GITHUB_PATH` so later steps can call `whygit` directly.

## 2. Local `pre-commit` Hook

Install the hook once per clone:

```bash
whygit hook install
```

`whygit hook install` writes a Git `pre-commit` hook that runs:

```bash
whygit check --diff --staged
```

The hook checks the staged change set, so it only evaluates what is about to be committed. This keeps the feedback loop short and avoids failing a commit because of unrelated unstaged work. The hook is a developer convenience, not a security boundary: a developer can bypass it with `git commit --no-verify`, and a fresh clone must run `whygit hook install` again.

Recommended local workflow:

```bash
whygit lint
whygit check --diff --staged
git commit -m "feat: tighten retry invariant"
```

Run `whygit lint` before pushing, especially after editing `.intent/records/`. It catches schema errors, timestamp ordering problems, duplicate invariant IDs, dangling `supersedes` references, supersession cycles, and direct `required_pattern` versus `forbidden_pattern` conflicts before CI does.

If a commit must bypass the hook during an incident, use `git commit --no-verify` and let CI enforce the same check. Do not disable the hook globally; reinstall it with `whygit hook install` after upgrading whygit.

## 3. CI Workflow: `.github/workflows/ci.yml`

The base CI workflow validates intent records and runs the diff-aware check. It is intentionally read-only and does not need pull-request write permissions.

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:

permissions:
  contents: read

jobs:
  whygit:
    name: whygit
    runs-on: ubuntu-latest
    steps:
      - name: Check out repository
        uses: actions/checkout@v4
        with:
          fetch-depth: 0

      - name: Install Rust toolchain
        uses: dtolnay/rust-toolchain@stable

      - name: Build whygit
        run: |
          cargo build --release --locked
          echo "$PWD/target/release" >> "$GITHUB_PATH"

      - name: Validate intent records
        run: whygit lint

      - name: Run whygit diff-aware check
        run: whygit check --diff
```

Why this order matters:

1. `whygit lint` fails fast on malformed or inconsistent `.intent/records/`. Running checks against a broken intent graph produces noisy or misleading results.
2. `whygit check --diff` evaluates the change set with the repository's anchors and invariants. Keep `fetch-depth: 0` so Git history is available to diff-aware logic.
3. `whygit lint` and `whygit check --diff` both return non-zero on errors, so the job fails and the required status check turns red.

If you need machine-readable lint output for an artifact, use `whygit lint --json` and upload the JSON file. Keep stdout clean: write the JSON to a file and send any wrapper diagnostics to stderr.

### Diff context in CI

`whygit check --diff` is the diff-aware check mode; `--staged` is the pre-commit variant. In CI, run the command in a checkout that represents the pull request's change set. Do not replace it with a raw `git diff` pipe: whygit must resolve anchors, symbols, and intent records itself. If your organization uses a merge-queue or stacked-PR workflow, keep the same command and ensure the checkout contains the comparison history the queue expects.

## 4. SARIF and Code Scanning: `.github/workflows/whygit-pr-check.yml`

`whygit check --diff --format sarif` writes SARIF to stdout. Redirect it to a file and upload it with GitHub's `upload-sarif` action. SARIF gives security and platform teams a standard alert stream in GitHub Code Scanning, while the CLI exit code remains the deterministic merge gate.

The workflow below also generates a Markdown report with `whygit check --diff --format markdown` and posts or updates a single pull-request comment. It captures the lint and check exit codes so the SARIF upload and comment still run when a check fails, then enforces the gate in a final step.

```yaml
name: whyGit PR check

on:
  pull_request:

permissions:
  contents: read
  security-events: write
  pull-requests: write

jobs:
  whygit:
    name: whygit
    runs-on: ubuntu-latest
    steps:
      - name: Check out repository
        uses: actions/checkout@v4
        with:
          fetch-depth: 0

      - name: Install Rust toolchain
        uses: dtolnay/rust-toolchain@stable

      - name: Build whygit
        id: build
        run: |
          cargo build --release --locked
          echo "$PWD/target/release" >> "$GITHUB_PATH"

      - name: Validate intent records
        id: lint
        continue-on-error: true
        run: |
          set +e
          whygit lint
          status=$?
          set -e
          echo "exit_code=$status" >> "$GITHUB_OUTPUT"
          exit 0

      - name: Run whygit check and write SARIF
        id: sarif
        if: always() && steps.build.outcome == 'success'
        continue-on-error: true
        run: |
          set +e
          whygit check --diff --format sarif > whygit.sarif
          status=$?
          set -e
          echo "exit_code=$status" >> "$GITHUB_OUTPUT"
          exit 0

      - name: Upload SARIF to GitHub Code Scanning
        if: always() && steps.sarif.outcome == 'success'
        uses: github/codeql-action/upload-sarif@v3
        with:
          sarif_file: whygit.sarif
          category: whygit

      - name: Run whygit check and write Markdown
        id: markdown
        if: always() && steps.build.outcome == 'success'
        continue-on-error: true
        run: |
          set +e
          whygit check --diff --format markdown > whygit.md
          status=$?
          set -e
          echo "exit_code=$status" >> "$GITHUB_OUTPUT"
          exit 0

      - name: Post or update pull-request comment
        if: always() && steps.markdown.outcome == 'success'
        uses: actions/github-script@v7
        env:
          WHYGIT_LINT_EXIT_CODE: ${{ steps.lint.outputs.exit_code }}
          WHYGIT_EXIT_CODE: ${{ steps.sarif.outputs.exit_code }}
        with:
          script: |
            const fs = require('fs');
            const marker = '<!-- whygit-pr-check -->';
            const report = fs.readFileSync('whygit.md', 'utf8');
            const body = [
              marker,
              '### whygit check',
              '',
              report,
              '',
              `Lint exit code: ${process.env.WHYGIT_LINT_EXIT_CODE}`,
              `Check exit code: ${process.env.WHYGIT_EXIT_CODE}`,
            ].join('\n');

            const { owner, repo } = context.repo;
            const issue_number = context.issue.number;
            const comments = await github.paginate(
              github.rest.issues.listComments,
              { owner, repo, issue_number }
            );
            const existing = comments.find(
              (comment) => comment.body && comment.body.includes(marker)
            );

            if (existing) {
              await github.rest.issues.updateComment({
                owner,
                repo,
                comment_id: existing.id,
                body,
              });
            } else {
              await github.rest.issues.createComment({
                owner,
                repo,
                issue_number,
                body,
              });
            }

      - name: Enforce whygit gate
        if: always()
        run: |
          lint_status="${{ steps.lint.outputs.exit_code }}"
          check_status="${{ steps.sarif.outputs.exit_code }}"
          if [ "$lint_status" != "0" ] || [ "$check_status" != "0" ]; then
            echo "whygit gate failed: lint=$lint_status check=$check_status"
            exit 1
          fi
```

### SARIF handling notes

- Write SARIF to a file; do not mix build logs or progress output into `whygit.sarif`. If a wrapper prints diagnostics, send them to stderr.
- Keep `category: whygit` stable so repeated uploads update the same analysis category instead of creating duplicate alert streams.
- `upload-sarif` requires `security-events: write`. On pull requests from forks, GitHub normally restricts write tokens. Keep the required CI check read-only and treat SARIF upload as a same-repository or trusted-branch capability.
- Do not switch to `pull_request_target` just to obtain write permissions while checking out and executing untrusted pull-request code. That pattern can expose repository secrets. If fork PRs need comments, use a separate trusted workflow that consumes artifacts from the read-only check.
- SARIF ingestion is asynchronous. A green `upload-sarif` step means the file was accepted, not that Code Scanning has finished processing every alert. Use the CLI exit code as the synchronous merge gate.

### Markdown comment notes

- The marker `<!-- whygit-pr-check -->` makes the comment idempotent: subsequent pushes update the existing comment instead of adding a new one on every run.
- The comment includes the lint and check exit codes so reviewers can see whether both gates passed even if the Markdown body is empty or truncated.
- If the Markdown report is large, keep the full SARIF artifact for detail and summarize the Markdown comment to the highest-signal findings. GitHub comment size limits are finite.
- `pull-requests: write` is required for comment creation and updates. For fork PRs, use the trusted follow-up workflow described above.

## 5. Branch Protection Gate Strategies

Branch protection should enforce the deterministic checks, not the reporting side effects. A practical configuration has two required status checks:

| Required check | Workflow | Purpose |
| --- | --- | --- |
| `CI / whygit` | `.github/workflows/ci.yml` | Blocks merges when `whygit lint` or `whygit check --diff` fails. |
| `whyGit PR check / whygit` | `.github/workflows/whygit-pr-check.yml` | Blocks merges when the PR check fails and ensures SARIF and Markdown reporting ran. |

Recommended branch protection settings for the default branch:

- Require status checks to pass before merging.
- Require branches to be up to date before merging, or use a merge queue that re-runs the checks on the merged result.
- Require conversation resolution if review comments are part of your workflow.
- Restrict who can bypass branch protection; keep `git commit --no-verify` as a local convenience only.
- Enable GitHub Code Scanning and, if available for your plan, code scanning merge protection for high-severity alerts.

### Gate strategies

1. **Hard gate on every pull request.** Require both `whygit lint` and `whygit check --diff`. This is the recommended default for repositories with active intent records. A non-zero exit blocks merge.
2. **Advisory SARIF, hard CLI gate.** Upload SARIF and post the Markdown comment for visibility, but make the CLI job the required check. This avoids coupling mergeability to asynchronous Code Scanning ingestion.
3. **Staged rollout.** Start with `whygit lint` as required and `whygit check --diff` as advisory on feature branches. Promote the check to required after the team has reviewed false positives and tuned `PatternScope` (`file` versus `symbol`) and pattern rules.
4. **Merge queue.** Run both workflows on the merge queue entry so the checks evaluate the exact commit that will land. Do not rely only on the pull-request head result when the base branch moves quickly.

### Avoid common gate mistakes

- **Path filters on required workflows.** If a workflow uses `paths` filters and is skipped, a required status check can remain pending and block merge. Either avoid path filters on required workflows or add an always-running job that reports the required check.
- **Treating the pre-commit hook as enforcement.** Hooks are local and bypassable. CI and branch protection are the enforcement layer.
- **Failing before SARIF upload.** If `whygit check --diff --format sarif` fails the step immediately, the upload step never runs. Capture the exit code, upload with `if: always()`, post the comment, then fail the job explicitly.
- **Posting a new comment on every push.** Use a stable marker and update the existing comment to keep pull-request timelines readable.
- **Ignoring lint warnings.** Orphan `superseded` warnings do not fail `whygit lint`, but they often reveal stale intent records. Review them in the Markdown or JSON output even when the gate is green.

## 6. Operational Checklist

- `whygit` v0.6.0 is installed locally and in CI.
- `whygit hook install` has been run in each developer clone.
- `.github/workflows/ci.yml` runs `whygit lint` and `whygit check --diff`.
- `.github/workflows/whygit-pr-check.yml` runs `whygit check --diff --format sarif`, uploads SARIF with `upload-sarif`, and posts the Markdown comment.
- Branch protection requires the CI and PR-check jobs.
- Fork PR behavior is understood: read-only checks remain required, and write-token reporting runs from a trusted workflow.
- SARIF artifacts are retained long enough for security review.
- The team has reviewed orphan `superseded` warnings and tuned `PatternScope` where file-scoped checks produce false positives.

With these layers in place, developers get immediate feedback from the `pre-commit` hook, reviewers get a concise Markdown summary, security teams get SARIF alerts in Code Scanning, and the default branch is protected by deterministic `whygit lint` and `whygit check --diff` gates.
