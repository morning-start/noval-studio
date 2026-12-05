# Caption: 补齐场景页面与状态

- Task: 按上一轮分析把「必须补」和「状态」清单做完：新建章节页、新书空态、设定提案页、复审页、设置里的模型 / Provider 分区，以及门禁运行、写盘失败、导入中断、切书失败四个状态；最后同步 README。
- Criteria:
  1. 新增 `new-chapter.html`、`proposals.html`、`recheck.html` 三屏，都能从现有屏（卷纲 / 单章 / 世界图 / 批注 / 审读）点进去，`_audit.js` 无死链。
  2. `overview.html?state=empty` 与 `outline.html?state=empty` 是「新书 0 章」的真实空态，CTA 指向 `new-chapter.html`，不残留 28 章的假数。
  3. `settings.html` 的「AI 与模型」有可编辑的 Provider 配置与「测试连接」三态（成功 / 401 / 超时），并写明「未配模型时对话栏明说没有模型」。
  4. 四个状态存在且可量：`gates?state=running`、`writing?state=writefail`、`pack?state=interrupted`、`shelf?state=switchfail`。
  5. `README.md` 改为 27 屏，场景表补 S12/S15/S21 与新页，拆书 / 盲评 / 体检标成「参考实现遗留、不在本轮批次」。
  6. `_audit.js` 24→27 屏 0 问题；`check_design` 对改动屏只剩已记录的滚动裁剪误报。
- Gate: `node _audit.cjs`（用 `_audit.js` 复制成 .cjs 跑，仓里是 ESM）+ `check_design` 对改动屏与全部新状态逐屏量。
- Flow: 代码（设计稿 HTML/CSS/JS）——先改源文件，再用设计台量。
- Approved: 2026-12-05 用户「把需要补的都补了」，承接上一轮分析里的补页 / 补状态清单。

## Approach

三张新屏都沿用现有骨架（titlebar + rail + main + inspector + statusbar + ai-dock），只新增一个局部前缀类：

- `new-chapter.html`（`nc-`）：卷纲 / 单章的「+」都指到这里。表单只问写第一章真正要定的五件事：章号（清单分配，只读）、标题、POV、目标字数、章纲模板；右栏写「会落哪三个文件」和编号规则。主按钮「创建并写」把新章建出来再进写作页。
- `proposals.html`（`pp-`）：世界图的「待回写」提案在这批。左列三条提案，右侧 before/after + 出处；两个出口「批准入图」「退回重拟（要理由）」，拒绝也留痕。它补的是 L1「生成器提案 → 作者批」。
- `recheck.html`（`rk-`）：审读改稿之后的复审队列。左侧两条已修批注，右侧原句 / 现句对照；出口「确认闭合」「退回重改」，并写清审读报告要重绑当前 revision。
- 空态不新开屏：`overview` 与 `outline` 各加一个 `?state=empty`，隐藏满数据区、给「写第一章」。
- 模型 / Provider 是 `settings.html` 的一个分区：base URL、密钥（掩码）、模型、测试连接；测试三态用按钮下方一行反馈，不弹窗。
- 四个失败 / 运行态沿用现有条状样式：门禁顶部一条运行进度、写作一条 `E_IO`、书包一条「导入中断，书架不变」、书架一条「切书失败，活动书仍是 A」。
- 不做：任务队列页、错误中心页、1000 章分页（需要压测 fixture，不是交互设计）、删书 / 删章、发布排版；⌘K 只去掉侧栏搜索里那句假承诺，不改 AI 对话的 ⌘K。

## Plan

- [x] 1. 新建章节页 `new-chapter.html` + 三个入口（outline 新建、chapter 侧栏 +、overview 空态）| gate: 文件在、链接可打开、_audit 无死链、check_design 无真问题
- [x] 2. 新书空态：`overview?state=empty`、`outline?state=empty`，CTA 到 new-chapter | gate: check_design 两态通过、CTA 指向存在
- [x] 3. 设定提案页 `proposals.html` + world「待回写」/ flow 01 入口，含批准 / 退回 | gate: audit/check、JS 语法、链接
- [x] 4. 复审页 `recheck.html` + annotations/review 入口，含闭合 / 退回 | gate: audit/check、JS 语法、链接
- [x] 5. 设置「AI 与模型」：Provider 可编辑 + 测试连接三态 + 未配模型说明 | gate: check_design settings、JS 语法
- [x] 6. 门禁运行态 `gates?state=running` | gate: check_design 该态无截断 / 溢出
- [x] 7. 写盘失败态 `writing?state=writefail` | gate: check_design 该态
- [x] 8. 导入中断态 `pack?state=interrupted` | gate: check_design 该态
- [x] 9. 切书失败态 `shelf?state=switchfail` | gate: check_design 该态
- [x] 10. README：27 屏、场景表、参考屏标注、剩余缺口 | gate: 计数一致、audit 0
- [x] 11. 去掉侧栏搜索的 ⌘K 假承诺（保留 AI 的 ⌘K）| gate: 全仓检索无「侧栏搜索 + ⌘K」组合
- [-] 12. 1000 章分页 —— 需要压测 fixture 与滚动策略，属实现期测量，不在这轮设计稿里假装（drop，见条目 12）

