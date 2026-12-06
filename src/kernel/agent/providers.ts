/**
 * 模型层：三个 Provider 的统一抽象。
 *
 * 设计要点：
 *   - 只依赖 fetch，不引 SDK：三者都是 HTTP + JSON，引 SDK 只会让打包变重、版本互相打架。
 *   - 统一成「一次请求 → 一段文本 + 用量」，工具调用与流式留到下一层，先证明连通。
 *   - 密钥不进代码、不进日志：只从调用方传进来，错误信息里做脱敏。
 */

export type ProviderId = "openai" | "response" | "anthropic";

export type ChatMessage = {
  role: "system" | "user" | "assistant";
  content: string;
};

export type ChatRequest = {
  model: string;
  messages: ChatMessage[];
  /** 上限由调用方给，Provider 不许自己放大。 */
  maxTokens?: number;
  temperature?: number;
  signal?: AbortSignal;
};

export type ChatUsage = {
  input: number;
  output: number;
};

export type ChatResult = {
  text: string;
  model: string;
  usage: ChatUsage;
  /** 原始响应里的 id，便于对账与复现。 */
  requestId?: string;
};

export type ProviderError = {
  code: "E_KEY" | "E_NET" | "E_HTTP" | "E_SHAPE";
  status?: number;
  message: string;
  /** 服务端返回的错误码，如 insufficient_quota。 */
  upstream?: string;
};

export type Provider = {
  id: ProviderId;
  label: string;
  defaultModel: string;
  chat(req: ChatRequest, apiKey: string): Promise<ChatResult>;
};

function fail(code: ProviderError["code"], message: string, status?: number, upstream?: string): never {
  const error: ProviderError = { code, message, status, upstream };
  throw Object.assign(new Error(message), { providerError: error });
}

/** 错误信息脱敏：密钥绝不进日志。 */
export function redact(text: string, apiKey: string): string {
  if (!apiKey) return text;
  return text.split(apiKey).join("sk-***");
}

async function postJson(
  url: string,
  apiKey: string,
  headers: Record<string, string>,
  body: unknown,
  signal?: AbortSignal,
): Promise<Record<string, unknown>> {
  if (!apiKey.trim()) fail("E_KEY", "缺少 API 密钥");
  let response: Response;
  try {
    response = await fetch(url, {
      method: "POST",
      headers: { "content-type": "application/json", ...headers },
      body: JSON.stringify(body),
      signal,
    });
  } catch (e) {
    fail("E_NET", redact(String((e as Error)?.message ?? e), apiKey));
  }
  const raw = await response.text();
  let parsed: Record<string, unknown> = {};
  try {
    parsed = raw ? (JSON.parse(raw) as Record<string, unknown>) : {};
  } catch {
    fail("E_SHAPE", "响应不是 JSON：" + redact(raw.slice(0, 200), apiKey), response.status);
  }
  if (!response.ok) {
    const err = parsed.error as { message?: string; code?: string; type?: string } | undefined;
    fail(
      "E_HTTP",
      redact(err?.message ?? "HTTP " + response.status, apiKey),
      response.status,
      err?.code ?? err?.type,
    );
  }
  return parsed;
}

function readUsage(usage: unknown, inputKey: string, outputKey: string): ChatUsage {
  const u = (usage ?? {}) as Record<string, number | undefined>;
  return { input: Number(u[inputKey] ?? 0), output: Number(u[outputKey] ?? 0) };
}

