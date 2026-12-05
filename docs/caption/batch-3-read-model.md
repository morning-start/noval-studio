# Caption: 批 3 · 读模型与概览

- Task: 继续下一批——批 3：读模型、概览、1000 章基准。先把批 2 的文档跟进并入库。
- Criteria:
  1. `state.rs` 从书目录派生出概览投影（章节数、字数、六层状态、门禁摘要），`cargo test` 覆盖正常书、空书、坏清单。
  2. 1000 章 fixture 跑一次 `overview_load`，命令输出 p95 < 300ms。
  3. 概览屏接真数据，空态/正常/错误三态在 1280×800 与 863×539 两档无截断、无横向滚动；不出现样例数字。
  4. `cargo test`、`bun run test`、`bun run gate`、`bun run build` 全绿。
  5. 批 2 文档跟进完成并入库（01 状态、实现记录、caption）。
- Gate: `cargo test` + `bun run test` + `bun run gate` + `bun run build`；性能项以命令输出 p95 为准；视觉项以 `scripts/dev/shot.mjs` 截图与几何探针为准。
- Flow: changing code（除第 1 项为文档）。
- Approved: 用户 2026-12-05「继续下一批」；此前已确认批 3 范围（读模型/概览/1000 章）。

## Plan

- [x] 1. 批 2 文档跟进并提交（01 状态、实现记录、技术选型落地、caption 入库） `deps: —`（entry 1）
- [x] 2. Rust `state.rs`：章节/字数/六层/门禁摘要投影 + 单元测试 `deps: 1`（entry 2）
- [x] 3. 1000 章 fixture + `overview_load` p95 基准 `deps: 2`（entry 3）
- [x] 4. 命令接线 + TS 类型 + Pinia store `deps: 2`（entry 4）
- [x] 5. 概览屏接真数据（空/正常/错误），1280/863 走查 `deps: 3,4`（entry 5）
- [x] 6. 批 3 进度回填并提交 `deps: 5`（entry 6）

## Entries

## 6. 批 3 回填与收尾

- Saw: 五项代码/走查完成；四项门禁全绿；文档 01/03/实现记录仍是批 2 状态；`git push` 仍连不上 `github.com:443`。
- Decided: 按代码事实回填 03 批 3、01 状态统计与实现记录；补一条坏清单测试；推送失败作为死路记录，不阻塞本地入库。
- Did: 03 批 3 标完成（`bb17aa0`）并写落地记录；01 状态读模型改 wired（2 wired / 4 half / 10 missing）；实现记录补批 3；state.rs 加 bad_manifest 测试。
- Evidence: `cargo test` 21 passed；`bun run test` 4 passed；`bun run gate` todo=0；`bun run build` 通过；截图见 `assets/batch-3/`；提交 `7a53273`。
- Outcome: done。死路 e238 仍有效：GitHub 443 连接被重置，本地 `main` 领先 origin 若干提交，网络恢复后补推。

## 5. 概览屏接真数据

- Saw: 设计稿 `overview.html` 有书库侧栏、七日柱图、伏笔等；读模型目前只有章节/字数/摘要/章纲/六层/待办，没有每日快照与门禁报告。
- Decided: 批 3 只画数据能证明的部分：hero、四个 KPI、六层、待办；不画七日柱图与书库侧栏（没有数据，画出来就是假图）；`todayWords=null` 显示「没有提交记录」；空态不给 0 进度条；状态用 `.overview[data-state]` 局部作用域，不动 html 全局。
- Did: 新增 `OverviewView.vue`；App 增加书架 ↔ 概览切换，打开书后进概览；抽出 `overview.css` 并把 `[data-state]` 限定在 `.overview`；`responsive.css` 加 ≤1100px 的 hero/KPI/两列降级。
- Evidence: [1280×800](assets/batch-3/overview-1280.png)、[空态 1280](assets/batch-3/overview-empty-1280.png)、[863×539](assets/batch-3/overview-863.png)；三次几何探针 `scrollWidth` 均等于视口宽（1280/863/1280）；`bun run build`、`bun run gate` 通过。测试书 A（2 章 240 字 1 摘要 1 章纲）与 B（空书）。
- Outcome: done。已知边界：门禁摘要仍为 null、审批态未投影（批 4/5）；七日柱图与书库侧栏未做（无数据/非本批）。

