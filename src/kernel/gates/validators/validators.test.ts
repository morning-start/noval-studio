import { describe, expect, it } from "vitest";
import { computeGateReport } from "../index";
import { parseOutlineMarkdown } from "../../outline";
import { capacityEnvelope, citationEnvelope, cognitionEnvelope, continuityEnvelope, coverageEnvelope, scanBanned, styleEnvelope, worldEnvelope } from "./index";

const fence = String.fromCharCode(96).repeat(3);

describe("gate validators", () => {
  it("禁词命中是阻塞，疲劳/AI 腔给密度", () => {
    const env = scanBanned("这是禁词和禁词", {
      banned: ["禁词"],
      fatigue: ["禁词"],
      aiTone: [],
      limits: { fatigue: 1, aiTone: 2 },
    });
    expect(env.blocking?.length).toBe(1);
    expect(env.blocking?.[0].code).toBe("E_BANNED");
    expect((env.data?.fatigue as { density: number }).density).toBeGreaterThan(1);
  });

  it("引证全 ok 才 allOk", () => {
    expect(citationEnvelope([{ ok: true }, { ok: true }]).data?.allOk).toBe(true);
    expect(citationEnvelope([{ ok: true }, { ok: false }]).data?.allOk).toBe(false);
  });

  it("beats 覆盖率用中文二元组，没有 beats 记 pending", () => {
    const env = coverageEnvelope(["林砚收摊", "旧钟出现"], "林砚把旧钟放在灯下。");
    expect(env.data?.coverage).toBe(1);
    expect(coverageEnvelope([], "正文").error).toBe("E_ARGS");
  });

  it("世界图缺失 pending，落后 fail", () => {
    expect(worldEnvelope({}, 2).error).toBe("E_NO_GRAPH");
    expect(worldEnvelope({ lastCheckedChapter: 1 }, 2).data?.stale).toBe(true);
    expect(worldEnvelope({ lastCheckedChapter: 2 }, 2).data?.stale).toBe(false);
  });

  it("衔接：首章放行，后续章缺上一章或未声明都 fail", () => {
    expect(continuityEnvelope(1, false, []).data?.linked).toBe(true);
    expect(continuityEnvelope(2, false, ["上一章"]).data?.linked).toBe(false);
    expect(continuityEnvelope(2, true, []).data?.linked).toBe(false);
    expect(continuityEnvelope(2, true, ["上一章"]).data?.linked).toBe(true);
  });

  it("认知边界必须作者确认，承载力/风格有明确失败", () => {
    expect(cognitionEnvelope(false).data?.confirmed).toBe(false);
    expect(cognitionEnvelope(true).data?.confirmed).toBe(true);
    expect(capacityEnvelope({ beats: ["一", "二"], wordTarget: { min: 100, max: 400 } }).data?.passed).toBe(true);
    expect(capacityEnvelope({ beats: ["一"], wordTarget: { min: 100, max: 100 } }).data?.passed).toBe(false);
    expect(styleEnvelope("众所周知，我来了。", { pov: "third", forbiddenPatterns: ["众所周知"] }).data?.violations).toHaveLength(2);
    expect(styleEnvelope("他来了。", { pov: "third", forbiddenPatterns: ["众所周知"] }).data?.passed).toBe(true);
  });

  it("全输入时 12 项通过、主门 4/4", () => {
    const md = "# 章纲\n" + fence + "json\n" + JSON.stringify({
      title: "灯灭之前",
      wordTarget: { min: 80, max: 300 },
      hook: { question: "钟楼为什么停了？" },
      beats: ["林砚收摊"],
      foreshadowActions: [],
      links: ["上一章"],
    }) + "\n" + fence;
    const outline = parseOutlineMarkdown(md);
    const prose = "林砚把旧钟放在灯下。" + "字".repeat(100);
    const report = computeGateReport({
      chapter: 1,
      outline,
      proseText: prose,
      env: {
        banned: scanBanned(prose, { banned: [], fatigue: [], aiTone: [] }),
        citation: citationEnvelope([{ ok: true }]),
        coverage: coverageEnvelope(["林砚收摊"], prose),
        worldCheck: worldEnvelope({ lastCheckedChapter: 1 }, 1),
        continuity: continuityEnvelope(1, false, []),
        cognition: cognitionEnvelope(true),
        capacity: capacityEnvelope(outline),
        style: styleEnvelope(prose, { pov: "third", forbiddenPatterns: [] }),
      },
    });
    expect(report.summary.mainGatesPassed).toBe(4);
    expect(report.summary.blocking).toBe(0);
    expect(report.summary.itemsPassed).toBe(12);
  });

  it("全输入时 8 项通过，7/9/11/12 仍 pending，主门只过 A", () => {
    const md = "# 章纲\n" + fence + "json\n" + JSON.stringify({
      title: "灯灭之前",
      wordTarget: { min: 80, max: 300 },
      hook: { question: "钟楼为什么停了？" },
      beats: ["林砚收摊"],
      foreshadowActions: [],
    }) + "\n" + fence;
    const outline = parseOutlineMarkdown(md);
    const prose = "林砚把旧钟放在灯下。" + "字".repeat(100);
    const report = computeGateReport({
      chapter: 1,
      outline,
      proseText: prose,
      env: {
        banned: scanBanned(prose, { banned: [], fatigue: [], aiTone: [] }),
        citation: citationEnvelope([{ ok: true }]),
        coverage: coverageEnvelope(["林砚收摊"], prose),
        worldCheck: worldEnvelope({ lastCheckedChapter: 1 }, 1),
      },
    });
    const verdicts = Object.fromEntries(
      report.gates.flatMap((gate) => gate.items).map((item) => [item.id, item.verdict]),
    );
    for (const id of [1, 2, 3, 4, 5, 6, 8, 10]) expect(verdicts[id]).toBe("pass");
    for (const id of [7, 9, 11, 12]) expect(verdicts[id]).toBe("pending");
    expect(report.summary.mainGatesPassed).toBe(1);
    expect(report.gates.find((gate) => gate.id === "A")?.pass).toBe(true);
  });
});
