//! 审读报告存储：只落盘，不判 pass/fail 的语义之外的东西。
use crate::book::{BookError, BookResult};
use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewOutcome {
    pub path: String,
    pub bytes: usize,
}

pub fn save_report(root: &Path, report: &serde_json::Value) -> BookResult<ReviewOutcome> {
    let conclusion = report.get("conclusion").and_then(|v| v.as_str());
    if !matches!(conclusion, Some("pass" | "fail")) {
        return Err(BookError::new("E_ARGS", "审读结论必须是 pass 或 fail"));
    }
    let scope = report
        .get("scope")
        .ok_or_else(|| BookError::new("E_ARGS", "审读报告缺 scope"))?;
    let from = scope.get("from").and_then(|v| v.as_u64()).unwrap_or(0);
    let to = scope.get("to").and_then(|v| v.as_u64()).unwrap_or(0);
    if from < 1 || to < from {
        return Err(BookError::new("E_ARGS", "scope 必须是 from>=1 且 to>=from"));
    }
    let revisions = report.get("revisions").and_then(|v| v.as_array());
    if revisions.map(|items| items.is_empty()).unwrap_or(true) {
        return Err(BookError::new("E_ARGS", "审读报告必须带非空 revisions"));
    }
    if revisions
        .unwrap()
        .iter()
        .any(|item| item.as_str().map(|text| text.is_empty()).unwrap_or(true))
    {
        return Err(BookError::new("E_ARGS", "revisions 只能是非空字符串"));
    }

    let dir = root.join("审读");
    fs::create_dir_all(&dir).map_err(|e| BookError::new("E_IO", format!("建审读目录失败：{e}")))?;
    let path = dir.join("报告.json");
    let tmp = dir.join(".报告.json.tmp");
    let body = serde_json::to_string_pretty(report)
        .map_err(|e| BookError::new("E_ARGS", format!("审读报告序列化失败：{e}")))?;
    let body = body + "\n";
    fs::write(&tmp, &body).map_err(|e| BookError::new("E_IO", format!("写审读临时文件失败：{e}")))?;
    fs::rename(&tmp, &path).map_err(|e| BookError::new("E_IO", format!("替换审读报告失败：{e}")))?;
    Ok(ReviewOutcome {
        path: "审读/报告.json".to_string(),
        bytes: body.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::test_support::temp_book;

    #[test]
    fn valid_report_is_written_atomically() {
        let dir = temp_book();
        let report = serde_json::json!({
            "conclusion": "pass",
            "scope": { "from": 1, "to": 3 },
            "revisions": ["abc"]
        });
        let out = save_report(&dir, &report).unwrap();
        assert_eq!(out.path, "审读/报告.json");
        let text = fs::read_to_string(dir.join("审读").join("报告.json")).unwrap();
        assert!(text.contains("\"conclusion\": \"pass\""));
        assert!(!dir.join("审读").join(".报告.json.tmp").exists());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn invalid_reports_are_rejected_without_file() {
        let dir = temp_book();
        for bad in [
            serde_json::json!({ "conclusion": "maybe", "scope": { "from": 1, "to": 3 }, "revisions": ["x"] }),
            serde_json::json!({ "conclusion": "pass", "scope": { "from": 0, "to": 3 }, "revisions": ["x"] }),
            serde_json::json!({ "conclusion": "pass", "scope": { "from": 1, "to": 3 }, "revisions": [] }),
        ] {
            assert_eq!(save_report(&dir, &bad).unwrap_err().code, "E_ARGS");
        }
        assert!(!dir.join("审读").join("报告.json").exists());
        fs::remove_dir_all(dir).ok();
    }
}
