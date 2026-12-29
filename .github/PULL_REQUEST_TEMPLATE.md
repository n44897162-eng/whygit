## Summary

Describe the problem and the change in one or two paragraphs. Link related issues with `Fixes #...` or `Refs #...`.

## Type of change

- [ ] Bug fix
- [ ] New feature
- [ ] Language extractor or parser support
- [ ] Refactor or internal cleanup
- [ ] Documentation or tooling

## Verification

- [ ] `cargo test --workspace` passes locally.
- [ ] `cargo build --release --bin whygit` succeeds.
- [ ] `whygit check --diff` reports no unexpected intent drift.
- [ ] `whygit check --diff --format markdown` output was reviewed for this change.
- [ ] New or changed behavior has focused tests.

## Intent and architecture

- [ ] `.intent/` updates for architectural changes are included, along with any public API or behavioral contract updates.
- [ ] If no `.intent/` update is needed, the PR description explains why the change is implementation-only.

## Benchmarks and compatibility

- [ ] Add or update benchmark coverage for performance-sensitive changes, or explain why benchmarks are not applicable.
- [ ] Public API, CLI flags, output formats, and MSRV 1.85+ compatibility were considered.
- [ ] User-facing documentation and examples were updated when behavior changed.

## Checklist

- [ ] The change is focused and does not include unrelated edits.
- [ ] No secrets, credentials, or private repository data are included.
- [ ] I have read the Code of Conduct and Security policy.
