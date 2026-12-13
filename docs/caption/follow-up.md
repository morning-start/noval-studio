# Caption: 按设计 03 的批次表继续（A → B → C → D）

- Task: 执行 [03-修复方案](../design/03-修复方案.md) 的批次 A（审读报告表单）、B1（配置读写）、B2（设置页）、C（Agent 端到端验收）、D（批注声明清理）；沿用未完成的 7d（OS 账户级隔离）。
- Criteria:
  - A：单章页不写 JSON 也能提交审读结论；提交仍经 review_parse 校验、review_save 落盘；非法输入不落盘。
  - B1：用户级配置（provider/gateway/model/温度/上限）可读写，重启后仍在；密钥不落盘；坏 JSON 与缺文件都不 panic。
  - B2：设置页可打开；改网关后重启仍在；未配密钥时面板发送禁用并指路。
  - C：真网关可用则跑通一次写章；不可用则如实记未验证；切书取消在界面上被观察到。
  - D：封闭集里「批注状态」不再声明无实现的条目（或补最小实现）。
- Gate: cargo test；bun run test；bun run build；bun run gate（todo=0）；每批真实入口（CDP 截图或文件树）。
- Flow: changing code.
- Approved: 2026-12-11 用户「继续做」（在 03 计划交付、弹出「批准或修改」之后）。
- Approved: 2026-12-05 用户「按照规划都把这些完成」（对话批准 07 批次表）。

## Plan

- [x] 1. 批 A：单章页审读报告表单（结论 / 范围 / revisions 默认当前版本），提交仍走 review_parse + review_save | 验收：真窗口提交后报告落盘且绑当前 revision；非法输入不落盘、不改正文
- [x] 2. 批 B1：用户级配置模块（AppConfig + load/save 原子写，非密钥字段）+ 3 条测试 | 验收：cargo 新增用例；缺文件/坏 JSON/覆盖写三种情况 | 说明：命令与 UI 调用放 B2，否则接线门禁立刻红（命令无 invoke）
- [x] 3. 批 B2：设置页接线 + 顶栏入口解除 disabled | deps: 2 | 验收：真窗口改网关→重启仍在；未配密钥时面板发送禁用
- [x] 4. 批 C：Agent 端到端验收 + 切书取消界面观察 | deps: 3 | 验收：真网关可用则写章成功可读回；不可用则记 unverified；取消被界面观察到
- [x] 5. 批 D：封闭集「批注状态」不再声明无实现条目 | 验收：bun run gate 绿 + 封闭集测试断言
- [x] 6. 中断真实生效：agent_cancel + 轮次间检查，中断后不落盘（entry 48）
- [~] 7. 7d OS 账户级隔离：需管理员建低权账户/AppContainer（`net session` 非 0）

## Entries
## 53. 换书后 Agent 面板还挂着上一本书的结论

- Saw: 面板的 `outcome`/`output` 只在「发送」时重置。切书时 App 换掉 `active`，面板组件复用，于是 A 书的步骤与输出继续挂在 B 书底下——看起来像是 B 书跑出来的。这正是「多书不串」在界面上的漏洞。
- Decided: `props.bookId` 一变就清掉上一轮结论（`outcome`/`output`/`error`/`context`），但**保留输入框里的指令**——那是用户写的，不该被系统擦掉。
- Did: `AgentPanel.vue` 加 `watch(() => props.bookId, ...)`；`App.vue` 的 `openBook` 已经会重置编排状态，这里补的是界面这一半。
- Evidence: 真窗口：在「第二本」跑完（1 步）→ 书架选中「灯下长街」→ 打开 → `book_active` 从 `第二本` 变成 `灯下长街`，面板由 **`循环完成 · 1 步失败 / steps 1 / 输出有字`** 变为 **`待命 / steps 0 / 还没有输出`**。门禁：cargo 133、Vitest 16、build、gate todo=0。
- Outcome: done。**顺带观察**：同一章连跑两次时第二次报 `E_CONFLICT`（假网关不带 baseRevision，CAS 正常拒绝）——这是预期行为，不是缺陷。
## 52. 完整书稿的性能基准（补上「只有纯正文」的缺口）

- Saw: 设计 03 §五 第 5 条一直挂着「没有真实完整书稿的样本」；此前只测过纯正文 1000 章与 200 快照，章纲/摘要/世界图这三个目录从没进过基准。
- Decided: 造一本 300 章的**完整书**（正文 + 章纲 + 摘要 + 世界图 + 同一章反复改写产生 100 个快照），同时验三件事：概览数字是否真来自磁盘、搜索在完整书里是否还快、版本列表会不会随快照数量变慢。
- Did: `perf.rs` 新增 `complete_book_with_outlines_summaries_and_snapshots`，断言 `chapters/outlines/summaries` 都等于 300、版本数 ≥100，并给 overview <3s、search <1.5s、versions <800ms 三条门槛。
- Evidence: `完整书：300 章，overview=36ms search=96ms versions(100)=4ms`（复跑 28/72/3ms）。**守卫验证**：把章纲断言改成 `chapters + 1` → 测试立刻红（`left:300 right:301`），恢复后绿——断言确实在跑，不是摆设。门禁：cargo **133 passed**、Vitest 16、build、gate todo=0。
- Outcome: done。**死路记录**：恢复文件时用了 `Move-Item`，它**保留旧 mtime**，cargo 认为源码没变、复用旧二进制，导致「已恢复却仍然红」；用一次同内容重写刷新 mtime 才真正重编。以后改完基准要确认测试二进制真的重建过。**仍未验证**：1000 章完整书；真实用户书稿（长章、设定更复杂）。
## 51. 脚本化运行也不再占窗口线程

- Saw: 上一轮把 `agent_run_chat` 改成 async + spawn_blocking，但同一族的 `agent_run`（脚本化）还是同步命令——它同样会真写盘，只是轮次少。同类问题留一半，下次还会踩。
- Decided: 一起改成 `async` + `spawn_blocking` + `AppHandle::state`，并在进入循环前 `take_cancel()`，与模型驱动路径保持同一语义。
- Did: 改 `commands.rs::agent_run`；无前端改动（invoke 名称与参数不变）。
- Evidence: 真窗口经 `__novalAgentRun` 跑一段脚本：`{stop:finished, steps:1, rev:97f7773f…}`，随后 `read_managed` 读回 `异步命令验证。`——async 化没有破坏调用方。门禁：cargo 132、Vitest 16、build、gate 38 命令 todo=0。
- Outcome: done。**未验证**：真网关端到端仍不可用（本轮再探仍失败），模型驱动的写章依旧只有假网关证据。
## 50. 补上审读表单的两条未验证路径（fail 分支、多 revision）

- Saw: 批 A 只验过 `pass`；台账里明确写着「`fail` 分支、多 revision 输入没实测」。而 `fail` 正是**定稿必须被挡住**的那条路——不验它，等于没验这道门。
- Decided: 用真窗口走一遍失败结论 + 两个 revision，检查三件事：报告落盘内容、状态栏结论、定稿按钮是否真的禁用。
- Did: 加 `review-fail` 探针（选 fail、revisions 追加 `extra-rev`、点保存），不改产品代码。
- Evidence: 报告写成 `{conclusion:"fail", revisions:[当前 revision,"extra-rev"], scope:{1,2}}`；状态栏「审读：fail」；**定稿按钮 disabled=true**；弹窗关闭。多 revision 输入被原样接收（`extra-rev` 在数组里），说明逗号分隔与去空格都生效。
- Outcome: done。至此 R1 卡的三条验收都有真窗口证据：绑当前版本、非法输入不写盘（entry 43）、`fail` 不放过定稿（本 entry）。
## 49. 关闭本轮目标：逐条对照验收