/** OpenAI Chat Completions（/v1/chat/completions）。 */
export const openaiProvider: Provider = {
  id: "openai",
  label: "OpenAI",
  defaultModel: "gpt-4o-mini",
  async chat(req, apiKey) {
    const body = {
      model: req.model,
      messages: req.messages,
      max_tokens: req.maxTokens ?? 1024,
      temperature: req.temperature ?? 1,
    };
    const json = await postJson(
      "https://api.openai.com/v1/chat/completions",
      apiKey,
      { authorization: "Bearer " + apiKey },
      body,
      req.signal,
    );
    const choices = json.choices as { message?: { content?: string } }[] | undefined;
    const text = choices?.[0]?.message?.content;
    if (typeof text !== "string") fail("E_SHAPE", "OpenAI 响应缺少 message.content");
    return {
      text,
      model: String(json.model ?? req.model),
      usage: readUsage(json.usage, "prompt_tokens", "completion_tokens"),
      requestId: typeof json.id === "string" ? json.id : undefined,
    };
  },
};

/** OpenAI Responses（/v1/responses）。 */
export const responseProvider: Provider = {
  id: "response",
  label: "OpenAI Responses",
  defaultModel: "gpt-4o-mini",
  async chat(req, apiKey) {
    const body = {
      model: req.model,
      input: req.messages.map((m) => ({ role: m.role, content: m.content })),
      max_output_tokens: req.maxTokens ?? 1024,
      temperature: req.temperature ?? 1,
    };
    const json = await postJson(
      "https://api.openai.com/v1/responses",
      apiKey,
      { authorization: "Bearer " + apiKey },
      body,
      req.signal,
    );
    const output = json.output as { type?: string; content?: { type?: string; text?: string }[] }[] | undefined;
    const texts: string[] = [];
    for (const item of output ?? []) {
      if (item.type !== "message") continue;
      for (const part of item.content ?? []) {
        if (part.type === "output_text" && typeof part.text === "string") texts.push(part.text);
      }
    }
    if (texts.length === 0 && typeof json.output_text === "string") texts.push(json.output_text);
    if (texts.length === 0) fail("E_SHAPE", "Responses 响应里没有 output_text");
    return {
      text: texts.join(""),
      model: String(json.model ?? req.model),
      usage: readUsage(json.usage, "input_tokens", "output_tokens"),
      requestId: typeof json.id === "string" ? json.id : undefined,
    };
  },
};

/** Anthropic Messages（/v1/messages）。 */
export const anthropicProvider: Provider = {
  id: "anthropic",
  label: "Anthropic",
  defaultModel: "claude-3-5-haiku-latest",
  async chat(req, apiKey) {
    const system = req.messages
      .filter((m) => m.role === "system")
      .map((m) => m.content)
      .join("\n\n");
    const messages = req.messages
      .filter((m) => m.role !== "system")
      .map((m) => ({ role: m.role, content: m.content }));
    const body = {
      model: req.model,
      max_tokens: req.maxTokens ?? 1024,
      temperature: req.temperature ?? 1,
      ...(system ? { system } : {}),
      messages,
    };
    const json = await postJson(
      "https://api.anthropic.com/v1/messages",
      apiKey,
      { "x-api-key": apiKey, "anthropic-version": "2023-06-01" },
      body,
      req.signal,
    );
    const content = json.content as { type?: string; text?: string }[] | undefined;
    const text = (content ?? [])
      .filter((c) => c.type === "text")
      .map((c) => c.text ?? "")
      .join("");
    if (!text) fail("E_SHAPE", "Anthropic 响应里没有 text 内容块");
    return {
      text,
      model: String(json.model ?? req.model),
      usage: readUsage(json.usage, "input_tokens", "output_tokens"),
      requestId: typeof json.id === "string" ? json.id : undefined,
    };
  },
};

export const providers: Record<ProviderId, Provider> = {
  openai: openaiProvider,
  response: responseProvider,
  anthropic: anthropicProvider,
};

export function getProvider(id: ProviderId): Provider {
  const provider = providers[id];
  if (!provider) fail("E_SHAPE", "未知 Provider：" + id);
  return provider;
}

/** 统一出口：按 id 选 Provider 并发一次请求。 */
export async function chatOnce(
  id: ProviderId,
  req: ChatRequest,
  apiKey: string,
): Promise<ChatResult> {
  return getProvider(id).chat(req, apiKey);
}
