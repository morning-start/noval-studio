# Caption: B1 新建书

- Task: 空书架可通过「新建书」创建一本空书并打开；书内只有清单与标准空目录，不塞示例正文。
- Criteria:
  - 空书架 UI「新建书」可点，输入书名后创建并进入概览；刷新后书架可见。
  - 新书目录只有 noval-book.json 与标准空目录（章节/正文、章节/章纲、设定、大纲/事件链、账本/摘要、审读、门禁、追踪），正文 0 章、字数 0。
  - 空书名/非法字符/同名书返回可读错误，且不留下半本书。
  - cargo test、Vitest、build、gate 全绿；真窗口 1280/863 截图。
- Gate: cargo test；bun run test；bun run build；bun run gate；CDP 真入口建书 + 文件树检查。
- Flow: changing code.
- Approved: 2026-12-05 用户「继续」（对话批准 06/07 方案；B1 为第一项）。

## Plan

- [x] 1. Rust book_create：创建清单+标准空目录，拒绝空/非法/同名；加测试 | deps: —（entry 1）
- [x] 2. TS API + ShelfView 新建弹层 + App 创建后打开 | deps: 1（entry 1）
- [x] 3. 真入口：空书架建书→概览 0 章，无正文；1280/863 截图 | deps: 2（entry 1）
- [x] 4. 文档回填（06/07/03/实现记录）与 caption entry | deps: 3（entry 2）

## Entries

## 2. B1 回填

- Saw: B1 代码、真窗口和错误态都过了；03/07/实现记录仍把新建书写成未开始。
- Decided: 03 批 2 标注 B1 追加；07 进度表标 done；实现记录补 B1 节与统计 33/28/14。
- Did: 03 行、07 进度、实现记录第十四节与验证统计。
- Evidence: `cargo test` 33、Vitest 28、`build`、`gate` 14 命令全绿；截图 `assets/b1/`。
- Outcome: done（B1 全闭合）。下一批按 07 是 B2 5.6b 四项校验器。

## 1. 空书架建书

- Saw: 空书架「新建书」按钮 disabled；commands 只有 13 个（无 create）；`ShelfView` 只能打开已有书。
- Decided: 只创建清单与 8 个标准空目录，不写任何正文/示例；书名 trim、≤60 字、拒绝路径/控制字符/同名；失败清理半本书；UI 用弹层输入，成功后直接进概览。
- Did: `AppState::create` + 两条 Rust 测试；`book_create` 命令与注册；`bookCreate` API；ShelfView 弹层 + App 创建后刷新书架/打开；eval 增加 open-create/fill-create/save-create。
- Evidence: `cargo test` **33 passed**（含 create 2 条）；Vitest 28；`build`；`gate` 14 命令 / 14 调用，todo=0。真窗口空书架建「空书测试」→ 概览显示「这本书还没有章节」，目录只有 `noval-book.json` + 8 个空目录、正文 0 文件；重复建同名显示 `E_ARGS · 同名书已存在`；[1280](assets/b1/empty-book-1280.png)、[863](assets/b1/empty-book-863.png)、[重复错误](assets/b1/duplicate-error-1280.png)。
- Outcome: done（B1 代码与真入口）。剩余：文档回填。