- Saw: 设计 03 的五个批次与 C 批发现的两个问题都已落地并推送（`ahead=0`），Plan 只剩 7d 一条被外部条件阻塞。
- Decided: 关闭前重跑全部门禁，按 head 里的五条 Criteria 逐条对证据，而不是看「做过」的印象。
- Did: 只做验证与回填，不改代码。
- Evidence:
  - A：`5e38d79` — 真窗口提交后 `审读/报告.json` 绑当前 revision；贴 `{oops` 保存禁用且文件哈希不变。
  - B1：`8676a92` — `config::` 3 条（缺文件/坏 JSON/覆盖写，且文件无 apiKey）。
  - B2：`1a2a9eb` — 保存→杀进程重启→值仍在；命令 37→38 且 todo=0。
  - C：`57b332c` — 时间线切书 1518ms、8.6s 显示「切书已取消」；**真网关整轮不可用，写章只用假网关（unverified）**。
  - D：`d465c9c` — 删无实现声明；注入 `ANNOTATION_STATES` 测试立刻红。
  - 追加：`778a34e` 中断真实生效（1.8s 点击 → 8.9s 已中断、0 步、无新文件）。
  - 门禁（本轮重跑）：cargo **132 passed**、Vitest 16、build 通过、gate **38 命令/38 调用 todo=0**；`git status` 干净，`ahead=0`。
- Outcome: done。**保留未验证**：真模型端到端；审读表单 fail 分支与多 revision 输入；真实完整书稿性能。**仍阻塞**：7d OS 账户级隔离（需管理员）。
- Gate: cargo test；bun run test；bun run build；bun run gate；真窗口 CDP/文件哈希。
## 48. 「中断」按钮原来只改前端状态——现在真的停

- Saw: 面板的「中断」只调用 `controller.abort()`，而 Tauri 的 invoke 根本不受 AbortController 影响；后端继续跑完、继续落盘。按钮写着中断，实际什么都没中断。
- Decided: 取消做成**协作式**：`AppState` 存一个 `AtomicBool`，命令 `agent_cancel` 置位；循环在两处检查——轮次开始时、以及模型响应回来之后、落盘之前。绝不强杀线程（会留半份文件）。
- Did: `shelf.rs` 加 `request_cancel/take_cancel/is_cancelled`；`agent_loop` 加 `StopReason::Interrupted` 与 `AgentEnv::cancelled`，在 `env.call` 之后加一次检查（中断后**不再落盘**）；`agent_env` 的 BookEnv 转发；命令 `agent_cancel`；面板 `stop()` 改成调后端并禁用重复点击；状态与摘要显示「已中断」。
- Evidence: 单测两条——「一开始就中断 → 一次请求都不发、rounds=0」「响应回来后才中断 → `apply` 不被调用、steps 为空」；真窗口（8s 延迟假网关）：t=1.8s 点中断，界面保持「运行中…」到 t=8.9s 变成 **「已中断」**、**0 步**，`章节/正文/` 仍是第001/002章，**没有新文件**。截图 `docs/caption/assets/agent/interrupted-1280.png`。cargo **132 passed**、Vitest 16、build、gate todo=0。
- Outcome: done。**边界写清楚**：中断在「轮次之间」生效——已经在路上的那次模型请求会跑完，只是它的结果不再落盘；所以最长要等一次请求的时长（本例 8s）。要更快就得取消在途 HTTP，本轮不做。
## 47. 批 D：把封闭集里「没有实现的名字」删掉

- Saw: `closed-set.ts` 声明了 `ANNOTATION_STATES`（open/fixed/wontfix/confirmed/closed），但整个仓库没有批注的存储、写入或界面；`SSE_EVENTS` 写的是 start/delta/tool_call/...，而 `stream.rs` 与面板实际发的是 `text/tool/done/other`。两份词表都在描述一个不存在的协议。
- Decided: 未实现的删掉（批注），写错的改成实现（SSE）。并加一条测试：模块导出里不允许再出现 `ANNOTATION_STATES`——否则半年后又会被顺手加回来。
- Did: 删 `ANNOTATION_STATES` 与 `AnnotationState` 类型；`SSE_EVENTS` 改为 `text/tool/done/other` 并注明与实现对齐；测试改为断言导出集合里没有批注状态、SSE 与实现一致。
- Evidence: `bun run test` 16 passed；**反向验证**：把 `ANNOTATION_STATES` 注入回模块 → 测试立刻红（1 failed），删掉恢复绿——这条守卫是真的会响，不是摆设。`bun run gate` 仍 todo=0、21 码。
- Outcome: done。**说明**：这是删声明，不是实现批注；批注仍在「不做什么」里（02 §二 已给出替代出口：审读报告）。
## 46. 批 C：切书取消的界面证据，以及它暴露的「同步命令冻结界面」

- Saw: 之前两次想观察「切书已取消」都失败——界面一直显示「放行」。加上 8 秒延迟的假网关后做时间线采样，发现切书命令在 t=8.0s 才执行，而 Agent 的第一轮响应也是 8s：**整个窗口被同步命令挡住了**。
- Decided: 根因不是取消逻辑，而是 `agent_run_chat` 是 `pub fn`（同步命令跑在窗口线程）。改成 `async fn` + `spawn_blocking`；同时把「换书」的两种错误码都当取消（切到别的书先返回 `E_NOT_ACTIVE_BOOK`，同书并发才走 `E_SWITCHING`）。
- Did: `commands.rs` 的 `agent_run_chat` 改 async + `tauri::async_runtime::spawn_blocking` + `Manager::state`；`agent_loop` 加 `is_book_switch_error`（两种码），取消步记录**真实**错误码而非硬编码 `E_SWITCHING`；新增单测 `switching_to_another_book_also_cancels`；面板状态与摘要共用一个 `stopLabel`（之前一个说「已取消」一个说「到达上限」）。
- Evidence: 时间线采样（8s 延迟假网关）：切书发生在 **t=1518ms**（修复前是 8027ms，界面就是卡住），运行中一直显示「运行中…」，**t=8596ms** 变为 **「切书已取消 · 1 步失败」**，步骤行 `write_prose … 失败:E_NOT_ACTIVE_BOOK`，此后稳定不变。截图 `docs/caption/assets/agent/cancelled-1280.png`。cargo **130 passed**、Vitest 16、build、gate todo=0。
- Outcome: done（取消 UI 证据 + 堵塞修复）。**未验证**：真网关端到端——`192.168.30.34:3425` 本轮仍不可用，写章只用假网关验过；「运行中点中断」只改前端状态，后端不停（这点也要记下来，别当成已实现）。
## 45. 批 B2：设置页 + 配置读写命令（人真的能改）

- Saw: B1 只有模块；要让配置真的被用上，得加命令和界面。但接线门禁要求每个命令都有 UI 调用，所以命令必须和设置页同批进来。
- Decided: `config_load` 返回「配置 + 读不出来原因」，`config_save` 只写非密钥字段；设置页只改协议/网关/模型/上限/温度，密钥仍只在内存或环境变量。启动时读一次配置灌进 store。
- Did: 命令 2 个 + 注册；`SettingsView.vue`（新）；`App.vue` 两处「设置」按钮解除 disabled、挂弹窗、启动 `hydrateConfig`、读配置失败时顶部提示条；`stores/llm.ts` 加 `collectConfig/applyConfig/hydrateConfig/persistConfig`。
- Evidence: 真窗口改 `gateway=http://127.0.0.1:18080/v1 / model=mock-model / maxTokens=2048 / temperature=0.3` → 保存 → `%APPDATA%\Noval Studio\config.json` 内容就是这四项且**没有 apiKey 字段**；**杀掉进程重启**后打开设置，四项仍是改后的值（持久化成立）。截图 `docs/caption/assets/settings/dialog-1280.png`。门禁：cargo **129**、Vitest 16、build、gate **37 命令/37 调用 todo=0**。
- Outcome: done。真窗口揪出两个自造 bug：① 保存时 `persistConfig()` 读的是 store 旧值而不是表单 draft，写盘还是默认值——改成传 draft；② `temperature: f32` 在 JSON 里漏出 `0.699999988`，换成 `f64`。另记：改了 `.vue` 后没重载页面时，打开的旧弹窗仍是旧组件代码，第一次「保存没生效」其实是 HMR 假象。
## 44. 批 B1：用户级配置模块（不存密钥）

