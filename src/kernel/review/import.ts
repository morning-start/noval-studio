import type { ReviewReport } from "../readiness";

export type ReviewImport = {
  report: ReviewReport;
  current: boolean;
  warning: string | null;
};

export type ReviewImportResult =
  | { ok: true; value: ReviewImport }
  | { ok: false; error: string };

/** 解析用户粘贴/导入的审读报告；只校验结构，不替人判 pass。 */
export function parseReviewReport(text: string, currentRevision: string | null): ReviewImportResult {
  const raw = text.trim();
  if (!raw) return { ok: false, error: "报告为空" };
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    return { ok: false, error: "不是合法 JSON" };
  }
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    return { ok: false, error: "报告必须是 JSON 对象" };
  }
  const report = value as Record<string, unknown>;
  const conclusion = report.conclusion;
  if (conclusion !== "pass" && conclusion !== "fail") {
    return { ok: false, error: "conclusion 必须是 pass 或 fail" };
  }
  const scope = report.scope as { from?: unknown; to?: unknown } | undefined;
  const from = Number(scope?.from);
  const to = Number(scope?.to);
  if (!Number.isInteger(from) || !Number.isInteger(to) || from < 1 || to < from) {
    return { ok: false, error: "scope 必须是 from>=1 且 to>=from 的整数" };
  }
  const revisions = report.revisions;
  if (!Array.isArray(revisions) || revisions.length === 0) {
    return { ok: false, error: "必须带非空 revisions" };
  }
  if (revisions.some((item) => typeof item !== "string" || item.length === 0)) {
    return { ok: false, error: "revisions 只能是非空字符串" };
  }
  const current = !!currentRevision && revisions.includes(currentRevision);
  return {
    ok: true,
    value: {
      report: { conclusion, scope: { from, to }, revisions: revisions as string[] },
      current,
      warning: current ? null : "revisions 不含当前正文 revision，保存后会被判为旧报告",
    },
  };
}
