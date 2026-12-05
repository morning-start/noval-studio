import { describe, expect, it } from "vitest";
import { parseOutlineMarkdown } from "./outline";

const fence = String.fromCharCode(96).repeat(3);

describe("outline parser", () => {
  it("取 json 代码块里的结构化章纲", () => {
    const md = "# 第001章\n\n" + fence + "json\n" + JSON.stringify({ title: "灯灭之前", hook: { question: "?" } }) + "\n" + fence + "\n";
    const outline = parseOutlineMarkdown(md);
    expect(outline?.title).toBe("灯灭之前");
    expect(outline?.hook?.question).toBe("?");
  });

  it("没有代码块或 JSON 坏了返回 null", () => {
    expect(parseOutlineMarkdown("# 没有块")).toBeNull();
    expect(parseOutlineMarkdown(fence + "json\n{\n" + fence)).toBeNull();
  });
});