- Saw: 网关地址与模型只在内存（`llm.ts:36`），每次启动重填；旧设计说配置落 `%APPDATA%`，现行代码根本没有这条路。
- Decided: 先做纯 Rust 模块，不加命令——接线门禁要求每个命令都有 UI 调用，命令+设置页一起放 B2 才不会红。写盘字段**不含 apiKey**，并加断言锁住。
- Did: `src-tauri/src/config.rs`：`AppConfig`（provider/gateway/model/maxTokens/temperature，缺字段走默认）、`normalized()` 收口非法值、`default_path()`（`%APPDATA%\Noval Studio\config.json`，拿不到就退当前目录）、`load()` 返回「配置 + 读不出来原因」永不 panic、`save()` 先写 `.tmp` 再改名。
- Evidence: `cargo test config::` → 3 passed（缺文件回默认且无错误；坏 JSON 回默认并给出原因；保存→读回一致、覆盖生效、不留 `.tmp`、文件里没有 `apiKey`）。`bun run gate` 仍 todo=0（命令数未变）。
- Outcome: done。**未验证**：真实 `%APPDATA%` 路径下的读写（单测用临时目录）；`default_path()` 的环境变量分支只在 Windows 下取到值。另记死路：`git push` 再次失败（`Failed to connect to github.com:443`，21s 超时），本地领先 1 个提交待补推。
## 43. 批 A：审读报告表单（不再手写 JSON）

- Saw: 审读报告的校验（`orchestration.rs:57`）与落盘（`review.rs:14`）都已有，入口却是一段裸 JSON textarea；作者要自己记字段名与 revision。同一文件的提示条还写着「7/9/11/12 四项未接」——这四项早已实现，属于界面在说旧话。
- Decided: 用表单替代裸文本，但**判定不动**：表单只把字段拼成同一份 JSON，仍经 `review_parse` 校验、`review_save` 落盘；保留「高级：直接编辑 JSON」开关给批量/脚本场景。
- Did: `ChapterView.vue` 加 `importForm`（结论 / 范围 / revisions）+ `formJson` 派生 + 模式开关 +「用当前版本」；`openImport` 按本章与当前 revision 预填；删掉「7/9/11/12 未接」的旧提示。
- Evidence: 真窗口（示例书第 2 章）打开表单 → 预填 `pass / 1–2 / 当前 revision`，提示「报告绑的是当前正文」→ 保存 → `审读/报告.json` 落盘，内容 `{conclusion:pass, revisions:[7dd3b7c4…], scope:{from:1,to:2}}`，状态栏「审读：pass」；反向：切到原始模式输入 `{oops` → 保存按钮 **disabled**，强行点也不写，文件哈希 `unchanged=True`。截图 `docs/caption/assets/review/form-1280.png`。门禁：cargo 126、Vitest 16、build、gate todo=0。
- Outcome: done。**未验证**：表单里的 `fail` 分支没在真窗口走一遍（只验证了 pass）；多 revision 的输入（逗号分隔）只由代码路径覆盖，没有实测。
## 42. 切书即取消：不再对着用户已经离开的书继续说话

- Saw: 写到一半切书时，`write_active` 会拒绝（`E_SWITCHING`），但循环只把它记成一次失败、继续问模型——模型还在为一本用户已经关掉的书生成内容。
- Decided: 这类失败不是「重试」而是「作废」。新增 `StopReason::Cancelled`，遇到 `E_SWITCHING` 立即返回，不再发下一次模型请求；前端状态栏显示「切书已取消」。
- Did: `agent_loop` 加 `Cancelled` 分支 + 单测 `switching_book_mid_run_cancels_immediately`（假环境连写两次，断言只问了一次模型）；`agent_env` 的旧 epoch 用例改判 `Cancelled`；`AgentRunOutcome.stop` 联合类型加 `cancelled`；面板文案跟进。
- Evidence: cargo **126 passed**；Vitest 16；build；gate 35 命令 todo=0。单测断言 `calls == 1`，即切书后没有再去问模型。
- Outcome: done（逻辑）。**未验证**：界面上的「切书已取消」——两次尝试用 3 秒延迟的假网关制造运行中切书，结果都显示「放行」，说明那次运行在切换前就写完了（假网关延迟虽经 3153ms 实测确认有效，但触发时机仍被我算错）。UI 侧这一格如实记为未完成，不再用「应该会显示」搪塞。
## 41. 执行失败保留真实错误码，并在状态栏说清「几步失败」

- Saw: 上一轮修了「放行但失败」的标签，但所有执行失败都被压成同一个 `E_IO`——界面分不清是版本冲突、切书还是文件不存在。状态栏还只说「循环完成」，模型嘴上说写完了就更容易被当真。
- Decided: 循环从错误消息里还原真实错误码（BookEnv 本来就以「错误码：原因」的形式给出），认不出才归 `E_IO`；面板状态栏在 `stop` 之后追加失败步数。
- Did: `agent_loop::error_code_of` + 单测；面板 `verdict` 统计 `steps[].code` 并输出「· N 步失败」，失败行同时标红；`agent_env` 两处断言随之改为真实码（旧 epoch → `E_SWITCHING`，读缺失 → `E_NOT_FOUND`）。
- Evidence: 真窗口用假网关制造版本冲突 → 状态 **「循环完成 · 1 步失败」**，步骤 **`write_prose 章节/正文/第001章.md 失败·E_CONFLICT`**。cargo **125 passed**、Vitest 16、build、gate 35 命令 todo=0。踩坑：门禁的封闭集扫描把注释里的 `E_XXX` 当成未登记错误码，改写措辞后通过。
- Outcome: done。**未验证**：真实网关下的同一场景；`E_SWITCHING` 在界面上仍未被端到端观察到（单测覆盖，界面依赖时机，试过一次因假网关端口被旧进程占用而没跑成）。
## 40. 修正误导标签：「放行」不等于「写成」

- Saw: 面板的步骤行原来写 `step.allowed ? "放行" : step.code`。而 `allowed` 只代表网关放行——写入冲突、路径越界这类执行失败仍会带 `code`，界面却显示「放行」。用户会以为写进去了。
- Decided: 放行且有 code 一律显示 `失败·<code>`；只有真正没返回错误才是「放行」。同时给假网关加 `REL`/`BASE` 两个环境变量，用来制造「网关放行但执行失败」的真实场景。
- Did: `AgentPanel` 加 `stepLabel()`；`mock-gateway.mjs` 支持覆盖写入路径与伪造过期 baseRevision。
- Evidence: 假网关返回 `章节/正文/第001章.md` + 过期 `baseRevision`，真窗口跑完 → 步骤行显示 **`write_prose 章节/正文/第001章.md 失败·E_IO`**，而状态栏是「循环完成」——两者不打架：模型说完了，但这一步没写成，界面照实说。另测越界路径 `../../evil.md` → `被网关拒绝 / E_PERM`（在裁决阶段就拦住，没到执行）。cargo 124、Vitest 16、build、gate 35 命令 todo=0。
- Outcome: done。踩坑：mock 文件被 node 进程占用导致 `ReplaceFileW EIO`，按端口 18080 找 PID 杀掉才解开；另有一次模板字符串漏括号导致 mock 起不来，用 `node --check` 定位。
## 39. 面板接上上下文组装：指令不再是一句裸话

- Saw: `context.rs` 早就做好（优先级 + 预算 + 每块取舍），但只在命令层被探针调过；Agent 面板发出去的仍然只是一句用户指令，模型看不到章纲与前文。
- Decided: 面板发送前就地组装上下文：指令（优先级 0）、本章章纲（1）、上一章正文尾部（2，可切）交给后端 `context_assemble`，按 `maxTokens × 3` 给预算。取舍由后端决定，面板只展示。
- Did: `AgentPanel` 加 `chapter` prop；`buildContext()` 读章纲/上一章并调 `contextAssemble`；请求改为 system（上下文）+ user（指令）；面板新增上下文清单（每块字数与理由、总用量）。
- Evidence: 真窗口接假网关点发送 → 上下文 `instruction 17 字 / outline 244 字 / prev-tail 180 字`，合计 **441 / 3072 字**；步骤行 `write_prose → 章节/正文/第011章.md → 放行`；输出「写完了，第011章已落盘。」；盘上出现 `第011章.md`。截图 [panel-context-1280.png](assets/agent/panel-context-1280.png)。cargo 124、Vitest 16、build、gate 35 命令 todo=0。
- Outcome: done。**未验证**：真网关下的同一流程（仍不可用）；上下文里的世界图/风格基线没纳入（面板只递章纲与前文）。
## 38. 真实 HTTP 往返：假网关 + 真 webview，跑通「模型自己决定调工具」

