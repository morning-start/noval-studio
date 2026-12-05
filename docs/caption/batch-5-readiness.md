# Caption: 批 5 · readiness 与定稿唯一入口

- Task: 继续下一批——批 5.1：readiness 五项判定 + finalize 唯一入口（先做可证明的判据层；单章页与审计落盘在 5.2）。
- Criteria:
  1. `readiness.ts` 聚合五项：L5 状态、前置层、正文产物、门禁 4/4 且 blocking=0 且绑当前 revision、审读 pass 且 scope 覆盖且 revisions 含当前 revision；任一项不满足返回 `E_NOT_READY`，旧报告返回 `E_REPORT_STALE`。
  2. `finalizeChapter` 只有 author 能调；agent / reviewer 返回 `E_PERM` 且不产审计事件；readiness 失败不产审计；同一章连续两次成功定稿只产出一条 approve。
  3. Vitest 覆盖：全绿、门禁 stale、旧报告、L5 非 review、越权、重复定稿；`bun run test` / build / gate 全绿。
  4. 文档回填。
- Gate: `bun run test` + `bun run build` + `bun run gate`；判据以 Vitest 用例为准。
- Flow: changing code.
- Approved: 用户 2026-12-05「继续」；批 5 范围已在上一轮说明。

## Plan

- [x] 1. readiness 五项 + reportFreshness + Vitest `deps: —`（entry 1）
- [x] 2. finalize 唯一入口（E_PERM / 单次 approve）+ Vitest `deps: 1`（entry 1，与 1 同文件同批测试）
- [x] 3. 批 5.1 文档回填并提交 `deps: 2`（entry 2）

## Entries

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
