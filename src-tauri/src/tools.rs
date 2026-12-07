//! 工具调用（function calling）与流式输出：协议层，不涉及模型厂商差异。
//!
//! 三家形状不同，但都收敛到同一个「模型说要调哪个工具、参数是什么」：
//!   - OpenAI / 网关：`choices[0].message.tool_calls[]`，`arguments` 是 JSON 字符串
//!   - Anthropic：`content[]` 里 `type:"tool_use"`，`input` 已是对象
//! 这里只做归一化；裁决与落盘由网关层负责。

use crate::book::{BookError, BookResult};
use serde::{Deserialize, Serialize};

/// 一个工具声明：名字、说明、JSON Schema 参数。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// 模型请求的一次工具调用（已归一化）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolTurn {
    /// 助手这一轮说了什么（可能为空）。
    pub text: String,
    /// 要调用的工具；空表示模型直接给答案。
    pub calls: Vec<ToolCall>,
    /// 是否还有后续（流式结束标记）。
    pub finished: bool,
}

/// 把归一化的工具调用转成 OpenAI 形状的请求体片段。
pub fn openai_tools(specs: &[ToolSpec]) -> serde_json::Value {
    serde_json::Value::Array(
        specs
            .iter()
            .map(|s| {
                serde_json::json!({
                    "type": "function",
                    "function": {
                        "name": s.name,
                        "description": s.description,
                        "parameters": s.parameters,
                    }
                })
            })
            .collect(),
    )
}

/// Anthropic 的工具声明形状（顶层数组，不是 type/function 包一层）。
pub fn anthropic_tools(specs: &[ToolSpec]) -> serde_json::Value {
    serde_json::Value::Array(
        specs
            .iter()
            .map(|s| {
                serde_json::json!({
                    "name": s.name,
                    "description": s.description,
                    "input_schema": s.parameters,
                })
            })
            .collect(),
    )
}

/// 工具结果回填：OpenAI 用 role:"tool" 消息，Anthropic 用 tool_result 内容块。
pub fn tool_result_message(provider: &str, call: &ToolCall, output: &str) -> serde_json::Value {
    match provider {
        "anthropic" => serde_json::json!({
            "role": "user",
            "content": [{
                "type": "tool_result",
                "tool_use_id": call.id,
                "content": output,
            }]
        }),
        _ => serde_json::json!({
            "role": "tool",
            "tool_call_id": call.id,
            "content": output,
        }),
    }
}

/// 助手发出工具调用后，需要先把这条消息放回历史，模型才知道自己调过。
pub fn assistant_tool_message(provider: &str, turn: &ToolTurn) -> serde_json::Value {
    match provider {
        "anthropic" => {
            let mut blocks: Vec<serde_json::Value> = Vec::new();
            if !turn.text.is_empty() {
                blocks.push(serde_json::json!({ "type": "text", "text": turn.text }));
            }
            for call in &turn.calls {
                blocks.push(serde_json::json!({
                    "type": "tool_use",
                    "id": call.id,
                    "name": call.name,
                    "input": call.arguments,
                }));
            }
            serde_json::json!({ "role": "assistant", "content": blocks })
        }
        _ => {
            let calls: Vec<serde_json::Value> = turn
                .calls
                .iter()
                .map(|c| {
                    serde_json::json!({
                        "id": c.id,
                        "type": "function",
                        "function": {
                            "name": c.name,
                            "arguments": serde_json::to_string(&c.arguments).unwrap_or_else(|_| "{}".into()),
                        }
                    })
                })
                .collect();
            serde_json::json!({
                "role": "assistant",
                "content": if turn.text.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(turn.text.clone()) },
                "tool_calls": calls,
            })
        }
    }
}

