# whygit v0.5.0 — Launch Copy

Launch drafts for Show HN, r/rust, X/Twitter, V2EX, and 掘金. All copy is grounded in the verified v0.5.0 facts: pure Rust 2024 workspace, 8 languages (19 extensions), `.intent/` v1 lifecycle, FNV-1a anchoring, 5 invariant rule types, SARIF 2.1.0, MCP stdio server with 6 tools, 60-case benchmark, and two runnable examples.

Posting note: the repository URL was not part of the brief, so these drafts do not include one. Attach the repository link when publishing.

---

## Section 1: Show HN

**Title**

Show HN: whygit – Intent-native version control in Rust to prevent AI code drift

**Comment**

Hi HN — I built `whygit`, a small Rust tool that records *why* code exists and checks whether a change drifts away from that intent.

Git tells you what changed. It doesn't tell you why a retry is capped at three attempts, why a field has to stay idempotent, or why two functions that look mergeable must stay separate. Those constraints usually live in someone's head, a stale wiki page, or a PR comment that nobody reads. With AI coding agents making larger edits faster, that context is easy to lose.

`whygit` stores intent records in `.intent/` as versioned TOML, anchors each record to structural symbols, and checks diffs against five invariant rule types: `anchor_must_exist`, `required_pattern`, `forbidden_pattern`, `require_review_on_touch`, and `semantic` (delegated to a command via `WHYGIT_SEMANTIC_CMD`). Anchors use deterministic FNV-1a fingerprints, and `whygit reanchor` detects rename-drift candidates so a refactor doesn't silently orphan a record.

A few engineering details:

- Pure Rust 2024 Cargo workspace with 6 crates and zero C toolchain build dependencies.
- 8 languages across 19 extensions: Rust, TypeScript/JavaScript, Python, Go, Java, C#, C/C++, Kotlin.
- Output formats: `text`, `json`, `markdown` for PR comments, and `sarif` (SARIF 2.1.0) for GitHub Code Scanning.
- `whygit bootstrap` mines Git history for rationale commits and drafts `.intent/` records; `whygit graph` exports a zero-dependency single-file HTML/SVG evolution graph.
- `whygit mcp` is a native MCP server over JSON-RPC 2.0 stdio (protocol `2024-11-05`) with 6 tools: `why_lookup`, `why_list_invariants`, `why_check_diff`, `why_record_intent`, `why_blame_impact`, `why_reanchor_check`.
- `whygit bench` runs 60 curated cross-language cases across all 8 languages. On deterministic rules it reports 1.00 precision and 1.00 recall. That number is on a curated benchmark, not a claim about arbitrary codebases — the semantic rule depends on whatever evaluator you plug in.

The repo dogfoods itself: whygit's own core invariants live in `.intent/records/`. There are two runnable examples, `examples/fintech-ledger` (Rust/TS/Python) and `examples/go-gateway` (Go).

It's MIT-licensed. I'd be interested in feedback on the `.intent/` format, the rule semantics, and whether the MCP tools map to how you'd actually want an agent to ask "why" before editing.

---

## Section 2: r/rust

**Title**

whygit v0.5.0: a zero-C-dep Rust 2024 workspace for intent tracking, drift checks, SARIF, and an MCP stdio server

**Body**

I've been working on `whygit`, a Rust tool that tracks engineering intent alongside code and checks diffs for drift. v0.5.0 is out, and this sub might care about the Rust side of it.

**Workspace layout**

The project is a Rust 2024 Cargo workspace with 6 crates:

- `whygit-core` — core types, `.intent/` v1 record model, invariant rule definitions
- `whygit-git` — Git repository access and commit-history mining
- `whygit-anchor` — pure-Rust symbol extractors, FNV-1a fingerprints, anchoring and re-anchoring
- `whygit-check` — drift detection engine and `text` / `json` / `markdown` / `sarif` output
- `whygit-mcp` — MCP server over JSON-RPC 2.0 stdio (protocol `2024-11-05`)
- `whygit-cli` — the `whygit` binary