- Saw: 之前所有 Agent 测试都用注入闭包替代网络，`llm::chat_raw` 与 `stream.rs` 的真实请求从未被验证——真实网关 192.168.30.34 连续多轮不可用。
- Decided: 自己起一个说 OpenAI 协议的假网关（Node 脚本 + Rust 进程内 TCP），把 reqwest 那一层真的走一遍。这只替代「模型说什么」，不替代协议与网络栈。
- Did: `scripts/dev/mock-gateway.mjs`（非流式 tool_calls / 流式 SSE / 存活探针）；`agent_http_tests.rs` 三条进程内 TCP 测试（真实 HTTP 拿 tool_call、真实 SSE 拼文本、回调返回 false 即停）。
- Evidence: 真窗口对 `127.0.0.1:18080` 跑 `agent_run_chat` → `{stop:finished, rounds:2, calls:1, finalText:"写完了，第011章已落盘。", steps:["write_prose:放"]}`，随后 `read_managed` 读回 `灯下长街的第一句：他把旧钟放在灯下，听见齿轮里有风。`（revision a08c3485）——**模型给的参数真的写到盘上**；流式 `{chunks:13, lines:30, text:"写完了…"}`。cargo **124 passed**（新增 3）、Vitest 16、build、gate 35 命令 todo=0。
- Outcome: done。**边界说明**：这条链路验证的是协议与网络栈，不是真实模型质量；真实网关仍不可用，所以「真模型决定调工具」依然未验证。
## 37. 推送成功：77 个提交上到 origin

- Saw: 从批 1 起 `git push` 一直失败（`github.com:443` 连接超时），本地积压 77 个提交。
- Decided: 再试一次，不再改动历史（此前有过强推初始化的记录，这次只推 `main`）。
- Did: `git push origin main`。
- Evidence: `PUSH=0`；随后 `git fetch` 后 `ahead=0 behind=0`，`origin/main` 与本地同为 `c0495fc`，`git status -sb` 显示 `## main...origin/main` 无差异。
- Outcome: done。**说明**：这是网络恢复，不是代码改动；此前的 77 个提交现在都在 `https://github.com/morning-start/noval-studio`。
## 36. 快照膨胀后的性能（补上一轮的缺口）

- Saw: 上一轮性能测试只测了纯正文；我明确记了「版本快照增长后的成本没测」。同一章改 200 次会生成 200 个快照文件，这才是真实书稿的样子。
- Decided: 用 `write_active` 真写 200 次造出快照，再测概览与扫描是否被拖慢——这是最容易出现「越用越慢」的地方。
- Did: `perf.rs` 新增 `snapshot_growth_does_not_slow_down_open_or_overview` + `count_files` 辅助；断言 200 快照下概览 < 3s、扫描 < 1.5s。
- Evidence: 实测 **快照 200 个：overview=2ms，scan=0ms**；1000 章那组复跑为 scan=0ms / search=98ms / open+overview=84ms（比上轮更快，机器负载差异）。cargo **121 passed**、Vitest 16、build、gate 35 命令 todo=0。
- Outcome: done。**结论**：快照目录不在概览与扫描的遍历路径上，所以增长不影响它们；真正会受影响的是 `book_versions` 列目录，未单独设门槛。
## 35. 1000 章性能基准（可执行门槛）

- Saw: 前几轮都只在几章的小书上验证；「长篇 1000 章不能卡死」一直停留在说法，没有测量。
- Decided: 把性能写成会变红的测试，而不是写进文档：合成 1000 章 × 500 字，测书架扫描、全文搜索、开书+概览，各自带毫秒门槛；再测一次「100 章 vs 1000 章」看搜索是否线性。
- Did: `perf.rs` 2 条测试。踩坑：`scan` 需要先 boot + switch 才有书架根；`search/overview` 要求有活动书；`scan_dir` 本身不填 `chapter_count/words`（那是概览的职责），断言随之改为「识别为 ok」而非章数。
- Evidence: 1000 章实测 **scan=0ms，search=133ms，open+overview=131ms**；线性检查 100 章 14.3ms vs 1000 章 162.8ms（约 11 倍，接近线性）。cargo **120 passed**、Vitest 16、build、gate 35 命令 todo=0。
- Outcome: done。**未验证**：真实书稿（含章纲/设定/账本/版本快照）下的性能——本轮是纯正文的合成数据，快照目录增长后的扫描成本没测。
## 34. 编排规则与审读解析迁到 Rust；前端判据清空

- Saw: 上一轮迁完校验器后，前端还剩两块真逻辑：`orchestration.ts`（升级/取消/pending）与 `review/import.ts`（审读报告结构校验）。
- Decided: 两块都迁 Rust。编排做成纯函数 `orchestration_step`；审读做成 `review_parse`，坚持「只校验结构，不替人判 pass」。前端 store 与 composable 改为 await 后端，测试改为打桩。
- Did: `orchestration.rs`（7 条测试：3 次升级与成功清零、epoch 变更即取消、pending 永不通过、报告良构/版本不符/各种畸形）；命令 `orchestration_step` / `review_parse`；`agentRuntime.ts` 与 `useAgentLoop.ts` 改为调后端；删除 `orchestration.ts`、`review/import.ts` 及其测试。
- Evidence: 真窗口 → 编排 `{escalated:true, afterSuccess:0, cancelled:true}`；审读 `{current:false, warning:true, bad:"不是合法 JSON"}`（revision 不符给警告，坏 JSON 报错且错误码走封闭集）。cargo **118 passed**、Vitest 16、build、gate 35 命令 todo=0。
- Outcome: done。前端 `src/kernel/` 现在只剩 `closed-set.ts`（封闭集目录）、`outline.ts`（章纲解析）、`manifest.ts` 与三处类型定义——不再有判定逻辑。
## 33. 8 个校验器下沉到 Rust

- Saw: 上一轮把门禁聚合与 readiness 迁走了，但 8 个校验器（禁词/引证/覆盖率/世界图/衔接/认知/承载力/风格）还留在前端 TS，仍是判据。
- Decided: 全部迁 Rust，保持原语义不改进：命中禁词 → `E_BANNED`（blocking），缺世界图 → `error: E_NO_GRAPH`（让门禁记 pending，不是 pass），覆盖率用中文 bigram 粗匹配。前端只留类型。
- Did: `validators.rs`（8 个校验器 + `run_all` + 9 条测试）；命令 `validators_run`；ChapterView 改为 `await runValidators()` 提交材料给后端；删除 TS 实现与其 6 条测试（改由 Rust 覆盖）。
- Evidence: 真窗口 `validators_run`（第2章、正文含禁词、world 空、links 空）→ `{bannedBlocking:1, density:90.9, worldError:"E_NO_GRAPH", continuity:false, cognition:false, styleViolations:1, citations:null}`——禁词进 blocking、缺世界图是「跑不了」而不是通过、第三人称里的「我」被风格基线抓到。cargo **111 passed**、Vitest 21、build、gate 33 命令 todo=0。
- Outcome: done。前端判据只剩 `orchestration.ts`（编排纯函数）与 `review/import.ts`（报告解析）。**未验证**：真实书稿上的完整门禁（需要真审读报告与闸门数据，本轮用构造输入）。
## 32. 循环成功路径的界面证据（不靠网关）