/// 从非流式响应里取工具调用。
pub fn parse_tool_calls(provider: &str, json: &serde_json::Value) -> BookResult<ToolTurn> {
    let text = crate::llm::extract_text(provider, json).unwrap_or_default();
    if provider == "anthropic" {
        let mut calls = Vec::new();
        if let Some(blocks) = json.get("content").and_then(|c| c.as_array()) {
            for block in blocks {
                if block.get("type").and_then(|t| t.as_str()) != Some("tool_use") {
                    continue;
                }
                let id = block.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                let name = block.get("name").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                let arguments = block.get("input").cloned().unwrap_or(serde_json::json!({}));
                if name.is_empty() || id.is_empty() {
                    return Err(BookError::new("E_IO", "Anthropic tool_use 缺少 id 或 name"));
                }
                calls.push(ToolCall { id, name, arguments });
            }
        }
        return Ok(ToolTurn { text, calls, finished: true });
    }

    let mut calls = Vec::new();
    let raw = json
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("tool_calls"))
        .and_then(|t| t.as_array());
    for item in raw.into_iter().flatten() {
        let id = item.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
        let func = item.get("function").cloned().unwrap_or(serde_json::json!({}));
        let name = func.get("name").and_then(|v| v.as_str()).unwrap_or_default().to_string();
        // arguments 是字符串形式的 JSON；解析失败要报错，不能静默当空对象。
        let raw_args = func.get("arguments").and_then(|v| v.as_str()).unwrap_or("{}");
        let arguments: serde_json::Value = serde_json::from_str(raw_args)
            .map_err(|e| BookError::new("E_SCHEMA", format!("工具参数不是合法 JSON：{e}")))?;
        if name.is_empty() || id.is_empty() {
            return Err(BookError::new("E_IO", "tool_calls 缺少 id 或 name"));
        }
        calls.push(ToolCall { id, name, arguments });
    }
    Ok(ToolTurn { text, calls, finished: true })
}

/// 流式增量：一行 SSE 的解析结果。
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    /// 正文增量
    Text(String),
    /// 一个工具调用的完整参数（收齐后才会出现）
    ToolCall(ToolCall),
    /// 结束
    Done,
    /// 其他事件（心跳、用量等），调用方可忽略
    Other,
}

