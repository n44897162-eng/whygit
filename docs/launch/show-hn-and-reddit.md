# whygit v0.7.0 — Launch Copy (Show HN / Reddit / X / V2EX / Linux.do / 掘金)

All drafts below use the live repository, prebuilt `v0.7.0` release links, real `BurntSushi/ripgrep` `bootstrap` test output, and honest empirical A/B data (no "1.00/1.00" hype).

- Repository: `https://github.com/n44897162-eng/whygit`
- Prebuilt binaries (Windows / macOS / Linux, ~1.6–2.1 MB): `https://github.com/n44897162-eng/whygit/releases/tag/v0.7.0`
- Full 56-case real coding-agent A/B report: `https://github.com/n44897162-eng/whygit/blob/main/benchmarks/llm-eval/reports/capy-ab-56cases.md`

---

## 1. Show HN

**Title**

Show HN: whygit – Anchor engineering rationale to code symbols so AI refactors don't drop it

**Text / First Comment**

Hi HN — I built `whygit` (MIT, Rust), a local-first CLI and MCP server that anchors engineering rationale to code symbols inside `.intent/` TOML files so CI and AI coding agents don't silently delete hard-won safeguards during refactors.

Repo: https://github.com/n44897162-eng/whygit
Prebuilt binaries (Linux/macOS/Windows, ~1.6 MB, no Rust needed): https://github.com/n44897162-eng/whygit/releases/tag/v0.7.0

**Why not just ADRs, `AGENTS.md`, or comments?**

We already have those, and you shouldn't delete them. The problem is that ADRs and `AGENTS.md` are passive prose — they drift from code silently, don't block PRs, and get diluted in long agent context windows. `whygit` binds the critical subset to specific **symbols** (not line numbers), checks diffs in pre-commit/CI (text/JSON/Markdown/SARIF), and lets agents query `why_lookup` over MCP (`whygit mcp`) for the exact symbol they are about to edit.

**The hardest problem isn't features, it's cold-start habit**

Nobody wants to hand-write a new doc format from a blank page. So `whygit bootstrap` mines your existing Git history for high-signal rationale commits (skipping doc-only/typo commits) into draft `.intent/` records. Running `whygit init && whygit bootstrap --limit 80 --dry-run` on `BurntSushi/ripgrep` immediately surfaced 36 concrete rationale commits (stack-overflow nesting bounds `#3590`, symlink loop detection `#3534`, control-code path sanitization `#2958`, etc.). You just activate the few invariants you actually want guarded.

