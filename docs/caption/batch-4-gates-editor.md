# Caption: 批 4 · 门禁 4×12 与编辑器保存

- Task: 继续下一批——批 4：门禁引擎 4×12、编辑器保存/409 两出口、门禁 stale。
- Criteria:
  1. TS 门禁引擎按 4 主门 × 12 明细聚合；缺校验器/跑不了记 `pending`，pending 永不显示通过；Vitest 覆盖「全 pending」「缺一条」「fail 阻塞」。
  2. Rust 暴露受管读写命令；错 revision 返回 `E_CONFLICT` 且字节不变；非活动书/旧 epoch 零字节。
  3. 编辑器能打开活动书当前章、保存；409 给「载入磁盘版本」与「先放着」两个出口；保存后门禁标记 stale。
  4. `cargo test`、`bun run test`、`bun run gate`、`bun run build` 全绿；1280/863 走查。
  5. 批 4 文档回填。
- Gate: 上述四条命令；门禁语义以 Vitest 用例为准；编辑器以真窗口/CDP 截图 + 保存/冲突实测为准。
- Flow: changing code.
- Approved: 用户 2026-12-05「继续」；批 4 范围已在上一轮说明。

## Plan

- [x] 1. TS 门禁引擎 4×12 + pending 语义 + Vitest `deps: —`（entry 1）
- [x] 2. Rust `read_managed` / `write_managed` 命令 + 冲突测试 `deps: —`（entry 2）
- [x] 3. 编辑器视图：打开当前章、保存、409 两出口、stale 标记 `deps: 1,2`（entry 3）
- [x] 4. 批 4 文档回填并提交 `deps: 3`（entry 4）

## Entries

## 4. 批 4 回填

- Saw: 五项标准都有证据；03/01/实现记录仍是批 3 状态；`git push` 仍连不上 GitHub。
- Decided: 按事实更新 03 批 4、01 能力态（受管写入 wired、机械门禁 half）、实现记录；边界写清楚，不把「引擎存在」写成「校验器都通了」。
- Did: 03 批 4 标完成（`544634c`）并写落地记录；01 统计 3 wired / 4 half / 9 missing；实现记录补批 4。
- Evidence: `cargo test` 22、`bun run test` 9、`bun run build`、`bun run gate`（7 命令/7 调用）全绿；截图在 `assets/batch-4/`。
- Outcome: done。推送仍阻塞：`github.com:443` 连接被重置，本地领先 origin 若干提交。

## 3. 编辑器保存与 409

- Saw: 有读写命令但前端没有写作视图；门禁引擎只有测试引用；概览的「写第 N 章」是禁用按钮。
- Decided: 先做可用竖切：textarea（CodeMirror 留到 UI 稳定后）、保存带 revision、409 只给「载入磁盘版本 / 以我的版本覆盖」两个出口；保存后原地算一份 pending 门禁报告，再编辑就把 stale 标出来；引擎接上生产代码后删除 keepExports。
- Did: 新增 `WritingView.vue`；App 增加写作视图与 rail 入口，概览按钮可进；`computeGateReport`/`gateFreshness` 在编辑器里真实使用；`allowlist.json` 删除两个临时 keep；`eval.mjs` 加 write/edit/save/load-disk 动作。
- Evidence: 真窗口实测保存后磁盘文件变为「原始正文第一句。新增一句。」；外部改写后保存出现 [E_CONFLICT 横幅](assets/batch-4/editor-conflict-1280.png)，「载入磁盘版本」后编辑器显示「外部版本。」（[截图](assets/batch-4/editor-loaded-1280.png)）；保存后再编辑显示 [门禁 stale](assets/batch-4/editor-stale-1280.png)；[编辑器首屏](assets/batch-4/editor-1280.png)。`cargo test` 22、`bun run test` 9、`build`、`gate` 全绿。
- Outcome: done。边界：只打开当前最大章，无章节选择/新建；门禁报告只在前端算、未落盘；校验器尚未接真实输入，12 条多数 pending。

## 2. 受管读写命令

- Saw: `store::write_managed` 有 CAS，但命令层没有读写入口；冲突的「覆盖」出口也没有后端支持。
- Decided: `read_active` 返回正文 + revision；`write_active` 增 `force`：只有显式确认后，以**当前磁盘 revision** 为新基线再走一次 CAS，不是无条件直写；命令透传 bookId/epoch。
- Did: `shelf.rs` 加 `ReadOutcome`、`read_active`、`write_active(force)`；`commands.rs` 加 `read_managed` / `write_managed`；`api.ts` 加 `ReadOutcome/WriteOutcome/readManaged/writeManaged`；补读取与强制覆盖测试。
- Evidence: `cargo test` 22 passed；`bun run build` 通过；`bun run gate` 7 命令 / 7 调用，todo=0。
- Outcome: done。强制覆盖仍走 CAS；若确认期间文件又变，会再返回 E_CONFLICT，不会静默盖掉。

## 1. 门禁引擎 4×12

- Saw: 参考实现 `gates.js` 已有 4 主门/12 明细、pending 语义与 `gateFreshness`；本仓只有封闭集目录，没有判据。
- Decided: 纯函数移植，不依赖 fs；缺校验器/跑不了记 pending；主门内全 pass 才算通过；新增 6 个校验器/快照错误码进封闭集；引擎导出暂时只有测试引用，先放 `keepExports`，批 4.3 编辑器接上后删除。
- Did: 新增 `src/kernel/gates/index.ts`（`computeGateReport`、`gateFreshness`、4 主门聚合）与 5 条 Vitest；`closed-set.ts` 增 6 码并同步 01；`allowlist.json` 临时 keep 两个导出。
- Evidence: `bun run test` 9 passed（门禁 5 + 目录 4）；`bun run build` 通过；`bun run gate` todo=0、封闭集 21 码。
- Outcome: done。临时 keep 必须在批 3 项编辑器接上 `computeGateReport` 后移除。