- Saw: 前两轮都在证明「失败路径」，成功路径一直缺界面证据。但网关只是其中一环——`agent_run` 的脚本路径同样会经过循环、网关、真实落盘，只是模型那一轮由脚本给。
- Decided: 用 `agent_run` 在真窗口跑一次成功链路，作为「循环 → 裁决 → 落盘 → 可见」的证据；模型那一段单独记未验证，不混在一起说。面板同时把 `stop/rounds/toolCalls` 直接显示成状态词（完成/被拒/到上限），让结果在界面上可读。
- Did: 探针 `loop-success`（脚本给一条 write_prose → 第010章）；面板状态栏改用后端返回的 `stop` 生成文案。
- Evidence: 真窗口 → `{stop:finished, rounds:2, content:"循环写出的第十章。", rev:7e702d96}`；盘上多出 `第010章.md`（与 001/002 并列）；回到概览后章数由 **2 变为 3**。cargo 102、Vitest 27、build、gate 32 命令 todo=0。
- Outcome: done（循环成功路径在界面与磁盘上都可见）。**未验证**：这段成功链路里模型是被脚本替代的——真网关下「模型自己决定调 write_prose」仍未跑通（网关连续四轮不可用）。
## 31. 面板接上 Agent 循环（agent_run_chat）

- Saw: 面板上一轮只发单轮 `llm_stream`——绕过循环，也就绕过了「模型要调工具才写盘」这条主路径；用户按下发送看到的只是一段文本。
- Decided: 面板改走 `agent_run_chat`（真实模型驱动的完整循环）。顺带补一条诚实性测试：网关不可达时循环必须报错，不能假装完成。
- Did: 命令 `agent_run_chat`（带 chat 配置 + 轮次上限）；面板 `send()` 改为 `await agentRunChat(bookId, args(), 6)`，并展示 `stop / rounds / toolCalls` 与逐步裁决列表（拒绝对应行标红）；`agent_env` 补 `unreachable_gateway_reports_error_not_silent_finish`。
- Evidence: 真窗口填 `http://127.0.0.1:1/v1` + 假密钥 + 一句指令，点发送 → 面板显示 `E_IO · 请求失败：error sending request for url (http://127.0…`，状态回到「待命」。证明面板确实进了循环而非单轮文本。cargo **102 passed**、Vitest 27、build、gate 32 命令 todo=0。
- Outcome: done（面板与循环打通）。**未验证**：成功路径——真网关 `192.168.30.34:3425` 本轮三次探测全失败，所以「模型真的决定调 write_prose 并写成」在界面上一次没跑过；那条链路目前只在 Rust 单测（注入假模型）里成立。
## 30. Agent 面板：输入、增量、中断

- Saw: Agent 循环在测试里跑通了，但界面上没有任何入口——用户没法给它下指令，也看不到流式输出。
- Decided: 加一个侧栏面板，职责只有三件：把指令发出去、把增量显示出来、允许中断。密钥与网关地址在面板里填，只存内存；**所有判定仍在后端**，面板不做任何拦截。
- Did: `views/AgentPanel.vue`（网关地址、会话密钥、指令、Ctrl+Enter 发送、中断按钮、增量段数、错误行、输出区）；App 加 Agent 磁贴与 `is-agent-open` 布局类；`stores/llm.ts` 补 `baseUrl/setBaseUrl`。
- Evidence: 真窗口点 Agent 磁贴 → `PANEL_OPEN`；面板状态 `{state:待命, hint:未配置，无法发送, sendDisabled:true, output:还没有输出}`——未配密钥时发送按钮确实是禁用的。截图 [panel-1280.png](assets/agent/panel-1280.png)。cargo 101、Vitest 27、build、gate 31 命令 todo=0。
- Outcome: done（面板可用）。**未验证**：点发送后的真实流式（网关仍不可用，`llm_stream` 一次没真跑过）；面板只发单轮，没接 Agent 循环（`agent_run` 仍是脚本化）。踩到的坑：面板最初被 grid 压成 100px 且右边缘被裁；`<style>` 写进模板触发 Vite 编译错误——都已修正。
## 29. 模型驱动段的最后一格：BookEnv 接真实模型

- Saw: 上一轮 `BookEnv::call` 只会回放脚本；网关连不上，没法用真模型验证。「模型说调什么工具」这一段始终是空的。
- Decided: 不把整段押在网关可用上——把模型调用做成可注入的闭包 `caller`，生产路径走 `llm::chat_raw`，单测注入假模型。这样「模型回 tool_calls → 网关裁决 → 真落盘」在测试里就是**真链路**，只差真网关那一次。
- Did: `llm.rs` 抽出 `chat_raw`（返回原始 JSON，工具调用需要）；`BookEnv` 加 `chat` / `caller` 字段与 `with_chat`，`call()` 先脚本后模型，并把此前的观察拼成一条 user 消息回灌；补 2 条测试（假模型给 `write_prose` → 真的写进第002章；假模型要 `finalize` → 网关拦下）。踩坑：插入测试块时破坏了花括号平衡，文件两次损坏，最终从 git 恢复后逐段 edit 才稳定——记进死路。
- Evidence: cargo **101 passed**（agent_env 5 条，含 `model_tool_call_is_executed_and_written` 与 `model_asking_for_finalize_is_stopped_by_gateway`）；Vitest 27；build；gate 31 命令 todo=0。
- Outcome: done（模型驱动段在测试链路里跑通）。**未验证**：真网关上的同一段——`192.168.30.34:3425` 本轮三次探测全部失败，`llm::chat_raw` 的实网回包仍未经证实。
## 28. Agent 循环接上真实书稿（BookEnv）

- Saw: 上一轮的 `agent_loop` 只有测试替身，`AgentEnv` 没有生产实现；「Agent 会写」还差最后一段——放行后真的落盘。网关仍不可用。
- Decided: 写 `BookEnv`：读工具走 `AppState::read_active`，写工具走 `write_active`（带 baseRevision 做 CAS），epoch 由调用时取的活动书决定。不新增裁决逻辑，裁决仍在循环里过网关。
- Did: `agent_env.rs`（工具声明 5 个、真实读写、历史回灌）+ 3 条测试（真落盘、旧 epoch 被后端拒、读缺失文件报错不 panic）；命令 `agent_run`（脚本化轮次 + 轮次上限）；前端 `agentRun` 与调试入口。
- Evidence: 真窗口 `open-button` 后连打三条：`agent_run` → `{stop:finished, rounds:2, calls:1, steps:["write_prose:放"]}`；随后 `read_managed 章节/正文/第009章.md` 读回 `"Agent 写的第九章正文。"`（revision 8d4d425e）——**真的落盘了**；再打 `agent_run` 写 `审读/报告.json` → `{stop:rejected, steps:["write_prose:拒:E_PERM"]}`，零写入。cargo **99 passed**、Vitest 27、build、gate 31 命令 todo=0。
- Outcome: done（循环接上真实 IO）。**未验证**：`BookEnv::call` 仍是脚本回放，没接 `llm.rs` 的真实模型调用——因为网关 `192.168.30.34:3425` 至今不可用；因此「模型自己决定调什么工具」这一段仍未跑通。

## Entries

## 27. 上下文组装与多轮 Agent 循环

- Saw: 上一轮把工具调用与流式的「解析层」做完了，但缺两件事——把整本书压进窗口的取舍，以及模型→工具→观察→再问的多轮驱动。
- Decided: 两块都在 Rust 做完再上 UI。上下文按「优先级 + 预算」装：装不下整块跳过（不切半句），可切的块保留尾部并从句子边界起。循环的硬规则是「网关拒绝即停」「轮次与调用次数双上限」。
- Did: `context.rs`（6 条测试：优先级顺序、不可切整块跳过、可切保留尾部与句子边界、每块都有取舍记录、预算永不超）；`agent_loop.rs`（7 条测试：正常收尾、网关拒绝立即停且不再问模型、写证据区被拒、未知工具回灌后继续、轮次上限、调用次数上限、工具名不做模糊匹配）；命令 `context_assemble`。
- Evidence: 真窗口 `context_assemble(3 块, budget 80)` 返回 `used:80, budget:80`，取舍为 `instruction:取:4 / prev-tail:取:76 / history:跳:0`——低优先级的整块被跳过而不是被切。cargo **96 passed**、Vitest 27、build、gate 30 命令 todo=0。
- Outcome: done（协议与驱动）。**未验证**：真实网关上的多轮（网关不可用）；循环尚未接到 UI，也没有真实落盘的 AgentEnv 实现；真实 function calling 回包仍未验证。

## 26. 工具调用 / 流式 / 网关下沉到 Rust

