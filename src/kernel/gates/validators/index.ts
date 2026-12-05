import type { Envelope } from "../index";

export type BannedTable = {
  banned?: string[];
  fatigue?: string[];
  aiTone?: string[];
  limits?: { fatigue?: number; aiTone?: number };
};

export type Citation = { text?: string; ok?: boolean };

export type WorldGraph = {
  lastCheckedChapter?: number | null;
};

function wordCount(text: string): number {
  return [...text.replace(/\s/g, "")].length;
}

function count(text: string, needle: string): number {
  if (!needle) return 0;
  let total = 0;
  let index = text.indexOf(needle);
  while (index >= 0) {
    total += 1;
    index = text.indexOf(needle, index + needle.length);
  }
  return total;
}

/** 禁词/疲劳词/AI 腔：一次扫描，给门禁 2 与 6 共用。 */
export function scanBanned(prose: string, table: BannedTable): Envelope {
  const leaks = (table.banned ?? []).filter((word) => count(prose, word) > 0);
  const words = Math.max(wordCount(prose), 1);
  const fatigueHits = (table.fatigue ?? []).reduce((sum, word) => sum + count(prose, word), 0);
  const toneHits = (table.aiTone ?? []).reduce((sum, word) => sum + count(prose, word), 0);
  return {
    blocking: leaks.slice(0, 8).map((word) => ({ code: "E_BANNED", msg: "命中禁词：" + word })),
    data: {
      bannedWords: (table.banned ?? []).length,
      fatigue: { density: (fatigueHits / words) * 1000, limit: table.limits?.fatigue ?? 3 },
      aiTone: { density: (toneHits / words) * 1000, limit: table.limits?.aiTone ?? 2 },
    },
  };
}

export function citationEnvelope(items: Citation[]): Envelope {
  const total = items.length;
  const failed = items.filter((item) => item.ok !== true).length;
  return { data: { allOk: failed === 0, counts: { total, failed } } };
}

function beatTokens(beat: string): string[] {
  const segments = beat
    .split(/[^\p{L}\p{N}]+/u)
    .map((token) => token.trim())
    .filter((token) => token.length >= 2);
  const out: string[] = [];
  for (const segment of segments) {
    if (/[\u4e00-\u9fff]/.test(segment)) {
      for (let index = 0; index + 2 <= segment.length; index += 1) {
        out.push(segment.slice(index, index + 2));
      }
    } else {
      out.push(segment);
    }
  }
  return out;
}

/** 章纲 beats 在正文里的粗覆盖率；没有 beats 就 pending（交给门禁的 unrunnable）。 */
export function coverageEnvelope(beats: string[], prose: string, threshold = 0.5): Envelope {
  const clean = beats.map((beat) => beat.trim()).filter(Boolean);
  if (!clean.length) return { error: "E_ARGS" };
  const matched = clean.filter((beat) => {
    const tokens = beatTokens(beat);
    return tokens.length ? tokens.some((token) => prose.includes(token)) : false;
  }).length;
  const coverage = matched / clean.length;
  return { data: { coverage, threshold, passed: coverage >= threshold, matched, total: clean.length } };
}

/** 世界图是否核对到本章；没有 lastCheckedChapter 就当跑不了（pending），不是通过。 */
export function worldEnvelope(world: WorldGraph, chapter: number): Envelope {
  const checked = world.lastCheckedChapter;
  if (checked === null || checked === undefined) return { error: "E_NO_GRAPH" };
  const stale = checked < chapter;
  return {
    data: {
      pendingChanges: [],
      travelWarnings: [],
      stale,
      lastCheckedChapter: checked,
    },
  };
}
