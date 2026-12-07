//! 模型调用走 Rust 侧：避开 webview 的 CORS，也让密钥不必进页面上下文。
//!
//! Provider 的请求形状与前端 `kernel/agent/providers.ts` 保持一致：
//! 三家接口的路径、鉴权头、消息结构都由调用方指定，这里只负责发出去与取回文本。

use crate::book::{BookError, BookResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatTurn {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatArgs {
    /// openai | response | anthropic
    pub provider: String,
    /// 网关根地址（含 /v1）；留空用官方端点。
    #[serde(default)]
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub messages: Vec<ChatTurn>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub temperature: Option<f32>,
    /// 允许明文 http（局域网网关）。
    #[serde(default)]
    pub allow_insecure: bool,
    /// 声明给模型的工具；空表示不启用工具调用。
    #[serde(default)]
    pub tools: Vec<crate::tools::ToolSpec>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatResult {
    pub text: String,
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub request_id: Option<String>,
}

fn official(provider: &str) -> BookResult<&'static str> {
    match provider {
        "openai" | "response" => Ok("https://api.openai.com/v1"),
        "anthropic" => Ok("https://api.anthropic.com/v1"),
        other => Err(BookError::new("E_ARGS", format!("未知 Provider：{other}"))),
    }
}

fn path_for(provider: &str) -> BookResult<&'static str> {
    match provider {
        "openai" => Ok("/chat/completions"),
        "response" => Ok("/responses"),
        "anthropic" => Ok("/messages"),
        other => Err(BookError::new("E_ARGS", format!("未知 Provider：{other}"))),
    }
}

/// 组请求体：三家形状不同，都按官方文档来。
pub fn build_body(args: &ChatArgs) -> serde_json::Value {
    let max = args.max_tokens.unwrap_or(1024);
    let temp = args.temperature.unwrap_or(1.0);
    match args.provider.as_str() {
        "openai" => serde_json::json!({
            "model": args.model,
            "messages": args.messages.iter().map(|m| serde_json::json!({"role": m.role, "content": m.content})).collect::<Vec<_>>(),
            "max_tokens": max,
            "temperature": temp,
            "tools": if args.tools.is_empty() { serde_json::Value::Null } else { crate::tools::openai_tools(&args.tools) },
        }),
        "response" => serde_json::json!({
            "model": args.model,
            "input": args.messages.iter().map(|m| serde_json::json!({"role": m.role, "content": m.content})).collect::<Vec<_>>(),
            "max_output_tokens": max,
            "temperature": temp,
        }),
        _ => {
            let system: Vec<&str> = args
                .messages
                .iter()
                .filter(|m| m.role == "system")
                .map(|m| m.content.as_str())
                .collect();
            let mut body = serde_json::json!({
                "model": args.model,
                "max_tokens": max,
                "temperature": temp,
                "messages": args.messages.iter().filter(|m| m.role != "system").map(|m| serde_json::json!({"role": m.role, "content": m.content})).collect::<Vec<_>>(),
            });
            if !args.tools.is_empty() {
                body["tools"] = crate::tools::anthropic_tools(&args.tools);
            }
            if !system.is_empty() {
                body["system"] = serde_json::Value::String(system.join("\n\n"));
            }
            body
        }
    }
}

/// 从响应里取正文：Responses 只认 output_text，Anthropic 只认 text 块。
pub fn extract_text(provider: &str, json: &serde_json::Value) -> Option<String> {
    match provider {
        "openai" => json
            .get("choices")?
            .get(0)?
            .get("message")?
            .get("content")?
            .as_str()
            .map(str::to_string),
        "response" => {
            let mut out = String::new();
            for item in json.get("output")?.as_array()? {
                if item.get("type").and_then(|v| v.as_str()) != Some("message") {
                    continue;
                }
                for part in item.get("content").and_then(|v| v.as_array()).map(|v| v.as_slice()).unwrap_or(&[]) {
                    if part.get("type").and_then(|v| v.as_str()) == Some("output_text") {
                        if let Some(text) = part.get("text").and_then(|v| v.as_str()) {
                            out.push_str(text);
                        }
                    }
                }
            }
            if out.is_empty() {
                json.get("output_text")?.as_str().map(str::to_string)
            } else {
                Some(out)
            }
        }
        _ => {
            let mut out = String::new();
            for part in json.get("content")?.as_array()? {
                if part.get("type").and_then(|v| v.as_str()) == Some("text") {
                    if let Some(text) = part.get("text").and_then(|v| v.as_str()) {
                        out.push_str(text);
                    }
                }
            }
            if out.is_empty() { None } else { Some(out) }
        }
    }
}

fn usage_of(provider: &str, json: &serde_json::Value) -> (u64, u64) {
    let u = json.get("usage");
    let pick = |k: &str| u.and_then(|v| v.get(k)).and_then(|v| v.as_u64()).unwrap_or(0);
    if provider == "openai" {
        (pick("prompt_tokens"), pick("completion_tokens"))
    } else {
        (pick("input_tokens"), pick("output_tokens"))
    }
}

pub fn endpoint(args: &ChatArgs) -> BookResult<String> {
    let base = if args.base_url.trim().is_empty() {
        official(&args.provider)?.to_string()
    } else {
        args.base_url.trim().trim_end_matches('/').to_string()
    };
    if base.starts_with("http://") && !args.allow_insecure {
        return Err(BookError::new("E_ARGS", "明文 http 需要显式允许"));
    }
    Ok(base + path_for(&args.provider)?)
}

/// HTTP 头：Anthropic 用 x-api-key + 版本号，其余用 Bearer。
pub fn headers(args: &ChatArgs) -> Vec<(String, String)> {
    let mut out = vec![("content-type".to_string(), "application/json".to_string())];
    if args.provider == "anthropic" {
        out.push(("x-api-key".into(), args.api_key.clone()));
        out.push(("anthropic-version".into(), "2023-06-01".into()));
    } else {
        out.push(("authorization".into(), format!("Bearer {}", args.api_key)));
    }
    out
}

/// 发一次请求，返回原始 JSON。工具调用需要它，`chat` 只是在其上取文本。
pub async fn chat_raw(args: ChatArgs) -> BookResult<serde_json::Value> {
    if args.api_key.trim().is_empty() {
        return Err(BookError::new("E_ARGS", "缺少 API 密钥"));
    }
    let url = endpoint(&args)?;
    let body = build_body(&args);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| BookError::new("E_IO", format!("构建 HTTP 客户端失败：{e}")))?;
    let mut req = client.post(&url).json(&body);
    for (k, v) in headers(&args) {
        req = req.header(k, v);
    }
    let res = req.send().await.map_err(|e| BookError::new("E_IO", format!("请求失败：{e}")))?;
    let status = res.status();
    let text = res.text().await.map_err(|e| BookError::new("E_IO", format!("读取响应失败：{e}")))?;
    let json: serde_json::Value = serde_json::from_str(&text)
        .map_err(|_| BookError::new("E_IO", format!("响应不是 JSON：{}", &text[..text.len().min(200)])))?;
    if !status.is_success() {
        let msg = json
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
            .unwrap_or("HTTP 错误");
        return Err(BookError::new("E_IO", format!("{} {}", status.as_u16(), msg)));
    }
    Ok(json)
}