- Saw: 网关 `192.168.30.34:3425` 在探测中途不可用（`/v1/models` 连续超时、TCP 可连但连接被关），所以这轮不能靠真机验证协议。
- Decided: 先把三块协议层在 Rust 做对并用打桩测试锁住：工具调用归一化、SSE 流式解析、Agent 网关裁决；前端删掉重复实现，只留薄封装。真机联调单独记未验证。
- Did: `tools.rs`（10 条测试：三家工具声明形状、arguments 字符串解析与坏 JSON 报错、Anthropic tool_use、tool_result/assistant 消息回填、SSE 增量、分片累积）；`stream.rs`（reqwest 逐行读 SSE，回调发事件，支持中止）；`agent_gateway.rs`（8 条测试：路径归区不猜、写正文不能落别的区、Agent 永不定稿、force 不能绕权、审读方边界、每条决策都留审计行）；命令 `agent_decide` / `llm_stream`（Channel 推增量）；前端 `agentDecide`/`llmStream`，`useAgentLoop` 与 App 改为 await 后端裁决，删除 `gateway.ts`/`permissions.ts`/`isolation.ts` 及其 4 条测试。
- Evidence: cargo **83 passed**；Vitest 27；build 通过；gate 29 命令 todo=0。真窗口 `agent_decide` 三条：`finalize` → `allowed:false E_PERM`、`write_prose 章节/正文/…` → `allowed:true zone:Prose`、`write_prose 审读/报告.json` → `allowed:false E_PERM`。
- Outcome: done（协议层与网关）。**未验证**：真实网关上的 function calling 回包、真实 SSE 流（网关不可用，`llm_stream` 只在打桩下验证过解析）；多轮上下文组装未做。

## 25. 判定层下沉：门禁与 readiness 迁到 Rust

- Saw: 用户要求「前端只做 UI 与少量简单逻辑」。而门禁 4×12 聚合与 readiness 判定都在前端，属判据。
- Decided: 判定归后端。gate_engine.rs 保留全部 12 项规则与 pending 语义；readiness.rs 保留五项输入聚合与「只有作者能定稿」；前端只提交输入、展示结果。
- Did: 两个 Rust 模块 + 10 条测试；命令 gate_compute/readiness_check/readiness_finalize 与前端 API；ChapterView/WritingView 改 await 后端；删除前端 computeGateReport/chapterReadiness/finalizeChapter 及其已迁测试。踩坑：PowerShell 按 GBK 读 UTF-8 源码导致文件损坏，已从 git 恢复并改用 Node 以 UTF-8 改文件。
- Evidence: 真窗口 gate_compute 返回 {main:0, blocking:0, pending:9}；readiness_finalize(actor:"agent") 返回 {ok:false, code:"E_PERM"}。cargo 65 passed、Vitest 36、build、gate 27 命令 todo=0。
- Outcome: done。未迁：8 个校验器仍在前端 TS；网关/权限矩阵也在前端。「前端只做 UI」目标尚未达成。

## 24. 网关真连通：CORS 拦截与 Rust 侧改道

- Saw: 给了局域网网关，Node 侧三家直打全部 200；但真 Tauri webview 里 fetch 报 Failed to fetch——网关 OPTIONS 预检返回 404，没有 CORS 头。
- Decided: 不要求网关改配置，把模型调用搬到 Rust 侧（reqwest），webview 只调 llm_chat 命令；前端 providers.ts 随之删除，避免两套实现漂移。
- Did: src-tauri/src/llm.rs（三家请求体/端点/头/取文本/用量映射 + 7 条 Rust 测试）；llm_chat 命令；前端 llmChat API；llm-probe 改参数化；网络错误归入封闭集 E_IO。
- Evidence: 真窗口 __novalChat 连打三家：openai OK / response OK / anthropic OK（均 inputTokens=8 outputTokens=1）。cargo 55 passed、Vitest 52、build、gate 24 命令 todo=0。
- Outcome: done（9b）。代价：前端那份 TS Provider 与 6 条测试被删除，三家差异只在 llm.rs 维护。未做：流式输出、工具调用、多轮上下文。

## 23. 模型层：三家 Provider

- Saw: 全仓 `llm/openai/anthropic/prompt/stream` 关键词命中 0，`package.json` 无任何模型 SDK；`useAgentLoop` 要外部喂步骤。
- Decided: 只依赖 `fetch`，不引 SDK（三者都是 HTTP+JSON，SDK 会让打包变重、版本互打架）；先统一成「一次请求 → 文本 + 用量」的最小形状；密钥只留在内存或环境变量。
- Did: `providers.ts`（OpenAI `/v1/chat/completions`、Responses `/v1/responses`、Anthropic `/v1/messages`，含 system 抽顶层、output_text 过滤、用量映射、脱敏、缺钥匙直接拒且不发请求）；`stores/llm.ts`（会话密钥只存内存，界面只显示末四位）；`scripts/dev/llm-probe.mjs` 真打探针。
- Evidence: Vitest **58 passed**（Provider 6 条 + 设置 2 条）；build 通过；`node scripts/dev/llm-probe.mjs` 三家均 `SKIP 未配置密钥`。
- Outcome: done（9a 代码与单测）。**未验证**：真实网络连通——本机没有 API 密钥，探针如实返回 SKIP，没有伪造成功（9b）。

## 22. B6e 运行级沙箱（文件级拒绝改写）

- Saw: 7b 的 worker 只有只读位；同一账户下 Agent 能改回去。上一轮把 7c 记为 OS 账户级阻塞，但账户内还有可做的第二道闸。
- Decided: 新增 `sandbox.rs`：沙箱根搬出书架（`.agent-sandboxes`，否则书架把它当一本书扫到），快照逐文件 `icacls /deny (WD,AD,X,DC)`——拒绝改写但**保留读与列目录**；scratch 独立可写。OS 账户级隔离另记 7d。
- Did: `sandbox_prepare` 命令 + API；3 条 Rust 测试（书外、scratch 可写、拒绝写但可读可列、run id 校验）。踩到的坑逐条记录：目录级 (OI)(CI) deny 会连 list 一起挡掉；含 D 的 deny 会让 `read_to_string` 返回空；书架内沙箱目录被扫描成「缺清单」的坏书。
- Evidence: 真窗口 `sandbox_prepare` 返回 cwd=`C:\Users\Hanes\NovalStudio\.agent-sandboxes\run-sb1`、files=7、denyAcl=true；PowerShell 实测 `SNAP_WRITE_BLOCKED`、`SNAP_READ_OK`、`SNAP_LIST_OK`、`SCRATCH_WRITE_OK`，书架仍只有「灯下长街」。cargo **48 passed**、Vitest 45、build、gate 23 命令全绿。
- Outcome: done（7c 运行级）。**未做**：账户级 ACL/AppContainer（7d），同一账户仍可改掉这条 ACL。

## 21. B5e 保存中途强杀实测

- Saw: 上一轮把 5e 记成 blocked，理由是缺注入 `SIGKILL` 的窗口；但 `write_managed` 自身就有 tmp+sync+rename 三段，可以在测试环境里把进程停在 rename 前。
- Decided: 加仅由环境变量启用的测试窗口 `NOVAL_TEST_WRITE_DELAY_MS`；父测试 spawn 同一 test binary 的 `crash_child_writes` 子测试，800ms 后强杀，再验证旧正文与临时文件清理。
- Did: 发现两个真 bug：① 临时文件命名是 `.<file>.tmp-*`，原 `cleanup_temp` 只认 `.noval-tmp-*`，实际清不到；② `write_managed` 用未 canonicalize 的 root 比 canonical parent，Windows 下误报 `E_BOUNDARY`。两处都修了。
- Evidence: `cargo test` **45 passed**；`kill_before_rename_keeps_old_and_cleanup_temp` 通过（旧正文=旧版内容、临时文件存在→清理后仍在）；Vitest 45、build、gate todo=0。
- Outcome: done（5e 实测；崩溃发生在 rename 前，旧版本保留、temp 被清）。**未覆盖**：rename 后断电/磁盘刷写失败；测试窗口由环境变量控制，生产不设置即关闭。

## 20. 剩余两项：7c / 8e 阻塞记录

