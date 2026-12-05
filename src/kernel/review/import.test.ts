import { describe, expect, it } from "vitest";
import { parseReviewReport } from "./import";

describe("review report import", () => {
  it("接受绑定当前 revision 的报告", () => {
    const result = parseReviewReport(
      JSON.stringify({ conclusion: "pass", scope: { from: 1, to: 3 }, revisions: ["r1"] }),
      "r1",
    );
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.value.current).toBe(true);
      expect(result.value.warning).toBeNull();
    }
  });

  it("旧 revision 仍可保存，但明确警告", () => {
    const result = parseReviewReport(
      JSON.stringify({ conclusion: "pass", scope: { from: 1, to: 3 }, revisions: ["r0"] }),
      "r1",
    );
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.value.current).toBe(false);
      expect(result.value.warning).toContain("旧报告");
    }
  });

  it("拒绝非法 JSON / 结论 / scope / revisions", () => {
    expect(parseReviewReport("{", "r1").ok).toBe(false);
    expect(parseReviewReport(JSON.stringify({ conclusion: "maybe", scope: { from: 1, to: 2 }, revisions: ["r1"] }), "r1").ok).toBe(false);
    expect(parseReviewReport(JSON.stringify({ conclusion: "pass", scope: { from: 0, to: 2 }, revisions: ["r1"] }), "r1").ok).toBe(false);
    expect(parseReviewReport(JSON.stringify({ conclusion: "pass", scope: { from: 1, to: 2 }, revisions: [] }), "r1").ok).toBe(false);
  });
});
