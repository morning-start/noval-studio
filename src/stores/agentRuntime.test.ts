import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../lib/api", () => ({
  orchestrationStep: vi.fn(async (state: any, ok: boolean, epoch: number) => {
    if (epoch !== state.bookEpoch) return { ...state, cancelled: true };
    if (ok) return { ...state, rejections: 0 };
    const rejections = state.rejections + 1;
    return { ...state, rejections, escalated: rejections >= 3 };
  }),
}));

import { agentLabel, agentRuntime, recordOutcome, resetAgentRuntime } from "./agentRuntime";

afterEach(() => {
  resetAgentRuntime(0);
});

describe("agent runtime store", () => {
  it("3 次被拒升级并给出可见标签", async () => {
    resetAgentRuntime(1);
    await recordOutcome(false, 1, "finalize");
    await recordOutcome(false, 1, "finalize");
    expect(agentLabel()).toBe("Agent：被拒 2 次");
    await recordOutcome(false, 1, "finalize");
    expect(agentRuntime.escalated).toBe(true);
    expect(agentLabel()).toBe("Agent：连续被拒，已升级");
  });

  it("切书后取消", async () => {
    resetAgentRuntime(1);
    await recordOutcome(true, 2, "read_overview");
    expect(agentRuntime.cancelled).toBe(true);
    expect(agentLabel()).toBe("Agent：切书已取消");
  });
});
