# 05 Agent 隔离与权限

> 状态：v1 设计稿，2026-12-05。回答两个问题：Agent 能操作什么、不能操作什么；以及怎么**物理隔开**，而不是只靠 if。
> 与 [04 书稿存储结构](04-书稿存储结构.md) 配套；不改现有书目录路径，先把信任区和工具边界定死。

## 〇、结论

- Agent **不是**「拿到书目录路径的第二个作者」。它只拿到**工具 API** 和一份**只读上下文快照**。
- 稿件区：Agent 可读、可按层受管写入（带 revision）；**不能删除、重命名、强制覆盖**。
- 证据区：门禁、审读、审计、版本、清单——Agent **不能直接读写**；只能通过宿主拿投影（如 readiness、gate summary）。门禁可以由 Agent **触发**，但快照由宿主写。
- 定稿、批准 L0–L4、切书、书包导入导出、设置/密钥、版本回滚——**只属于作者/宿主**，Agent 调用一律 E_PERM。
- 物理隔离：Agent 进程的工作目录是 `agent scratch`，不是书目录；书目录不传给它；强隔离再加 OS 账户/ACL 与只读挂载。

## 一、信任区

| 区 | 内容 | Agent 直接文件访问 | 作者/UI | 宿主/Rust |
|---|---|---|---|---|
| Z0 书稿区 | 章节/正文、章节/章纲、设定、大纲、账本 | 只读快照；写只走工具 | 读写（受管） | 唯一写者 |
| Z1 证据区 | 门禁/、审读/、追踪/、versions/ | **禁止**；只读投影 | 只读/触发 | 唯一写者 |
| Z2 清单区 | noval-book.json | 只读快照 | 建书/迁移 | 唯一写者 |
| Z3 应用区 | 设置、模型 key、ACL、日志 | **禁止** | 设置页 | 宿主 |
| Z4 Agent 工作区 | 会话 scratch、上下文快照、临时输出 | 读写 | 不直接看 | 创建/清理 |
| Z5 书包暂存 | 导入解包、导出临时目录 | **禁止** | 触发 | 宿主 |

关键：Z1/Z2/Z3/Z5 不是「Agent 有权限但被拒绝」，而是**Agent 进程根本拿不到这些路径**；强隔离下 OS 也不给它读。

## 二、Agent 能做 / 不能做

### 2.1 允许

| 工具 | 作用 | 约束 |
|---|---|---|
| read_overview | 概览投影 | 只读 |
| read_chapter | 读某章正文 | 只读，返回 revision |
| read_outline | 读章纲/卷纲/事件链 | 只读 |
| read_world | 读世界图 | 只读 |
| read_ledger | 读摘要/伏笔/词表 | 只读 |
| search | 只读搜索 | 不写索引到书里 |
| read_readiness | 只读 readiness/gate 投影 | 不返回 audit 原始行 |
| write_prose | 写正文 | 仅 L5；必须 baseRevision；无 force |
| write_outline | 写章纲 | 仅 L4；baseRevision |
| write_world | 写世界图 | 仅 L1；baseRevision |
| write_volume | 写卷纲 | 仅 L2；baseRevision |
| write_event_chain | 写事件链 | 仅 L3；baseRevision |
| write_summary | 写摘要 | 账本；baseRevision |
| run_gate | 触发门禁计算 | 报告由宿主写；Agent 只拿结果 |

### 2.2 拒绝（E_PERM）

| 动作 | 原因 |
|---|---|
| finalize / approve L5 | 定稿唯一入口，只属于作者 |
| approve L0–L4 | 审批是作者动作；Agent 只能提交建议 |
| 写审读报告 / 批注 | 审读方角色，Agent 不能自审 |
| 直接写 门禁/、追踪/、versions/、noval-book.json | 证据/历史/清单归宿主 |
| 切书 / 打开另一本书 | 会话绑定一本书，Agent 无切换权 |
| 书包导入/导出 | 搬书是作者动作 |
| 删除/重命名任何书内文件 | 受管写入只覆盖，不删 |
| force 覆盖 | 冲突必须作者确认；Agent 永远不传 force |
| 设置、密钥、ACL | 应用区，Agent 不可见 |
| 读审计原文 | 只给 phase/readiness 投影，不给原始事件 |

## 三、物理隔离四层

### 第 1 层：进程

- Agent 跑在**独立 worker/sidecar 进程**，不与 Vue/WebView 共享同一个 JS 上下文。
- 它没有 Tauri 的 `invoke`；只能通过本地 IPC 调**工具网关**（JSON 请求/响应）。
- 工具网关是唯一入口；网关不转发任意命令名，只转发白名单工具。

### 第 2 层：工作目录

- Agent 进程的 cwd 设为 `%LOCALAPPDATA%/NovalStudio/agent/<session>/`。
- 会话启动时，宿主把当前书复制成**只读上下文快照**（正文/章纲/设定/大纲/账本 + 投影 JSON），放在 `context/`。
- Agent 的临时输出只能写 `work/`；会话结束整个目录删除。
- **书目录的绝对路径不放进 Agent 的 argv、env、prompt 或工具返回**；Agent 只拿 bookId/chapter 这类不透明句柄。

