# Caption: 批 5 · readiness 与定稿唯一入口

- Task: 继续下一批——批 5.1：readiness 五项判定 + finalize 唯一入口（先做可证明的判据层；单章页与审计落盘在 5.2）。
- Criteria:
  1. `readiness.ts` 聚合五项：L5 状态、前置层、正文产物、门禁 4/4 且 blocking=0 且绑当前 revision、审读 pass 且 scope 覆盖且 revisions 含当前 revision；任一项不满足返回 `E_NOT_READY`，旧报告返回 `E_REPORT_STALE`。
  2. `finalizeChapter` 只有 author 能调；agent / reviewer 返回 `E_PERM` 且不产审计事件；readiness 失败不产审计；同一章连续两次成功定稿只产出一条 approve。
  3. Vitest 覆盖：全绿、门禁 stale、旧报告、L5 非 review、越权、重复定稿；`bun run test` / build / gate 全绿。
  4. 文档回填。
- Gate: `bun run test` + `bun run build` + `bun run gate`；判据以 Vitest 用例为准。
- Flow: changing code.
- Approved: 用户 2026-12-05「继续」；批 5 范围已在上一轮说明。路线 A 由用户 2026-12-05「A吧」确认。

## Plan

- [x] 1. readiness 五项 + reportFreshness + Vitest `deps: —`（entry 1）
- [x] 2. finalize 唯一入口（E_PERM / 单次 approve）+ Vitest `deps: 1`（entry 1，与 1 同文件同批测试）
- [x] 3. 批 5.1 文档回填并提交 `deps: 2`（entry 2）
- [x] 4. Rust `append_audit` 命令 + 单行/零写入测试 `deps: —`（entry 3）
- [x] 5. 单章页：readiness 十项 + 定稿按钮；删四个临时 keep `deps: 4`（entry 4）
- [x] 6. 批 5.2 文档回填 `deps: 5`（entry 5）
- [x] 7. Rust 阶段状态机（audit 回放 + L5 送审）+ 测试 `deps: —`（entry 6）
- [x] 8. 审读报告存储 `review_save` + 测试 `deps: —`（entry 6）
- [x] 9. 单章页接阶段/送审（只读报告）`deps: 7`（entry 6）
- [x] 10. 批 5.3 文档回填 `deps: 9`（entry 7）
- [x] 11. 门禁报告落盘 `gate_save` + 单章页「跑门禁」`deps: —`（entry 8）
- [x] 12. 批 5.4 文档回填 `deps: 11`（entry 9）
- [x] 13. 后续执行计划（路线 + 逐批卡 + 坑）`deps: —`（entry 10）
- [x] 14. `phase_approve`（仅 L0–L4；L5 拒绝）+ Rust 测试 `deps: —`（entry 11）
- [x] 15. 单章页：L4 送审/批准按钮，prereq 变绿 `deps: 14`（entry 11）
- [x] 16. 5.5a 文档回填 `deps: 15`（entry 12）
- [x] 17. 审读报告导入（解析/校验/预览/落盘）`deps: —`（entry 13）
- [x] 18. 5.5b 文档回填 `deps: 17`（entry 14）
- [x] 19. 书稿/软件文案分界：内置示例小说 + 种子脚本 + 文档 `deps: —`（entry 15）
- [x] 20. 书稿存储结构设计（目录/职责/格式/权限/迁移）`deps: —`（entry 16）
- [x] 21. Agent 隔离与权限设计（信任区/工具表/物理隔离）`deps: —`（entry 17）
- [x] 22. 章纲解析 + 1/2/3/4/5/6/8/10 校验器 + Vitest `deps: —`（entry 18）
- [x] 23. 单章页跑门禁接真实 outline/env（不再永远 null/{}）`deps: 22`（entry 18）
- [x] 24. 5.6a 文档回填 `deps: 23`（entry 19）

## Entries

## 19. 5.6a 回填

- Saw: 8 项校验器接通，示例书 items 8/12、主门 1/4、pending 只剩 7/9/11/12；03/01/实现记录仍写 12 项未接。
- Decided: 03 批 4 改 🟡（引擎/编辑器完成，校验器 8/12 在 5.6a 继续）；01 机械门禁改一半；实现记录补 5.6a。
- Did: 03 行/记录；01 能力态；实现记录第十三节与统计 31/28/13。
- Evidence: `cargo test` 31、`bun run test` 28、`build`、`gate` 13 命令全绿；截图 `assets/batch-5/chapter-validators-*`。
- Outcome: done（5.6a）。主门仍 1/4；5.6b 接 7/9/11/12 后才可能 4/4。

