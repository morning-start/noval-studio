//! 把 Agent 循环接到真实书稿：读工具读盘、写工具走 CAS 写入。
//!
//! 这是 `AgentEnv` 的生产实现。它不做裁决——裁决在循环里已过网关；
//! 它只负责「放行之后真的把动作做完」，并把结果作为观察交回模型。

use serde_json::json;

use crate::agent_loop::{AgentEnv, Applied};
use crate::book::BookResult;
use crate::shelf::AppState;
use crate::tools::{ToolCall, ToolSpec, ToolTurn};

/// 工具声明：只暴露给模型「能做什么」，参数 schema 与实现一致。
pub fn specs() -> Vec<ToolSpec> {
    let path_param = json!({
        "type": "object",
        "properties": { "rel": { "type": "string", "description": "书内相对路径，如 章节/正文/第001章.md" } },
        "required": ["rel"]
    });
    let write_param = json!({
        "type": "object",
        "properties": {
            "rel": { "type": "string" },
            "content": { "type": "string" },
            "baseRevision": { "type": "string", "description": "读到的版本；不填表示新建" }
        },
        "required": ["rel", "content"]
    });
    vec![
        ToolSpec { name: "read_chapter".into(), description: "读一章正文".into(), parameters: path_param.clone() },
        ToolSpec { name: "read_outline".into(), description: "读章纲/设定/大纲".into(), parameters: path_param.clone() },
        ToolSpec { name: "read_ledger".into(), description: "读账本（禁词、引证、风格基线）".into(), parameters: path_param },
        ToolSpec { name: "write_prose".into(), description: "写正文；带 baseRevision 做冲突检测".into(), parameters: write_param.clone() },
        ToolSpec { name: "write_outline".into(), description: "写章纲/设定/大纲".into(), parameters: write_param },
    ]
}

/// 真实环境：持有 AppState、当前 book/epoch，以及要回灌的历史。
pub struct BookEnv<'a> {
    pub state: &'a AppState,
    pub book_id: String,
    /// 运行开始时记下的 epoch；变了写入会被后端拒。
    pub epoch: u64,
    pub history: Vec<serde_json::Value>,
    /// 待回放的模型轮次；耗尽即收尾（真实模型由 llm 层产生）。
    pub pending: Vec<ToolTurn>,
}

impl<'a> BookEnv<'a> {
    pub fn new(state: &'a AppState, book_id: String, epoch: u64, pending: Vec<ToolTurn>) -> Self {
        BookEnv { state, book_id, epoch, history: Vec::new(), pending }
    }

    fn arg_str(call: &ToolCall, key: &str) -> Result<String, String> {
        call.arguments
            .get(key)
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("工具 {} 缺少参数 {key}", call.name))
    }
}

impl<'a> AgentEnv for BookEnv<'a> {
    fn specs(&self) -> Vec<ToolSpec> {
        specs()
    }

    fn call(
        &mut self,
        _history: &mut Vec<serde_json::Value>,
        _tools: &[ToolSpec],
    ) -> Result<ToolTurn, String> {
        if self.pending.is_empty() {
            return Ok(ToolTurn { text: String::new(), calls: Vec::new(), finished: true });
        }
        Ok(self.pending.remove(0))
    }

    fn apply(&mut self, call: &ToolCall) -> Result<Applied, String> {
        let rel = Self::arg_str(call, "rel")?;
        match call.name.as_str() {
            "read_chapter" | "read_outline" | "read_ledger" => {
                let out = self
                    .state
                    .read_active(&self.book_id, &rel)
                    .map_err(|e| format!("{}：{}", e.code, e.message))?;
                Ok(Applied {
                    revision: Some(out.revision.clone()),
                    observation: format!("读取成功（{} 字，revision {}）", out.content.chars().count(), &out.revision[..8.min(out.revision.len())]),
                })
            }
            "write_prose" | "write_outline" => {
                let content = Self::arg_str(call, "content")?;
                let base = call.arguments.get("baseRevision").and_then(|v| v.as_str());
                let out = self
                    .state
                    .write_active(&self.book_id, &rel, &content, base, self.epoch, false)
                    .map_err(|e| format!("{}：{}", e.code, e.message))?;
                Ok(Applied {
                    revision: Some(out.revision.clone()),
                    observation: format!("写入成功（{} 字，revision {}）", content.chars().count(), &out.revision[..8.min(out.revision.len())]),
                })
            }
            other => Err(format!("未知工具：{other}")),
        }
    }

