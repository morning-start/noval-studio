//! 流式调用：读 SSE、抽增量、把工具调用收齐后交给上层。
//!
//! 这里只做「读流 → 发事件」，不写盘、不裁决。

use crate::book::{BookError, BookResult};
use crate::llm::{build_body, endpoint, headers, ChatArgs};
use crate::tools::{parse_sse_line, StreamEvent};

#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamSummary {
    pub text: String,
    pub lines: usize,
    pub tool_calls_seen: usize,
}

/// 读一整条 SSE 流，遇到事件就回调；回调返回 false 表示调用方要求中止。
pub async fn stream_chat<F>(args: &ChatArgs, mut on_event: F) -> BookResult<StreamSummary>
where
    F: FnMut(StreamEvent) -> bool,
{
    if args.api_key.trim().is_empty() {
        return Err(BookError::new("E_ARGS", "缺少 API 密钥"));
    }
    let url = endpoint(args)?;
    let mut body = build_body(args);
    body["stream"] = serde_json::Value::Bool(true);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| BookError::new("E_IO", format!("构建 HTTP 客户端失败：{e}")))?;
    let mut request = client.post(&url).json(&body);
    for (k, v) in headers(args) {
        request = request.header(k, v);
    }
    let response = request.send().await.map_err(|e| BookError::new("E_IO", format!("请求失败：{e}")))?;
    if !response.status().is_success() {
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        let preview: String = text.chars().take(200).collect();
        return Err(BookError::new(
            "E_IO",
            format!("{} {}", status.as_u16(), preview),
        ));
    }

    let mut stream = response.bytes_stream();
    let mut buffer = String::new();
    let mut summary = StreamSummary::default();

    use futures_util::StreamExt;
    'outer: while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| BookError::new("E_IO", format!("读取流失败：{e}")))?;
        buffer.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(idx) = buffer.find('\n') {
            let line: String = buffer.drain(..=idx).collect();
            summary.lines += 1;
            for event in parse_sse_line(&args.provider, &line) {
                match &event {
                    StreamEvent::Text(t) => summary.text.push_str(t),
                    StreamEvent::ToolCall(_) => summary.tool_calls_seen += 1,
                    _ => {}
                }
                if !on_event(event) {
                    break 'outer;
                }
            }
        }
    }
    Ok(summary)
}
