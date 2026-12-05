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
- [ ] 2. Rust `state.rs`：章节/字数/六层/门禁摘要投影 + 单元测试 `deps: 1`
- [ ] 3. 1000 章 fixture + `overview_load` p95 基准 `deps: 2`
- [ ] 4. 命令接线 + TS 类型 + Pinia store `deps: 2`
- [ ] 5. 概览屏接真数据（空/正常/错误），1280/863 走查 `deps: 3,4`
- [ ] 6. 批 3 进度回填并提交 `deps: 5`

## Entries

## 1. 批 2 文档跟进

- Saw: 01 的能力态仍写「16 项全 missing、脚手架 half」，与批 2 代码不符；没有实现记录；技术选型没有「已落地」；`docs/caption/` 未入库；`git push` 连续两次在 `github.com:443` 超时。
- Decided: 只改文档，不动代码；以 commit、测试与走查为证据更新 01；新增实现记录；技术选型标已落地；设计 Agent 的 caption 一并入库；推送失败记为死路，网络恢复后再补。
- Did: 更新 01 顶部三条/先做哪批/§五 状态与统计；新增 [实现记录](../design/实现记录.md)；技术选型补「已落地」；02 加状态说明；提交 `61b858d`。
- Evidence: `git show --stat 61b858d`（5 files, +226/−9）；01 §五 统计 1 wired / 4 half / 11 missing；`docs/caption/complete-scenario-pages.md` 已入库；`cargo test` 15 条通过（批 2 收尾时）。
- Outcome: done（文档部分）。推送仍阻塞：本地 `main` 领先 origin 3 个提交，死路记录 GitHub 443 不可达。