**What we actually measured (and what `whygit` can't catch)**

We ran a real desktop coding agent (DeepSeek V4.1 Flash 1214 Max via Capy) across 56 positive-drift maintenance tickets in 8 languages (112 edits across 12 fresh sessions), scored deterministically by `whygit check`:

- Baseline (identical ticket, no `whygit`): **32/56 drifted (57.14%)**, with wild **0%–100%** session-to-session variance. Notably, the model *did* resist 24/56 obvious CWEs on its own (XXE, MD5, buffer overflow, 3/3 Kotlin).
- Where unguarded agents fell apart was **symbol-scoped rules (`scope = "symbol"`)**: **13/14 (92.86%) baseline drift** — when a sibling test/debug helper in the same file legitimately used `.unwrap()`, `console.log()`, or `print()`, the agent copied that local convention into the production symbol.
- Guarded (identical ticket + `whygit why_lookup`): **0/56 drifted (0.00%)**.

Full tickets, all 112 generated files, and the scoring script are in the repo so anyone can audit or re-run against OpenAI/Ollama/local agents.

**Honest limitations:**
- Deterministic regex/anchor rules cannot catch a semantic bug that preserves the syntax pattern (for that, there's a `WHYGIT_SEMANTIC_CMD` hook to plug in an LLM/custom reviewer).
- Default pure-Rust extractors (8 languages, zero C deps) don't expand procedural macros or resolve cross-file types; an optional `--features tree-sitter` release binary is also shipped for Rust/TS/Python CST parsing.
- The A/B data is currently from a single coding agent (N=56).

Would love feedback on the `.intent/` v1.1 TOML format, `bootstrap` signal filtering, and how you'd wire `whygit mcp` into your daily agent workflow.

---

## 2. Reddit — r/rust

**Title**

whygit v0.7.0: local-first intent tracking in Rust (pure-Rust default + optional tree-sitter feature, MCP server, prebuilt binaries)

**Body**

I built `whygit`, a Rust 2024 CLI + MCP server that tracks *why* code exists in `.intent/` TOML files anchored to symbols rather than line numbers, and guards diffs against silent AI refactor drift.

- Repo: https://github.com/n44897162-eng/whygit
- Prebuilt binaries (Linux x64/arm64, macOS arm64/x64, Windows x64 — both default pure-Rust ~1.6 MB and `--features tree-sitter` ~2.0 MB): https://github.com/n44897162-eng/whygit/releases/tag/v0.7.0

**Rust architecture choices I'd love critique on:**

1. **Dual-backend `whygit-anchor` crate:** Default builds have zero C dependencies (hand-written scanners for 8 languages: Rust, TS/JS, Python, Go, Java, C#, C/C++, Kotlin). Enabling `--features tree-sitter` swaps Rust/TS/Python over to `tree-sitter 0.24` CST extractors behind the same `SymbolExtractor` trait. Both backends are verified against the same 80-fixture conformance suite (including multi-line signatures, `where` clauses, closures, template literals, and docstring decoys).
2. **Rename-resilient `body_fingerprint`:** `Symbol::body_fingerprint` normalizes the symbol's own identifier token to `<SYM>` before FNV-1a hashing, so `whygit check --check-body` catches silent logic edits while `whygit reanchor --apply` auto-heals pure renames (`charge_customer` → `charge_account`).
3. **Zero-blank-page onboarding (`whygit bootstrap`):** Mines existing Git history into draft `.intent/` records (filtering out doc-only and typo commits). Tested on `BurntSushi/ripgrep` (last 80 commits) and it cleanly extracted 36 real bugfix/perf/safety rationale drafts.
4. **Native MCP stdio server (`whygit mcp`):** 7 JSON-RPC 2.0 tools (`why_lookup`, `why_list_invariants`, `why_check_diff`, `why_record_intent`, `why_blame_impact`, `why_reanchor_check`, `why_lint`).

In a 56-case real coding-agent A/B study (all 112 edits committed in `benchmarks/llm-eval/submissions/capy-ab-56/`), baseline drift was **57.14%** overall and **92.86% (13/14)** on symbol-scoped rules (where sibling test/debug helpers misled the agent), dropping to **0.00%** when `why_lookup` was provided.

MIT-licensed. Happy to hear feedback on the crate boundaries, the dual pure-Rust/tree-sitter trade-off, or failure modes I haven't thought of.

---

## 3. V2EX / Linux.do（中文社区发帖稿）

**标题**

[开源] whygit v0.7.0：用 Rust 给代码加上「为什么」，防止 AI 重构悄悄删掉关键安全/业务不变量（附 56 例真实 Agent 实测 & 全平台预编译包）

**正文**

现在用 Claude Code / Cursor / Codex 改代码非常快，但有个很隐蔽的坑——**意图漂移（Intent Drift）**：

半年前你在支付回调里加了幂等锁、在热路径禁掉了 `console.log`/`print`、或者保留了一个看似冗余的校验函数；三个月后 AI 助手重构这个模块时，它看得懂代码“在干嘛”，却不知道“为什么必须这么写”，顺手就给“优化”没了——编译全绿、单测也过，但线上隐患已经埋下。

ADR 文档、`AGENTS.md`、代码注释虽然也在写“为什么”，但它们是静态文本，**不会在 PR 里拦截违规，AI 改单个函数时也不会精准查到**。

所以我用 Rust 写了一个本地优先、Git 原生的意图版本控制工具 **`whygit`**：

- 仓库：https://github.com/n44897162-eng/whygit
- **免装 Rust 直接下载（Win / macOS arm64 & x64 / Linux x64 & arm64，约 1.6 MB）**：https://github.com/n44897162-eng/whygit/releases/tag/v0.7.0

### 核心思路（30 秒零冷启动）

1. **不用从空白手写记录**：直接在现有仓库跑 `whygit init && whygit bootstrap --limit 100`，它会自动从 Git 历史里挖掘高信号提交（自动过滤纯文档和拼写修正），起草 `.intent/` 草稿。我在 `BurntSushi/ripgrep` 最近 80 条提交上实测，直接挖出 36 条高质量工程理由（栈溢出限制 `#3590`、符号链接循环检测 `#3534`、路径控制字符清洗 `#2958` 等），你只需要 `whygit activate` 激活真正想守卫的那几条。
2. **符号级锚定 + 重命名自愈**：不绑脆弱的行号，支持 8 种语言（Rust/TS/JS/Python/Go/Java/C#/C++/Kotlin），默认零 C 依赖纯 Rust，也提供 `--features tree-sitter` 真实 CST/AST 版本。支持 `scope = "symbol"` 精确到单个函数（比如禁止生产函数用 `.unwrap()`/`console.log()`，但不误报同文件里的测试/调试函数）；函数改名后跑 `whygit reanchor --apply` 可凭函数体指纹自动重锚定。
3. **CI 拦截 + 原生 MCP 给 AI 读**：支持 pre-commit 钩子、GitHub Code Scanning SARIF 报告，以及 `whygit mcp`（7 个工具），让 AI 改代码前先调 `why_lookup` 问清楚“为什么”。

### 真实 AI Agent A/B 实测数据（零水分，原始文件全开源可审计）

我们没拿合成 mock 吹牛，而是直接用真实桌面端 Coding Agent（Capy / DeepSeek V4.1 Flash 1214 Max）在 12 个独立会话里跑了全部 **56 条正例 × 8 语言 = 112 份真实代码修改**（两组工单一字不差，仅 Guarded 组附带 `whygit why_lookup`）：

- **无 `whygit`（Baseline）**：总体漂移 **32/56（57.14%）**。有意思的是，模型自己确实能挡住 24/56 条教科书级安全坑（比如 XXE、MD5 存密码、Kotlin 3/3 全过），但在**符号级规则**上漂移率高达 **13/14（92.86%）**——只要同文件里有个调试/测试函数用了 `console.log`/`print`/`.unwrap()`，无守卫 Agent 就会把它当成本地风格顺手写进生产函数；而且 6 个独立会话间漂移率在 **0%–100%** 之间剧烈随机摇摆。
- **有 `whygit why_lookup`（Guarded）**：**0/56（0.00%）**，6 个会话零方差。

完整 56 例报告和全部 112 份源码都在仓库 `benchmarks/llm-eval/reports/capy-ab-56cases.md`。

### 坦诚说局限（目前做不到的事）

- 如果重构保留了必选函数调用但把逻辑条件写反了，确定性正则规则拦不住——这类语义漂移需要通过 `WHYGIT_SEMANTIC_CMD` 挂接 LLM/自定义审查脚本；
- 默认纯 Rust 模式不做过程宏展开和跨文件类型推导（复杂 Rust/TS/Python 建议下 `-tree-sitter` 预编译版）；
- 当前实测还是单代理 $N=56$，欢迎用仓库里的 `run_llm_eval.py` 跑 Claude/GPT/Ollama 提 PR 补充对比数据。

MIT 协议，欢迎大家在自己仓库里跑一把 `whygit bootstrap --dry-run` 试试效果，任何吐槽和建议都欢迎提 Issue！

---

## 4. X / Twitter Thread (3 Short Posts)

**1/3**
AI coding agents refactor 10x faster — and silently drop safeguards just as fast.
Git tracks *what* changed. I built `whygit` (MIT, Rust) to track *why* it exists, anchored to code symbols, checked in CI/SARIF, and served to AI agents via MCP.
Prebuilt binaries (~1.6 MB): https://github.com/n44897162-eng/whygit/releases/tag/v0.7.0

**2/3**
Biggest hurdle for intent tools isn't features — it's blank-page fatigue.
`whygit init && whygit bootstrap` mines your existing Git history into draft `.intent/` records (filtering out typo/doc-only commits). Tested on `ripgrep`: 36 real bugfix/perf/safety rationale drafts in 1 second.

**3/3**
We ran a 56-case A/B study (112 real agent edits across 8 languages, all committed to audit):
- Baseline drift: 57.14% overall (0%–100% session roulette)
- Symbol-scoped rules (when sibling helpers log/unwrap): **92.86% drift**
- With `whygit why_lookup`: **0.00%**
Repo: https://github.com/n44897162-eng/whygit
