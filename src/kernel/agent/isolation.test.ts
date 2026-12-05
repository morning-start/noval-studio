import { describe, expect, it } from "vitest";
import { canAgentAccess, zoneOf } from "./isolation";

describe("agent isolation zones", () => {
  it("稿件可读不可直写；证据/配置/暂存不可访问", () => {
    expect(zoneOf("章节/正文/第001章.md")).toBe("manuscript");
    expect(canAgentAccess("章节/正文/第001章.md", "read")).toBe(true);
    expect(canAgentAccess("章节/正文/第001章.md", "write")).toBe(false);
    for (const rel of ["门禁/第001章.json", "审读/报告.json", "追踪/audit.jsonl", "settings/key", "staging/x.zip"]) {
      expect(canAgentAccess(rel, "read")).toBe(false);
      expect(canAgentAccess(rel, "write")).toBe(false);
    }
  });

  it("scratch 可读写；路径穿越归 unknown", () => {
    expect(canAgentAccess("scratch/work/out.md", "write")).toBe(true);
    expect(zoneOf("../门禁/x")).toBe("unknown");
    expect(canAgentAccess("../门禁/x", "read")).toBe(false);
  });
});
