#!/usr/bin/env node
/**
 * 真实连通探针：打一次三家接口，打印 HTTP 状态与解析后的首段文本。
 *
 *   node scripts/dev/llm-probe.mjs <baseUrl> <apiKey> [model]
 *
 * 例：node scripts/dev/llm-probe.mjs http://192.168.30.34:3425/v1 sk-xxx group/free
 */
const [baseArg, keyArg, modelArg] = process.argv.slice(2);
const base = (baseArg || process.env.NOVAL_LLM_BASE_URL || "").replace(/\/$/, "");
const key = keyArg || process.env.NOVAL_LLM_KEY || "";
const model = modelArg || process.env.NOVAL_LLM_MODEL || "group/free";

if (!base || !key) {
  console.log("用法：node scripts/dev/llm-probe.mjs <baseUrl> <apiKey> [model]");
  process.exit(2);
}

const prompt = "Reply exactly: OK";

const cases = [
  {
    id: "openai",
    path: "/chat/completions",
    headers: { authorization: "Bearer " + key },
    body: { model, max_tokens: 32, messages: [{ role: "user", content: prompt }] },
    pick: (j) => j?.choices?.[0]?.message?.content,
    usage: (j) => [j?.usage?.prompt_tokens, j?.usage?.completion_tokens],
  },
  {
    id: "response",
    path: "/responses",
    headers: { authorization: "Bearer " + key },
    body: { model, max_output_tokens: 32, input: [{ role: "user", content: prompt }] },
    pick: (j) =>
      (j?.output || [])
        .filter((o) => o.type === "message")
        .flatMap((o) => o.content || [])
        .filter((c) => c.type === "output_text")
        .map((c) => c.text)
        .join(""),
    usage: (j) => [j?.usage?.input_tokens, j?.usage?.output_tokens],
  },
  {
    id: "anthropic",
    path: "/messages",
    headers: { "x-api-key": key, "anthropic-version": "2023-06-01" },
    body: { model, max_tokens: 32, messages: [{ role: "user", content: prompt }] },
    pick: (j) => (j?.content || []).filter((c) => c.type === "text").map((c) => c.text).join(""),
    usage: (j) => [j?.usage?.input_tokens, j?.usage?.output_tokens],
  },
];

const redact = (s) => String(s ?? "").split(key).join("sk-***");

for (const c of cases) {
  try {
    const res = await fetch(base + c.path, {
      method: "POST",
      headers: { "content-type": "application/json", ...c.headers },
      body: JSON.stringify(c.body),
    });
    const raw = await res.text();
    let json = null;
    try {
      json = JSON.parse(raw);
    } catch {
      console.log(c.id.padEnd(10), "SHAPE   HTTP " + res.status + "  " + redact(raw.slice(0, 200)));
      continue;
    }
    if (!res.ok) {
      console.log(c.id.padEnd(10), "FAIL    HTTP " + res.status + "  " + redact(json?.error?.message ?? json?.error?.code ?? ""));
      continue;
    }
    const text = c.pick(json);
    const [input, output] = c.usage(json);
    const ok = typeof text === "string" && text.trim().length > 0;
    console.log(
      c.id.padEnd(10),
      (ok ? "OK" : "EMPTY") + "    model=" + (json.model ?? model) + "  tokens=" + input + "/" + output + "  text=" + JSON.stringify(text),
    );
  } catch (e) {
    console.log(c.id.padEnd(10), "NETERR  " + redact(e?.message ?? e));
  }
}