pub async fn chat(args: ChatArgs) -> BookResult<ChatResult> {
    let provider = args.provider.clone();
    let model_hint = args.model.clone();
    let json = chat_raw(args).await?;
    let text = extract_text(&provider, &json)
        .ok_or_else(|| BookError::new("E_IO", "响应里没有正文"))?;
    let (input_tokens, output_tokens) = usage_of(&provider, &json);
    Ok(ChatResult {
        text,
        model: json
            .get("model")
            .and_then(|m| m.as_str())
            .unwrap_or(&model_hint)
            .to_string(),
        input_tokens,
        output_tokens,
        request_id: json.get("id").and_then(|v| v.as_str()).map(str::to_string),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn args(provider: &str) -> ChatArgs {
        ChatArgs {
            provider: provider.into(),
            base_url: String::new(),
            api_key: "k".into(),
            model: "m".into(),
            messages: vec![
                ChatTurn { role: "system".into(), content: "你是编辑".into() },
                ChatTurn { role: "user".into(), content: "写一段".into() },
            ],
            max_tokens: Some(32),
            temperature: Some(0.5),
            allow_insecure: false,
            tools: Vec::new(),
        }
    }

    #[test]
    fn endpoint_picks_official_or_gateway() {
        assert_eq!(endpoint(&args("openai")).unwrap(), "https://api.openai.com/v1/chat/completions");
        assert_eq!(endpoint(&args("anthropic")).unwrap(), "https://api.anthropic.com/v1/messages");
        let mut gw = args("response");
        gw.base_url = "http://10.0.0.2:3425/v1/".into();
        assert!(endpoint(&gw).is_err(), "明文 http 未允许要拒绝");
        gw.allow_insecure = true;
        assert_eq!(endpoint(&gw).unwrap(), "http://10.0.0.2:3425/v1/responses");
    }

    #[test]
    fn unknown_provider_is_refused() {
        assert_eq!(endpoint(&args("nope")).unwrap_err().code, "E_ARGS");
    }

    #[test]
    fn anthropic_moves_system_to_top_level() {
        let body = build_body(&args("anthropic"));
        assert_eq!(body["system"], "你是编辑");
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
        assert_eq!(body["messages"][0]["role"], "user");
    }

    #[test]
    fn openai_keeps_system_in_messages() {
        let body = build_body(&args("openai"));
        assert_eq!(body["messages"].as_array().unwrap().len(), 2);
        assert!(body.get("system").is_none());
    }

    #[test]
    fn extract_skips_non_message_and_reasoning() {
        let responses = json!({
            "output": [
                {"type": "reasoning", "content": [{"type": "output_text", "text": "不该取"}]},
                {"type": "message", "content": [{"type": "output_text", "text": "正文"}]}
            ]
        });
        assert_eq!(extract_text("response", &responses).unwrap(), "正文");
        let anthropic = json!({"content": [{"type": "text", "text": "答"}]});
        assert_eq!(extract_text("anthropic", &anthropic).unwrap(), "答");
        let openai = json!({"choices": [{"message": {"content": "你好"}}]});
        assert_eq!(extract_text("openai", &openai).unwrap(), "你好");
    }

    #[test]
    fn headers_match_provider_conventions() {
        let a = headers(&args("anthropic"));
        assert!(a.iter().any(|(k, _)| k == "x-api-key"));
        let o = headers(&args("openai"));
        assert!(o.iter().any(|(k, v)| k == "authorization" && v.starts_with("Bearer ")));
    }

    #[test]
    fn usage_maps_both_conventions() {
        let o = json!({"usage": {"prompt_tokens": 8, "completion_tokens": 1}});
        assert_eq!(usage_of("openai", &o), (8, 1));
        let a = json!({"usage": {"input_tokens": 16, "output_tokens": 2}});
        assert_eq!(usage_of("anthropic", &a), (16, 2));
    }
}
