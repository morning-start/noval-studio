import { describe, expect, it } from "vitest";
import { dispatchTool } from "./gateway";

describe("tool gateway", () => {
  it("Agent 写正文放行；定稿被拒且零调用", () => {
    let called = 0;
    const events: string[] = [];
    const handlers = { write_prose: () => { called += 1; return "ok"; }, finalize: () => { called += 1; } };
    const ok = dispatchTool("agent", { tool: "write_prose", args: { chapter: 1 } }, handlers, (e) => events.push(e.action));
    expect(ok.ok).toBe(true);
    expect(called).toBe(1);
    const denied = dispatchTool("agent", { tool: "finalize" }, handlers, (e) => events.push(e.action));
    expect(denied.ok).toBe(false);
    if (!denied.ok) expect(denied.code).toBe("E_PERM");
    expect(called).toBe(1);
    expect(events).toEqual(["allowed", "rejected"]);
  });

  it("force 被拒；未注册工具返回 E_ARGS", () => {
    const audit: string[] = [];
    const denied = dispatchTool("agent", { tool: "write_prose", force: true }, {}, (e) => audit.push(e.action));
    expect(denied.ok).toBe(false);
    const missing = dispatchTool("agent", { tool: "read_overview" }, {}, (e) => audit.push(e.action));
    expect(missing.ok).toBe(false);
    if (!missing.ok) expect(missing.code).toBe("E_ARGS");
    expect(audit).toEqual(["rejected", "rejected"]);
  });
});
