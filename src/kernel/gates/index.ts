/**
 * 机械门禁 4×12：只聚合，不重跑校验器。
 * 缺校验器或跑不了记 pending —— pending 永不显示为通过。
 */
import { GATE_ITEMS } from "../closed-set";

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
  id: MainGate;
  name: string;
  pass: boolean;
  items: GateItemOut[];
};

export type GateReport = {
  chapter: number;
  summary: {
    mainGatesPassed: number;
    mainGatesTotal: 4;
    itemsPassed: number;
    itemsTotal: 12;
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

const MAIN_GATES: { id: MainGate; name: string; items: number[] }[] = [
  { id: "A", name: "合规与完整", items: [1, 2, 5] },
  { id: "B", name: "一致性", items: [3, 8, 9] },
  { id: "C", name: "结构", items: [4, 7, 10, 11] },
  { id: "D", name: "质量", items: [6, 12] },
];

const UNRUNNABLE = new Set(["E_ARGS", "E_NO_LEDGER", "E_NO_BOOK", "E_SCHEMA", "E_NO_GRAPH"]);

function unrunnable(env?: Envelope): string | null {
  if (!env) return null;
  if (env.error) return "校验器出错：" + env.error;
  const hit = (env.blocking ?? []).find((item) => UNRUNNABLE.has(item.code));
  return hit ? hit.msg : null;
}

function words(text: string): number {
  return [...text.replace(/\s/g, "")].length;
}

function entry(id: number, verdict: Verdict, evidence?: string): GateItemOut {
  const spec = GATE_ITEMS.find((item) => item.id === id);
  if (!spec) throw new Error("未登记的门禁明细：" + id);
  return { id, name: spec.name, severity: spec.severity, verdict, ...(evidence ? { evidence } : {}) };
}

export function computeGateReport(input: GateInput): GateReport {
  const outline = input.outline;
  const prose = input.proseText ?? "";
  const env = input.env ?? {};
  const items: GateItemOut[] = [];

  // 1 字数区间
  {
    const target = outline?.wordTarget;
    if (!target || !prose) {
      items.push(entry(1, "pending", prose ? "章纲缺 wordTarget" : "无正文"));
    } else {
      const n = words(prose);
      const ok = n >= target.min && n <= target.max;
      items.push(entry(1, ok ? "pass" : "fail", n + " 字 / 目标 " + target.min + "–" + target.max));
    }
  }

  // 2 禁泄扫描
  {
    const e = env.banned;
    const why = unrunnable(e);
    if (!e) items.push(entry(2, "pending", "scan-banned 未跑"));
    else if (why) items.push(entry(2, "pending", "跑不了：" + why));
    else {
      const leaks = (e.blocking ?? []).filter((item) => item.code === "E_BANNED");
      items.push(
        leaks.length
          ? entry(2, "fail", leaks.map((item) => item.msg).join("；").slice(0, 160))
          : entry(2, "pass", "无命中"),
      );
    }
  }

  // 3 引证入账
  {
    const e = env.citation;
    const why = unrunnable(e);
    if (!e) items.push(entry(3, "pending", "validate-citation 未跑"));
    else if (why) items.push(entry(3, "pending", "跑不了：" + why));
    else {
      const data = e.data ?? {};
      const counts = (data.counts as { total?: number; failed?: number } | undefined) ?? {};
      items.push(
        data.allOk
          ? entry(3, "pass", (counts.total ?? 0) + " 条全中")
          : entry(3, "fail", (counts.failed ?? 0) + "/" + (counts.total ?? 0) + " 条引证未匹配"),
      );
    }
  }

  // 4 计划遵循
  {
    const e = env.coverage;
    const why = unrunnable(e);
    if (!e) items.push(entry(4, "pending", "plan-coverage 未跑"));
    else if (why) items.push(entry(4, "pending", "跑不了：" + why));
    else {
      const data = e.data ?? {};
      const coverage = Number(data.coverage);
      const threshold = Number(data.threshold ?? 0.6);
      const passed = typeof data.passed === "boolean" ? data.passed : coverage >= threshold;
      const item = entry(4, passed ? "pass" : "fail", "覆盖率 " + (Number.isFinite(coverage) ? coverage.toFixed(2) : "?") + (passed ? " ≥ " : " < ") + threshold);
      item.metrics = { coverage: Number.isFinite(coverage) ? coverage : null, threshold };
      items.push(item);
    }
  }

  // 5 章末钩子
  {
    const question = outline?.hook?.question;
    if (!outline) items.push(entry(5, "pending", "无章纲"));
    else items.push(question && String(question).trim() ? entry(5, "pass", String(question).slice(0, 80)) : entry(5, "fail", "章纲 hook.question 为空"));
  }

  // 6 疲劳词 / AI 腔
  {
    const e = env.banned;
    const why = unrunnable(e);
    if (!e || !e.data || why) items.push(entry(6, "pending", why ? "跑不了：" + why : "scan-banned 未跑"));
    else {
      const fatigue = (e.data.fatigue as { density?: number; limit?: number } | undefined) ?? {};
      const tone = (e.data.aiTone as { density?: number; limit?: number } | undefined) ?? {};
      const over = (fatigue.density ?? 0) > (fatigue.limit ?? 3) || (tone.density ?? 0) > (tone.limit ?? 2);
      items.push(entry(6, over ? "fail" : "pass", "疲劳 " + (fatigue.density ?? "?") + "/千字，AI 腔 " + (tone.density ?? "?") + "/千字"));
    }
  }

  // 7 衔接：首章放行；后续章要有上一章且章纲声明
  {
    const e = env.continuity;
    const why = unrunnable(e);
    if (!e) items.push(entry(7, "pending", "衔接校验未跑"));
    else if (why) items.push(entry(7, "pending", "跑不了：" + why));
    else {
      const data = e.data ?? {};
      const linked = data.linked === true;
      items.push(linked ? entry(7, "pass", String(data.reason ?? "已声明上一章")) : entry(7, "fail", String(data.reason ?? "缺少上一章衔接")));
    }
  }

  // 8 世界图一致性
  {
    const e = env.worldCheck;
    const why = unrunnable(e);
    if (!e) items.push(entry(8, "pending", "world-check 未跑"));
    else if (why) items.push(entry(8, "pending", "跑不了：" + why));
    else {
      const data = e.data ?? {};
      const pending = ((data.pendingChanges as unknown[] | undefined) ?? []).length;
      const travel = ((data.travelWarnings as unknown[] | undefined) ?? []).length;
      const stale = data.stale === true;
      items.push(
        pending || travel || stale
          ? entry(8, "fail", stale ? "世界图未核对到本章" : pending + " 项待回写" + (travel ? "，" + travel + " 组 travel 不同步" : ""))
          : entry(8, "pass", "无待回写项"),
      );
    }
  }

  // 9 认知边界：作者显式确认
  {
    const e = env.cognition;
    const why = unrunnable(e);
    if (!e) items.push(entry(9, "pending", "认知边界未确认"));
    else if (why) items.push(entry(9, "pending", "跑不了：" + why));
    else if (e.data?.confirmed === true) items.push(entry(9, "pass", "作者已确认认知边界"));
    else items.push(entry(9, "fail", "作者未确认认知边界"));
  }

  // 10 伏笔动作
  {
    const actions = outline?.foreshadowActions ?? [];
    if (!outline) items.push(entry(10, "pending", "无章纲"));
    else if (!actions.length) items.push(entry(10, "pass", "本章无伏笔动作"));
    else {
      const missing = actions.filter((action) => {
        const keyword = (action.note ?? "").trim();
        return keyword ? !prose.includes(keyword) : false;
      });
      items.push(missing.length ? entry(10, "fail", missing.length + "/" + actions.length + " 条声明的动作未在正文检出") : entry(10, "pass", actions.length + " 条动作已标注"));
    }
  }

  // 11 承载力
  {
    const e = env.capacity;
    const why = unrunnable(e);
    if (!e) items.push(entry(11, "pending", "承载力校验未跑"));
    else if (why) items.push(entry(11, "pending", "跑不了：" + why));
    else {
      const data = e.data ?? {};
      items.push(
        data.passed === true
          ? entry(11, "pass", String(data.beats) + " 个 beats / 目标 " + data.max + " 字")
          : entry(11, "fail", "beats 与目标字数不匹配（" + data.beats + " / " + data.max + "）"),
      );
    }
  }

  // 12 风格基线
  {
    const e = env.style;
    const why = unrunnable(e);
    if (!e) items.push(entry(12, "pending", "风格基线未跑"));
    else if (why) items.push(entry(12, "pending", "跑不了：" + why));
    else {
      const violations = ((e.data?.violations as string[] | undefined) ?? []);
      items.push(violations.length ? entry(12, "fail", violations.slice(0, 3).join("；")) : entry(12, "pass", "无风格违规"));
    }
  }

  const gates: GateMainOut[] = MAIN_GATES.map((main) => {
    const own = items.filter((item) => main.items.includes(item.id)).sort((a, b) => a.id - b.id);
    return { id: main.id, name: main.name, pass: own.every((item) => item.verdict === "pass"), items: own };
  });

  const itemsPassed = items.filter((item) => item.verdict === "pass").length;
  const blocking = items.filter((item) => item.verdict === "fail").length;

  return {
    chapter: input.chapter,
    summary: {
      mainGatesPassed: gates.filter((gate) => gate.pass).length,
      mainGatesTotal: 4,
      itemsPassed,
      itemsTotal: 12,
      blocking,
    },
    gates,
    generatedAt: Date.now(),
  };
}

export function gateFreshness(report: GateReport | null, currentRevision: string): { ok: true } | { ok: false; code: "E_NO_GATE" | "E_GATE_UNKNOWN" | "E_GATE_STALE"; msg?: string } {
  if (!report) return { ok: false, code: "E_NO_GATE" };
  if (!("proseRevision" in report)) return { ok: false, code: "E_GATE_UNKNOWN", msg: "门禁快照没有记正文版本，请重跑门禁" };
  if (report.proseRevision !== currentRevision) return { ok: false, code: "E_GATE_STALE", msg: "正文改过了，门禁快照是旧版本的 —— 请重跑门禁" };
  return { ok: true };
}
