//! 阶段状态：从 audit.jsonl 回放，产物存在性只作初始态。
use crate::book::{BookError, BookResult};
use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseLayer {
    pub layer: String,
    pub name: String,
    pub status: String,
    pub has_artifact: bool,
}

const LAYERS: [(&str, &str); 6] = [
    ("L0", "立意"),
    ("L1", "世界图"),
    ("L2", "卷纲"),
    ("L3", "事件链"),
    ("L4", "章纲"),
    ("L5", "正文"),
];

fn has_files(dir: &Path, ext: &str) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries
        .filter_map(|entry| entry.ok())
        .any(|entry| {
            entry.file_type().map(|kind| kind.is_file()).unwrap_or(false)
                && entry.file_name().to_string_lossy().ends_with(ext)
        })
}

fn artifact_present(root: &Path, layer: &str) -> bool {
    match layer {
        "L0" => root.join("立意.md").exists(),
        "L1" => root.join("设定").join("world-graph.json").exists(),
        "L2" => root.join("大纲").join("卷纲.md").exists(),
        "L3" => has_files(&root.join("大纲").join("事件链"), ".json"),
        "L4" => has_files(&root.join("章节").join("章纲"), ".md"),
        "L5" => has_files(&root.join("章节").join("正文"), ".md"),
        _ => false,
    }
}

/// 状态只由 audit 事件改；没有事件时按产物存在给 in_progress/locked。
pub fn state(root: &Path) -> BookResult<Vec<PhaseLayer>> {
    let mut layers: Vec<PhaseLayer> = LAYERS
        .iter()
        .map(|(layer, name)| {
            let has_artifact = artifact_present(root, layer);
            PhaseLayer {
                layer: (*layer).to_string(),
                name: (*name).to_string(),
                status: if has_artifact { "in_progress" } else { "locked" }.to_string(),
                has_artifact,
            }
        })
        .collect();

    let audit_path = root.join("追踪").join("audit.jsonl");
    let Ok(text) = fs::read_to_string(audit_path) else {
        return Ok(layers);
    };
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if value.get("kind").and_then(|v| v.as_str()) != Some("phase") {
            continue;
        }
        let Some(layer) = value.get("layer").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(action) = value.get("action").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(target) = layers.iter_mut().find(|item| item.layer == layer) else {
            continue;
        };
        match action {
            "submit" => target.status = "review".to_string(),
            "approve" => target.status = "approved".to_string(),
            "reopen" => target.status = "in_progress".to_string(),
            _ => {}
        }
    }
    Ok(layers)
}

pub fn approve_event(layer: &str) -> BookResult<serde_json::Value> {
    if layer == "L5" {
        return Err(BookError::new(
            "E_PERM",
            "L5 只能走定稿入口（finalize），不能直接 approve",
        ));
    }
    if !LAYERS.iter().any(|(id, _)| *id == layer) {
        return Err(BookError::new("E_ARGS", format!("未知层：{layer}")));
    }
    Ok(serde_json::json!({
        "kind": "phase",
        "action": "approve",
        "layer": layer,
        "actor": "author",
        "at": now_millis(),
    }))
}

pub fn submit_event(layer: &str) -> BookResult<serde_json::Value> {
    if !LAYERS.iter().any(|(id, _)| *id == layer) {
        return Err(BookError::new("E_ARGS", format!("未知层：{layer}")));
    }
    Ok(serde_json::json!({
        "kind": "phase",
        "action": "submit",
        "layer": layer,
        "actor": "author",
        "at": now_millis(),
    }))
}

pub fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::test_support::temp_book;

    #[test]
    fn artifact_without_audit_is_in_progress() {
        let dir = temp_book();
        fs::create_dir_all(dir.join("章节").join("正文")).unwrap();
        fs::write(dir.join("章节").join("正文").join("第001章.md"), "正文").unwrap();
        let layers = state(&dir).unwrap();
        let l5 = layers.iter().find(|item| item.layer == "L5").unwrap();
        assert_eq!(l5.status, "in_progress");
        assert!(l5.has_artifact);
        assert_eq!(layers.iter().find(|item| item.layer == "L0").unwrap().status, "locked");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn l5_approve_is_rejected_by_event_builder() {
        assert_eq!(approve_event("L5").unwrap_err().code, "E_PERM");
        assert_eq!(approve_event("L9").unwrap_err().code, "E_ARGS");
        assert_eq!(approve_event("L4").unwrap()["action"], "approve");
    }

    #[test]
    fn audit_submit_then_approve_replays() {
        let dir = temp_book();
        fs::create_dir_all(dir.join("追踪")).unwrap();
        fs::write(
            dir.join("追踪").join("audit.jsonl"),
            "{\"kind\":\"phase\",\"action\":\"submit\",\"layer\":\"L5\"}\n{\"kind\":\"phase\",\"action\":\"approve\",\"layer\":\"L5\"}\n",
        )
        .unwrap();
        let layers = state(&dir).unwrap();
        assert_eq!(layers.iter().find(|item| item.layer == "L5").unwrap().status, "approved");
        fs::remove_dir_all(dir).ok();
    }
}
