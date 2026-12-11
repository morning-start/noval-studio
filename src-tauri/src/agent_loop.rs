//! Agent 循环：模型给工具调用 → 网关裁决 → 落盘 → 把结果回灌 → 再问模型。
//!
//! 三条硬规则：
//!   - 每一轮的工具调用都要过网关；网关拒绝即终止本轮运行，不重试绕行
//!   - 轮次与工具调用次数都有上限，超了停而不是无限自转
//!   - 每一步都留痕：谁的调用、裁决结果、落盘版本
//!
//! 模型与文件读写都由调用方注入，便于单测与替换。

use serde::{Deserialize, Serialize};

use crate::agent_gateway::{decide, Actor, Tool, ToolRequest};
use crate::tools::{ToolCall, ToolSpec, ToolTurn};

/// 一次运行的上限：防止模型自转把书改乱。
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub max_rounds: u32,
    pub max_tool_calls: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { max_rounds: 8, max_tool_calls: 16 }
    }
}

/// 一行运行记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepLog {
    pub round: u32,
    pub tool: String,
    pub path: Option<String>,
    pub allowed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StopReason {
    /// 模型不再调工具，给出了最终答复
    Finished,
    /// 作者按了「中断」：轮次之间停下
    Interrupted,
    /// 被网关拒绝
    Rejected,
    /// 到达轮次或调用次数上限
    Limit,
    /// 写到一半书被切走（epoch 变了）：立刻停，不再问模型
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunOutcome {
    pub stop: StopReason,
    pub rounds: u32,
    pub tool_calls: u32,
    pub final_text: String,
    pub steps: Vec<StepLog>,
}

/// 一次工具的落盘结果。
#[derive(Debug, Clone)]
pub struct Applied {
    pub revision: Option<String>,
    pub observation: String,
}

/// 由调用方实现：与模型说话、执行工具、记录历史。
pub trait AgentEnv {
    /// 作者是否按了「中断」。默认不中断，脚本化环境不用管。
    fn cancelled(&self) -> bool {
        false
    }
    fn specs(&self) -> Vec<ToolSpec>;
    /// 发一轮请求，返回模型这一轮说了什么、要调什么。
    fn call(&mut self, history: &mut Vec<serde_json::Value>, tools: &[ToolSpec]) -> Result<ToolTurn, String>;
    /// 把工具调用落盘；返回给模型看的观察结果。
    fn apply(&mut self, call: &ToolCall) -> Result<Applied, String>;
    /// 把助手消息与工具结果写回历史（供下一轮）。
    fn push_assistant(&mut self, turn: &ToolTurn);
    fn push_tool_result(&mut self, call: &ToolCall, observation: &str);
}

/// 工具名 → 网关里的工具枚举；未知工具直接判为拒绝。
pub fn tool_of(name: &str) -> Option<Tool> {
    Some(match name {
        "read_overview" => Tool::ReadOverview,
        "read_chapter" => Tool::ReadChapter,
        "read_outline" => Tool::ReadOutline,
        "read_world" => Tool::ReadWorld,
        "read_ledger" => Tool::ReadLedger,
        "read_readiness" => Tool::ReadReadiness,
        "read_audit" => Tool::ReadAudit,
        "write_prose" => Tool::WriteProse,
        "write_outline" => Tool::WriteOutline,
        "write_world" => Tool::WriteWorld,
        "write_volume" => Tool::WriteVolume,
        "write_event_chain" => Tool::WriteEventChain,
        "write_summary" => Tool::WriteSummary,
        "finalize" => Tool::Finalize,
        "write_review" => Tool::WriteReview,
        _ => return None,
    })
}

/// 这两个码都表示「这次运行所属的书已经不是活动书了」。
fn is_book_switch_error(code: &str) -> bool {
    code == "E_SWITCHING" || code == "E_NOT_ACTIVE_BOOK"
}

/// 从「错误码：原因」里取出错误码；认不出来就归为 E_IO。
pub fn error_code_of(message: &str) -> String {
    let head = message.split(['：', ':']).next().unwrap_or("").trim();
    let looks_like_code = head.len() >= 3
        && head.len() <= 24
        && head.starts_with("E_")
        && head.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit());
    if looks_like_code {
        head.to_string()
    } else {
        "E_IO".to_string()
    }
}

