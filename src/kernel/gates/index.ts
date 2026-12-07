/**
 * 机械门禁 4×12：只聚合，不重跑校验器。
 * 缺校验器或跑不了记 pending —— pending 永不显示为通过。
 */

export type Verdict = "pass" | "fail" | "pending";
export type Severity = "hard" | "soft";
export type MainGate = "A" | "B" | "C" | "D";

export type GateItemOut = {
  id: number;
  name: string;
  severity: Severity;
  verdict: Verdict;
  evidence?: string;
  metrics?: Record<string, number | null>;
};

export type GateMainOut = {
  id: string;
  name: string;
  pass: boolean;
  items: GateItemOut[];
};

export type GateReport = {
  chapter: number;
  summary: {
    mainGatesPassed: number;
    mainGatesTotal: number;
    itemsPassed: number;
    itemsTotal: number;
    blocking: number;
  };
  gates: GateMainOut[];
  proseRevision?: string;
  generatedAt: number;
};

export type Envelope = {
  error?: string;
  blocking?: { code: string; msg: string }[];
  data?: Record<string, unknown>;
};

export type Outline = {
  title?: string;
  wordTarget?: { min: number; max: number };
  hook?: { question?: string };
  beats?: string[];
  foreshadowActions?: { note?: string }[];
  links?: string[];
  knowledgeBoundary?: string;
};

export type GateEnv = {
  banned?: Envelope;
  citation?: Envelope;
  coverage?: Envelope;
  worldCheck?: Envelope;
  continuity?: Envelope;
  cognition?: Envelope;
  capacity?: Envelope;
  style?: Envelope;
};

export type GateInput = {
  chapter: number;
  outline: Outline | null;
  proseText: string;
  env?: GateEnv;
};

// 判定已迁到 Rust：src-tauri/src/gate_engine.rs。这里只剩类型与 freshness。

export function gateFreshness(report: GateReport | null, currentRevision: string): { ok: true } | { ok: false; code: "E_NO_GATE" | "E_GATE_UNKNOWN" | "E_GATE_STALE"; msg?: string } {
  if (!report) return { ok: false, code: "E_NO_GATE" };
  if (!("proseRevision" in report)) return { ok: false, code: "E_GATE_UNKNOWN", msg: "门禁快照没有记正文版本，请重跑门禁" };
  if (report.proseRevision !== currentRevision) return { ok: false, code: "E_GATE_STALE", msg: "正文改过了，门禁快照是旧版本的 —— 请重跑门禁" };
  return { ok: true };
}
