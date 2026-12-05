import { describe, expect, it } from "vitest";
import {
  ANNOTATION_STATES,
  ERROR_CODES,
  GATE_ITEMS,
  GATE_MAINS,
  GATE_VERDICTS,
  LAYER_STATES,
  LAYERS,
  REVIEW_CONCLUSIONS,
  SSE_EVENTS,
} from "./closed-set";

describe("closed set", () => {
  it("错误码唯一、形状统一，且覆盖设计里点名的关键码", () => {
    expect(new Set(ERROR_CODES).size).toBe(ERROR_CODES.length);
    for (const code of ERROR_CODES) expect(code).toMatch(/^E_[A-Z][A-Z0-9_]*$/);
    expect(ERROR_CODES).toEqual(
      expect.arrayContaining([
        "E_PERM",
        "E_CONFLICT",
        "E_GATE_STALE",
        "E_REPORT_STALE",
        "E_NOT_READY",
        "E_NOT_ACTIVE_BOOK",
        "E_SWITCHING",
        "E_BOUNDARY",
        "E_ARCHIVE_INVALID",
        "E_ARCHIVE_NO_VALUE",
      ]),
    );
  });

  it("六层与五个层状态没有第六种写法", () => {
    expect(LAYERS).toEqual(["L0", "L1", "L2", "L3", "L4", "L5"]);
    expect(LAYER_STATES).toEqual([
      "locked",
      "in_progress",
      "review",
      "approved",
      "skipped",
    ]);
  });

  it("12 条门禁明细按 1–12 唯一编号，severity 只有 hard / soft", () => {
    expect(GATE_ITEMS).toHaveLength(12);
    expect(GATE_ITEMS.map((item) => item.id)).toEqual([
      1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
    ]);
    for (const item of GATE_ITEMS) expect(["hard", "soft"]).toContain(item.severity);
    expect(GATE_MAINS).toEqual(["A", "B", "C", "D"]);
    expect(GATE_VERDICTS).toEqual(["pass", "fail", "pending"]);
  });

  it("审读结论、批注状态、SSE 事件保持封闭", () => {
    expect(REVIEW_CONCLUSIONS).toEqual(["pass", "revise", "reject"]);
    expect(ANNOTATION_STATES).toEqual([
      "open",
      "fixed",
      "wontfix",
      "confirmed",
      "closed",
    ]);
    expect(SSE_EVENTS).toEqual([
      "start",
      "delta",
      "tool_call",
      "tool_result",
      "done",
      "error",
    ]);
  });
});