/// 从工具参数里取路径（约定的字段名 rel）。
pub fn path_of(call: &ToolCall) -> Option<String> {
    call.arguments.get("rel").and_then(|v| v.as_str()).map(str::to_string)
}

/// 主循环。任何一步被拒都立即停止，不尝试绕过。
pub fn run<E: AgentEnv>(env: &mut E, limits: Limits) -> Result<RunOutcome, String> {
    let specs = env.specs();
    let mut history: Vec<serde_json::Value> = Vec::new();
    let mut steps: Vec<StepLog> = Vec::new();
    let mut rounds = 0u32;
    let mut calls_done = 0u32;
    let mut final_text = String::new();

    loop {
        // 中断在轮次之间生效：一轮请求已经在路上，就让它回来再停。
        if env.cancelled() {
            return Ok(RunOutcome { stop: StopReason::Interrupted, rounds, tool_calls: calls_done, final_text, steps });
        }
        if rounds >= limits.max_rounds {
            return Ok(RunOutcome { stop: StopReason::Limit, rounds, tool_calls: calls_done, final_text, steps });
        }
        rounds += 1;
        let turn = env.call(&mut history, &specs)?;
        // 模型刚回来的这一轮也要看一眼：中断后不再落盘。
        if env.cancelled() {
            return Ok(RunOutcome { stop: StopReason::Interrupted, rounds, tool_calls: calls_done, final_text, steps });
        }
        if !turn.text.is_empty() {
            final_text = turn.text.clone();
        }
        if turn.calls.is_empty() {
            return Ok(RunOutcome { stop: StopReason::Finished, rounds, tool_calls: calls_done, final_text, steps });
        }

        env.push_assistant(&turn);
        for call in &turn.calls {
            if calls_done >= limits.max_tool_calls {
                return Ok(RunOutcome { stop: StopReason::Limit, rounds, tool_calls: calls_done, final_text, steps });
            }
            calls_done += 1;
            let path = path_of(call);
            let request = ToolRequest {
                actor: Actor::Agent,
                tool: match tool_of(&call.name) {
                    Some(tool) => tool,
                    None => {
                        // 未知工具：拒绝，并把原因回灌给模型，让它自己纠正。
                        let message = format!("未知工具：{}", call.name);
                        steps.push(StepLog {
                            round: rounds,
                            tool: call.name.clone(),
                            path,
                            allowed: false,
                            code: Some("E_ARGS".into()),
                            message: Some(message.clone()),
                            revision: None,
                        });
                        env.push_tool_result(call, &format!("拒绝：{message}"));
                        continue;
                    }
                },
                path: path.clone(),
                force: false,
            };
            let decision = decide(&request);
            if !decision.allowed {
                steps.push(StepLog {
                    round: rounds,
                    tool: call.name.clone(),
                    path,
                    allowed: false,
                    code: decision.code.clone(),
                    message: decision.message.clone(),
                    revision: None,
                });
                return Ok(RunOutcome { stop: StopReason::Rejected, rounds, tool_calls: calls_done, final_text, steps });
            }
            match env.apply(call) {
                Ok(applied) => {
                    steps.push(StepLog {
                        round: rounds,
                        tool: call.name.clone(),
                        path,
                        allowed: true,
                        code: None,
                        message: None,
                        revision: applied.revision.clone(),
                    });
                    env.push_tool_result(call, &applied.observation);
                }
                Err(err) => {
                    // 书被切走：继续跑只会对一本用户已经离开的书说话，立刻停。
                    // 两种码都算：切到别的书写时 active.id 先不匹配（E_NOT_ACTIVE_BOOK），
                    // 切回同一本或并发切换时靠 epoch 不匹配（E_SWITCHING）。
                    if is_book_switch_error(&error_code_of(&err)) {
                        steps.push(StepLog {
                            round: rounds,
                            tool: call.name.clone(),
                            path,
                            allowed: true,
                            code: Some(error_code_of(&err)),
                            message: Some(err.clone()),
                            revision: None,
                        });
                        return Ok(RunOutcome {
                            stop: StopReason::Cancelled,
                            rounds,
                            tool_calls: calls_done,
                            final_text,
                            steps,
                        });
                    }
                    // 其它落盘失败不是越权：把错误回灌，让模型决定下一步。
                    // 尽量保留原始错误码（BookEnv 以「错误码：原因」的形式给出），
                    // 否则界面只能看到笼统的 E_IO，分不清是冲突还是切书。
                    steps.push(StepLog {
                        round: rounds,
                        tool: call.name.clone(),
                        path,
                        allowed: true,
                        code: Some(error_code_of(&err)),
                        message: Some(err.clone()),
                        revision: None,
                    });
                    env.push_tool_result(call, &format!("执行失败：{err}"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ToolTurn;
    use serde_json::json;

    /// 按脚本逐轮返回的假模型。
    struct ScriptedEnv {
        script: Vec<ToolTurn>,
        cursor: usize,
        applied: Vec<ToolCall>,
        history: Vec<serde_json::Value>,
    }

    impl ScriptedEnv {
        fn new(script: Vec<ToolTurn>) -> Self {
            ScriptedEnv { script, cursor: 0, applied: Vec::new(), history: Vec::new() }
        }
    }

    impl AgentEnv for ScriptedEnv {
        fn specs(&self) -> Vec<ToolSpec> {
            vec![ToolSpec { name: "write_prose".into(), description: "写正文".into(), parameters: json!({"type":"object"}) }]
        }
        fn call(&mut self, _history: &mut Vec<serde_json::Value>, _tools: &[ToolSpec]) -> Result<ToolTurn, String> {
            let turn = self.script.get(self.cursor).cloned().unwrap_or(ToolTurn { text: "完".into(), calls: vec![], finished: true });
            self.cursor += 1;
            Ok(turn)
        }
        fn apply(&mut self, call: &ToolCall) -> Result<Applied, String> {
            self.applied.push(call.clone());
            Ok(Applied { revision: Some("rev-2".into()), observation: "已写入".into() })
        }
        fn push_assistant(&mut self, _turn: &ToolTurn) {}
        fn push_tool_result(&mut self, call: &ToolCall, observation: &str) {
            self.history.push(json!({"tool": call.name, "obs": observation}));
        }
    }

    fn call(name: &str, rel: Option<&str>) -> ToolCall {
        ToolCall {
            id: format!("c-{name}"),
            name: name.into(),
            arguments: rel.map(|r| json!({ "rel": r })).unwrap_or_else(|| json!({})),
        }
    }

    #[test]
    fn loops_until_model_stops_calling_tools() {
        let mut env = ScriptedEnv::new(vec![
            ToolTurn { text: "先看看".into(), calls: vec![call("read_chapter", Some("章节/正文/第001章.md"))], finished: true },
            ToolTurn { text: "写完了".into(), calls: vec![], finished: true },
        ]);
        let out = run(&mut env, Limits::default()).unwrap();
        assert_eq!(out.stop, StopReason::Finished);
        assert_eq!(out.rounds, 2);
        assert_eq!(out.tool_calls, 1);
        assert_eq!(out.final_text, "写完了");
        assert_eq!(out.steps.len(), 1);
        assert_eq!(out.steps[0].revision.as_deref(), Some("rev-2"));
    }

    #[test]
    fn gateway_rejection_stops_the_run_at_once() {
        let mut env = ScriptedEnv::new(vec![
            ToolTurn { text: "".into(), calls: vec![call("finalize", None)], finished: true },
            ToolTurn { text: "不该到这里".into(), calls: vec![], finished: true },
        ]);
        let out = run(&mut env, Limits::default()).unwrap();
        assert_eq!(out.stop, StopReason::Rejected);
        assert_eq!(out.steps[0].code.as_deref(), Some("E_PERM"));
        assert!(env.applied.is_empty(), "被拒的调用不得落盘");
        assert_eq!(env.cursor, 1, "被拒后不得再问模型");
    }

    #[test]
    fn writing_into_evidence_zone_is_rejected_by_gateway() {
        let mut env = ScriptedEnv::new(vec![ToolTurn {
            text: "".into(),
            calls: vec![call("write_prose", Some("审读/报告.json"))],
            finished: true,
        }]);
        let out = run(&mut env, Limits::default()).unwrap();
        assert_eq!(out.stop, StopReason::Rejected);
        assert!(env.applied.is_empty());
    }

    #[test]
    fn unknown_tool_is_reported_back_and_loop_continues() {
        let mut env = ScriptedEnv::new(vec![
            ToolTurn { text: "".into(), calls: vec![call("rm_rf", None)], finished: true },
            ToolTurn { text: "改主意了".into(), calls: vec![], finished: true },
        ]);
        let out = run(&mut env, Limits::default()).unwrap();
        assert_eq!(out.stop, StopReason::Finished);
        assert_eq!(out.steps[0].code.as_deref(), Some("E_ARGS"));
        assert!(env.applied.is_empty());
        assert!(env.history.iter().any(|h| h["obs"].as_str().unwrap_or("").contains("未知工具")));
    }

    #[test]
    fn round_limit_stops_infinite_self_looping() {
        let spin = vec![ToolTurn {
            text: "".into(),
            calls: vec![call("read_chapter", Some("章节/正文/第001章.md"))],
            finished: true,
        }];
        let mut env = ScriptedEnv::new((0..20).map(|_| spin[0].clone()).collect());
        let out = run(&mut env, Limits { max_rounds: 3, max_tool_calls: 100 }).unwrap();
        assert_eq!(out.stop, StopReason::Limit);
        assert_eq!(out.rounds, 3);
    }

    #[test]
    fn tool_call_limit_stops_a_burst() {
        let burst = ToolTurn {
            text: "".into(),
            calls: (0..5).map(|i| call("read_chapter", Some(&format!("章节/正文/第00{i}章.md")))).collect(),
            finished: true,
        };
        let mut env = ScriptedEnv::new(vec![burst.clone(), burst.clone(), burst]);
        let out = run(&mut env, Limits { max_rounds: 10, max_tool_calls: 6 }).unwrap();
        assert_eq!(out.stop, StopReason::Limit);
        assert_eq!(out.tool_calls, 6);
    }

    #[test]
    fn switching_book_mid_run_cancels_immediately() {
        // 假模型想连写两次；第二次的写入会遇到切书（E_SWITCHING）。
        struct SwitchingEnv {
            calls: u32,
        }
        impl AgentEnv for SwitchingEnv {
            fn specs(&self) -> Vec<ToolSpec> {
                Vec::new()
            }
            fn call(&mut self, _h: &mut Vec<serde_json::Value>, _t: &[ToolSpec]) -> Result<ToolTurn, String> {
                self.calls += 1;
                Ok(ToolTurn {
                    text: String::new(),
                    calls: vec![ToolCall {
                        id: format!("c{}", self.calls),
                        name: "write_prose".into(),
                        arguments: json!({ "rel": "章节/正文/第001章.md" }),
                    }],
                    finished: true,
                })
            }
            fn apply(&mut self, _call: &ToolCall) -> Result<Applied, String> {
                Err("E_SWITCHING：写请求来自旧 epoch".into())
            }
            fn push_assistant(&mut self, _turn: &ToolTurn) {}
            fn push_tool_result(&mut self, _call: &ToolCall, _obs: &str) {}
        }

        let mut env = SwitchingEnv { calls: 0 };
        let out = run(&mut env, Limits::default()).unwrap();
        assert_eq!(out.stop, StopReason::Cancelled);
        assert_eq!(out.steps[0].code.as_deref(), Some("E_SWITCHING"));
        assert_eq!(env.calls, 1, "切书后不得再向模型发请求");
    }

    #[test]
    fn interruption_is_checked_between_rounds() {
        struct Env {
            stop: bool,
            calls: u32,
        }
        impl AgentEnv for Env {
            fn cancelled(&self) -> bool {
                self.stop
            }
            fn specs(&self) -> Vec<ToolSpec> {
                Vec::new()
            }
            fn call(&mut self, _h: &mut Vec<serde_json::Value>, _t: &[ToolSpec]) -> Result<ToolTurn, String> {
                self.calls += 1;
                Ok(ToolTurn { text: "半句".into(), calls: Vec::new(), finished: true })
            }
            fn apply(&mut self, _c: &ToolCall) -> Result<Applied, String> {
                unreachable!("没有工具调用就到不了这里")
            }
            fn push_assistant(&mut self, _t: &ToolTurn) {}
            fn push_tool_result(&mut self, _c: &ToolCall, _o: &str) {}
        }

        // 一开始就按过中断：不该发任何一次模型请求。
        let mut env = Env { stop: true, calls: 0 };
        let out = run(&mut env, Limits::default()).unwrap();
        assert_eq!(out.stop, StopReason::Interrupted);
        assert_eq!(env.calls, 0, "已中断就不该再发请求");
        assert_eq!(out.rounds, 0);
    }

    #[test]
    fn interruption_after_the_model_returns_does_not_write() {
        // 请求在途时按下中断：模型回来了也不能落盘。
        struct Env {
            calls: u32,
        }
        impl AgentEnv for Env {
            fn cancelled(&self) -> bool {
                self.calls > 0
            }
            fn specs(&self) -> Vec<ToolSpec> {
                Vec::new()
            }
            fn call(&mut self, _h: &mut Vec<serde_json::Value>, _t: &[ToolSpec]) -> Result<ToolTurn, String> {
                self.calls += 1;
                Ok(ToolTurn {
                    text: String::new(),
                    calls: vec![ToolCall {
                        id: "c1".into(),
                        name: "write_prose".into(),
                        arguments: json!({ "rel": "章节/正文/第001章.md" }),
                    }],
                    finished: true,
                })
            }
            fn apply(&mut self, _c: &ToolCall) -> Result<Applied, String> {
                panic!("中断后不该落盘");
            }
            fn push_assistant(&mut self, _t: &ToolTurn) {}
            fn push_tool_result(&mut self, _c: &ToolCall, _o: &str) {}
        }

        let mut env = Env { calls: 0 };
        let out = run(&mut env, Limits::default()).unwrap();
        assert_eq!(out.stop, StopReason::Interrupted);
        assert!(out.steps.is_empty(), "中断后不得产生任何一步");
    }

    #[test]
    fn switching_to_another_book_also_cancels() {
        // 切到别的书时 write_active 先判 active.id，返回 E_NOT_ACTIVE_BOOK——
        // 这同样是「书被切走」，不能当成普通失败继续跑。
        struct Env {
            calls: u32,
        }
        impl AgentEnv for Env {
            fn specs(&self) -> Vec<ToolSpec> {
                Vec::new()
            }
            fn call(&mut self, _h: &mut Vec<serde_json::Value>, _t: &[ToolSpec]) -> Result<ToolTurn, String> {
                self.calls += 1;
                Ok(ToolTurn {
                    text: String::new(),
                    calls: vec![ToolCall {
                        id: format!("c{}", self.calls),
                        name: "write_prose".into(),
                        arguments: json!({ "rel": "章节/正文/第001章.md" }),
                    }],
                    finished: true,
                })
            }
            fn apply(&mut self, _c: &ToolCall) -> Result<Applied, String> {
                Err("E_NOT_ACTIVE_BOOK：活动书是 B，不是 A".into())
            }
            fn push_assistant(&mut self, _t: &ToolTurn) {}
            fn push_tool_result(&mut self, _c: &ToolCall, _o: &str) {}
        }

        let mut env = Env { calls: 0 };
        let out = run(&mut env, Limits::default()).unwrap();
        assert_eq!(out.stop, StopReason::Cancelled);
        assert_eq!(out.steps[0].code.as_deref(), Some("E_NOT_ACTIVE_BOOK"));
        assert_eq!(env.calls, 1, "换书后不得再请求模型");
    }

    #[test]
    fn execution_errors_keep_their_original_code() {
        assert_eq!(error_code_of("E_SWITCHING：写请求来自旧 epoch"), "E_SWITCHING");
        assert_eq!(error_code_of("E_CONFLICT: 版本冲突"), "E_CONFLICT");
        assert_eq!(error_code_of("写入磁盘失败"), "E_IO");
        assert_eq!(error_code_of("E_：太短"), "E_IO");
    }

    #[test]
    fn unknown_tool_names_are_not_mapped_by_guessing() {
        assert_eq!(tool_of("write_prose"), Some(Tool::WriteProse));
        assert_eq!(tool_of("Write_Prose"), None);
        assert_eq!(tool_of("write-prose"), None);
        assert_eq!(tool_of("rm_rf"), None);
    }
}