There are no C toolchain build dependencies. The 8-language extractor layer (Rust, TypeScript/JavaScript, Python, Go, Java, C#, C/C++, Kotlin; 19 extensions) is written in pure Rust, so `cargo build --release` is the whole build story.

**What it does**

- `.intent/` v1 records with a full lifecycle: `init`, `add`, `activate`, `deprecate`, `supersede`, `list`, `show`, `blame`, `status`, `anchor`, `reanchor`.
- Deterministic FNV-1a fingerprints for structural symbol anchors, plus rename-drift candidate detection and `whygit reanchor --apply`.
- `whygit check --diff` with five invariant rule types: `anchor_must_exist`, `required_pattern`, `forbidden_pattern`, `require_review_on_touch`, and `semantic` via `WHYGIT_SEMANTIC_CMD`.
- SARIF 2.1.0 output for GitHub Code Scanning and Markdown output for PR comments.
- `whygit bootstrap` (mine Git history for rationale commits and draft records) and `whygit graph` (zero-dependency single-file interactive HTML/SVG evolution graph).
- `whygit mcp` with 6 tools: `why_lookup`, `why_list_invariants`, `why_check_diff`, `why_record_intent`, `why_blame_impact`, `why_reanchor_check`.

**Benchmark**

`whygit bench` is a built-in reproducible harness with 60 curated cross-language Intent-Drift Benchmark cases across all 8 languages. On deterministic rules it reports 1.00 precision / 1.00 recall. I want to be precise about what that means: it measures the deterministic rule engine on a curated suite, not open-world accuracy. The `semantic` rule is only as good as the evaluator you wire up through `WHYGIT_SEMANTIC_CMD`.

**Dogfooding and examples**

`whygit` tracks its own core invariants in `.intent/records/`. Two runnable examples ship in the repo: `examples/fintech-ledger` (Rust/TS/Python) and `examples/go-gateway` (Go).

**Questions for r/rust**

- Would you split the crate boundaries differently, especially around `whygit-anchor` and `whygit-check`?
- Is a hand-written pure-Rust extractor per language the right trade-off here versus pulling in parser crates? The zero-C-dep constraint was deliberate, but I'm curious where you'd draw the line.
- Any suggestions for making the benchmark harness more rigorous or easier to audit?

MIT-licensed. Repo link in the comments.

---

## Section 3: Short X/Twitter and Chinese tech community blurbs

### X/Twitter (English)

**Post 1**

whygit v0.5.0 is out: intent-native version control in pure Rust.

Git tracks what changed. whygit tracks why it exists — and checks diffs for AI drift.

8 languages · .intent/ v1 · SARIF 2.1.0 · MCP stdio (6 tools) · 60-case bench (1.00/1.00 deterministic)

MIT.

**Post 2**

New in whygit v0.5.0:

- 8 languages / 19 extensions
- whygit reanchor --apply
- whygit bootstrap + whygit graph
- whygit bench: 60 cases, 8 languages
- whygit mcp: 6 tools over JSON-RPC 2.0 stdio

Pure Rust 2024, zero C build deps.

### V2EX

**标题**

分享一个用 Rust 写的意图版本控制工具 whygit：给代码改动补上「为什么」

**正文**

Git 记录代码改了什么，但记录不了「为什么必须这样写」。比如为什么重试次数不能超过 3 次、为什么这个字段必须幂等、为什么两段看起来能合并的逻辑不能合并。AI 编程助手改代码越来越快，这些约束反而更容易在重构里悄悄丢掉。

`whygit` 是我用纯 Rust（Rust 2024，6 个 crate，零 C 工具链依赖）写的工具：把工程意图写成 `.intent/` 下的 v1 记录，锚定到结构化符号上，再用 `whygit check --diff` 检查变更是否偏离意图。

v0.5.0 的主要更新：

- 支持 8 种语言、19 种扩展名：Rust、TypeScript/JavaScript、Python、Go、Java、C#、C/C++、Kotlin
- 完整的 `.intent/` v1 生命周期：`init`、`add`、`activate`、`deprecate`、`supersede`、`list`、`show`、`blame`、`status`、`anchor`、`reanchor`
- 确定性 FNV-1a 指纹锚定，`whygit reanchor --apply` 处理重命名导致的锚点漂移
- 5 种不变量规则：`anchor_must_exist`、`required_pattern`、`forbidden_pattern`、`require_review_on_touch`、`semantic`（通过 `WHYGIT_SEMANTIC_CMD`）
- 输出格式：`text`、`json`、`markdown`（PR 评论）、`sarif`（SARIF 2.1.0）
- `whygit bootstrap` 从 Git 历史挖掘决策提交并起草记录；`whygit graph` 导出单文件交互式 HTML/SVG 演化图
- `whygit bench` 内置 60 个跨语言基准用例，确定性规则上 1.00 精确率 / 1.00 召回率
- `whygit mcp` 原生 MCP Server（JSON-RPC 2.0 stdio，协议 `2024-11-05`），提供 6 个工具

仓库里有两个可运行示例：`examples/fintech-ledger`（Rust/TS/Python）和 `examples/go-gateway`（Go）。项目自己也用 `.intent/records/` 追踪核心不变量。MIT 协议。

欢迎拍砖，尤其是 `.intent/` 格式设计和规则语义。

### 掘金

**标题**

用 Rust 给 AI 时代的代码加上「为什么」：whygit v0.5.0 发布

**摘要**

Git 记录 what，whygit 记录 why。本文介绍纯 Rust 工具 whygit v0.5.0：8 种语言符号锚定、`.intent/` v1 记录生命周期、5 类不变量规则、SARIF 2.1.0 与 MCP stdio 集成，以及 60 个跨语言用例的基准测试结果。

**正文导语**

AI 编程助手可以在几分钟内重写一个模块，但代码里那些「看起来奇怪、其实必须如此」的约束，往往只存在于作者的记忆里。`whygit` 想解决的就是这个问题：把工程意图变成可版本化、可检查、可被 AI 读取的 `.intent/` 记录，并在每次 diff 时检查是否发生意图漂移。

`whygit` 是一个纯 Rust 2024 Cargo workspace，包含 `whygit-core`、`whygit-git`、`whygit-anchor`、`whygit-check`、`whygit-mcp`、`whygit-cli` 六个 crate，零 C 工具链构建依赖，MIT 许可。

v0.5.0 带来了完整的 `.intent/` v1 生命周期命令、基于确定性 FNV-1a 指纹的符号锚定与 `whygit reanchor --apply` 重锚定、`whygit check --diff` 的 5 种不变量规则、`text`/`json`/`markdown`/`sarif` 四种输出、`whygit bootstrap` 与 `whygit graph`、6 个工具的 MCP Server，以及覆盖 8 种语言 60 个用例的 `whygit bench` 基准测试（确定性规则 1.00 精确率 / 1.00 召回率）。

如果你也在思考「如何让 AI 改代码时不丢掉工程约束」，欢迎从 `examples/fintech-ledger` 和 `examples/go-gateway` 两个示例仓库开始体验，或直接阅读 `docs/SPEC-v1.md` 了解 `.intent/` v1 规范。
