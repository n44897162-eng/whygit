# whygit

> Git 记录代码**改了什么**（what），`whygit` 记录它**为什么存在**（why）——并守护你的工程意图，防止它在 AI 时代悄然漂移。

[English README](README.md) · [`.intent/` v1 规范](docs/SPEC-v1.md) · [快速开始](docs/guides/quickstart.md) · [MCP 集成指南](docs/guides/mcp-integration.md)

`whygit` 是一个用纯 Rust（Rust 2024 Edition）编写的开源工具。它把代码背后的设计决策、约束与不变量写成结构化的 `.intent/` 记录，锚定到具体符号上，并在每次代码变更时检查这些意图是否被无意破坏。它不替代 Git，而是与 Git 并行工作：Git 管理版本历史，`whygit` 管理工程意图。

当 AI 编程助手可以在几分钟内重写一个模块时，代码里那些「看起来奇怪但必须如此」的约束最容易丢失：为什么这里不能重试、为什么这个字段必须保持幂等、为什么这段逻辑不能合并。`whygit` 把这些「为什么」变成可版本化、可检查、可被 AI 读取的工程资产。

## 为什么需要 whygit

- **意图会随人员流动而丢失**：约束往往只存在于作者记忆、过时的 wiki 或没人看的 PR 评论里。
- **AI 改代码越来越快**：没有意图约束的自动化重构，容易在无人察觉的情况下破坏关键不变量。
- **传统检查工具只知道「怎么写」**：linter 和类型系统能检查语法与类型，却无法回答「这里为什么必须这样写」。

`whygit` 的做法很直接：把「为什么」写成 `.intent/` 记录，锚定到符号，然后在 diff 上做确定性检查；需要语义判断时，再显式接入外部评估器。

## 核心特性

- **8 种语言、19 种扩展名**：Rust、TypeScript/JavaScript、Python、Go、Java、C#、C/C++、Kotlin。
- **结构化符号锚定**：基于确定性 FNV-1a 指纹定位符号，支持重命名漂移候选检测，并可通过 `whygit reanchor --apply` 批量更新锚点。
- **完整的 `.intent/` v1 记录生命周期**：`init`、`add`、`activate`、`deprecate`、`supersede`、`list`、`show`、`blame`、`status`、`anchor`、`reanchor`。
- **漂移检测**：`whygit check --diff` 支持 5 种不变量规则类型：
  - `anchor_must_exist`：锚定的符号必须存在；
  - `required_pattern`：变更中必须包含指定模式；
  - `forbidden_pattern`：变更中禁止出现指定模式；
  - `require_review_on_touch`：触及相关代码时必须经过评审；
  - `semantic`：通过 `WHYGIT_SEMANTIC_CMD` 调用外部语义评估脚本。
- **多种输出格式**：`text`、`json`、`markdown`（可直接作为 GitHub PR 评论）以及 `sarif`（SARIF 2.1.0，可接入 GitHub Code Scanning）。
- **`whygit bootstrap`**：从 Git 提交历史中挖掘高信号的决策类提交，自动起草 `.intent/` 记录，让存量项目也能低成本起步。
- **`whygit graph`**：导出零依赖的单文件交互式 HTML/SVG「Intent-Code Evolution Graph」（意图-代码演化图）。
- **`whygit bench`**：内置可复现的基准测试框架，覆盖 8 种语言的 60 个精选跨语言 Intent-Drift Benchmark 用例；在确定性规则上达到 1.00 精确率 / 1.00 召回率。
- **原生 MCP Server**：`whygit mcp` 通过 JSON-RPC 2.0 stdio 提供 6 个工具，让 AI 编程助手在改代码前先理解「为什么」。
- **零 C 工具链依赖**：纯 Rust 2024 Cargo workspace，构建时不需要 C 编译器。
- **MIT 许可证**。

## 快速开始

### 构建

需要 Rust 工具链（Rust 2024 Edition），无需 C 编译器：

```bash
cargo build --release
```

构建完成后，`whygit` 可执行文件位于 `target/release/`（Windows 下为 `target\release\whygit.exe`）。每个子命令的完整参数可通过 `whygit <subcommand> --help` 查看。

### 常用命令

```bash
# 在当前仓库初始化 .intent/ 账本
whygit init

# 新增一条意图记录（具体参数见 whygit add --help）
whygit add

# 追溯某段代码或某个符号背后的意图（具体参数见 whygit blame --help）
whygit blame

# 对当前 diff 做漂移检查
whygit check --diff

# 检测重命名导致的锚点漂移，并批量应用重锚定
whygit reanchor --apply

# 从 Git 历史中挖掘决策提交，自动起草意图记录
whygit bootstrap

# 导出单文件交互式意图-代码演化图
whygit graph

# 运行内置基准测试
whygit bench

# 启动原生 MCP Server（stdio）
whygit mcp
```

### 记录生命周期

`.intent/` v1 记录支持完整的状态流转与管理命令：

