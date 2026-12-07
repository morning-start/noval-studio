#!/usr/bin/env node
const base = (process.env.BASE || "http://192.168.30.34:3425/v1").replace(/\/$/, "");
const key = process.env.K || "";

async function post(path, body) {
  const res = await fetch(base + path, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: "Bearer " + key },
    body: JSON.stringify(body),
  });
  const text = await res.text();
  return { status: res.status, json: (() => { try { return JSON.parse(text); } catch { return null; } })(), raw: text };
}

const simple = await post("/chat/completions", { model: "group/free", max_tokens: 20, messages: [{ role: "user", content: "Reply exactly: OK" }] });
console.log("simple:", simple.status, JSON.stringify(simple.json?.choices?.[0]?.message?.content));

const withTools = await post("/chat/completions", {
  model: "group/free",
  max_tokens: 300,
  messages: [{ role: "user", content: "Read chapter 001 using the tool." }],
  tools: [{ type: "function", function: { name: "read_chapter", description: "Read a chapter body file", parameters: { type: "object", properties: { rel: { type: "string" } }, required: ["rel"] } } }],
  tool_choice: "auto",
});
console.log("tools:", withTools.status, "finish=", withTools.json?.choices?.[0]?.finish_reason);
console.log("tool_calls:", JSON.stringify(withTools.json?.choices?.[0]?.message?.tool_calls));
if (!withTools.json) console.log("raw:", withTools.raw.slice(0, 200));