### 第 3 层：OS 权限（强隔离）

- Windows：Agent worker 用独立低权限账户或 AppContainer 运行；对书目录只读（证据区无读），对 `agent/<session>` 读写。
- macOS/Linux：独立用户/沙箱；书目录 ACL 去掉 Agent 写权限，证据区去掉读权限。
- 同一 OS 用户下「只靠 cwd」不算物理隔离；Agent 仍可能猜路径。强隔离必须让 OS 拒绝。
- 书包暂存目录不对 Agent 开放；导入解包由宿主做。

### 第 4 层：数据与命令

- 工具参数只接受 `bookId`、`chapter`、`layer`、`baseRevision`、`content`；**不接受绝对路径/`rel`**，路径由宿主拼。
- 网关校验 tool → actor → 参数 schema → 层 → 路径边界 → 调 Rust。
- Rust 命令再校验一次 actor/layer/epoch；双重拒绝。
- 审计由宿主写，Agent 不能调 `append_audit`；被拒尝试也由网关写一条 rejected。
- 密钥由宿主 broker 持有；Agent 只拿模型响应，不拿 key。

## 四、请求流

```text
Agent worker
  │  tool_call(name, args)
  ▼
工具网关（可信宿主）
  │  1. actor=agent 固定，不由模型传
  │  2. 工具白名单 + schema
  │  3. 映射 chapter/layer → 真实路径
  │  4. 权限矩阵（默认拒绝）
  ▼
Rust 命令（actor=agent）
  │  5. 活动书/epoch/路径/层校验
  │  6. CAS 写入或只读投影
  ▼
书目录（仅宿主可写）
  │
  └─ 审计追加（宿主）
```

Agent 永远看不到第 3 步之后的路径。

## 五、三种隔离强度（选一个）

| 方案 | 做法 | 强度 | 建议 |
|---|---|---|---|
| A 逻辑隔离 | 同进程 + 工具白名单 + 路径校验 | 低；模型仍可能通过其他漏洞碰文件 | 只做开发期 |
| B 进程 + 快照（推荐 v1） | 独立 worker + scratch cwd + 只读快照 + 工具网关 | 中高；Agent 拿不到 live 路径 | 8b 起 |
| C OS 级隔离 | B + 独立账户/AppContainer + ACL + 只读挂载 | 高 | 多用户/同步前 |

推荐：**8b 先做 B**；在设置里明确「Agent 进程/工作区」；C 作为上生产前的加固项。

## 六、当前代码的差距

- 现有 13 个 Tauri 命令全部对 UI 开放；Agent 绝不能直接拿到 `invoke`。
- `append_audit`、`gate_save`、`review_save`、`phase_approve`、`write_managed(force)` 必须**只出现在宿主工具网关**，不出现在 Agent 工具表。
- `write_managed` 的 `force` 参数只能由作者确认流程设置；网关对 Agent 强制 `false`。
- `read_managed` 允许读 `rel`；Agent 工具层不接受 `rel`，只接受 chapter/layer，避免路径注入。
- 阶段/readiness 投影已经存在；Agent 读投影即可，不需要读 `audit.jsonl`。

## 七、验收（隔离必须能证明）

1. Agent 工具表与权限键集**完全相等**；多一个工具就红。
2. Agent 调 `finalize`/`phase_approve`/`review_save`/`pack_import` → `E_PERM`，书内字节不变。
3. Agent 传 `../门禁/...`、绝对路径、`rel` → `E_BOUNDARY/E_ARGS`，零字节。
4. Agent 进程的 cwd 在 scratch；书目录不在 argv/env；直接打开 live 书路径在方案 C 下被 OS 拒绝。
5. Agent 写正文必须带 baseRevision；冲突 `E_CONFLICT`；不存在 force 路径。
6. 被拒尝试也写一条审计（actor=agent, action=rejected），但不产生 approve/正文变更。
7. 杀掉 Agent 进程，书目录仍一致；scratch 可整体删除。
8. 书包导出不含 scratch、密钥、审计（可选）；导入不由 Agent 触发。

## 八、落地顺序

- 8a：只做 Provider/chat，不给工具；Agent 无文件权限。
- 8b：工具网关 + 权限矩阵 + 进程/快照（方案 B）；先证明拒绝与零字节。
- 8b.1：OS 账户/ACL（方案 C）与书包暂存隔离。
- 8c：编排只读 readiness/gate 投影；3 次被拒升级。
- 9：恢复/备份不动 Agent 隔离。

## 九、待拍板

1. Agent 进程形态：独立 sidecar（推荐）还是 WebView 内 worker（弱）？
2. 隔离强度：v1 做到 B，还是直接 C？
3. Agent 是否可读审读报告（只读）？推荐可以读结论，不可写。
4. Agent 是否可读审计原文？推荐不给，只给 phase/readiness 投影。
5. 被拒事件审计保留多久？先全留，后续归档。
6. Agent 工作区位置：`%LOCALAPPDATA%/NovalStudio/agent`（推荐）还是书旁 `.agent`（不推荐，易被书包带走）。