## 18. 5.6a 八项校验器

- Saw: 门禁 12 条全 pending；单章页永远传 `outline:null, env:{}`，所以主门 0/4，readiness 卡在 gate-complete。
- Decided: 先接 1/2/3/4/5/6/8/10；缺文件/缺 beats 仍 pending，不把 pending 改 pass；7/9/11/12 留给 5.6b。世界图只做「是否核对到本章」的陈旧检查，不假装能判 travel。
- Did: `outline.ts` 解析章纲 JSON 块；`validators` 做禁词/引证/覆盖率/世界图；单章页读章纲/禁词/引证/world，跑门禁传真实 env；示例书补词表/引证/lastCheckedChapter。
- Evidence: 示例书第 2 章跑门禁：**itemsPassed 8/12，mainGatesPassed 1/4，blocking 0，pending 7/9/11/12**；页面 6/10，标签「主门 1/4，4 条 pending」；[1280](assets/batch-5/chapter-validators-1280.png)、[863](assets/batch-5/chapter-validators-863.png)。Vitest 28、cargo 31、build、gate 13 命令全绿。
- Outcome: done（5.6a）。主门仍 1/4；7/9/11/12 与 readiness 10/10 要 5.6b。

## 17. Agent 隔离与权限设计

- Saw: 04 只定了书稿目录；Agent 未来会写正文/章纲，但没有定义能写哪些、哪些必须物理隔离；现有 13 个 Tauri 命令全对 UI 开放，Agent 不能直接拿 invoke。
- Decided: Agent 只拿工具 API + 只读上下文快照，不拿 live 书路径；稿件区可读/受管写，证据区（门禁/审读/审计/版本/清单）禁止直接访问；定稿/审批/切书/书包/设置只归作者/宿主；推荐「独立 worker + scratch cwd + 工具网关 + 只读快照」，OS ACL 作为上生产加固。
- Did: 新增 `docs/design/05-Agent隔离与权限.md`（信任区、能做/不能做、四层物理隔离、请求流、三种强度、当前差距、验收、落地顺序、待拍板）；04/README 加链接。
- Evidence: 文档与 04 配套；未改代码；04 的 `fixtures/示例小说` 结构可作为 Agent 只读快照来源。
- Outcome: done（设计）。8b 实现时按此做工具网关与 worker，先证明 E_PERM 零字节。

## 16. 书稿存储结构设计

- Saw: 用户指出设计稿把文字直接画出来，但书稿内容必须来自文件；当前代码路径已存在，却缺一份整体结构说明，后续权限/版本/书包都容易各写各的。
- Decided: 先冻结 v1 目录与职责，不改现有路径；明确源/派生/追加三类文件；软件文案与书稿内容分界；权限放应用侧；版本先拷贝，后续可内容寻址；破坏性变更必须迁移。
- Did: 新增 `docs/design/04-书稿存储结构.md`（目录树、职责表、清单/章纲/正文/摘要/世界图/审读/门禁/审计/versions 格式、读路径、权限、迁移、UI 边界、待拍板、验收）；README 加链接。
- Evidence: 文档已并入 01–03 的设计序列；`fixtures/示例小说` 按该结构落盘；Rust 测试可读示例书。
- Outcome: done（设计）。代码暂不迁移；当前 UI 文案可保留，书稿字段继续走文件投影。

## 15. 书稿与软件文案分界

- Saw: 用户指出界面/截图里出现了不该由代码写死的字。审计：`src/` 没有小说正文；截图里的「测试书 A / 原始正文…」是临时测试书，已删；默认书架现在是空的。缺的是一本明确的、以文件形式存在的示例书。
- Decided: 仓库内置 `fixtures/示例小说` 作为**数据**（清单/立意/世界图/卷纲/事件链/章纲/正文/摘要）；软件文案仍只在 `src/`；加 `bun run seed:sample` 按需复制到书架，不自动创建、不覆盖；测试继续只写系统临时目录。
- Did: 写示例书 11 个文件 + `fixtures/README.md`；`scripts/dev/seed-sample.mjs`；package 脚本；Rust 测试 `bundled_sample_book_is_readable`；README 与实现记录补「书稿数据与示例」。
- Evidence: `bun run seed:sample -- --dest .tmp-sample` 复制 11 个书稿文件；`cargo test` 31、Vitest 21、`gate` 13 命令全绿；默认书架仍为空。
- Outcome: done。示例书是数据，不是内置正文；想用就手动 seed。