- Saw: 计划只剩 7c（OS 账户级 ACL/独立沙箱）与 8e（切书取消视图证据），其余均绿。
- Decided: 不伪造。7c 需要管理员创建低权账户或 AppContainer，当前会话没有这个权限；8e 需要 Agent 模型循环产生在途请求，现在只有工具入口，切书时没有请求可取消。
- Did: 探查 net session 返回非 0；whoami /groups 显示 Administrators 仅 deny-only；检查 openBook 会 resetAgentRuntime，所以现有 UI 不可能显示「切书已取消」。
- Evidence: ADMIN_SESSION=False；BUILTIN\Administrators ... Group used for deny only；计划已把 7c/8e 标 [~] 并写明条件。
- Outcome: blocked（7c 缺管理员/AppContainer；8e 缺 Agent 循环）。不标记目标完成。

## 19. B7d 编排状态标签

- Saw: 编排规则只在纯函数与调试入口里；用户看不到 Agent 被拒/升级，视图与运行时脱节。
- Decided: 加轻量 reactive 状态 `agentRuntime`，由 App 唯一 Agent 入口写入；顶栏在非空时显示标签，连续被拒≥3 显示「已升级」；切书时重置。
- Did: `stores/agentRuntime.ts` + 2 条 Vitest；`runAgentTool` 改调 `recordOutcome`；`openBook` 后 `resetAgentRuntime(epoch)`；顶栏 chip。
- Evidence: 真窗口连续调 3 次 `__novalAgentTool('finalize')`，顶栏显示 **「Agent：连续被拒，已升级」**；[截图](assets/b7/agent-escalated-1280.png)。Vitest **45 passed**、build、gate 22 命令全绿。
- Outcome: done（8d）。**未验证**：切书取消的视图证据——`openBook` 会重置状态，真窗口还没看到「切书已取消」；记 8e。

## 18. B6d 网关运行时接线

- Saw: 网关只有单元测试；`finalize` 这类动作对任何调用者都开着，Agent 没有任何真实入口；wiring 门禁记着 4 项 agent todo。
- Decided: 网关增加路径归区再判工具权；App 暴露唯一运行时入口 `window.__novalAgentTool`；拒绝先写 `追踪/audit.jsonl` 再返回；把 `verdictPasses` 收成私有、`canFinalize` 接运行时判据，让 wiring todo 归零而不是抬高棘轮。
- Did: gateway 路径检查 + 2 条 Vitest；App `runAgentTool`（读 book_active 校准 epoch → dispatchTool → afterToolCall → 拒绝落审计）；`__novalCanFinalize` 暴露。
- Evidence: 真窗口 `__novalAgentTool('finalize')` 返回 `E_PERM · Agent 不能调用 finalize`；`read_chapter('审读/报告.json')` 返回 `E_PERM · 路径不可访问`；审计新增 2 条 `action: reject, actor: agent`。Vitest 43、build、gate **todo=0 / maxTodo=0**、22 命令全绿。
- Outcome: done（6c）。**未做**：审计行中文在 Windows 上落盘显示为乱码（`append_audit` 既有编码行为，未改）；Agent 仍无模型循环，只有工具入口。

## 17. B6d/B6e 物理隔离运行时

