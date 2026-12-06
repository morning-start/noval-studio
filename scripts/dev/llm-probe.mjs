#!/usr/bin/env node
/**
 * 真实连通探针：用环境变量里的密钥真打一次三家接口。
 * 没有密钥时只报告「未配置」，绝不伪造成功。
 *   NOVAL_OPENAI_KEY=... NOVAL_ANTHROPIC_KEY=... node scripts/dev/llm-probe.mjs
 */
const cases = [
  { id: "openai", key: process.env.NOVAL_OPENAI_KEY, model: "gpt-4o-mini" },
  { id: "response", key: process.env.NOVAL_OPENAI_KEY, model: "gpt-4o-mini" },
  { id: "anthropic", key: process.env.NOVAL_ANTHROPIC_KEY, model: "claude-3-5-haiku-latest" },
];

const endpoints = {
  openai: "https://api.openai.com/v1/chat/completions",
  response: "https://api.openai.com/v1/responses",
  anthropic: "https://api.anthropic.com/v1/messages",
};

function body(id, model) {
  if (id === "anthropic") {
    return { model, max_tokens: 16, messages: [{ role: "user", content: "回复两个字：收到" }] };
  }
  if (id === "response") {
    return { model, max_output_tokens: 16, input: [{ role: "user", content: "回复两个字：收到" }] };
  }
  return { model, max_tokens: 16, messages: [{ role: "user", content: "回复两个字：收到" }] };
}

function headers(id, key) {
  if (id === "anthropic") return { "content-type": "application/json", "x-api-key": key, "anthropic-version": "2023-06-01" };
  return { "content-type": "application/json", authorization: "Bearer " + key };
}

for (const c of cases) {
  if (!c.key) {
    console.log(c.id.padEnd(10), "SKIP   未配置密钥");
    continue;
  }
  try {
    const res = await fetch(endpoints[c.id], {
      method: "POST",
      headers: headers(c.id, c.key),
      body: JSON.stringify(body(c.id, c.model)),
    });
    const text = await res.text();
    const ok = res.ok;
    const preview = text.slice(0, 120).replaceAll(c.key, "sk-***");
    console.log(c.id.padEnd(10), (ok ? "OK" : "FAIL") + "   " + res.status + "  " + preview);
  } catch (e) {
    console.log(c.id.padEnd(10), "NETERR " + String(e.message ?? e).replaceAll(c.key, "sk-***"));
  }
}
