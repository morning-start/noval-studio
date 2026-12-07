/**
 * readiness：一章能不能定稿的唯一判定。
 * 不造判据，只把五处输入聚合到一处；失败不写审计。
 */

import type { GateReport } from "../gates";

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

// 判定已迁到 Rust：src-tauri/src/readiness.rs。这里只剩类型与 reportFreshness。
