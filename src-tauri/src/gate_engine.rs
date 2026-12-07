//! 门禁 4×12 判定：只聚合校验器结果，不重跑校验器。
//! 缺校验器或跑不了记 pending —— pending 永不显示为通过。
//!
//! 判定从前端 `kernel/gates` 迁来：判据属于后端，前端只展示。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateReport {
    pub chapter: u32,
    pub summary: GateSummary,
    pub gates: Vec<GateMain>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prose_revision: Option<String>,
    pub generated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateSummary {
    pub main_gates_passed: u32,
    pub main_gates_total: u32,
    pub items_passed: u32,
    pub items_total: u32,
    pub blocking: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateMain {
    pub id: String,
    pub name: String,
    pub pass: bool,
    pub items: Vec<GateItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateItem {
    pub id: u8,
    pub name: String,
    pub severity: String,
    pub verdict: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Envelope {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub blocking: Vec<Blocking>,
    #[serde(default)]
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Blocking {
    pub code: String,
    pub msg: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateInput {
    pub chapter: u32,
    #[serde(default)]
    pub outline: Option<serde_json::Value>,
    #[serde(default)]
    pub prose_text: String,
    #[serde(default)]
    pub env: GateEnv,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GateEnv {
    #[serde(default)]
    pub banned: Option<Envelope>,
    #[serde(default)]
    pub citation: Option<Envelope>,
    #[serde(default)]
    pub coverage: Option<Envelope>,
    #[serde(default)]
    pub world_check: Option<Envelope>,
    #[serde(default)]
    pub continuity: Option<Envelope>,
    #[serde(default)]
    pub cognition: Option<Envelope>,
    #[serde(default)]
    pub capacity: Option<Envelope>,
    #[serde(default)]
    pub style: Option<Envelope>,
}

pub const GATE_ITEMS: [(u8, &str, &str); 12] = [
    (1, "字数区间", "hard"),
    (2, "禁泄扫描", "hard"),
    (3, "引证入账", "hard"),
    (4, "计划遵循", "hard"),
    (5, "章末钩子", "hard"),
    (6, "疲劳词/AI 腔", "soft"),
    (7, "衔接四路", "hard"),
    (8, "世界图一致性", "hard"),
    (9, "认知边界", "soft"),
    (10, "伏笔动作", "hard"),
    (11, "承载力", "soft"),
    (12, "风格基线", "soft"),
];

const MAIN_GATES: [&str; 4] = ["合规与完整", "一致性", "结构", "质量"];
const MAIN_MEMBERS: [&[u8]; 4] = [&[1, 2, 5], &[3, 8, 9], &[4, 7, 10, 11], &[6, 12]];
const UNRUNNABLE: [&str; 5] = ["E_ARGS", "E_NO_LEDGER", "E_NO_BOOK", "E_SCHEMA", "E_NO_GRAPH"];

fn spec(id: u8) -> (String, String) {
    match GATE_ITEMS.iter().find(|(i, _, _)| *i == id) {
        Some((_, name, sev)) => (name.to_string(), sev.to_string()),
        None => panic!("未登记的门禁明细：{id}"),
    }
}

fn item(id: u8, verdict: &str, evidence: Option<String>) -> GateItem {
    let (name, severity) = spec(id);
    GateItem { id, name, severity, verdict: verdict.to_string(), evidence, metrics: None }
}

fn unrunnable(env: &Option<Envelope>) -> Option<String> {
    let env = env.as_ref()?;
    if let Some(err) = &env.error {
        return Some(format!("校验器出错：{err}"));
    }
    env.blocking.iter().find(|b| UNRUNNABLE.contains(&b.code.as_str())).map(|b| b.msg.clone())
}

fn num(data: &serde_json::Value, key: &str) -> Option<f64> {
    data.get(key).and_then(|v| v.as_f64())
}

fn count_word_chars(text: &str) -> usize {
    text.chars().filter(|c| !c.is_whitespace()).count()
}

pub fn compute(input: &GateInput) -> GateReport {
    let prose = &input.prose_text;
    let env = &input.env;
    let outline = input.outline.as_ref();
    let mut items: Vec<GateItem> = Vec::with_capacity(12);

    // 1 字数区间
    {
        let target = outline.and_then(|o| o.get("wordTarget"));
        let min = target.and_then(|t| t.get("min")).and_then(|v| v.as_f64());
        let max = target.and_then(|t| t.get("max")).and_then(|v| v.as_f64());
        match (min, max) {
            (Some(min), Some(max)) if !prose.is_empty() => {
                let n = count_word_chars(prose) as f64;
                let ok = n >= min && n <= max;
                items.push(item(1, if ok { "pass" } else { "fail" }, Some(format!("{n} 字 / 目标 {min}–{max}"))));
            }
            _ => items.push(item(
                1,
                "pending",
                Some(if prose.is_empty() { "无正文".into() } else { "章纲缺 wordTarget".into() }),
            )),
        }
    }

    // 2 禁泄扫描
    match (&env.banned, unrunnable(&env.banned)) {
        (None, _) => items.push(item(2, "pending", Some("scan-banned 未跑".into()))),
        (Some(_), Some(why)) => items.push(item(2, "pending", Some(format!("跑不了：{why}")))),
        (Some(e), None) => {
            let leaks: Vec<&str> = e.blocking.iter().filter(|b| b.code == "E_BANNED").map(|b| b.msg.as_str()).collect();
            items.push(if leaks.is_empty() {
                item(2, "pass", Some("无命中".into()))
            } else {
                item(2, "fail", Some(leaks.join("；").chars().take(160).collect::<String>()))
            });
        }
    }

    // 3 引证入账
    match (&env.citation, unrunnable(&env.citation)) {
        (None, _) => items.push(item(3, "pending", Some("validate-citation 未跑".into()))),
        (Some(_), Some(why)) => items.push(item(3, "pending", Some(format!("跑不了：{why}")))),
        (Some(e), None) => {
            let counts = e.data.get("counts");
            let total = counts.and_then(|c| c.get("total")).and_then(|v| v.as_f64()).unwrap_or(0.0);
            let failed = counts.and_then(|c| c.get("failed")).and_then(|v| v.as_f64()).unwrap_or(0.0);
            let all_ok = e.data.get("allOk").and_then(|v| v.as_bool()).unwrap_or(false);
            items.push(if all_ok {
                item(3, "pass", Some(format!("{} 条全中", total as u64)))
            } else {
                item(3, "fail", Some(format!("{} / {} 条引证未匹配", failed as u64, total as u64)))
            });
        }
    }

    // 4 计划遵循
    match (&env.coverage, unrunnable(&env.coverage)) {
        (None, _) => items.push(item(4, "pending", Some("plan-coverage 未跑".into()))),
        (Some(_), Some(why)) => items.push(item(4, "pending", Some(format!("跑不了：{why}")))),
        (Some(e), None) => {
            let coverage = num(&e.data, "coverage").unwrap_or(0.0);
            let threshold = num(&e.data, "threshold").unwrap_or(0.6);
            let passed = e.data.get("passed").and_then(|v| v.as_bool()).unwrap_or(coverage >= threshold);
            let mut out = item(
                4,
                if passed { "pass" } else { "fail" },
                Some(format!("覆盖率 {coverage:.2} {} {threshold}", if passed { "≥" } else { "<" })),
            );
            out.metrics = Some(serde_json::json!({ "coverage": coverage, "threshold": threshold }));
            items.push(out);
        }
    }

    // 5 章末钩子
    {
        let question = outline
            .and_then(|o| o.get("hook"))
            .and_then(|h| h.get("question"))
            .and_then(|q| q.as_str())
            .map(str::trim)
            .unwrap_or("");
        items.push(if outline.is_none() {
            item(5, "pending", Some("无章纲".into()))
        } else if question.is_empty() {
            item(5, "fail", Some("章纲 hook.question 为空".into()))
        } else {
            item(5, "pass", Some(question.chars().take(80).collect::<String>()))
        });
    }

    // 6 疲劳词 / AI 腔
    {
        let why = unrunnable(&env.banned);
        let has_data = env.banned.as_ref().map(|e| !e.data.is_null()).unwrap_or(false);
        if !has_data || why.is_some() {
            let note = match why {
                Some(w) => format!("跑不了：{w}"),
                None => "scan-banned 未跑".to_string(),
            };
            items.push(item(6, "pending", Some(note)));
        } else {
            let data = &env.banned.as_ref().unwrap().data;
            let density = |key: &str| data.get(key).and_then(|v| v.get("density")).and_then(|v| v.as_f64());
            let limit = |key: &str| data.get(key).and_then(|v| v.get("limit")).and_then(|v| v.as_f64());
            let fatigue = density("fatigue").unwrap_or(0.0);
            let tone = density("aiTone").unwrap_or(0.0);
            let over = fatigue > limit("fatigue").unwrap_or(3.0) || tone > limit("aiTone").unwrap_or(2.0);
            items.push(item(
                6,
                if over { "fail" } else { "pass" },
                Some(format!("疲劳 {fatigue}/千字，AI 腔 {tone}/千字")),
            ));
        }
    }

    // 7 衔接
    match (&env.continuity, unrunnable(&env.continuity)) {
        (None, _) => items.push(item(7, "pending", Some("衔接校验未跑".into()))),
        (Some(_), Some(why)) => items.push(item(7, "pending", Some(format!("跑不了：{why}")))),
        (Some(e), None) => {
            let linked = e.data.get("linked").and_then(|v| v.as_bool()).unwrap_or(false);
            let reason = e
                .data
                .get("reason")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| if linked { "已声明上一章".into() } else { "缺少上一章衔接".into() });
            items.push(item(7, if linked { "pass" } else { "fail" }, Some(reason)));
        }
    }

    // 8 世界图一致性
    match (&env.world_check, unrunnable(&env.world_check)) {
        (None, _) => items.push(item(8, "pending", Some("world-check 未跑".into()))),
        (Some(_), Some(why)) => items.push(item(8, "pending", Some(format!("跑不了：{why}")))),
        (Some(e), None) => {
            let len_of = |key: &str| e.data.get(key).and_then(|v| v.as_array()).map(|v| v.len()).unwrap_or(0);
            let pending = len_of("pendingChanges");
            let travel = len_of("travelWarnings");
            let stale = e.data.get("stale").and_then(|v| v.as_bool()).unwrap_or(false);
            let (verdict, evidence) = if stale {
                ("fail", "世界图未核对到本章".to_string())
            } else if pending > 0 || travel > 0 {
                ("fail", format!("{pending} 项待回写{}", if travel > 0 { format!("，{travel} 组 travel 不同步") } else { String::new() }))
            } else {
                ("pass", "无待回写项".to_string())
            };
            items.push(item(8, verdict, Some(evidence)));
        }
    }

    // 9 认知边界
    match (&env.cognition, unrunnable(&env.cognition)) {
        (None, _) => items.push(item(9, "pending", Some("认知边界未确认".into()))),
        (Some(_), Some(why)) => items.push(item(9, "pending", Some(format!("跑不了：{why}")))),
        (Some(e), None) => {
            let confirmed = e.data.get("confirmed").and_then(|v| v.as_bool()).unwrap_or(false);
            items.push(item(
                9,
                if confirmed { "pass" } else { "fail" },
                Some(if confirmed { "作者已确认认知边界".into() } else { "作者未确认认知边界".into() }),
            ));
        }
    }

    // 10 伏笔动作
    {
        let actions = outline
            .and_then(|o| o.get("foreshadowActions"))
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        items.push(if outline.is_none() {
            item(10, "pending", Some("无章纲".into()))
        } else if actions.is_empty() {
            item(10, "pass", Some("本章无伏笔动作".into()))
        } else {
            let missing = actions
                .iter()
                .filter(|a| {
                    let keyword = a.get("note").and_then(|n| n.as_str()).unwrap_or("").trim();
                    !keyword.is_empty() && !prose.contains(keyword)
                })
                .count();
            if missing > 0 {
                item(10, "fail", Some(format!("{missing}/{} 条声明的动作未在正文检出", actions.len())))
            } else {
                item(10, "pass", Some(format!("{} 条动作已标注", actions.len())))
            }
        });
    }

    // 11 承载力
    match (&env.capacity, unrunnable(&env.capacity)) {
        (None, _) => items.push(item(11, "pending", Some("承载力校验未跑".into()))),
        (Some(_), Some(why)) => items.push(item(11, "pending", Some(format!("跑不了：{why}")))),
        (Some(e), None) => {
            let passed = e.data.get("passed").and_then(|v| v.as_bool()).unwrap_or(false);
            let beats = num(&e.data, "beats").unwrap_or(0.0);
            let max = num(&e.data, "max").unwrap_or(0.0);
            items.push(if passed {
                item(11, "pass", Some(format!("{beats} 个 beats / 目标 {max} 字")))
            } else {
                item(11, "fail", Some(format!("beats 与目标字数不匹配（{beats} / {max}）")))
            });
        }
    }

    // 12 风格基线
    match (&env.style, unrunnable(&env.style)) {
        (None, _) => items.push(item(12, "pending", Some("风格基线未跑".into()))),
        (Some(_), Some(why)) => items.push(item(12, "pending", Some(format!("跑不了：{why}")))),
        (Some(e), None) => {
            let violations: Vec<String> = e
                .data
                .get("violations")
                .and_then(|v| v.as_array())
                .map(|v| v.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            items.push(if violations.is_empty() {
                item(12, "pass", Some("无风格违规".into()))
            } else {
                item(12, "fail", Some(violations.iter().take(3).cloned().collect::<Vec<_>>().join("；")))
            });
        }
    }

    let gates: Vec<GateMain> = (0..4)
        .map(|i| {
            let own: Vec<GateItem> = MAIN_MEMBERS[i]
                .iter()
                .filter_map(|id| items.iter().find(|it| it.id == *id).cloned())
                .collect();
            let pass = !own.is_empty() && own.iter().all(|it| it.verdict == "pass");
            GateMain { id: ["A", "B", "C", "D"][i].to_string(), name: MAIN_GATES[i].to_string(), pass, items: own }
        })
        .collect();

    GateReport {
        chapter: input.chapter,
        summary: GateSummary {
            main_gates_passed: gates.iter().filter(|g| g.pass).count() as u32,
            main_gates_total: 4,
            items_passed: items.iter().filter(|i| i.verdict == "pass").count() as u32,
            items_total: 12,
            blocking: items.iter().filter(|i| i.verdict == "fail").count() as u32,
        },
        gates,
        prose_revision: None,
        generated_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    }
}

/// 门禁快照能不能用：正文版本对不上就不算通过。
pub fn freshness(report: Option<&GateReport>, current_revision: &str) -> Result<(), (&'static str, &'static str)> {
    let report = match report {
        None => return Err(("E_NO_GATE", "门禁还没跑")),
        Some(r) => r,
    };
    match &report.prose_revision {
        None => Err(("E_GATE_UNKNOWN", "门禁快照没有记正文版本，请重跑门禁")),
        Some(rev) if rev != current_revision => {
            Err(("E_GATE_STALE", "正文改过了，门禁快照是旧版本的 —— 请重跑门禁"))
        }
        Some(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn base() -> GateInput {
        GateInput {
            chapter: 1,
            outline: Some(json!({ "wordTarget": { "min": 100, "max": 2000 }, "hook": { "question": "他会回头吗？" } })),
            prose_text: "正文正文正文".into(),
            env: GateEnv::default(),
        }
    }

    #[test]
    fn unrun_validators_stay_pending_never_pass() {
        let report = compute(&base());
        assert_eq!(report.summary.items_total, 12);
        assert_eq!(report.summary.main_gates_passed, 0, "缺校验器时不得有主门通过");
        let pending = report.gates.iter().flat_map(|g| g.items.iter()).filter(|i| i.verdict == "pending").count();
        assert!(pending >= 6, "pending 至少 6 项，实际 {pending}");
    }

    #[test]
    fn all_envelopes_pass_means_four_main_gates() {
        let mut input = base();
        input.outline = Some(json!({
            "wordTarget": { "min": 1, "max": 99999 },
            "hook": { "question": "他会回头吗？" },
            "foreshadowActions": []
        }));
        input.env = GateEnv {
            banned: Some(Envelope { error: None, blocking: vec![], data: json!({"fatigue": {"density": 1, "limit": 3}, "aiTone": {"density": 1, "limit": 2}}) }),
            citation: Some(Envelope { error: None, blocking: vec![], data: json!({"allOk": true, "counts": {"total": 3, "failed": 0}}) }),
            coverage: Some(Envelope { error: None, blocking: vec![], data: json!({"coverage": 0.9, "threshold": 0.6}) }),
            world_check: Some(Envelope { error: None, blocking: vec![], data: json!({"pendingChanges": [], "travelWarnings": []}) }),
            continuity: Some(Envelope { error: None, blocking: vec![], data: json!({"linked": true}) }),
            cognition: Some(Envelope { error: None, blocking: vec![], data: json!({"confirmed": true}) }),
            capacity: Some(Envelope { error: None, blocking: vec![], data: json!({"passed": true, "beats": 4, "max": 1200}) }),
            style: Some(Envelope { error: None, blocking: vec![], data: json!({"violations": []}) }),
        };
        let report = compute(&input);
        assert_eq!(report.summary.main_gates_passed, 4);
        assert_eq!(report.summary.blocking, 0);
        assert_eq!(report.summary.items_passed, 12);
    }

    #[test]
    fn banned_hit_fails_gate_a() {
        let mut input = base();
        input.env.banned = Some(Envelope {
            error: None,
            blocking: vec![Blocking { code: "E_BANNED".into(), msg: "众所周知".into() }],
            data: json!({"fatigue": {"density": 0, "limit": 3}, "aiTone": {"density": 0, "limit": 2}}),
        });
        let report = compute(&input);
        let gate_a = report.gates.iter().find(|g| g.id == "A").unwrap();
        assert!(!gate_a.pass);
        assert_eq!(gate_a.items.iter().find(|i| i.id == 2).unwrap().verdict, "fail");
    }

    #[test]
    fn unrunnable_envelope_is_pending_not_fail() {
        let mut input = base();
        input.env.citation = Some(Envelope {
            error: None,
            blocking: vec![Blocking { code: "E_NO_LEDGER".into(), msg: "没有账本".into() }],
            data: json!({}),
        });
        let report = compute(&input);
        let item3 = report.gates.iter().flat_map(|g| g.items.iter()).find(|i| i.id == 3).unwrap();
        assert_eq!(item3.verdict, "pending");
        assert!(item3.evidence.as_deref().unwrap_or("").contains("跑不了"));
    }

    #[test]
    fn freshness_detects_stale_revision() {
        let mut report = compute(&base());
        assert!(freshness(None, "rev1").is_err());
        assert_eq!(freshness(Some(&report), "rev1").unwrap_err().0, "E_GATE_UNKNOWN");
        report.prose_revision = Some("rev1".into());
        assert!(freshness(Some(&report), "rev1").is_ok());
        assert_eq!(freshness(Some(&report), "rev2").unwrap_err().0, "E_GATE_STALE");
    }
}
