//! 真实 HTTP 往返的验证：用进程内假网关证明请求/解析/流式都真的走过网络。
//!
//! 其它单测用注入闭包替代网络，测不到「body 是否合法」「SSE 是否按行到达」。
//! 这里起一个真 TCP 服务，说 OpenAI 的协议，让 reqwest 真的发一次请求。

#![cfg(test)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// 一次响应的种类。
#[derive(Clone)]
enum Reply {
    /// 非流式 JSON
    Json(String),
    /// SSE：每条是一行
    Sse(Vec<String>),
}

/// 起一个只服务 N 个请求的假网关，返回根地址。
fn serve(replies: Vec<Reply>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("绑定端口");
    let addr = listener.local_addr().expect("取地址");
    let counter = Arc::new(AtomicUsize::new(0));
    let replies = Arc::new(replies);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = match stream {
                Ok(s) => s,
                Err(_) => break,
            };
            let n = counter.fetch_add(1, Ordering::SeqCst);
            if n >= replies.len() {
                break;
            }
            // 读请求（到空行为止），再读 Content-Length 指定的 body。
            let mut raw = Vec::new();
            let mut buf = [0u8; 1024];
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(len) => {
                        raw.extend_from_slice(&buf[..len]);
                        if let Some(pos) = find_headers_end(&raw) {
                            let head = String::from_utf8_lossy(&raw[..pos]).to_string();
                            let content_length = head
                                .lines()
                                .find_map(|line| {
                                    let lower = line.to_ascii_lowercase();
                                    if lower.starts_with("content-length:") {
                                        lower.split(':').nth(1).and_then(|v| v.trim().parse::<usize>().ok())
                                    } else {
                                        None
                                    }
                                })
                                .unwrap_or(0);
                            if raw.len() >= pos + 4 + content_length {
                                break;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }

            match &replies[n] {
                Reply::Json(body) => {
                    let response = format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(response.as_bytes());
                }
                Reply::Sse(lines) => {
                    let mut response = String::from(
                        "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n",
                    );
                    // 用 chunked：每行一个 chunk，最后 0 长度收尾。
                    for line in lines {
                        let payload = format!("{line}\n\n");
                        response.push_str(&format!("{:x}\r\n{}\r\n", payload.len(), payload));
                    }
                    response.push_str("0\r\n\r\n");
                    let _ = stream.write_all(response.as_bytes());
                }
            }
            let _ = stream.flush();
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    });
    format!("http://{}", addr)
}

fn find_headers_end(raw: &[u8]) -> Option<usize> {
    raw.windows(4).position(|w| w == b"\r\n\r\n")
}

fn chat_args(base_url: &str, tools: Vec<crate::tools::ToolSpec>) -> crate::llm::ChatArgs {
    crate::llm::ChatArgs {
        provider: "openai".into(),
        base_url: base_url.to_string(),
        api_key: "mock-key".into(),
        model: "mock-model".into(),
        messages: vec![crate::llm::ChatTurn { role: "user".into(), content: "写第011章".into() }],
        max_tokens: Some(128),
        temperature: None,
        allow_insecure: true,
        tools,
    }
}

fn tool_spec() -> crate::tools::ToolSpec {
    crate::tools::ToolSpec {
        name: "write_prose".into(),
        description: "写正文".into(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": { "rel": { "type": "string" }, "content": { "type": "string" } },
            "required": ["rel", "content"]
        }),
    }
}

#[test]
fn chat_raw_over_real_http_returns_tool_call() {
    let body = serde_json::json!({
        "id": "chatcmpl-1",
        "model": "mock-model",
        "choices": [{
            "index": 0,
            "finish_reason": "tool_calls",
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{
                    "id": "call_1",
                    "type": "function",
                    "function": { "name": "write_prose", "arguments": "{\"rel\":\"章节/正文/第011章.md\",\"content\":\"灯下有人。\"}" }
                }]
            }
        }]
    })
    .to_string();
    let base = serve(vec![Reply::Json(body)]);
    let args = chat_args(&base, vec![tool_spec()]);
    let raw = tauri::async_runtime::block_on(crate::llm::chat_raw(args)).expect("请求成功");
    let turn = crate::tools::parse_tool_calls("openai", &raw).expect("解析成功");
    assert_eq!(turn.calls.len(), 1);
    assert_eq!(turn.calls[0].name, "write_prose");
    assert_eq!(turn.calls[0].arguments["rel"], "章节/正文/第011章.md");
    assert_eq!(turn.calls[0].arguments["content"], "灯下有人。");
}

#[test]
fn stream_chat_over_real_http_assembles_text() {
    let lines: Vec<String> = ["灯", "下", "有", "人", "。"]
        .iter()
        .map(|ch| format!("data: {}", serde_json::json!({ "choices": [{ "delta": { "content": ch } }] })))
        .collect();
    let mut all = lines;
    all.push("data: [DONE]".to_string());
    let base = serve(vec![Reply::Sse(all)]);
    let args = chat_args(&base, Vec::new());
    let mut seen = String::new();
    let summary = tauri::async_runtime::block_on(crate::stream::stream_chat(&args, |event| {
        if let crate::tools::StreamEvent::Text(t) = event {
            seen.push_str(&t);
        }
        true
    }))
    .expect("流式成功");
    assert_eq!(summary.text, "灯下有人。", "增量要按顺序拼起来");
    assert_eq!(seen, "灯下有人。", "回调也要收到同样的文本");
    assert!(summary.lines >= 5, "至少 5 行事件，实际 {}", summary.lines);
}

#[test]
fn stream_stops_when_caller_returns_false() {
    let lines: Vec<String> = (0..10)
        .map(|i| format!("data: {}", serde_json::json!({ "choices": [{ "delta": { "content": i.to_string() } }] })))
        .collect();
    let base = serve(vec![Reply::Sse(lines)]);
    let args = chat_args(&base, Vec::new());
    let mut count = 0;
    let summary = tauri::async_runtime::block_on(crate::stream::stream_chat(&args, |_| {
        count += 1;
        count < 3
    }))
    .expect("流式成功");
    assert_eq!(count, 3, "第三次回调返回 false 后应停止，实际 {count}");
    assert!(summary.lines < 10, "不该读完整个流");
}
