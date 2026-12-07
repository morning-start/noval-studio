import { describe, expect, it } from "vitest";
import { capacityEnvelope, citationEnvelope, cognitionEnvelope, continuityEnvelope, coverageEnvelope, scanBanned, styleEnvelope, worldEnvelope } from "./index";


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
});
