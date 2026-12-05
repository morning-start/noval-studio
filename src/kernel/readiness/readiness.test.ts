import { describe, expect, it } from "vitest";
import { GATE_ITEMS } from "../closed-set";
import type { GateReport } from "../gates";
import { chapterReadiness, finalizeChapter, reportFreshness } from "./index";

const GROUPS = [
  { id: "A", name: "合规与完整", items: [1, 2, 5] },
  { id: "B", name: "一致性", items: [3, 8, 9] },
  { id: "C", name: "结构", items: [4, 7, 10, 11] },
  { id: "D", name: "质量", items: [6, 12] },
] as const;

function gateReport(revision = "r1", mainPassed = 4): GateReport {
  const items = GATE_ITEMS.map((spec) => ({
    id: spec.id,
    name: spec.name,
    severity: spec.severity,
    verdict: "pass" as const,
  }));
  return {
    chapter: 2,
    summary: {
      mainGatesPassed: mainPassed,
      mainGatesTotal: 4,
      itemsPassed: 12,
      itemsTotal: 12,
      blocking: 0,
    },
    gates: GROUPS.map((main) => ({
      id: main.id,
      name: main.name,
      pass: mainPassed === 4,
      items: items.filter((item) => (main.items as readonly number[]).includes(item.id)),
    })),
    proseRevision: revision,
    generatedAt: 1,
  };
}

const base = {
  chapter: 2,
  phase: { status: "review", hasArtifact: true },
  prereq: { layer: "L4", status: "approved", ok: true },
  gate: gateReport(),
  report: { conclusion: "pass", scope: { from: 1, to: 3 }, revisions: ["r1"] },
  currentRevision: "r1",
  now: 100,
};

describe("chapter readiness", () => {
  it("五项全过才 ready", () => {
    const result = chapterReadiness(base);
    expect(result.ok).toBe(true);
    expect(result.code).toBe("");
    expect(result.items).toHaveLength(10);
    expect(result.auditReason).toContain("12/12");
    expect(result.auditReason).toContain("4/4");
  });

  it("门禁绑的是旧正文 → E_NOT_READY", () => {
    const result = chapterReadiness({ ...base, gate: gateReport("r0") });
    expect(result.ok).toBe(false);
    expect(result.code).toBe("E_NOT_READY");
    expect(result.failed.map((item) => item.id)).toContain("gate-fresh");
  });

  it("门禁 pending 不算 4/4 → E_NOT_READY", () => {
    const result = chapterReadiness({ ...base, gate: gateReport("r1", 3) });
    expect(result.ok).toBe(false);
    expect(result.failed.map((item) => item.id)).toContain("gate-complete");
  });

  it("旧审读报告 → E_REPORT_STALE", () => {
    const result = chapterReadiness({ ...base, report: { ...base.report, revisions: ["r0"] } });
    expect(result.ok).toBe(false);
    expect(result.code).toBe("E_REPORT_STALE");
    expect(result.failed.map((item) => item.id)).toContain("report-fresh");
  });

  it("L5 不在 review → E_NOT_READY", () => {
    const result = chapterReadiness({ ...base, phase: { status: "in_progress", hasArtifact: true } });
    expect(result.ok).toBe(false);
    expect(result.code).toBe("E_NOT_READY");
    expect(result.failed.map((item) => item.id)).toContain("phase");
  });
});

describe("finalize unique entry", () => {
  it("Agent / 审读方越权 → E_PERM，不产审计", () => {
    for (const actor of ["agent", "reviewer"] as const) {
      const result = finalizeChapter(base, actor);
      expect(result.ok).toBe(false);
      expect(result.code).toBe("E_PERM");
      expect(result.audit).toBeUndefined();
    }
  });

  it("readiness 失败不产审计", () => {
    const result = finalizeChapter({ ...base, gate: gateReport("r0") }, "author");
    expect(result.ok).toBe(false);
    expect(result.audit).toBeUndefined();
  });

  it("同一章两次定稿只产出一条 approve", () => {
    const audits: unknown[] = [];
    const first = finalizeChapter(base, "author");
    expect(first.ok).toBe(true);
    if (first.audit) audits.push(first.audit);

    const second = finalizeChapter(
      { ...base, phase: { status: "approved", hasArtifact: true } },
      "author",
    );
    expect(second.ok).toBe(false);
    if (second.audit) audits.push(second.audit);
    expect(audits).toHaveLength(1);
  });

  it("reportFreshness 分开说没有报告与旧报告", () => {
    expect(reportFreshness(null, "r1").code).toBe("E_NOT_READY");
    expect(reportFreshness({ conclusion: "pass" }, "r1").code).toBe("E_REPORT_STALE");
    expect(reportFreshness({ conclusion: "pass", revisions: ["r1"] }, "r1").ok).toBe(true);
  });
});