/// 解析一行 SSE（不含 "data: " 前缀），返回 0..n 个事件。
/// 这是纯函数：网络与缓冲由调用方负责，便于用打桩数据测协议。
pub fn parse_sse_line(provider: &str, line: &str) -> Vec<StreamEvent> {
    let payload = line.trim();
    if payload.is_empty() || payload.starts_with(':') || payload.starts_with("event:") {
        return Vec::new();
    }
    let data = match payload.strip_prefix("data:") {
        Some(rest) => rest.trim(),
        None => payload,
    };
    if data == "[DONE]" {
        return vec![StreamEvent::Done];
    }
    let json: serde_json::Value = match serde_json::from_str(data) {
        Ok(j) => j,
        Err(_) => return vec![StreamEvent::Other],
    };

    if provider == "anthropic" {
        return match json.get("type").and_then(|t| t.as_str()) {
            Some("content_block_delta") => json
                .get("delta")
                .and_then(|d| d.get("text"))
                .and_then(|t| t.as_str())
                .map(|t| vec![StreamEvent::Text(t.to_string())])
                .unwrap_or_else(|| vec![StreamEvent::Other]),
            Some("message_stop") => vec![StreamEvent::Done],
            _ => vec![StreamEvent::Other],
        };
    }

    // Responses 流式：事件名在 type 上
    if provider == "response" {
        return match json.get("type").and_then(|t| t.as_str()) {
            Some("response.output_text.delta") => json
                .get("delta")
                .and_then(|d| d.as_str())
                .map(|t| vec![StreamEvent::Text(t.to_string())])
                .unwrap_or_else(|| vec![StreamEvent::Other]),
            Some("response.completed") => vec![StreamEvent::Done],
            _ => vec![StreamEvent::Other],
        };
    }

    // OpenAI chat.completion.chunk
    let mut out = Vec::new();
    let choices = match json.get("choices").and_then(|c| c.as_array()) {
        Some(c) => c,
        None => return vec![StreamEvent::Other],
    };
    for choice in choices {
        let delta = choice.get("delta").cloned().unwrap_or(serde_json::json!({}));
        if let Some(text) = delta.get("content").and_then(|c| c.as_str()) {
            if !text.is_empty() {
                out.push(StreamEvent::Text(text.to_string()));
            }
        }
        if let Some(tool_calls) = delta.get("tool_calls").and_then(|t| t.as_array()) {
            // 增量里的 arguments 是分片的，这里只在拿到完整一段时产出一个调用；
            // 真正的拼接由调用方按 index 累积，parsing 只报告「这一片是什么」。
            for call in tool_calls {
                let id = call.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                let name = call
                    .get("function")
                    .and_then(|f| f.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let args = call
                    .get("function")
                    .and_then(|f| f.get("arguments"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !name.is_empty() && serde_json::from_str::<serde_json::Value>(args).is_ok() {
                    out.push(StreamEvent::ToolCall(ToolCall {
                        id,
                        name,
                        arguments: serde_json::from_str(args).unwrap_or(serde_json::json!({})),
                    }));
                }
            }
        }
        if choice.get("finish_reason").and_then(|f| f.as_str()).is_some() {
            out.push(StreamEvent::Done);
        }
    }
    out
}

/// 流式缓冲：按 index 累积 arguments 分片，直到 finish 才交付完整调用。
#[derive(Debug, Default)]
pub struct ToolCallAccumulator {
    parts: Vec<(String, String, String)>,
}

impl ToolCallAccumulator {
    pub fn push(&mut self, index: usize, id: &str, name: &str, arguments_delta: &str) {
        while self.parts.len() <= index {
            self.parts.push((String::new(), String::new(), String::new()));
        }
        let slot = &mut self.parts[index];
        if !id.is_empty() {
            slot.0.push_str(id);
        }
        if !name.is_empty() {
            slot.1.push_str(name);
        }
        slot.2.push_str(arguments_delta);
    }

    pub fn finish(&self) -> BookResult<Vec<ToolCall>> {
        self.parts
            .iter()
            .map(|(id, name, args)| {
                let arguments: serde_json::Value = serde_json::from_str(args)
                    .map_err(|e| BookError::new("E_SCHEMA", format!("工具参数拼完不是合法 JSON：{e}")))?;
                Ok(ToolCall { id: id.clone(), name: name.clone(), arguments })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec() -> ToolSpec {
        ToolSpec {
            name: "write_prose".into(),
            description: "写入正文".into(),
            parameters: json!({ "type": "object", "properties": { "rel": { "type": "string" } }, "required": ["rel"] }),
        }
    }

    #[test]
    fn openai_and_anthropic_tool_shapes_differ() {
        let specs = vec![spec()];
        let o = openai_tools(&specs);
        assert_eq!(o[0]["type"], "function");
        assert_eq!(o[0]["function"]["name"], "write_prose");
        let a = anthropic_tools(&specs);
        assert_eq!(a[0]["name"], "write_prose");
        assert!(a[0].get("input_schema").is_some());
        assert!(a[0].get("function").is_none());
    }

    #[test]
    fn parse_openai_tool_calls_parses_argument_string() {
        let json = json!({
            "choices": [{
                "message": {
                    "content": null,
                    "tool_calls": [{
                        "id": "call_1",
                        "type": "function",
                        "function": { "name": "write_prose", "arguments": r#"{"rel":"章节/正文/第001章.md"}"# }
                    }]
                }
            }]
        });
        let turn = parse_tool_calls("openai", &json).unwrap();
        assert_eq!(turn.calls.len(), 1);
        assert_eq!(turn.calls[0].name, "write_prose");
        assert_eq!(turn.calls[0].arguments["rel"], "章节/正文/第001章.md");
    }

    #[test]
    fn bad_argument_json_is_an_error_not_empty_object() {
        let json = json!({
            "choices": [{ "message": { "tool_calls": [{ "id": "c", "function": { "name": "x", "arguments": r#"{oops"# } }] } }]
        });
        let err = parse_tool_calls("openai", &json).unwrap_err();
        assert_eq!(err.code, "E_SCHEMA");
    }

    #[test]
    fn parse_anthropic_tool_use_keeps_object_input() {
        let json = json!({
            "content": [
                { "type": "text", "text": "我来写" },
                { "type": "tool_use", "id": "tu_1", "name": "write_prose", "input": { "rel": "a.md" } }
            ]
        });
        let turn = parse_tool_calls("anthropic", &json).unwrap();
        assert_eq!(turn.text, "我来写");
        assert_eq!(turn.calls[0].arguments["rel"], "a.md");
    }

    #[test]
    fn tool_result_messages_match_provider_conventions() {
        let call = ToolCall { id: "c1".into(), name: "read_chapter".into(), arguments: json!({}) };
        let o = tool_result_message("openai", &call, "正文");
        assert_eq!(o["role"], "tool");
        assert_eq!(o["tool_call_id"], "c1");
        let a = tool_result_message("anthropic", &call, "正文");
        assert_eq!(a["content"][0]["type"], "tool_result");
        assert_eq!(a["content"][0]["tool_use_id"], "c1");
    }

    #[test]
    fn assistant_tool_message_round_trips_call() {
        let turn = ToolTurn {
            text: "".into(),
            calls: vec![ToolCall { id: "c1".into(), name: "write_prose".into(), arguments: json!({"rel":"a"}) }],
            finished: true,
        };
        let o = assistant_tool_message("openai", &turn);
        assert_eq!(o["tool_calls"][0]["function"]["name"], "write_prose");
        let a = assistant_tool_message("anthropic", &turn);
        assert_eq!(a["content"][0]["type"], "tool_use");
    }

    #[test]
    fn sse_text_delta_and_done() {
        let line = r#"data: {"choices":[{"delta":{"content":"灯"}}]}"#;
        assert_eq!(parse_sse_line("openai", line), vec![StreamEvent::Text("灯".into())]);
        assert_eq!(parse_sse_line("openai", "data: [DONE]"), vec![StreamEvent::Done]);
        let stop = r#"data: {"choices":[{"delta":{},"finish_reason":"stop"}]}"#;
        assert!(parse_sse_line("openai", stop).contains(&StreamEvent::Done));
    }

    #[test]
    fn sse_anthropic_and_responses_deltas() {
        let a = r#"data: {"type":"content_block_delta","delta":{"text":"影"}}"#;
        assert_eq!(parse_sse_line("anthropic", a), vec![StreamEvent::Text("影".into())]);
        let r = r#"data: {"type":"response.output_text.delta","delta":"光"}"#;
        assert_eq!(parse_sse_line("response", r), vec![StreamEvent::Text("光".into())]);
        assert_eq!(parse_sse_line("anthropic", r#"data: {"type":"message_stop"}"#), vec![StreamEvent::Done]);
    }

    #[test]
    fn accumulator_joins_fragments_until_complete() {
        let mut acc = ToolCallAccumulator::default();
        acc.push(0, "c1", "write_prose", r#"{"rel":"#);
        acc.push(0, "", "", r#""章节"}"#);
        let calls = acc.finish().unwrap();
        assert_eq!(calls[0].arguments["rel"], "章节");
    }

    #[test]
    fn accumulator_reports_broken_json() {
        let mut acc = ToolCallAccumulator::default();
        acc.push(0, "c1", "write_prose", "{oops");
        assert_eq!(acc.finish().unwrap_err().code, "E_SCHEMA");
    }
}
