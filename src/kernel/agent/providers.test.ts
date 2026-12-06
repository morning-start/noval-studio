import { afterEach, describe, expect, it, vi } from "vitest";
import { anthropicProvider, chatOnce, openaiProvider, redact, responseProvider } from "./providers";

const originalFetch = globalThis.fetch;

function mockFetch(status: number, body: unknown): ReturnType<typeof vi.fn> {
  const fn = vi.fn(async () => new Response(JSON.stringify(body), { status }));
  globalThis.fetch = fn as unknown as typeof fetch;
  return fn;
}

afterEach(() => {
  globalThis.fetch = originalFetch;
});

describe("providers", () => {
  it("OpenAI：解析 chat/completions 文本与用量", async () => {
    const fn = mockFetch(200, {
      id: "cmpl-1",
      model: "gpt-4o-mini",
      choices: [{ message: { content: "你好" } }],
      usage: { prompt_tokens: 10, completion_tokens: 3 },
    });
    const out = await chatOnce("openai", { model: "gpt-4o-mini", messages: [{ role: "user", content: "hi" }] }, "k1");
    expect(out.text).toBe("你好");
    expect(out.usage).toEqual({ input: 10, output: 3 });
    expect(out.requestId).toBe("cmpl-1");
    const [url, init] = fn.mock.calls[0] as [string, RequestInit];
    expect(url).toBe("https://api.openai.com/v1/chat/completions");
    expect((init.headers as Record<string, string>).authorization).toBe("Bearer k1");
  });

  it("Responses：只取 output_text，跳过非 message 项", async () => {
    mockFetch(200, {
      id: "resp-1",
      model: "gpt-4o-mini",
      output: [
        { type: "reasoning", content: [{ type: "text", text: "不该取" }] },
        { type: "message", content: [{ type: "output_text", text: "正文片段" }] },
      ],
      usage: { input_tokens: 7, output_tokens: 4 },
    });
    const out = await responseProvider.chat({ model: "m", messages: [{ role: "user", content: "hi" }] }, "k2");
    expect(out.text).toBe("正文片段");
    expect(out.usage).toEqual({ input: 7, output: 4 });
  });

  it("Anthropic：system 抽出来放顶层，其余进 messages", async () => {
    const fn = mockFetch(200, {
      id: "msg-1",
      model: "claude",
      content: [{ type: "text", text: "答" }],
      usage: { input_tokens: 5, output_tokens: 2 },
    });
    const out = await anthropicProvider.chat(
      {
        model: "claude",
        messages: [
          { role: "system", content: "你是编辑" },
          { role: "user", content: "看这段" },
        ],
      },
      "k3",
    );
    expect(out.text).toBe("答");
    const [url, init] = fn.mock.calls[0] as [string, RequestInit];
    expect(url).toBe("https://api.anthropic.com/v1/messages");
    const body = JSON.parse(String(init.body)) as { system?: string; messages: unknown[] };
    expect(body.system).toBe("你是编辑");
    expect(body.messages).toHaveLength(1);
    expect((init.headers as Record<string, string>)["anthropic-version"]).toBe("2023-06-01");
  });

  it("缺密钥直接拒绝，不发请求", async () => {
    const fn = mockFetch(200, {});
    await expect(openaiProvider.chat({ model: "m", messages: [] }, "  ")).rejects.toThrow(/密钥/);
    expect(fn).not.toHaveBeenCalled();
  });

  it("HTTP 错误带上状态码，且密钥被脱敏", async () => {
    mockFetch(401, { error: { message: "bad key sk-leak-123", code: "invalid_api_key" } });
    await expect(
      openaiProvider.chat({ model: "m", messages: [{ role: "user", content: "x" }] }, "sk-leak-123"),
    ).rejects.toMatchObject({
      providerError: { code: "E_HTTP", status: 401, message: "bad key sk-***", upstream: "invalid_api_key" },
    });
  });

  it("脱敏函数不残留密钥", () => {
    expect(redact("a sk-secret b", "sk-secret")).toBe("a sk-*** b");
    expect(redact("无密钥", "")).toBe("无密钥");
  });
});