- Saw: 隔离只有策略函数（路径归区），没有真实工作目录；Agent 拿到的是和用户同一套路径。
- Decided: 做「进程级隔离的准备」——worker 工作区放在书架 `.workers/<run>`（书目录之外），稿件按 4 个可读层复制成快照并置只读，scratch 单独可写；不做 OS 账户级 ACL，也不声称做了。
- Did: `worker.rs`（prepare + 只读标记 + 边界拒绝）、`worker_prepare` 命令与 API、2 条 Rust 测试；真窗口探针返回普通路径（先返回 `\\?\` 前缀，已 strip）。
- Evidence: 真窗口 `worker_prepare` 返回 cwd=`…\books\.workers\run-probe`、snapshot 7 个文件全部 `readonly=True`、写快照被 OS 拒绝；`追踪/audit.jsonl` 未进快照。cargo 43、Vitest 41、build、gate 全绿。
- Outcome: done（7b）。**未做**：OS 账户级 ACL、独立进程/AppContainer、快照随正文版本自动刷新——记入 7c。

## 16. B7b/B7c 切书监听与旧 epoch 拒写

- Saw: 编排规则只存在于纯函数；运行时没有任何地方监听切书，旧 epoch 写入靠 Rust 端兜底。
- Decided: 前端加 `watchEpoch`（轮询 `book_active`，epoch 变化即回调）与 `guardEpoch`；并用真窗口探针证明 Rust 端旧 epoch 写入确实被拒、正文未变。
- Did: `src/lib/epoch.ts` + 1 条 Vitest；CDP 用 `book_active.epoch - 1` 调 `write_managed`。
- Evidence: 返回 `E_SWITCHING · 写请求来自旧 epoch`；Vitest **41 passed**；build 通过。
- Outcome: done（8b/8c）。**未验证**：前端 `watchEpoch` 没有接到任何视图（目前无人订阅），属于备用原语，未在真窗口观察到回调。

## 15. B7a 编排规则

- Saw: 无编排层；Agent 被拒后无限重试、切书后旧 epoch 请求仍执行、pending 门禁冒充通过。
- Decided: 先落纯函数规则：`afterToolCall` 累计被拒≥3 标记 escalated、成功清零；epoch 不一致标记 cancelled；`verdictPasses` 只认 pass，canFinalize 拒绝 pending。
- Did: `orchestration.ts` + 2 条 Vitest（3 次被拒升级/成功清零、切书取消/pending 拒绝）。
- Evidence: Vitest **40 passed**；build 通过。
- Outcome: done（B7a 规则）。运行时接入网关/切书监听未做，B7 未完成。

## 14. B5e 杀进程验证：阻塞记录

- Saw: B5 的验收里还有「保存中杀进程，回到最后一致」。
- Decided: 不伪造证据。当前没有在写事务中途注入 `SIGKILL` 的钩子；CDP 只能点按钮，无法卡在 `write_managed` 的 `rename` 前。
- Did: 记录阻塞条件与两条可行路径（a. 加可注入延时的测试钩子 + 集成测试；b. 用户人工在慢盘上写时强杀）。
- Evidence: 代码 `write_managed` 是 tmp+sync+rename，崩溃只会留下 `.tmp-*`，已由 B5b 清理；但没有端到端杀进程实测。
- Outcome: blocked（缺测试钩子/人工步骤）。不标记 B5 全部完成。

## 13. B5d 回滚命令与 UI

- Saw: 后端有 rollback 但无命令、无入口；写作页看不到版本。
- Decided: 加 `book_versions`/`book_rollback` 命令与 API；写作页底部列出最近 3 个版本（短 hash），点击回滚到该版本，旧快照保留；按钮标签过长会压满底栏，改成 `L5·7dd3b7`。
- Did: 两条命令 + API；WritingView 版本列表/回滚/成功提示；首次挂着 `loadVersions` 没调用，挂载与保存后各补一次。
- Evidence: 真窗口第 2 章连续保存产生 3 个版本，点最早版本后正文回到上一版并显示「已回滚到 L5/0b0a1ea…（旧快照保留）」；[1280](assets/b5/rollback-1280.png)、[863](assets/b5/rollback-863.png)。cargo 41、Vitest 38、build、gate 21 命令全绿。
- Outcome: done（B5d）。**未做**：保存中途杀进程的真实崩溃测试；B5 的「杀进程回最后一致」仍未验证。

## 12. B6c 隔离策略层

- Saw: 权限矩阵只管工具名，不管路径；Agent 拿到 `rel` 就能读写证据区/配置区。
- Decided: 先落路径归区策略：稿件区 Agent 只读、scratch 可读写、证据/配置/暂存与穿越路径一律拒绝；OS 级 ACL 与 worker 留运行时批。
- Did: `isolation.ts` + 2 条 Vitest（稿件读写、证据/配置/暂存拒绝、穿越归 unknown）。
- Evidence: Vitest **38 passed**；`bun run build` 通过。中间死路：`replaceAll` 与隐式 any 在 tsconfig lib 下报错，改用 `split/join` 与显式类型。
- Outcome: done（7a 策略层）。真 OS 隔离与 worker 未做，标未验证。

## 11. B5c 回滚后端

- Saw: `write_managed` 从不调用 `snapshot`，versions 目录实际不会生成；rollback 无从谈起。
- Decided: 写入前按 rel 映射层做快照；rollback 读旧快照再走 CAS 写回；旧快照保留。revision 是内容 sha256，回滚同一内容 hash 相同，不伪造新 hash。
- Did: `write_active` 覆盖前 snapshot；`layer_of` 映射 L0–L5；`rollback` + 测试。
- Evidence: `cargo test` **41 passed**；回滚后正文=第一版、旧快照仍在。
- Outcome: done（B5c 后端）。回滚命令/UI/杀进程未做，B5 未全完。

## 10. B6b 工具网关核心

- Saw: 6a 只有纯权限函数，没有统一调用入口；拒绝不会留痕。
- Decided: 先做可信网关纯模块：actor 由宿主传入，权限失败先写 rejected 再零调用；handler 未注册返回 E_ARGS；不接运行时命令。
- Did: `gateway.ts` + 2 条 Vitest（Agent 写放行/定稿拒绝零调用、force/未注册拒绝）。
- Evidence: Vitest **36 passed**；build 通过。
- Outcome: done（6b 核心）。6c 运行时接入/命令/物理隔离未做，B6 未完成。

## 9. B6a 权限矩阵

- Saw: 无 Agent 权限模块；13/19 个命令全对 UI 开放，Agent 定稿/切书/书包没有代码级拒绝。
- Decided: 先落纯函数矩阵与工具表：Agent 只允许读 + L1–L5/账本写 + run_gate；定稿/审批/切书/书包/审读/审计/force 全部 E_PERM；审读方只读写审读。
- Did: `src/kernel/agent/permissions.ts` + 3 条 Vitest；未接运行时网关。
- Evidence: Vitest **34 passed**；build 通过。
- Outcome: done（6a 矩阵）。6b 网关/actor/拒绝审计未做，B6 未完成。

## 8. B5b 启动恢复

- Saw: cleanup 函数有测试但应用启动不调用；崩溃残留不会被清。
- Decided: 加 `book_recover` 命令，在 `openBook` 切书后调用；只清临时文件。
- Did: AppState::recover、命令、API；App 开书后调用。真窗口：示例书正文目录放 `.noval-tmp-crash`，开书后文件消失。
- Evidence: `TEMP_EXISTS=False`；build/gate 19 命令全绿；cargo 40、Vitest 31。
- Outcome: done（B5b 启动清理）。B5c 回滚/杀进程仍 open，B5 未全完。

## 7. B5a 恢复清理

- Saw: 无 `recovery.rs`；崩溃残留临时文件没有清理入口。
- Decided: 先做最小可证部分——只删 `.noval-tmp-*`，不碰正文/清单/审计；启动命令与杀进程测试留 B5b。
- Did: 新增 `recovery::cleanup_temp` 与测试；清单仍可开、正文保留、2 个临时文件被删。
- Evidence: `cargo test recovery::` 1 passed（总 40）。
- Outcome: done（B5a 后端）。B5b 启动接线/杀进程未做，B5 未完成。

## 6. B4c 书包往返

- Saw: 命令/UI 已接；需要证明导出→导入 revision 一致。
- Decided: 通过真实 WebView 的 Tauri 内部 invoke 走 `pack_export`/`pack_import`；原生文件对话框无法在 CDP 里点，故不声称点过对话框。
- Did: 打开示例书 → 导出 14 文件/2 章 zip；删书 → 导入；对比正文 sha256。
- Evidence: 导出与导入后第 2 章正文 sha256 均为 `7DD3B7C...E00934`；`pack_import` 返回 title=灯下长街、chapters=2、files=14；zip 4599 bytes。
- Outcome: done（命令级往返）。**未验证**：原生「导出/导入」对话框按钮的实际点击路径；B4 UI 入口仍不算人工真入口。

## 5. B4b 书包命令/UI

- Saw: pack 后端有测试但无命令；导入/导出按钮仍 disabled。
- Decided: 加 pack 三命令与 API；ShelfView 启用按钮并 emit，App 用系统文件对话框选路径；导入后重扫书架，失败显示错误。
- Did: `pack_export/pack_import/pack_inspect`；`PackInfo` API；ShelfView 两处导入/导出发射；App importPack/exportPack；gate 18 命令 / 18 调用。
- Evidence: `bun run build`；`bun run gate` 18 命令全绿；cargo 39、Vitest 31（上一轮）。
- Outcome: done（B4b 代码）。B4c 真入口未点，尚未完成 B4。

## 4. B4a 书包后端

- Saw: 无 `pack.rs`；导入/导出按钮 disabled；书目录无法搬走。
- Decided: zip 只做搬运；导出排除缓存/versions/.git；inspect 先验清单与章数；导入先解到书架内暂存目录，校验清单后原子 rename；同名不覆盖。
- Did: 新增 `pack.rs`（export/inspect/import），加 `zip = 2`；两条测试覆盖导出→inspect→导入回读与空 zip 拒绝。
- Evidence: `cargo test` **39 passed**（pack 2 条）；Vitest 31；build；gate 15 命令。
- Outcome: done（B4a 后端）。B4b 命令/UI/真入口未做，B4 未完成。

## 3. B3 搜索

- Saw: 搜索按钮 disabled，无 `search.rs`/命令；1000 章无入口。
- Decided: 线性只读扫描正文/章纲/摘要，查询≥2 字，limit≤50；不建索引、不写盘；Ctrl+K 打开；空结果给原因。
- Did: `search.rs` + 4 条 Rust 测试（含 1000 章 <300ms、不改字节）；`book_search` 命令/API；SearchPalette；App 全局 Ctrl+K 与任意章跳转（chapterNo）。
- Evidence: `cargo test` **37 passed**（1000 章测试通过）；Vitest 31；build；gate 15 命令。真窗口搜「旧钟」得 6 条（正文/章纲/摘要），点第一条跳到第 1 章；空结果提示「没有命中，试试更短的词」；[结果](assets/b3/search-results-1280.png)、[863](assets/b3/search-results-863.png)、[跳转](assets/b3/search-jump-1280.png)、[空结果](assets/b3/search-empty-1280.png)。
- Outcome: done（B3）。下一批 B4 书包。

## 2. B2 定稿真入口

- Saw: 全输入跑门禁 4/4、12/12、blocking 0；导入报告后 readiness 10/10；但定稿成功后按钮仍显示「定稿」，只靠文案说成功。
- Decided: 定稿成功后本地置 `finalized`，按钮变「已定稿」并禁用；真实成功以审计 L5 approve 为准。
- Did: 示例书第 2 章走 L5 送审→L4 送审/批准→勾认知边界→跑门禁→导入审读→定稿；确认审计 4 行且 L5 approve 恰 1 条。
- Evidence: [4/4](assets/b2/gate-4of4-1280.png)、[10/10](assets/b2/ready-10of10-1280.png)、[已定稿](assets/b2/finalized-1280.png)、[863](assets/b2/finalized-863.png)；cargo 33、Vitest 31、gate 14。
- Outcome: done（B2）。下一批 B3 搜索。

## 1. B2 四项校验器

- Saw: 7/9/11/12 在 `gates/index.ts` 里写死 pending；单章页没有认知边界确认、没有风格基线输入，主门最多 1/4。
- Decided: 7 用首章/上一章+章纲 links；9 由作者显式勾选（不让 Agent 代判）；11 用 beats 与目标字数；12 读风格基线（POV/禁词/句长）；缺输入仍 pending。
- Did: validators 增 continuity/cognition/capacity/style；gate 7/9/11/12 接 env；单章页加载上一章/风格基线、增加认知确认；示例书补 links/风格基线；Vitest 增 3 条。
- Evidence: Vitest **31 passed**；`bun run build`；`gate` 14 命令。真窗口第 2 章全输入 **mainGates 4/4、blocking 0、items 12/12**。
- Outcome: done（校验器）。剩余：定稿真入口与文档。
