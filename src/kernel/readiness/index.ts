/**
 * readiness：一章能不能定稿的唯一判定。
 * 不造判据，只把五处输入聚合到一处；失败不写审计。
 */
import { gateFreshness, type GateReport } from "../gates";

export type PhaseInput = { status: string; hasArtifact: boolean };
export type PrereqInput = { layer: string; status: string; ok: boolean; reason?: string };
export type ReviewReport = {
  conclusion: string;
  scope?: { from: number; to: number };
  revisions?: string[];
};

export type ReadinessInput = {
  chapter: number;
  phase: PhaseInput | null;
  prereq: PrereqInput | null;
  gate: GateReport | null;
  report: ReviewReport | null;
  currentRevision: string | null;
  now?: number;
};

export type ReadinessItem = {
  id: string;
  ok: boolean;
  label: string;
  evidence?: string;
};

export type ReadinessCode = "" | "E_NOT_READY" | "E_REPORT_STALE";

export type ReadinessResult = {
  ok: boolean;
  code: ReadinessCode;
  items: ReadinessItem[];
  failed: ReadinessItem[];
  auditReason: string;
};

export type AuditEvent = {
  kind: "phase";
  action: "approve";
  layer: "L5";
  chapter: number;
  actor: "author";
  reason: string;
  at: number;
};

export type FinalizeActor = "author" | "agent" | "reviewer";

export type FinalizeResult = {
  ok: boolean;
  code: "" | "E_PERM" | "E_NOT_READY" | "E_REPORT_STALE";
  msg?: string;
  readiness?: ReadinessResult;
  audit?: AuditEvent;
};

export function reportFreshness(
  report: ReviewReport | null,
  currentRevision: string | null,
): { ok: boolean; code: "E_NOT_READY" | "E_REPORT_STALE"; msg: string } {
  if (!report) return { ok: false, code: "E_NOT_READY", msg: "还没有审读报告" };
  if (!Array.isArray(report.revisions) || report.revisions.length === 0) {
    return { ok: false, code: "E_REPORT_STALE", msg: "审读报告没有记 revisions（旧版报告），无法确认审的是这一版" };
  }
  if (!currentRevision || !report.revisions.includes(currentRevision)) {
    return { ok: false, code: "E_REPORT_STALE", msg: "正文改过了，审读报告绑的是旧版本 —— 请重新送审" };
  }
  return { ok: true, code: "E_NOT_READY", msg: "审读报告绑的是当前正文" };
}

export function chapterReadiness(input: ReadinessInput): ReadinessResult {
  const items: ReadinessItem[] = [];
  const add = (id: string, ok: boolean, label: string, evidence = ""): void => {
    items.push({ id, ok, label, evidence });
  };

  const phase = input.phase;
  const phaseOk = phase?.status === "review";
  add(
    "phase",
    phaseOk,
    phaseOk ? "L5 在待审状态" : "L5 现在不是待审，不能直接定稿",
    phase ? "当前：" + phase.status : "没有 L5",
  );

  add(
    "prereq",
    !!input.prereq?.ok,
    input.prereq?.ok ? "前置层已批准" : "前置层未批准",
    input.prereq?.reason ?? (input.prereq ? input.prereq.layer + "：" + input.prereq.status : "缺前置状态"),
  );

  const hasProse = !!phase?.hasArtifact && !!input.currentRevision;
  add("artifact", hasProse, hasProse ? "正文在盘上" : "这一章还没有正文", input.currentRevision ?? "");

  const gate = input.gate;
  const hasGate = !!(gate && gate.summary);
  add("gate-present", hasGate, hasGate ? "门禁报告在" : "门禁还没跑", hasGate ? "" : "先跑门禁");

  const blocking = hasGate ? gate!.summary.blocking : -1;
  add(
    "gate-blocking",
    hasGate && blocking === 0,
    hasGate && blocking === 0 ? "门禁无阻塞" : hasGate ? "门禁还有 " + blocking + " 条阻塞" : "（读不到门禁）",
  );

  const mainPassed = hasGate ? gate!.summary.mainGatesPassed : -1;
  add(
    "gate-complete",
    hasGate && mainPassed === 4,
    hasGate && mainPassed === 4 ? "4/4 主门通过" : hasGate ? "主门 " + mainPassed + "/4；pending 不算通过" : "（读不到门禁）",
  );

  const fresh = hasGate ? gateFreshness(gate!, input.currentRevision ?? "") : { ok: false, msg: "门禁还没跑" };
  add("gate-fresh", fresh.ok, fresh.ok ? "门禁绑的是当前正文" : fresh.msg ?? "门禁是旧版本");

  const report = input.report;
  const reportPass = !!report && report.conclusion === "pass";
  add("report", reportPass, reportPass ? "审读结论 pass" : report ? "审读结论是「" + report.conclusion + "」" : "还没有审读报告", reportPass ? "" : "要 pass");

  const scope = report?.scope;
  const hasScope = !!scope && scope.from >= 1 && scope.to >= scope.from;
  const covered = hasScope && input.chapter >= scope!.from && input.chapter <= scope!.to;
  add(
    "report-scope",
    covered,
    covered ? "报告覆盖第 " + input.chapter + " 章" : hasScope ? "报告范围第 " + scope!.from + "–" + scope!.to + " 章，不含本章" : "报告没有章范围",
  );

  const reportFresh = reportFreshness(report, input.currentRevision);
  add("report-fresh", reportFresh.ok, reportFresh.msg);

  const failed = items.filter((item) => !item.ok);
  const staleReport = failed.some((item) => item.id === "report-fresh") && report !== null;
  const code: ReadinessCode = failed.length ? (staleReport ? "E_REPORT_STALE" : "E_NOT_READY") : "";
  const summary = hasGate ? gate!.summary : null;
  const auditReason = summary
    ? "定稿：门禁无阻塞（" + summary.itemsPassed + "/" + summary.itemsTotal + " 明细通过，" + summary.mainGatesPassed + "/4 主门）+ 审读 pass 且绑当前 revision"
    : "定稿：门禁无阻塞 + 审读 pass 且绑当前 revision";

  return { ok: failed.length === 0, code, items, failed, auditReason };
}

export function finalizeChapter(input: ReadinessInput, actor: FinalizeActor): FinalizeResult {
  if (actor !== "author") {
    return { ok: false, code: "E_PERM", msg: "只有作者能定稿；Agent 与审读方只能提报告" };
  }
  const readiness = chapterReadiness(input);
  if (!readiness.ok) {
    return { ok: false, code: readiness.code || "E_NOT_READY", readiness };
  }
  return {
    ok: true,
    code: "",
    readiness,
    audit: {
      kind: "phase",
      action: "approve",
      layer: "L5",
      chapter: input.chapter,
      actor: "author",
      reason: readiness.auditReason,
      at: input.now ?? Date.now(),
    },
  };
}
