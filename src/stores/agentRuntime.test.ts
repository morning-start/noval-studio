import { describe, expect, it } from "vitest";
import { agentRuntime, agentLabel, recordOutcome } from "./agentRuntime";

describe("agent runtime state", () => {
  it("3 次被拒升级并给出可见标签", () => {
    agentRuntime.rejections = 0;
    agentRuntime.escalated = false;
    agentRuntime.cancelled = false;
    agentRuntime.bookEpoch = 1;
    recordOutcome({ ok: false, code: "E_PERM" }, 1, "finalize");
    recordOutcome({ ok: false, code: "E_PERM" }, 1, "finalize");
    expect(agentLabel()).toBe("Agent：被拒 2 次");
    recordOutcome({ ok: false, code: "E_PERM" }, 1, "finalize");
    expect(agentRuntime.escalated).toBe(true);
    expect(agentLabel()).toBe("Agent：连续被拒，已升级");
  });

  it("切书后取消", () => {
    agentRuntime.bookEpoch = 1;
    recordOutcome({ ok: true }, 2, "read_overview");
    expect(agentRuntime.cancelled).toBe(true);
    expect(agentLabel()).toBe("Agent：切书已取消");
  });
});
