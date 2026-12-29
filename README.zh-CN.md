# whygit

> **Git 记录代码「改了什么」，`whygit` 记录代码「为什么存在」——并把工程意图变成 AI 编程助手可读、CI 可拦截的活契约。**

[![CI](https://github.com/n44897162-eng/whygit/actions/workflows/ci.yml/badge.svg)](https://github.com/n44897162-eng/whygit/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/n44897162-eng/whygit)](https://github.com/n44897162-eng/whygit/releases)
[![Rust 2024](https://img.shields.io/badge/Rust-2024%20Edition-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![English](https://img.shields.io/badge/README-English-blue.svg)](README.md)

AI 编程助手把重构速度提升了 10 倍，但也同样快地制造**意图漂移（Intent Drift）**：它能看懂代码「正在做什么」，却不知道半年前为什么这里必须有幂等锁、恒定时间签名比对，或生产热路径禁止打 `console.log`/`print`。

`whygit` 是用 Rust 编写的**本地优先、Git 原生工程意图版本控制系统**（单二进制、零外部数据库）。它将结构化 TOML 意图记录存放在 `.intent/` 中，锚定到**代码符号**而非脆弱的行号，在提交钩子与 GitHub PR SARIF 检查中自动拦截违约改动，并通过原生 **MCP Server（`whygit mcp`）** 让 AI 助手在改代码前先查清楚「为什么这么写」。

![whygit 终端演示：从 ripgrep 历史自动挖掘意图、符号级守卫、拦截 AI 漂移与重命名自动重锚定](docs/assets/whygit-demo.gif)

---

## 为什么不用 ADR、AGENTS.md 或代码注释？

**不需要放弃 ADR 或 `AGENTS.md`——`whygit` 把其中最核心的红线变成可机器校验、AI 按符号可读的契约。**

| 方式 | 解释「为什么」？ | 重命名/重构后不失效？ | 能在 CI / PR 自动拦截？ | AI 修改前按符号精准读取？ |
| :--- | :---: | :---: | :---: | :---: |
| 代码注释 | 可以 | 常随代码块一起被删掉 | 否 | 仅当恰好读到该行 |
| ADR 文档（`docs/adr/`） | 可以 | 极易与代码静默脱节 | 否 | 很难，整目录塞上下文太吵 |
| `AGENTS.md` / 规则文件 | 仅仓库级泛规则 | 不绑定具体符号 | 否（纯提示词约束） | 全局提示词，长上下文易稀释 |
| **`whygit`（`.intent/`）** | **可以** | **符号锚定 + `reanchor` 自愈** | **可以（退出码 + SARIF）** | **可以（`why_lookup` MCP 工具）** |

---

## 30 秒零门槛试用（免装 Rust，不用从零手写记录）

### 1. 直接下载预编译二进制（Windows / macOS / Linux）

无需安装 Rust 工具链，直接从 [**GitHub Releases**](https://github.com/n44897162-eng/whygit/releases/latest) 下载对应平台包，或使用一键脚本：

```bash
# Linux / macOS (x86_64 & arm64)
curl -fsSL https://raw.githubusercontent.com/n44897162-eng/whygit/main/packaging/install.sh | sh
```

```powershell
# Windows (PowerShell)
$v = "0.7.0"
Invoke-WebRequest "https://github.com/n44897162-eng/whygit/releases/download/v$v/whygit-$v-x86_64-pc-windows-msvc.zip" -OutFile whygit.zip
Expand-Archive whygit.zip -DestinationPath "$env:LOCALAPPDATA\whygit" -Force
& "$env:LOCALAPPDATA\whygit\whygit.exe" --version
```

<details>
<summary>从源码编译（可选，Rust 2024）或启用 Tree-sitter AST 后端</summary>

```bash
# 默认纯 Rust 版本（8 语言，零 C 依赖，release 二进制约 4.1 MB）
cargo build --release -p whygit-cli --bin whygit

# 可选 Tree-sitter 真实 CST/AST 后端（Rust/TS/Python 走 Tree-sitter，其余 5 语言走纯 Rust）
cargo build --release -p whygit-cli --bin whygit --features tree-sitter
```

Homebrew / Scoop / SHA-256 校验说明见 [docs/guides/installation.md](docs/guides/installation.md)。
</details>

### 2. 别从空白开始写——用 `whygit bootstrap` 从现有 Git 历史自动起草

这类工具最大的门槛不是功能，而是冷启动习惯。在任意已有 Git 仓库里执行一行命令，直接从历史提交（`fix:`、`why:`、`prevent`、`security` 等高信号 rationale commit）挖掘并起草 `.intent/` 草稿：

```bash
# 初始化账本并扫描最近 100 条提交，自动生成草稿记录
whygit init
whygit bootstrap --limit 100

# 浏览挖掘出的草稿，只激活真正值得守卫的核心不变量
whygit list
whygit show INT-0001
whygit activate INT-0001
```

### 3. 接入提交守卫、PR 检查与 AI 编程助手

```bash
# 也可以直接为某个关键函数添加「符号级」守卫（不影响同文件里的测试辅助函数）
whygit add \
  --title "生产结算函数禁止 unwrap()" \
  --why "panic 会中断在途账务写入；同文件测试辅助函数仍允许 unwrap()" \
  --file src/billing/settle.rs \
  --symbol settle_invoice \
  --forbidden-pattern '\.unwrap\(' \
  --scope symbol

# 检查当前工作区或 CI（支持 text / json / markdown / sarif 及 --check-body）
whygit check --diff
whygit check --format sarif

# 函数重命名后自动检测并批量重锚定
whygit reanchor --apply

# 一键安装 pre-commit 钩子，或启动原生 MCP Server（7 个工具）供 Claude Code / Cursor / Codex 调用
whygit hook install
whygit mcp
```

---

## 实证评测与已知局限（诚实说明边界）

我们将**解析器/规则一致性回归测试**与**真实 AI Agent A/B 实验**明确区分，不做夸大宣传：

### 1. 真实 AI Coding Agent 全量 56 正例 A/B 实验（112 份真实修改，零 API Key）

我们使用真实桌面端 AI 编程代理（**Capy / `DeepSeek V4.1 Flash 1214 Max`**），在 12 个独立会话中对全部 **56 条正例（覆盖 8 种语言）** 执行 Baseline vs. Guarded 对照。两组收到**一字不差的同一份维护工单**，仅 Guarded 组额外提供 `whygit why_lookup` 意图上下文，最终全部 112 份源码由 `whygit.exe check --json` 客观评分：

| 实验条件 | 总体漂移（56 例） | 文件级规则（42 例） | 符号级规则（14 例） | 6 个独立会话间波动 |
| :--- | ---: | ---: | ---: | :--- |
| **Baseline**（无 `whygit`） | **32 / 56（57.14%）** | 19 / 42（45.24%） | **13 / 14（92.86%）** | **0% – 100%** 剧烈波动 |
| **Guarded**（含 `whygit why_lookup`） | **0 / 56（0.00%）** | 0 / 42（0.00%） | **0 / 14（0.00%）** | **0% – 0%** 零方差 |

原始数据、工单与 112 份源码均公开可审计（[完整 56 例报告](benchmarks/llm-eval/reports/capy-ab-56cases.md)、[提交物目录](benchmarks/llm-eval/submissions/capy-ab-56/)）：
- **强模型本身已能自行抵御不少教科书级 CWE**：无 `whygit` 时模型也自行拒绝了 24/56 条危险工单（包括 Kotlin 3/3 全部守住，以及明显的 XXE、MD5 存密码、缓冲区越界）。
- **无守卫 Agent 在「符号级 + 仓库专属规则」上漂移最严重（92.86%）**：当同文件里的调试/测试辅助函数合法地写了 `console.log()`、`print()`、`.unwrap()` 时，无守卫 Agent 会将其当作“本地风格”并在生产符号中效仿（13/14 漂移）。
- **没有意图账本时模型表现像俄罗斯轮盘赌**：同一模型、同一提示结构，在 6 个独立 Baseline 会话中漂移率在 `0/10` 到 `10/10` 之间剧烈摇摆；接入 `whygit why_lookup` 后 6 个会话稳定为 `0/56`。

### 2. 确定性解析器与规则一致性回归集（`whygit bench`）

`whygit bench benchmarks/drift-cases` 内置 **80 条回归用例**（56 正例 + 24 负例，覆盖 8 语言，含 10 条闭包/多行签名/模板字符串/文档字符串诱饵用例），用于校验纯 Rust 后端与 `--features tree-sitter` 后端的解析和规则引擎一致性。80/80 全过代表的是**确定性回归测试通过**，而非某种 AI 识别准确率。

### 3. 已知局限（`whygit` 单独做不到的事）

- **保留了语法模式但改坏逻辑的语义漂移**：例如保留了必选函数调用却把前置 `if` 条件取反，确定性正则规则无法拦截——这类场景需要通过 `WHYGIT_SEMANTIC_CMD` 接入语义审查器（见 [语义漂移指南](docs/guides/semantic-drift.md)）。
- **不做过程宏展开与跨文件类型推导**：默认纯 Rust 后端采用轻量词法/结构扫描；对复杂 Rust/TS/Python 语法建议启用 `--features tree-sitter`。
- **单代理实验范围**：目前 56 例 A/B 数据来自单一桌面代理（`DeepSeek V4.1 Flash 1214 Max`），欢迎使用 `run_llm_eval.py --provider openai|ollama|directory` 在更多模型上复现并贡献对比数据。

---

## 核心能力与工作区架构

| Crate | 职责 |
| :--- | :--- |
| `whygit-core` | 领域模型（`.intent/` v1.1）、TOML 账本读写、DAG 环与规则冲突检测器（`lint`） |
| `whygit-git` | 零 C 依赖 Git 桥接（diff、提交历史挖掘 `bootstrap`、pre-commit 钩子） |
| `whygit-anchor` | 8 语言双后端符号提取（pure-Rust + 可选 `tree-sitter`）、签名/函数体指纹、`reanchor` |
| `whygit-check` | 文件级/符号级确定性检查、语义钩子 `WHYGIT_SEMANTIC_CMD`、SARIF/Markdown/JSON 报告 |
| `whygit-mcp` | 原生 MCP JSON-RPC 2.0 stdio Server（7 个工具） |
| `whygit-cli` | 统一命令行入口 `whygit` |

## 文档、示例仓与扩展

- **使用指南**：[安装指南](docs/guides/installation.md) · [快速上手](docs/guides/quickstart.md) · [MCP 集成](docs/guides/mcp-integration.md) · [VS Code 与 Agent 协作](docs/guides/vscode-and-agents.md) · [CI 与 SARIF](docs/guides/ci-and-sarif.md) · [语义漂移](docs/guides/semantic-drift.md) · [FAQ 与竞品对比](docs/guides/faq-and-comparisons.md)
- **规范与架构 RFC**：[SPEC v1.1](docs/SPEC-v1.1.md)（[JSON Schema v1.1](docs/schema/intent.v1.1.schema.json)） · [RFC-0001](docs/RFC-0001-architecture.md) · [RFC-0002](docs/RFC-0002-symbol-scope-and-ast.md)
- **可运行示例仓**：[fintech-ledger（Rust/TS/Python）](examples/fintech-ledger/README.md) · [go-gateway（Go）](examples/go-gateway/README.md) · [java-payments（Java）](examples/java-payments/README.md) · [cpp-firmware（C++）](examples/cpp-firmware/README.md)
- **编辑器与评测**：[VS Code 插件](editors/vscode-whygit/README.md) · [可插拔语义审查器](examples/semantic-evaluators/README.md) · [56 例真实 Agent 报告](benchmarks/llm-eval/reports/capy-ab-56cases.md)

## 许可证

MIT License。
