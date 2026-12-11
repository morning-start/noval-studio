#!/usr/bin/env node
/**
 * 本地假网关：说 OpenAI 的形状，用来在没有真网关时验证 HTTP 往返。
 *
 * 用法：node scripts/dev/mock-gateway.mjs [port]
 *   POST /v1/chat/completions  非流式：第一次给 write_prose，之后给收尾文本
 *                              stream:true 时按 SSE 回增量
 *   GET  /v1/models            存活探针
 *
 * 环境变量：REL 覆盖写入路径，BASE 伪造过期 baseRevision（用于制造执行失败）。
 */
import http from "node:http";

const port = Number(process.argv[2] || 18080);
const WRITE_REL = process.env.REL || "章节/正文/第011章.md";
const WRITE_BASE = process.env.BASE || "";
let callCount = 0;
// 用 MOCK_DELAY 毫秒延迟响应，便于制造「运行中切书」的时间窗。
const DELAY = Number(process.env.MOCK_DELAY || 0);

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
  const args = { rel: WRITE_REL, content: PROSE };
  if (WRITE_BASE) args.baseRevision = WRITE_BASE;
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
                arguments: JSON.stringify(args),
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
  for (const ch of text.split("")) {
    res.write("data: " + JSON.stringify({ choices: [{ delta: { content: ch } }] }) + "\n\n");
  }
  res.write("data: " + JSON.stringify({ choices: [{ delta: {}, finish_reason: "stop" }] }) + "\n\n");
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

    // 判定用「请求里有没有我们的回灌摘要」，而不是全局调用次数——
    // 次数会被探针/重试打乱，导致同一个测试时而给 tool_call 时而给文本。
    const isFollowUp = raw.includes("到目前为止的执行结果");
    const round = hasTools && !isFollowUp ? toolCallRound() : textRound();
    const finish = () => {
      if (streaming) return sse(res, round);
      return json(res, 200, round);
    };
    if (DELAY > 0) return setTimeout(finish, DELAY);
    return finish();
  });
});

server.listen(port, "127.0.0.1", () => {
  console.log(`mock gateway on http://127.0.0.1:${port}/v1`);
});
