import { afterEach, describe, expect, it } from "vitest";
import { hasKey, keyFor, maskedKey, llmSettings, setSessionKey } from "./llm";

afterEach(() => {
  setSessionKey("");
});

describe("llm settings", () => {
  it("会话密钥优先，且只显示末四位", () => {
    setSessionKey("sk-abcdef1234");
    expect(keyFor("openai")).toBe("sk-abcdef1234");
    expect(maskedKey("openai")).toBe("****1234");
    expect(hasKey("openai")).toBe(true);
  });

  it("没有密钥时为空，不伪造占位", () => {
    setSessionKey("");
    expect(maskedKey("anthropic")).not.toContain("sk-");
    expect(llmSettings.sessionKey).toBe("");
  });
});