## 1. 新建章节页与三个入口

- Saw: 24 屏里卷纲卡头只有「改」，单章侧栏的「+」是无动作按钮；开书后没有建第一章的落点。
- Decided: 新增 `new-chapter.html`，只问章号（只读）、标题、POV、目标字数、章纲模板；右栏写会落哪三个文件与编号规则；入口放卷纲卡头、单章侧栏 +、单章「更多」。
- Did: 写 `new-chapter.html`（680px 表单 + 五场/三幕/空白模板 + 第一段可选 + 创建中/已创建 + 状态栏）；chapter 侧栏改链接、更多菜单加「新建下一章」；outline 卷纲卡头加「新建章」。
- Evidence: `_audit` 25 屏 0 问题；`check_design new-chapter.html` 只剩两条滚动裁剪误报（S4 与滚出视口的模板卡、右栏 chip 与状态栏）；17 个跳转全开。
- Outcome: done

## 2. 新书空态

- Saw: 概览与卷纲都假设 28 章；空书会看到 21,540 字、5/12 硬门、9/10 章纲已批这些假数，侧栏与状态栏也有。
- Decided: 不加新屏，两屏各加 `?state=empty`：概览隐藏 hero / KPI / 两栏 / 侧栏，只留书封与「写第一章」；卷纲隐藏 doc-head、侧栏、检查器与满数据卡，状态栏只留卷名。
- Did: `overview.html` 加 `.ov-empty` 与 empty 规则；`outline.html` 加 `.ol-empty`、本地样式与 `sb-ok` 状态栏；两屏加 `dsh-states`。
- Evidence: `look_design` 两张空态截图无假数；`check_design` 两屏 empty 态只剩 dock / 滚动裁剪误报；`_audit` 25 屏 0 问题。
- Outcome: done

## 3. 设定提案页

- Saw: `world.html` 是只读图谱，「待回写」chip 只由 JS 生成；侧栏「新建实体」按钮无动作，且与只读边界矛盾；flow 02 段没有提案入口。
- Decided: 新增 `proposals.html`：左列三条、右侧「现在 / 批后 / 影响」；批准写 `world_update`，退回必须给理由；world 侧栏按钮改为提案入口，flow 02 加「提案 3 条」。
- Did: 写 `proposals.html`（选择、批准、退回理由、状态栏）；world 侧栏按钮换链接；flow 02 段加入口。
- Evidence: `_audit` 27 屏 0 问题；`check_design proposals.html` 只剩 dock / 状态栏滚动裁剪误报；17 个跳转可开；整屏截图无截断。
- Outcome: done

## 4. 复审页

- Saw: `review.html` 只有一份当前报告，`annotations.html` 有状态却没有「复审 / 闭合」动作；S21 每章 1–3 次。
- Decided: 新增 `recheck.html`：两条已修批注，原句 / 现句对照；确认闭合写 `annotation_fix`，退回写 `reopen`；报告仍绑 R1，要重审。
- Did: 写 `recheck.html`（选择、闭合、退回理由、待复审计数）；`annotations.html` 头加「复审 2」，`review.html` 头加「复审 2 条」。
- Evidence: `_audit` 27 屏 0 问题；`check_design recheck.html` 只剩 dock / 状态栏误报；整屏截图无截断。
- Outcome: done

## 5. 设置里的模型 / Provider

- Saw: `settings.html` 的 AI 分区已有模型、温度、上下文、密钥掩码、流式，但模型名只读、没有接口地址、没有测试连接；8a「未配模型明说」没有落点。
- Decided: 在同一分区加「接口地址」与「连接测试」；测试三态用 URL 状态 `?state=unauth|timeout` 与点击后的成功态；补一行「没有密钥时对话栏说没有模型」。
- Did: settings 加 `data-state` 与 `dsh-states`、两行设置、状态反馈与 `paint()`；卡片头 chip 跟着变（已连接 / 401 / 超时）。
- Evidence: `check_design settings.html` 三种状态只剩 dock 与滚动裁剪误报；`#ai` 元素截图显示接口地址、测试行、未配模型说明都在；`_audit` 27 屏 0 问题。
- Outcome: done

## 6. 门禁运行态

- Saw: `gates.html` 只有静态结论与「重跑」按钮，没有「跑起来了」的样子；「跑不了」的行看不出正在处理。
- Decided: 加 `?state=running` 与顶部一条运行进度；运行中把重跑按钮降为不可点、颜色压到 muted（不用 opacity，避免对比度掉到 4.5 以下）。
- Did: gates 加 `data-state`、`dsh-states`、`.run-bar`、按钮禁用态；把行内五列从 flex 改为 grid 固定列，避免 chip 与按钮的边界被内容挤。
- Evidence: `check_design` 两态只剩文字外接矩形的误报，没有对比度 / 截断；`.group:nth-of-type(2) .gate:nth-of-type(2)` 元素截图里 chip 与按钮间距正常。
- Outcome: done

## 7. 写盘失败态

