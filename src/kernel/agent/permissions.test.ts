import { describe, expect, it } from "vitest";
import { AGENT_TOOLS, canUse } from "./permissions";

describe("agent permissions", () => {
  it("Agent 能写正文/章纲但不能定稿/切书/收发书包/force", () => {
    expect(canUse("agent", "write_prose").ok).toBe(true);
    expect(canUse("agent", "write_outline").ok).toBe(true);
    for (const tool of ["finalize", "approve_layer", "switch_book", "pack_import", "pack_export", "write_review", "append_audit"] as const) {
      const result = canUse("agent", tool);
      expect(result.ok).toBe(false);
      if (!result.ok) expect(result.code).toBe("E_PERM");
    }
    expect(canUse("agent", "write_prose", { force: true }).ok).toBe(false);
  });

  it("审读方只读与写审读报告；作者可定稿", () => {
    expect(canUse("reviewer", "write_review").ok).toBe(true);
    expect(canUse("reviewer", "write_prose").ok).toBe(false);
    expect(canUse("author", "finalize").ok).toBe(true);
  });

  it("Agent 工具表就是允许表，没有隐藏工具", () => {
    const allowed = AGENT_TOOLS.filter((tool) => canUse("agent", tool).ok);
    expect(allowed).toEqual(AGENT_TOOLS);
  });
});