| 命令 | 作用 |
| --- | --- |
| `whygit init` | 初始化 `.intent/` 目录与账本结构 |
| `whygit add` | 新增意图记录 |
| `whygit activate` | 激活一条意图记录，使其参与漂移检查 |
| `whygit deprecate` | 将记录标记为废弃 |
| `whygit supersede` | 用新记录取代旧记录 |
| `whygit list` | 列出记录 |
| `whygit show` | 查看单条记录详情 |
| `whygit blame` | 追溯代码或符号关联的意图 |
| `whygit status` | 查看账本与锚点健康状态 |
| `whygit anchor` | 管理符号锚点 |
| `whygit reanchor` | 检测并修复重命名导致的锚点漂移（`--apply` 应用变更） |

## 工作区架构

`whygit` 是一个包含 6 个 crate 的纯 Rust 2024 Cargo workspace：

| Crate | 职责 |
| --- | --- |
| `whygit-core` | 核心数据模型、`.intent/` v1 记录格式与不变量规则定义 |
| `whygit-git` | Git 仓库访问与提交历史挖掘（`bootstrap` 的基础） |
| `whygit-anchor` | 8 语言符号提取、确定性 FNV-1a 指纹、锚定与重锚定 |
| `whygit-check` | 漂移检测引擎与 `text` / `json` / `markdown` / `sarif` 输出 |
| `whygit-mcp` | 原生 MCP Server（JSON-RPC 2.0 stdio，协议版本 `2024-11-05`） |
| `whygit-cli` | `whygit` 命令行入口，串联全部子命令 |

## MCP 集成

`whygit mcp` 启动一个基于 JSON-RPC 2.0 stdio 的原生 MCP Server（协议版本 `2024-11-05`），向 AI 编程助手暴露 6 个工具：

| 工具 | 说明 |
| --- | --- |
| `why_lookup` | 查询与指定代码或符号相关的意图记录 |
| `why_list_invariants` | 列出当前生效的不变量规则 |
| `why_check_diff` | 对当前 diff 执行漂移检查 |
| `why_record_intent` | 记录新的工程意图 |
| `why_blame_impact` | 评估一次改动可能影响到的意图 |
| `why_reanchor_check` | 检查锚点是否因重命名而漂移，并给出重锚定建议 |

这样，AI 助手在修改代码之前可以先「问为什么」，在提交之前可以「检查是否漂移」。完整配置与工具说明见 [docs/guides/mcp-integration.md](docs/guides/mcp-integration.md)。

## 基准测试与真实 AI Agent 实证评测

- **确定性基准（`whygit bench`）**：内置 **80 个跨语言用例（覆盖全部 8 种语言，含 10 条复杂 AST 折磨用例）**，在纯 Rust 默认后端与可选 `--features tree-sitter` AST 后端上均达到 **TP=56 / FP=0 / TN=24 / FN=0（精确率 / 召回率 / F1 = 1.00）**。
- **全量 56 正例真实 AI Coding Agent A/B 实证（零 API Key）**：使用 Capy（`DeepSeek V4.1 Flash 1214 Max`）在 12 个独立会话中完成全部 **56 条正例 × Baseline/Guarded 对照（112 份真实代码修改）**，由 `whygit.exe` 客观评分：
  - **总体漂移率**：Baseline **57.14%（32/56）** → Guarded **0.00%（0/56）**，漂移降低 **100.00%**
  - **符号级规则（`scope = "symbol"`）**：Baseline **92.86%（13/14）** → Guarded **0.00%（0/14）**
  - **会话间随机波动**：无 `whygit` 时 6 个会话漂移率在 **0%–100%** 间剧烈波动；接入 `whygit why_lookup` 后全部 6 个会话均为 **0%**
  - 完整报告与逐例审计见 [`benchmarks/llm-eval/reports/capy-ab-56cases.md`](benchmarks/llm-eval/reports/capy-ab-56cases.md)

## 示例仓库

- [`examples/fintech-ledger`](examples/fintech-ledger/README.md)：Rust / TypeScript / Python 三语言示例，演示跨语言账本场景下的意图记录与漂移检查。
- [`examples/go-gateway`](examples/go-gateway/README.md)：Go 语言示例，展示网关服务中的不变量与锚点管理。
- [`examples/java-payments`](examples/java-payments/README.md)：Java 企业支付示例，演示防 XXE、SQL 注入与弱哈希守卫。
- [`examples/cpp-firmware`](examples/cpp-firmware/README.md)：C++ 嵌入式固件安全示例（4 条意图、7 条不变量）。

## Dogfooding

`whygit` 用自己的 `.intent/` 账本追踪自身的核心不变量，记录位于 `.intent/records/`。换句话说，这个仓库本身就是 `whygit` 的第一个用户。

## 文档

- [docs/SPEC-v1.md](docs/SPEC-v1.md)：`.intent/` v1 规范
- [docs/guides/quickstart.md](docs/guides/quickstart.md)：快速开始指南
- [docs/guides/mcp-integration.md](docs/guides/mcp-integration.md)：MCP 集成指南
- [examples/fintech-ledger/README.md](examples/fintech-ledger/README.md)：fintech-ledger 示例说明
- [examples/go-gateway/README.md](examples/go-gateway/README.md)：go-gateway 示例说明

## 许可证

MIT License。