- Saw: `writing.html` 只有 `E_CONFLICT`（版本冲突），没有 S07「断」分支的磁盘满 / 无权限。
- Decided: 加 `?state=writefail` 与 `.save-io` 条：说明原文件仍是 R2、临时文件已清，给「重试 / 先放着」，不伪装成冲突的两个版本出口。
- Did: writing 加状态、IO 条、重试与关闭逻辑；Esc 同时收起冲突条与 IO 条；重试成功后写「已保存 · R3 · 门禁待重跑」。
- Evidence: `check_design writing.html` 三态只剩 dock 裁剪误报；整屏截图里 IO 条没有压住正文与动作条。
- Outcome: done

## 8. 导入中断态

- Saw: `pack.html` 有空壳与校验通过，没有「解到一半进程被杀」；书架状态栏会错误地显示「校验通过」。
- Decided: 加 `?state=interrupted`：保留包卡片、隐藏校验行，给「导入中断，书架 3 本」与「重试」；状态栏跟着换。
- Did: pack 加状态、`.pk-interrupt`、重试逻辑、`paint()` 的第四种状态文案。
- Evidence: 临时 `data-state=interrupted` 截图确认包卡仍在、校验行不显示、状态栏为「导入中断 · 书架 3 本」；`check_design` 该态只剩 dock 裁剪误报。
- Outcome: done

## 9. 切书失败态

- Saw: `shelf.html` 有切书中，但没有「目标书清单损坏，指针留在 A」；S09 的失败分支没有可见形态。
- Decided: 加 `?state=switchfail`：一条失败条 + 右栏失败卡 + 状态栏「切书失败 · 仍为潮汐纪年」；不写审计、不动正文。
- Did: shelf 加状态、`.sh-fail` / `.sh-fail-card`、重试按钮；切书失败时隐藏正常右栏与活动书状态项。
- Evidence: `data-state=switchfail` 截图确认失败条、右栏与状态栏一致；`check_design` 该态只剩 dock 裁剪误报。
- Outcome: done

## 10. README 同步

- Saw: README 仍按 24 屏写，五屏表、场景表、失败表都没有新建章节 / 提案 / 复审与四个新状态；参考实现遗留的拆书 / 盲评 / 体检没有范围说明。
- Decided: 全量改 27 屏；补三行屏表与样例数据；五屏表扩成八屏；场景表把 S01/S07/S09/S12/S15/S21/S28 指向新落点；失败表加四行；交互补五条；拆书 / 盲评 / 体检标成「参考实现遗留、不排期」；剩余缺口改成三处。
- Did: README 多处改写；「跨书与工具页」标题与正文改八屏；书架补「切书失败」；写盘失败进失败表。
- Evidence: `Select-String` 无「24 屏」「四个状态」「还差的是」残留；`_audit` 27 屏 0 问题。
- Outcome: done

## 11. 侧栏 ⌘K 假承诺

- Saw: `writing.html` 与 `chapter.html` 的侧栏搜索框写着 `⌘K`，但 `ai-dock.js` 全局把 ⌘K 绑到 AI 输入框；两处承诺同一个键。
- Decided: 去掉侧栏的 `⌘K` 提示，不新增键位；搜索页自己的 ⌘K 保留（它确实聚焦搜索框）。
- Did: 从 writing / chapter 的 `.side-search` 删掉 `<kbd>⌘K</kbd>`；修掉 PowerShell 写回带的 BOM。
- Evidence: 检索这两份文件无 `kbd>⌘K`；`_audit` 27 屏 0 问题。
- Outcome: done

## 12. 收尾与验收

- Saw: 三张新屏、两屏空态、设置分区、四个状态都已落盘；README 改成 27 屏。
- Decided: 按计划收口，不再加第 13 项；1000 章分页按 drop 处理（需要压测 fixture，属实现期测量）。
- Did: 最终 `_audit` 与 `check_design` 全量复核；清理临时状态文件与 BOM；同步 todo 与计划。
- Evidence: `_audit` = 「图标库 42 个；27 屏，0 屏有问题」；`check_design` 对 chapter / flow / world / annotations / review / new-chapter / proposals / recheck 只报 dock 与滚动容器的文字外接矩形误报（沿 README「已知限制」的判据）；`check_design` 对 settings / gates / writing / pack / shelf / overview / outline 的每一个新状态均无截断、溢出、对比度或点击区问题。
- 死路与修正: PowerShell `Set-Content -Encoding UTF8` 给 writing / chapter 写了 BOM，已用 `UTF8Encoding($false)` 去掉并重跑 `_audit`；`check_design` 对 gate 行「未跑 / 跑」的重叠是外接矩形误报，元素截图里间距正常，没有按误报改布局。
- Unverified: 所有按钮的点击动效（新建、批准 / 退回、闭合、测试连接、重试）只做了脚本逻辑与状态截图，没有在真实浏览器里逐个点击；这部分留给实现期走查。
- Goal: 宿主拒绝在本轮调用 `update_goal complete`（要求 goal round 或顶层人类回合）；标准已满足，留待下一次自动续跑收口，计划不再新开项。
- Outcome: done