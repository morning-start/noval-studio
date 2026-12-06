import { describe, expect, it } from "vitest";
import { dispatchTool } from "./gateway";

describe("gateway path zones", () => {
  it("Agent 读稿件放行；碰证据区即使工具允许也被拒", () => {
    const audit: string[] = [];
    const handlers = { read_chapter: () => "正文" };
    const ok = dispatchTool("agent", { tool: "read_chapter", path: "章节/正文/第001章.md" }, handlers, (e) =>
      audit.push(e.action),
    );
    expect(ok.ok).toBe(true);
    const denied = dispatchTool("agent", { tool: "read_chapter", path: "审读/报告.json" }, handlers, (e) =>
      audit.push(e.action),
    );
    expect(denied.ok).toBe(false);
    if (!denied.ok) expect(denied.code).toBe("E_PERM");
    expect(audit).toEqual(["allowed", "rejected"]);
  });

  it("经 write_prose 写稿件放行；写证据区仍被路径区拒绝", () => {
    const called: string[] = [];
    const ok = dispatchTool(
      "agent",
      { tool: "write_prose", path: "章节/正文/第001章.md", write: true },
      { write_prose: () => called.push("hit") },
    );
    expect(ok.ok).toBe(true);
    const denied = dispatchTool(
      "agent",
      { tool: "write_prose", path: "追踪/audit.jsonl", write: true },
      { write_prose: () => called.push("bad") },
    );
    expect(denied.ok).toBe(false);
    expect(called).toEqual(["hit"]);
  });
});
