//! 门禁报告落盘：只存快照，不重算判据。
use crate::book::{BookError, BookResult};
use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GateOutcome {
    pub path: String,
    pub bytes: usize,
}

pub fn save_report(root: &Path, report: &serde_json::Value) -> BookResult<GateOutcome> {
    let chapter = report
        .get("chapter")
        .and_then(|value| value.as_u64())
        .filter(|value| *value >= 1)
        .ok_or_else(|| BookError::new("E_ARGS", "门禁报告缺有效 chapter"))?;
    if report.get("summary").and_then(|value| value.as_object()).is_none() {
        return Err(BookError::new("E_ARGS", "门禁报告缺 summary"));
    }
    let gates = report
        .get("gates")
        .and_then(|value| value.as_array())
        .ok_or_else(|| BookError::new("E_ARGS", "门禁报告缺 gates"))?;
    if gates.len() != 4 {
        return Err(BookError::new("E_ARGS", "门禁报告必须是 4 道主门"));
    }
    let revision = report
        .get("proseRevision")
        .and_then(|value| value.as_str())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| BookError::new("E_ARGS", "门禁报告必须绑 proseRevision"))?;
    let _ = revision;

    let dir = root.join("门禁");
    fs::create_dir_all(&dir).map_err(|e| BookError::new("E_IO", format!("建门禁目录失败：{e}")))?;
    let name = format!("第{chapter:03}章.json");
    let path = dir.join(&name);
    let tmp = dir.join(format!(".{name}.tmp"));
    let body = serde_json::to_string_pretty(report)
        .map_err(|e| BookError::new("E_ARGS", format!("门禁报告序列化失败：{e}")))?;
    let body = body + "\n";
    fs::write(&tmp, &body).map_err(|e| BookError::new("E_IO", format!("写门禁临时文件失败：{e}")))?;
    fs::rename(&tmp, &path).map_err(|e| BookError::new("E_IO", format!("替换门禁报告失败：{e}")))?;
    Ok(GateOutcome {
        path: format!("门禁/{name}"),
        bytes: body.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::test_support::temp_book;

    fn report() -> serde_json::Value {
        serde_json::json!({
            "chapter": 1,
            "summary": { "mainGatesPassed": 0, "mainGatesTotal": 4, "itemsPassed": 0, "itemsTotal": 12, "blocking": 0 },
            "gates": [
                { "id": "A", "name": "合规与完整", "pass": false, "items": [] },
                { "id": "B", "name": "一致性", "pass": false, "items": [] },
                { "id": "C", "name": "结构", "pass": false, "items": [] },
                { "id": "D", "name": "质量", "pass": false, "items": [] }
            ],
            "proseRevision": "abc",
            "generatedAt": 1
        })
    }

    #[test]
    fn saves_four_gate_report_with_revision() {
        let dir = temp_book();
        let out = save_report(&dir, &report()).unwrap();
        assert_eq!(out.path, "门禁/第001章.json");
        let text = fs::read_to_string(dir.join("门禁").join("第001章.json")).unwrap();
        assert!(text.contains("\"proseRevision\": \"abc\""));
        assert!(!dir.join("门禁").join(".第001章.json.tmp").exists());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rejects_missing_revision_or_wrong_gate_count() {
        let dir = temp_book();
        let mut no_rev = report();
        no_rev.as_object_mut().unwrap().remove("proseRevision");
        assert_eq!(save_report(&dir, &no_rev).unwrap_err().code, "E_ARGS");

        let mut three = report();
        three["gates"].as_array_mut().unwrap().pop();
        assert_eq!(save_report(&dir, &three).unwrap_err().code, "E_ARGS");
        assert!(!dir.join("门禁").join("第001章.json").exists());
        fs::remove_dir_all(dir).ok();
    }
}