    fn push_assistant(&mut self, turn: &ToolTurn) {
        self.history.push(json!({ "role": "assistant", "text": turn.text, "calls": turn.calls.len() }));
    }

    fn push_tool_result(&mut self, call: &ToolCall, observation: &str) {
        self.history.push(json!({ "role": "tool", "name": call.name, "observation": observation }));
    }
}

/// 只在单测里构造 AppState 用的辅助。
#[cfg(test)]
pub mod test_support {
    use super::*;
    use crate::agent_loop::{run, Limits, StopReason};
    use crate::tools::ToolCall;
    use std::fs;
    use std::path::PathBuf;

    fn temp_state() -> (AppState, PathBuf, String) {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let shelf: PathBuf = std::env::temp_dir().join(format!("noval-env-{stamp}"));
        fs::create_dir_all(&shelf).unwrap();
        let state = AppState::new();
        state.boot(Some(shelf.to_string_lossy().into_owned())).unwrap();
        let created = state.create("测试书").unwrap();
        let book_id = created.id.clone();
        (state, shelf, book_id)
    }

    fn call(name: &str, rel: &str, content: Option<&str>, base: Option<&str>) -> ToolCall {
        let mut args = serde_json::Map::new();
        args.insert("rel".into(), json!(rel));
        if let Some(c) = content {
            args.insert("content".into(), json!(c));
        }
        if let Some(b) = base {
            args.insert("baseRevision".into(), json!(b));
        }
        ToolCall { id: format!("c-{name}"), name: name.into(), arguments: serde_json::Value::Object(args) }
    }

    #[test]
    fn writes_real_prose_and_reports_revision() {
        let (state, shelf, book_id) = temp_state();
        let epoch = state.active().map(|a| a.epoch).unwrap_or(1);
        let pending = vec![
            ToolTurn { text: "开始写".into(), calls: vec![call("write_prose", "章节/正文/第001章.md", Some("灯下有人。"), None)], finished: true },
            ToolTurn { text: "写完了".into(), calls: vec![], finished: true },
        ];
        let mut env = BookEnv::new(&state, book_id.clone(), epoch, pending);
        let out = run(&mut env, Limits::default()).unwrap();
        assert_eq!(out.stop, StopReason::Finished);
        let disk = state.read_active(&book_id, "章节/正文/第001章.md").unwrap();
        assert_eq!(disk.content, "灯下有人。", "必须真的落盘");
        fs::remove_dir_all(shelf).ok();
    }

    #[test]
    fn stale_epoch_write_is_refused_by_backend() {
        let (state, shelf, book_id) = temp_state();
        let epoch = state.active().map(|a| a.epoch).unwrap_or(1);
        let pending = vec![ToolTurn {
            text: "".into(),
            calls: vec![call("write_prose", "章节/正文/第001章.md", Some("旧 epoch"), None)],
            finished: true,
        }];
        // 故意用过期的 epoch
        let mut env = BookEnv::new(&state, book_id.clone(), epoch + 99, pending);
        let out = run(&mut env, Limits::default()).unwrap();
        assert_eq!(out.stop, StopReason::Finished, "落盘失败不算越权，回到 Finished");
        let step = &out.steps[0];
        assert_eq!(step.code.as_deref(), Some("E_IO"));
        assert!(state.read_active(&book_id, "章节/正文/第001章.md").is_err(), "旧 epoch 不得写盘");
        fs::remove_dir_all(shelf).ok();
    }

    #[test]
    fn reading_a_missing_file_reports_error_not_panic() {
        let (state, shelf, book_id) = temp_state();
        let epoch = state.active().map(|a| a.epoch).unwrap_or(1);
        let pending = vec![ToolTurn {
            text: "".into(),
            calls: vec![call("read_chapter", "章节/正文/第999章.md", None, None)],
            finished: true,
        }];
        let mut env = BookEnv::new(&state, book_id.clone(), epoch, pending);
        let out = run(&mut env, Limits::default()).unwrap();
        assert_eq!(out.steps[0].code.as_deref(), Some("E_IO"));
        assert!(env.history.iter().any(|h| h["observation"].as_str().unwrap_or("").contains("E_")));
        fs::remove_dir_all(shelf).ok();
    }
}
