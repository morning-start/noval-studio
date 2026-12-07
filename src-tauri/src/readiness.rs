//! readiness：一章能不能定稿的唯一判定。
//! 不造判据，只把五处输入聚合到一处；失败不写审计。
//!
//! 从前端 `kernel/readiness` 迁来：这是判据，属于后端。

use crate::gate_engine::{freshness, GateReport};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseInput {
    pub status: String,
    pub has_artifact: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrereqInput {
    pub layer: String,
    pub status: String,
    pub ok: bool,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewReport {
    pub conclusion: String,
    #[serde(default)]
    pub scope: Option<Scope>,
    #[serde(default)]
    pub revisions: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scope {
    pub from: u32,
    pub to: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadinessInput {
    pub chapter: u32,
    #[serde(default)]
    pub phase: Option<PhaseInput>,
    #[serde(default)]
    pub prereq: Option<PrereqInput>,
    #[serde(default)]
    pub gate: Option<GateReport>,
    #[serde(default)]
    pub report: Option<ReviewReport>,
    #[serde(default)]
    pub current_revision: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadinessItem {
    pub id: String,
    pub ok: bool,
    pub label: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadinessResult {
    pub ok: bool,
    pub code: String,
    pub items: Vec<ReadinessItem>,
    pub failed: Vec<ReadinessItem>,
    pub audit_reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinalizeResult {
    pub ok: bool,
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub msg: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readiness: Option<ReadinessResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audit: Option<serde_json::Value>,
}

/// 审读报告能不能用：绑的不是当前正文就不算。
pub fn report_freshness(report: Option<&ReviewReport>, current: Option<&str>) -> (bool, &'static str, String) {
    let report = match report {
        None => return (false, "E_NOT_READY", "还没有审读报告".into()),
        Some(r) => r,
    };
    let revisions = report.revisions.clone().unwrap_or_default();
    if revisions.is_empty() {
        return (false, "E_REPORT_STALE", "审读报告没有记 revisions（旧版报告），无法确认审的是这一版".into());
    }
    match current {
        Some(rev) if revisions.iter().any(|r| r == rev) => (true, "E_NOT_READY", "审读报告绑的是当前正文".into()),
        _ => (false, "E_REPORT_STALE", "正文改过了，审读报告绑的是旧版本 —— 请重新送审".into()),
    }
}

pub fn chapter_readiness(input: &ReadinessInput) -> ReadinessResult {
    let mut items: Vec<ReadinessItem> = Vec::new();
    let mut add = |id: &str, ok: bool, label: String, evidence: String| {
        items.push(ReadinessItem { id: id.to_string(), ok, label, evidence })
    };

    let phase_ok = input.phase.as_ref().map(|p| p.status == "review").unwrap_or(false);
    add(
        "phase",
        phase_ok,
        if phase_ok { "L5 在待审状态".into() } else { "L5 现在不是待审，不能直接定稿".into() },
        match &input.phase {
            Some(p) => format!("当前：{}", p.status),
            None => "没有 L5".into(),
        },
    );

    let prereq_ok = input.prereq.as_ref().map(|p| p.ok).unwrap_or(false);
    add(
        "prereq",
        prereq_ok,
        if prereq_ok { "前置层已批准".into() } else { "前置层未批准".into() },
        input.prereq.as_ref().map(|p| p.reason.clone().unwrap_or_else(|| format!("{}：{}", p.layer, p.status))).unwrap_or_else(|| "缺前置状态".into()),
    );

    let has_prose = input.phase.as_ref().map(|p| p.has_artifact).unwrap_or(false) && input.current_revision.is_some();
    add(
        "artifact",
        has_prose,
        if has_prose { "正文在盘上".into() } else { "这一章还没有正文".into() },
        input.current_revision.clone().unwrap_or_default(),
    );

    let has_gate = input.gate.as_ref().map(|g| g.summary.items_total > 0).unwrap_or(false);
    add("gate-present", has_gate, if has_gate { "门禁报告在".into() } else { "门禁还没跑".into() }, if has_gate { String::new() } else { "先跑门禁".into() });

    let blocking = input.gate.as_ref().map(|g| g.summary.blocking);
    add(
        "gate-blocking",
        blocking == Some(0),
        match blocking {
            Some(0) => "门禁无阻塞".to_string(),
            Some(n) => format!("门禁还有 {n} 条阻塞"),
            None => "（读不到门禁）".to_string(),
        },
        String::new(),
    );

    let main_passed = input.gate.as_ref().map(|g| g.summary.main_gates_passed);
    add(
        "gate-complete",
        main_passed == Some(4),
        match main_passed {
            Some(4) => "4/4 主门通过".to_string(),
            Some(n) => format!("主门 {n}/4；pending 不算通过"),
            None => "（读不到门禁）".to_string(),
        },
        String::new(),
    );

    let current = input.current_revision.clone();
    let fresh = freshness(input.gate.as_ref(), current.as_deref().unwrap_or(""));
    let fresh_ok = fresh.is_ok();
    add(
        "gate-fresh",
        fresh_ok,
        if fresh_ok { "门禁绑的是当前正文".to_string() } else { fresh.clone().err().map(|e| e.1.to_string()).unwrap_or_default() },
        String::new(),
    );

    let report_pass = input.report.as_ref().map(|r| r.conclusion == "pass").unwrap_or(false);
    add(
        "report",
        report_pass,
        match &input.report {
            Some(r) if report_pass => "审读结论 pass".to_string(),
            Some(r) => format!("审读结论是「{}」", r.conclusion),
            None => "还没有审读报告".to_string(),
        },
        if report_pass { String::new() } else { "要 pass".into() },
    );

    let scope = input.report.as_ref().and_then(|r| r.scope.clone());
    let has_scope = scope.as_ref().map(|s| s.from >= 1 && s.to >= s.from).unwrap_or(false);
    let covered = has_scope
        && scope.as_ref().map(|s| input.chapter >= s.from && input.chapter <= s.to).unwrap_or(false);
    add(
        "report-scope",
        covered,
        match (&scope, covered) {
            (s, true) => format!("报告覆盖第 {} 章", input.chapter),
            (Some(s), false) => format!("报告范围第 {}–{} 章，不含本章", s.from, s.to),
            (None, _) => "报告没有章范围".to_string(),
        },
        String::new(),
    );

    let (rf_ok, _, rf_msg) = report_freshness(input.report.as_ref(), current.as_deref());
    add("report-fresh", rf_ok, rf_msg, String::new());

    let failed: Vec<ReadinessItem> = items.iter().filter(|i| !i.ok).cloned().collect();
    let stale_report = failed.iter().any(|i| i.id == "report-fresh") && input.report.is_some();
    let code = if failed.is_empty() {
        ""
    } else if stale_report {
        "E_REPORT_STALE"
    } else {
        "E_NOT_READY"
    };
    let audit_reason = match input.gate.as_ref() {
        Some(g) => format!(
            "定稿：门禁无阻塞（{}/{} 明细通过，{}/4 主门）+ 审读 pass 且绑当前 revision",
            g.summary.items_passed, g.summary.items_total, g.summary.main_gates_passed
        ),
        None => "定稿：门禁无阻塞 + 审读 pass 且绑当前 revision".to_string(),
    };
    ReadinessResult { ok: failed.is_empty(), code: code.to_string(), items, failed, audit_reason }
}

/// 定稿入口：只有作者能定稿，Agent 与审读方只能提报告。
pub fn finalize_chapter(input: &ReadinessInput, actor: &str) -> FinalizeResult {
    if actor != "author" {
        return FinalizeResult {
            ok: false,
            code: "E_PERM".into(),
            msg: Some("只有作者能定稿；Agent 与审读方只能提报告".into()),
            readiness: None,
            audit: None,
        };
    }
    let readiness = chapter_readiness(input);
    if !readiness.ok {
        let code = if readiness.code.is_empty() { "E_NOT_READY".to_string() } else { readiness.code.clone() };
        return FinalizeResult { ok: false, code, msg: None, readiness: Some(readiness), audit: None };
    }
    let audit = serde_json::json!({
        "kind": "phase",
        "action": "approve",
        "layer": "L5",
        "chapter": input.chapter,
        "actor": "author",
        "reason": readiness.audit_reason,
        "at": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
    });
    FinalizeResult { ok: true, code: String::new(), msg: None, readiness: Some(readiness), audit: Some(audit) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passing_gate() -> GateReport {
        GateReport {
            chapter: 1,
            summary: crate::gate_engine::GateSummary { main_gates_passed: 4, main_gates_total: 4, items_passed: 12, items_total: 12, blocking: 0 },
            gates: vec![],
            prose_revision: Some("rev1".into()),
            generated_at: 0,
        }
    }

    fn all_ok() -> ReadinessInput {
        ReadinessInput {
            chapter: 1,
            phase: Some(PhaseInput { status: "review".into(), has_artifact: true }),
            prereq: Some(PrereqInput { layer: "L4".into(), status: "approved".into(), ok: true, reason: None }),
            gate: Some(passing_gate()),
            report: Some(ReviewReport { conclusion: "pass".into(), scope: Some(Scope { from: 1, to: 3 }), revisions: Some(vec!["rev1".into()]) }),
            current_revision: Some("rev1".into()),
        }
    }

    #[test]
    fn all_five_inputs_ok_means_ready() {
        let result = chapter_readiness(&all_ok());
        assert!(result.ok, "失败项：{:?}", result.failed.iter().map(|i| &i.id).collect::<Vec<_>>());
        assert_eq!(result.code, "");
    }

    #[test]
    fn pending_gate_never_counts_as_pass() {
        let mut input = all_ok();
        input.gate.as_mut().unwrap().summary.main_gates_passed = 3;
        let result = chapter_readiness(&input);
        assert!(!result.ok);
        assert_eq!(result.code, "E_NOT_READY");
    }

    #[test]
    fn stale_report_has_its_own_code() {
        let mut input = all_ok();
        input.current_revision = Some("rev2".into());
        let result = chapter_readiness(&input);
        assert_eq!(result.code, "E_REPORT_STALE");
    }

    #[test]
    fn agent_cannot_finalize() {
        let result = finalize_chapter(&all_ok(), "agent");
        assert!(!result.ok);
        assert_eq!(result.code, "E_PERM");
    }

    #[test]
    fn author_finalize_emits_audit() {
        let result = finalize_chapter(&all_ok(), "author");
        assert!(result.ok);
        let audit = result.audit.unwrap();
        assert_eq!(audit["actor"], "author");
        assert_eq!(audit["action"], "approve");
    }
}