## 14. 5.5b 回填

- Saw: 审读导入走通，页面 9/10；03/01/实现记录仍停在 5.5a。
- Decided: 03 标 🟡 5.1–5.5b，只剩主门 4/4；01 最痛第二条收到只剩校验器；实现记录补 5.5b。
- Did: 03 行/记录；01 最痛；实现记录第十二节、统计 21/30/13。
- Evidence: `cargo test` 30、`bun run test` 21、`build`、`gate` 13 命令全绿；截图 `assets/batch-5/`。
- Outcome: done（5.5b）。下一步 5.6 校验器，主门 4/4 后定稿按钮才会第一次可点。

## 13. 审读报告导入

- Saw: 报告只能手写文件；单章页没有导入入口；旧 revision 永远过不了 report-fresh，页面停在 8/10。
- Decided: 用「粘贴 JSON → 解析/校验 → 预览 → 保存」，不给作者一个「审读通过」按钮；revisions 不含当前 revision 仍允许保存，但明确警告并让 readiness 判旧报告。
- Did: 新增 `src/kernel/review/import.ts`（parseReviewReport）+ 3 条 Vitest；单章页加「导入审读」弹层、当前 revision 展示、预览与保存；真窗口用当前 revision 导入。
- Evidence: `审读/报告.json` revisions 实写当前 revision；页面 **9/10**，「审读报告绑的是当前正文」变绿；[弹层](assets/batch-5/chapter-import-modal-1280.png)、[导入后](assets/batch-5/chapter-imported-1280.png)、[863](assets/batch-5/chapter-imported-863.png)。Vitest 21、cargo 30、gate 13 命令全绿。
- Outcome: done（5.5b）。只剩主门 4/4（5.6 校验器）。

## 12. 5.5a 回填

- Saw: L4 审批走通，页面 8/10；03/01/实现记录仍停在 5.4。
- Decided: 03 标 🟡 5.1–5.5a，剩余审读写入 UI/主门 4/4；01 最痛第二条推进到 5.5b/5.6。
- Did: 03 行/记录；01 最痛；实现记录第十一节与验证统计 30/18/13。
- Evidence: `cargo test` 30、`bun run test` 18、`build`、`gate` 13 命令全绿；截图 `assets/batch-5/`。
- Outcome: done（5.5a）。5.5b 审读导入与 5.6 校验器未做。

## 11. L4 审批

- Saw: 单章页 7/10，L4 一直是 locked；没有 approve 入口，前置层永远过不了。
- Decided: 只给 L0–L4 开 approve（必须 review），L5 仍只走 finalize；单章页只在 L4 in_progress/review 时露出对应按钮，避免常驻一排按钮。
- Did: `phase::approve_event`（L5 → E_PERM）、`AppState::phase_approve`、命令/API；单章页「送审 L4」「批准 L4」；真窗口走通 L5 送审 → L4 送审 → L4 批准。
- Evidence: 审计实写 3 行（L5 submit / L4 submit / L4 approve）；页面 **8/10**，「前置层已批准 L4: approved」变绿；[1280](assets/batch-5/chapter-l4-approved-1280.png)、[863](assets/batch-5/chapter-l4-approved-863.png)。`cargo test` 30、Vitest 18、`gate` 13 命令全绿。
- Outcome: done（5.5a）。剩余：审读报告写入 UI（5.5b）与主门 4/4（5.6）。

## 10. 后续执行计划

- Saw: 批 5 只到 5.4，单章页 7/10；批 6–9 只有 03 的一行目标，没有可直接照做的步骤；用户要「多规划一些方案」。
- Decided: 写一份独立执行计划，给三条互斥路线（A 先闭环 / B 价值优先 / C 最小可用）+ 逐批执行卡（文件、步骤、验收、回滚）+ 并行边界 + 已知坑；建议路线 A。
- Did: 新增 `docs/design/后续执行计划.md`（现状表、路线、5.5/5.6/6/7/8a-c/9、固定模板、坑、第一天清单）。
- Evidence: 文档已链接 01/03 与 ledger；`cargo test` 29、Vitest 18、gate 12 命令不变。
- Outcome: done。计划本身不改变代码；执行从 5.5 开始。

