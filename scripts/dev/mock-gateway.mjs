#!/usr/bin/env node
/**
 * 本地假网关：说 OpenAI 的形状，用来在没有真网关时验证 HTTP 往返。
 *
 * 它不是"假装成功"——它按 OpenAI 协议回 tool_calls / SSE 增量，
 * 让 llm::chat_raw、tools::parse_tool_calls、stream.rs 真的走一遍网络。
 *
 * 用法：node scripts/dev/mock-gateway.mjs [port]
 *   POST /v1/chat/completions   非流式：第一轮给 write_prose，第二轮给收尾文本
 *                               stream:true 时按 SSE 回增量
 *   GET  /v1/models             存活探针
 */
import http from "node:http";

const port = Number(process.argv[2] || 18080);
let callCount = 0;

const PROSE = "灯下长街的第一句：他把旧钟放在灯下，听见齿轮里有风。";

function json(res, code, body) {
  const text = JSON.stringify(body);
  res.writeHead(code, {
    "content-type": "application/json; charset=utf-8",
    "content-length": Buffer.byteLength(text),
  });
  res.end(text);
}

function toolCallRound() {
  return {
    id: "chatcmpl-mock-1",
    object: "chat.completion",
    model: "mock-model",
    choices: [
      {
        index: 0,
        finish_reason: "tool_calls",
        message: {
          role: "assistant",
          content: null,
          tool_calls: [
            {
              id: "call_mock_1",
              type: "function",
              function: {
                name: "write_prose",
                arguments: JSON.stringify({
                  rel: "章节/正文/第011章.md",
                  content: PROSE,
                }),
              },
            },
          ],
        },
      },
    ],
    usage: { prompt_tokens: 12, completion_tokens: 8 },
  };
}

function textRound() {
  return {
    id: "chatcmpl-mock-2",
    object: "chat.completion",
    model: "mock-model",
    choices: [
      {
        index: 0,
        finish_reason: "stop",
        message: { role: "assistant", content: "写完了，第011章已落盘。" },
      },
    ],
    usage: { prompt_tokens: 20, completion_tokens: 6 },
  };
}

function sse(res, round) {
  res.writeHead(200, {
    "content-type": "text/event-stream; charset=utf-8",
    "cache-control": "no-cache",
    connection: "keep-alive",
  });
  const text = round.choices[0].message.content ?? "";
  // 按字切片，模拟真实增量
  for (const ch of text.split("")) {
    res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: ch } }] })}\n\n`);
  }
  res.write(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "stop" }] })}\n\n`);
  res.write("data: [DONE]\n\n");
  res.end();
}

const server = http.createServer((req, res) => {
  const url = new URL(req.url, "http://localhost");
  if (req.method === "GET" && url.pathname === "/v1/models") {
    return json(res, 200, { data: [{ id: "mock-model", object: "model" }] });
  }
  if (req.method !== "POST" || url.pathname !== "/v1/chat/completions") {
    return json(res, 404, { error: { message: "not found" } });
  }

  let raw = "";
  req.on("data", (chunk) => (raw += chunk));
  req.on("end", () => {
    let body = {};
    try {
      body = JSON.parse(raw);
    } catch {
      return json(res, 400, { error: { message: "bad json" } });
    }
    const hasTools = Array.isArray(body.tools) && body.tools.length > 0;
    const streaming = body.stream === true;
    callCount += 1;

    // 带工具且第一次被问：给一个 tool_call。之后给收尾文本。
    const round = hasTools && callCount % 2 === 1 ? toolCallRound() : textRound();
    if (streaming) return sse(res, round);
    return json(res, 200, round);
  });
});

server.listen(port, "127.0.0.1", () => {
  console.log(`mock gateway on http://127.0.0.1:${port}/v1`);
});