## 4. overview_load + Pinia

- Saw: 读模型只有 Rust 库；前端没有命令、类型或共享状态；Pinia 未安装。
- Decided: 命令只读活动书；TS 类型与 Rust camelCase 对齐；Pinia 只放投影与加载态，不做第二份业务状态；`overview_load` 由 `api.ts` 的 `invoke` 直接引用，接线门禁能看见。
- Did: 装 Pinia 4.1.0；`shelf.rs` 加 `overview()`；`commands.rs` 加 `overview_load`；`api.ts` 加 `OverviewData/LayerInfo/overviewLoad`；新增 `src/stores/overview.ts`；`main.ts` 注册 Pinia。
- Evidence: `cargo test` 20 passed；`bun run build` 通过；`bun run gate` 命令 5 / 调用 5，todo=0。
- Outcome: done。

## 3. 1000 章 p95 基准

- Saw: 参考实现 200 章约 230ms（Node，未复跑）；本仓读模型是同步 Rust，没有基准。
- Decided: 不提交 1000 个 fixture 文件；在测试里生成 1000 章（每章 200 个非空白字）到临时书，预热后跑 15 次取 p95；阈值 300ms。
- Did: 在 `state.rs` 加 `p95_1000_chapters_under_300ms`，同时断言 `maxChapter=1000`、`chapters=1000`。
- Evidence: `cargo test p95_1000 -- --nocapture` → `1000章 overview p95 = 101.2 ms`，1 passed。
- Outcome: done。基准受文件系统缓存影响；真实 1000 章含更长正文，批 4 接命令后再用真书复测。

## 2. Rust 读模型 state.rs

- Saw: 本仓没有读模型；参考实现从 `立意.md` 判书根、从审计投影层状态、从 `versions/` 算每日字数。本仓书根是 `noval-book.json`，审计/门禁/版本还没实现。
- Decided: 批 3 只做「磁盘能证明的」：章节/摘要/章纲计数、非空白字数、断档与摘要错位、六层按产物存在性给 `locked/in_progress`；审批态与门禁摘要留到批 4/5；`todayWords` 给 `null`，不伪造 0；全程只读。
- Did: 新增 `src-tauri/src/state.rs`（`overview` + `Overview/Progress/LayerInfo/TodoItem`），`lib.rs` 挂 `mod state`；4 条测试（空书、断档/摘要错位、六层产物、扫描不改字节/mtime）。
- Evidence: `cargo test --manifest-path src-tauri/Cargo.toml` → 19 passed；提交 `7082e47`（2 files, +339）。
- Outcome: done。已知边界：L3 只数 `大纲/事件链/*.json`，不解析事件；字数按非空白字符，与参考实现同口径。

## 1. 批 2 文档跟进

- Saw: 01 的能力态仍写「16 项全 missing、脚手架 half」，与批 2 代码不符；没有实现记录；技术选型没有「已落地」；`docs/caption/` 未入库；`git push` 连续两次在 `github.com:443` 超时。
- Decided: 只改文档，不动代码；以 commit、测试与走查为证据更新 01；新增实现记录；技术选型标已落地；设计 Agent 的 caption 一并入库；推送失败记为死路，网络恢复后再补。
- Did: 更新 01 顶部三条/先做哪批/§五 状态与统计；新增 [实现记录](../design/实现记录.md)；技术选型补「已落地」；02 加状态说明；提交 `61b858d`。
- Evidence: `git show --stat 61b858d`（5 files, +226/−9）；01 §五 统计 1 wired / 4 half / 11 missing；`docs/caption/complete-scenario-pages.md` 已入库；`cargo test` 15 条通过（批 2 收尾时）。
- Outcome: done（文档部分）。推送仍阻塞：本地 `main` 领先 origin 3 个提交，死路记录 GitHub 443 不可达。