## 9. 批 5.4 回填

- Saw: 门禁报告已能落盘，单章页 7/10；03 仍写 5.1–5.3，01 最痛第二条仍写门禁报告落盘未接。
- Decided: 03 标 🟡 5.1–5.4，明确剩余 L4 审批/审读写入；01 最痛第二条推到 5.5；实现记录补 5.4 与统计。
- Did: 03 行/记录；01 最痛；实现记录第十节、验证统计 29/18/12。
- Evidence: `cargo test` 29、`bun run test` 18、`build`、`gate` 12 命令全绿；截图 `assets/batch-5/`。
- Outcome: done（5.4）。剩余：L4 审批、审读报告写入 UI；定稿仍禁用。

## 8. 门禁报告落盘

- Saw: 单章页的 gate 始终缺失；门禁报告只在前端算，没落盘，readiness 的 gate-present/blocking/fresh 永远过不了。
- Decided: 落盘只校验结构（chapter、summary、4 道主门、非空 proseRevision），不重算；报告由前端算完再存，避免第二套判据。
- Did: 新增 `gate.rs`（原子写 `门禁/第NNN章.json`）、`AppState::gate_save`、命令/API；单章页加「跑门禁」，报告绑当前 revision。
- Evidence: 真窗口点送审 + 跑门禁后，`门禁/第001章.json` 实写 4 门/12 项、`proseRevision` 为当前正文；页面 7/10，通过项含「门禁报告在 / 无阻塞 / 绑当前正文」，主门 0/4 仍明确标未过；[1280](assets/batch-5/chapter-gate-1280.png)、[863](assets/batch-5/chapter-gate-863.png)。`cargo test` 29、`bun run test` 18、`gate` 12 命令全绿。
- Outcome: done。边界：主门仍 0/4（校验器未接），L4 审批与审读报告版本未接，定稿仍禁用。

## 7. 批 5.3 回填

- Saw: 阶段/送审/审读存储完成；03 仍写 5.1/5.2；01 最痛第二条还停在 5.3 之前。
- Decided: 03 标 🟡 5.1–5.3，明确「门禁报告落盘/L4 审批未接」；01 最痛第二条更新到 5.4；实现记录补 5.3。
- Did: 03 行与记录；01 最痛；实现记录第九节与验证统计（27/18/11）。
- Evidence: `cargo test` 27、`bun run test` 18、`build`、`gate`（11 命令/11 调用）全绿；送审前后截图 `assets/batch-5/`。
- Outcome: done（5.3）。整批 5 仍未全绿：门禁报告落盘、L4 审批、审读写入 UI 未接，定稿按钮仍禁用。

## 6. 阶段状态机、审读存储与送审

- Saw: 单章页把 L5 硬编码成 in_progress，永远过不了 phase；审读报告只能手写文件；没有送审入口。
- Decided: 阶段状态从 `追踪/audit.jsonl` 回放（submit→review、approve→approved、reopen→in_progress），产物只作初始态；送审只允许 in_progress 且有产物；审读报告单独存储，只校验结构（pass/fail、scope、非空 revisions）。
- Did: 新增 `phase.rs`（回放/送审事件）、`review.rs`（原子写报告）；`AppState` 加 `phase_state/phase_submit/review_save` 与命令；ChapterView 读阶段并加「送审」按钮。
- Evidence: 真窗口点「送审」后审计写入 `{"action":"submit","layer":"L5"}`，L5 变 review，通过项 3/10 → 4/10；[送审前](assets/batch-5/chapter-before-submit-1280.png)、[送审后](assets/batch-5/chapter-submitted-1280.png)、[863](assets/batch-5/chapter-submitted-863.png)。`cargo test` 27、`bun run test` 18、`build`、`gate`（11 命令/11 调用）全绿。
- Outcome: done（阶段/送审）。边界：L4 审批、门禁报告落盘、审读报告写入 UI 未接；定稿仍禁用。

## 5. 批 5.2 回填

