/**
 * 封闭集：错误码、层状态、门禁明细、审读结论、SSE 事件。
 *
 * 只登记**真的有实现**的名字。批注没有实现，所以批注状态不在册——
 * 一个没有写路径的词表比缺一张词表更坏（见 03 §三）。
 *
 * 这是唯一目录。代码或文档里出现的名字必须在这里；批 0 的
 * scripts/gate/closed-set.mjs 会交叉检查，没登记的名字直接红。
 */

export const ERROR_CODES = [
  "E_PERM",
  "E_NOT_ACTIVE_BOOK",
  "E_SWITCHING",
  "E_CONFLICT",
  "E_BOUNDARY",
  "E_ARGS",
  "E_NOT_FOUND",
  "E_IO",
  "E_GATE_STALE",
  "E_REPORT_STALE",
  "E_NOT_READY",
  "E_ARCHIVE_INVALID",
  "E_ARCHIVE_NO_VALUE",
  "E_NO_SHELF",
  "E_NO_BOOK",
  "E_NO_LEDGER",
  "E_SCHEMA",
  "E_NO_GRAPH",
  "E_BANNED",
  "E_NO_GATE",
  "E_GATE_UNKNOWN",
] as const;

export const LAYERS = ["L0", "L1", "L2", "L3", "L4", "L5"] as const;

export const LAYER_STATES = [
  "locked",
  "in_progress",
  "review",
  "approved",
  "skipped",
] as const;

export const GATE_MAINS = ["A", "B", "C", "D"] as const;

/** 4 主门 × 12 明细；severity 只有 hard / soft。 */
export const GATE_ITEMS = [
  { id: 1, name: "字数区间", severity: "hard" },
  { id: 2, name: "禁泄扫描", severity: "hard" },
  { id: 3, name: "引证入账", severity: "hard" },
  { id: 4, name: "计划遵循", severity: "hard" },
  { id: 5, name: "章末钩子", severity: "hard" },
  { id: 6, name: "疲劳词/AI 腔", severity: "soft" },
  { id: 7, name: "衔接四路", severity: "hard" },
  { id: 8, name: "世界图一致性", severity: "hard" },
  { id: 9, name: "认知边界", severity: "soft" },
  { id: 10, name: "伏笔动作", severity: "hard" },
  { id: 11, name: "承载力", severity: "soft" },
  { id: 12, name: "风格基线", severity: "soft" },
] as const;

export const GATE_VERDICTS = ["pass", "fail", "pending"] as const;

export const REVIEW_CONCLUSIONS = ["pass", "revise", "reject"] as const;

/// 与 `stream.rs` / AgentPanel 实际发出的 kind 一一对应。
/// 这里曾经写着 start/delta/tool_call/... ——那是**设想**的协议，不是实现的协议。
export const SSE_EVENTS = ["text", "tool", "done", "other"] as const;

export type ErrorCode = (typeof ERROR_CODES)[number];
export type Layer = (typeof LAYERS)[number];
export type LayerState = (typeof LAYER_STATES)[number];
export type GateMain = (typeof GATE_MAINS)[number];
export type GateVerdict = (typeof GATE_VERDICTS)[number];
export type ReviewConclusion = (typeof REVIEW_CONCLUSIONS)[number];
export type SseEvent = (typeof SSE_EVENTS)[number];
