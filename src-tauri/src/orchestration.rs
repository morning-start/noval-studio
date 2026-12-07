//! 编排规则与审读报告解析：两块纯判定，从前端 TS 迁来。
//!
//! 编排：被拒累计到 3 次就升级；切书（epoch 变）即取消；pending 永不当通过。
//! 审读解析：只校验结构，不替人判断 pass——结论是审读方给的，报告必须绑 revision。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationState {
    pub rejections: u32,
    pub escalated: bool,
    pub book_epoch: u64,
    pub cancelled: bool,
}

impl OrchestrationState {
    pub fn new(book_epoch: u64) -> Self {
        OrchestrationState { rejections: 0, escalated: false, book_epoch, cancelled: false }
    }
}

/// 每次工具调用后的编排推进。epoch 变即取消；成功清零；连续被拒 3 次升级。
pub fn after_tool_call(mut state: OrchestrationState, ok: bool, current_epoch: u64) -> OrchestrationState {
    if current_epoch != state.book_epoch {
        state.cancelled = true;
        return state;
    }
    if ok {
        state.rejections = 0;
        return state;
    }
    state.rejections += 1;
    state.escalated = state.rejections >= 3;
    state
}

/// 门禁/readiness：只有 pass 算通过；pending 一律不算。
pub fn verdict_passes(verdict: &str) -> bool {
    verdict == "pass"
}

/// 整体能否定稿：至少一项且全部 pass。
pub fn can_finalize(verdicts: &[String]) -> bool {
    !verdicts.is_empty() && verdicts.iter().all(|v| verdict_passes(v))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewImport {
    pub report: crate::readiness::ReviewReport,
    pub current: bool,
    pub warning: Option<String>,
}

/// 解析粘贴/导入的审读报告。返回 Err(原因) 时调用方应原样展示，不要猜。
pub fn parse_review_report(text: &str, current_revision: Option<&str>) -> Result<ReviewImport, String> {
    let raw = text.trim();
    if raw.is_empty() {
        return Err("报告为空".into());
    }
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|_| "不是合法 JSON".to_string())?;
    if !value.is_object() {
        return Err("报告必须是 JSON 对象".into());
    }
    let conclusion = value
        .get("conclusion")
        .and_then(|c| c.as_str())
        .ok_or_else(|| "conclusion 必须是 pass 或 fail".to_string())?;
    if conclusion != "pass" && conclusion != "fail" {
        return Err("conclusion 必须是 pass 或 fail".into());
    }
    let scope = value.get("scope").ok_or_else(|| "scope 必须是 from>=1 且 to>=from 的整数".to_string())?;
    let from = scope.get("from").and_then(|v| v.as_u64());
    let to = scope.get("to").and_then(|v| v.as_u64());
    let (from, to) = match (from, to) {
        (Some(f), Some(t)) if f >= 1 && t >= f => (f as u32, t as u32),
        _ => return Err("scope 必须是 from>=1 且 to>=from 的整数".into()),
    };
    let revisions: Vec<String> = value
        .get("revisions")
        .and_then(|r| r.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    if revisions.is_empty() {
        return Err("必须带非空 revisions".into());
    }
    let raw_len = value.get("revisions").and_then(|r| r.as_array()).map(|a| a.len()).unwrap_or(0);
    if raw_len != revisions.len() {
        return Err("revisions 只能是非空字符串".into());
    }
    let current = current_revision.map(|rev| revisions.iter().any(|r| r == rev)).unwrap_or(false);
    Ok(ReviewImport {
        report: crate::readiness::ReviewReport {
            conclusion: conclusion.to_string(),
            scope: Some(crate::readiness::Scope { from, to }),
            revisions: Some(revisions),
        },
        current,
        warning: if current {
            None
        } else {
            Some("revisions 不含当前正文 revision，保存后会被判为旧报告".into())
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_rejections_promote_and_success_resets() {
        let mut s = OrchestrationState::new(1);
        s = after_tool_call(s, false, 1);
        s = after_tool_call(s, false, 1);
        assert!(!s.escalated);
        s = after_tool_call(s, false, 1);
        assert!(s.escalated);
        let reset = after_tool_call(s, true, 1);
        assert_eq!(reset.rejections, 0);
    }

    #[test]
    fn epoch_change_cancels_even_on_success() {
        let s = after_tool_call(OrchestrationState::new(1), true, 2);
        assert!(s.cancelled);
    }

    #[test]
    fn pending_never_passes() {
        assert!(!verdict_passes("pending"));
        assert!(!verdict_passes("fail"));
        assert!(verdict_passes("pass"));
        assert!(!can_finalize(&[]));
        assert!(!can_finalize(&["pass".into(), "pending".into()]));
        assert!(can_finalize(&["pass".into()]));
    }

    #[test]
    fn review_import_accepts_well_formed_report() {
        let text = r#"{"conclusion":"pass","scope":{"from":1,"to":3},"revisions":["rev1"]}"#;
        let out = parse_review_report(text, Some("rev1")).unwrap();
        assert!(out.current);
        assert!(out.warning.is_none());
        assert_eq!(out.report.scope.unwrap().to, 3);
    }

    #[test]
    fn review_import_warns_when_revision_mismatches() {
        let text = r#"{"conclusion":"pass","scope":{"from":1,"to":3},"revisions":["rev1"]}"#;
        let out = parse_review_report(text, Some("rev2")).unwrap();
        assert!(!out.current);
        assert!(out.warning.unwrap().contains("旧报告"));
    }

    #[test]
    fn review_import_rejects_malformed_shapes() {
        assert_eq!(parse_review_report("", None).unwrap_err(), "报告为空");
        assert_eq!(parse_review_report("nope", None).unwrap_err(), "不是合法 JSON");
        assert_eq!(parse_review_report("[]", None).unwrap_err(), "报告必须是 JSON 对象");
        let bad_conclusion = r#"{"conclusion":"maybe","scope":{"from":1,"to":2},"revisions":["r"]}"#;
        assert!(parse_review_report(bad_conclusion, None).unwrap_err().contains("conclusion"));
        let bad_scope = r#"{"conclusion":"pass","scope":{"from":3,"to":1},"revisions":["r"]}"#;
        assert!(parse_review_report(bad_scope, None).unwrap_err().contains("scope"));
        let no_rev = r#"{"conclusion":"pass","scope":{"from":1,"to":2},"revisions":[]}"#;
        assert!(parse_review_report(no_rev, None).unwrap_err().contains("revisions"));
        let bad_rev = r#"{"conclusion":"pass","scope":{"from":1,"to":2},"revisions":[1]}"#;
        assert!(parse_review_report(bad_rev, None).unwrap_err().contains("revisions"));
    }

    #[test]
    fn review_import_does_not_judge_pass_itself() {
        // 结论由审读方给；解析层只搬运，不改写。
        let text = r#"{"conclusion":"fail","scope":{"from":1,"to":1},"revisions":["r"]}"#;
        let out = parse_review_report(text, Some("r")).unwrap();
        assert_eq!(out.report.conclusion, "fail");
    }
}
