import { describe, expect, it } from "vitest";
import { afterToolCall, canFinalize, initialOrchestration, verdictPasses } from "./orchestration";

describe("orchestration", () => {
  it("连续 3 次被拒后升级；成功一次清零", () => {
    let state = initialOrchestration(1);
    state = afterToolCall(state, { ok: false, code: "E_PERM" }, 1);
    state = afterToolCall(state, { ok: false, code: "E_PERM" }, 1);
    expect(state.escalated).toBe(false);
    state = afterToolCall(state, { ok: false, code: "E_PERM" }, 1);
    expect(state.escalated).toBe(true);
    const reset = afterToolCall(state, { ok: true }, 1);
    expect(reset.rejections).toBe(0);
  });

  it("切书后取消；pending 永不当通过", () => {
    const state = afterToolCall(initialOrchestration(1), { ok: true }, 2);
    expect(state.cancelled).toBe(true);
    expect(verdictPasses("pending")).toBe(false);
    expect(canFinalize(["pass", "pass"])).toBe(true);
    expect(canFinalize(["pass", "pending"])).toBe(false);
    expect(canFinalize([])).toBe(false);
  });
});