- Saw: 单章页与审计追加完成；03 仍只写 5.1；01 的最痛第二条仍写「判据不存在」。
- Decided: 03 标 🟡 5.1/5.2 完成，明确「阶段/审读报告存储未接」；01 改最痛第二条；实现记录补 5.2。
- Did: 03 加 5.2 记录与行状态；01 最痛第二条；实现记录第八节。
- Evidence: `cargo test` 23、`bun run test` 18、`build`、`gate`（8 命令/8 调用）全绿；截图 `assets/batch-5/`；提交 `a7cdec8`。
- Outcome: done（5.2）。整批 5 仍未完成：阶段状态机、审读报告存储、真实全绿路径未接。

## 4. 单章页与 keep 清理

- Saw: readiness/finalize 只有测试引用；没有单章页；四个导出在 allowlist 里。
- Decided: 单章页显示真实十项检查，能读到的（正文 revision、审读报告、门禁快照）都读，读不到的明确写「未接入」；定稿按钮只在全绿时可点；删四个 keep，让门禁重新证明接线。
- Did: 新增 `ChapterView.vue`，rail 单章入口；`App` 增加 chapter 视图；`MAIN_GATES` 不再导出、测试改用本地分组；allowlist 删除四个导出；补 `eval.mjs` 动作。
- Evidence: 1280 与 863 实截（[1280](assets/batch-5/chapter-1280.png)、[863](assets/batch-5/chapter-863.png)）；页面 3/10 通过、定稿禁用；`bun run gate` 无 keep、todo=0；`bun run test` 18、`build` 通过。
- Outcome: done（页面）。边界：L5 阶段与审读报告存储未接，门禁快照没落盘，真实路径还到不了全绿；finalize 成功路径只有 kernel 测试覆盖，审计命令 UI 未实际调用。

## 3. 审计追加

- Saw: 定稿判据只在内存里返回 audit 事件，没有落盘命令；`追踪/audit.jsonl` 还没有写者。
- Decided: Rust 只做「追加一行」这一件事：要求活动书 + 当前 epoch + 事件带 action；失败零字节；不做判据/去重（去重靠 L5 状态与 finalize 单入口）。
- Did: `AppState::append_audit`、`AuditOutcome`、命令 `append_audit`、`api.ts` 包装；测试单行、二次追加、错书零写入、旧 epoch 不写。
- Evidence: `cargo test` 23 passed；`bun run build` 通过；`bun run gate` 8 命令 / 8 调用。
- Outcome: done。

## 2. 批 5.1 回填

- Saw: kernel + 测试完成；批 5 的完整范围还包含单章页、审计落盘、审读报告存储；03 仍写批 5 未开始。
- Decided: 只回填已证明的 5.1，03 标「🟡 5.1 判据层完成；单章页/审计未做」，不冒充整批完成；01 定稿入口记 half。
- Did: 03 加批 5.1 记录；01 定稿入口改 half、统计 3 wired / 5 half / 8 missing；实现记录补 5.1。
- Evidence: `bun run test` 18 passed；`bun run build` 通过；`bun run gate` todo=0；提交 `e5f71f3`。
- Outcome: done（5.1）。5.2 未做：磁盘输入、审计落盘、单章页；临时 keep 待删。

## 1. readiness + finalize 判据

- Saw: 参考 `readiness.js` 五项聚合，但门禁只要求 `blocking===0`，pending 仍可定稿（已知假通过口子）；审读报告没有 revisions 绑定。
- Decided: 本仓门禁项要求 **4/4 主门 + blocking=0 + 绑当前 revision**，pending 不冒充通过；审读报告必须有 `revisions` 且含当前 revision，旧报告/无 revisions 返回 `E_REPORT_STALE`；finalize 只允许 author，Agent/审读方 `E_PERM`；判据纯函数，不碰盘。
- Did: 新增 `src/kernel/readiness/index.ts`（`chapterReadiness`、`reportFreshness`、`finalizeChapter`）与 9 条 Vitest；`allowlist.json` 临时 keep 四个导出，等单章页接上后删。
- Evidence: `bun run test` 18 passed（readiness 9 + gates 5 + 目录 4）；`bun run build` 通过；`bun run gate` todo=0（临时 keep）。
- Outcome: done。边界：还没有磁盘输入、审计落盘与单章页（5.2）；临时 keep 必须删。
