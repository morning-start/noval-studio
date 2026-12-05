import { describe, expect, it } from "vitest";
import { computeGateReport, gateFreshness, type GateReport } from "./index";

const prose = "字".repeat(100);
const outline = {
  wordTarget: { min: 80, max: 120 },
  hook: { question: "接下来呢？" },
  foreshadowActions: [],
};

const fullEnv = {
  banned: { data: { fatigue: { density: 1, limit: 3 }, aiTone: { density: 1, limit: 2 } } },
  citation: { data: { allOk: true, counts: { total: 2, failed: 0 } } },
  coverage: { data: { coverage: 0.8, threshold: 0.6, passed: true } },
  worldCheck: { data: { pendingChanges: [], travelWarnings: [] } },
};

describe("gate engine 4x12", () => {
  it("没有输入时全部 pending，主门 0/4", () => {
    const report = computeGateReport({ chapter: 1, outline: null, proseText: "" });
    expect(report.summary.mainGatesPassed).toBe(0);
    expect(report.summary.itemsPassed).toBe(0);
    expect(report.gates.every((gate) => !gate.pass)).toBe(true);
    expect(report.gates.flatMap((gate) => gate.items).every((item) => item.verdict === "pending")).toBe(true);
  });

  it("全绿也只到 1/4：未接通的三条 pending 不冒充通过", () => {
    const report = computeGateReport({ chapter: 1, outline, proseText: prose, env: fullEnv });
    expect(report.summary.itemsPassed).toBe(8);
    expect(report.summary.mainGatesPassed).toBe(1);
    expect(report.gates.find((gate) => gate.id === "A")?.pass).toBe(true);
    expect(report.gates.find((gate) => gate.id === "B")?.pass).toBe(false);
    expect(report.gates.find((gate) => gate.id === "D")?.pass).toBe(false);
    const pendingIds = report.gates
      .flatMap((gate) => gate.items)
      .filter((item) => item.verdict === "pending")
      .map((item) => item.id)
      .sort((a, b) => a - b);
    expect(pendingIds).toEqual([7, 9, 11, 12]);
  });

  it("缺一个校验器只让该条 pending，不记 fail", () => {
    const { banned: _banned, ...withoutBanned } = fullEnv;
    const report = computeGateReport({ chapter: 1, outline, proseText: prose, env: withoutBanned });
    const item2 = report.gates.flatMap((gate) => gate.items).find((item) => item.id === 2);
    expect(item2?.verdict).toBe("pending");
    expect(report.summary.blocking).toBe(0);
    expect(report.gates.find((gate) => gate.id === "A")?.pass).toBe(false);
  });

  it("硬失败算阻塞，主门不通过", () => {
    const env = {
      ...fullEnv,
      banned: { blocking: [{ code: "E_BANNED", msg: "命中禁词" }], data: { fatigue: { density: 1, limit: 3 }, aiTone: { density: 1, limit: 2 } } },
    };
    const report = computeGateReport({ chapter: 1, outline, proseText: prose, env });
    const item2 = report.gates.flatMap((gate) => gate.items).find((item) => item.id === 2);
    expect(item2?.verdict).toBe("fail");
    expect(report.summary.blocking).toBe(1);
    expect(report.gates.find((gate) => gate.id === "A")?.pass).toBe(false);
  });
});

describe("gate freshness", () => {
  const base: GateReport = computeGateReport({ chapter: 1, outline, proseText: prose, env: fullEnv });

  it("没有快照 / 没记 revision / revision 不同", () => {
    expect(gateFreshness(null, "r1")).toEqual({ ok: false, code: "E_NO_GATE" });
    expect(gateFreshness(base, "r1")).toEqual({ ok: false, code: "E_GATE_UNKNOWN", msg: "门禁快照没有记正文版本，请重跑门禁" });
    const withRev = { ...base, proseRevision: "r1" };
    expect(gateFreshness(withRev, "r2")).toEqual({ ok: false, code: "E_GATE_STALE", msg: "正文改过了，门禁快照是旧版本的 —— 请重跑门禁" });
    expect(gateFreshness(withRev, "r1")).toEqual({ ok: true });
  });
});
