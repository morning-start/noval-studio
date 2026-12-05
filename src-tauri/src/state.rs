//! 读模型：概览投影。只读，派生数据不落盘。

use crate::book::{open_book, BookError, BookResult};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub book: BookInfo,
    pub chapter: u32,
    pub max_chapter: u32,
    pub phases: Vec<LayerInfo>,
    pub progress: Progress,
    pub gate: Option<GateSummary>,
    pub todos: Vec<TodoItem>,
    pub generated_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookInfo {
    pub id: String,
    pub name: String,
    pub has_manifest: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerInfo {
    pub layer: String,
    pub name: String,
    pub status: String,
    pub has_artifact: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub chapters: usize,
    pub summaries: usize,
    pub outlines: usize,
    pub words: u64,
    pub today_words: Option<u64>,
    pub daily: Vec<DailyWords>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyWords {
    pub date: String,
    pub words: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GateSummary {
    pub chapter: u32,
    pub blocking: u32,
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoItem {
    pub level: String,
    pub text: String,
}

const LAYERS: [(&str, &str); 6] = [
    ("L0", "立意"),
    ("L1", "世界图"),
    ("L2", "卷纲"),
    ("L3", "事件链"),
    ("L4", "章纲"),
    ("L5", "正文"),
];

fn io_error(e: std::io::Error) -> BookError {
    BookError::new("E_IO", e.to_string())
}

/// 从文件名取章号：第001章.md / 第1章.json 都认。
fn chapter_of(name: &str) -> Option<u32> {
    let rest = name.strip_prefix('第')?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || !rest[digits.len()..].starts_with('章') {
        return None;
    }
    digits.parse().ok()
}

fn list_chapters(dir: &Path, ext: &str) -> BookResult<Vec<(u32, PathBuf)>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        if !entry.file_type().map_err(io_error)?.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(ext) {
            continue;
        }
        if let Some(num) = chapter_of(&name) {
            out.push((num, entry.path()));
        }
    }
    out.sort_by_key(|(num, _)| *num);
    Ok(out)
}

fn count_files(dir: &Path, ext: &str) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry.file_type().map(|kind| kind.is_file()).unwrap_or(false)
                && entry.file_name().to_string_lossy().ends_with(ext)
        })
        .count()
}

fn world_graph_present(root: &Path) -> bool {
    let path = root.join("设定").join("world-graph.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return false;
    };
    ["characters", "locations", "factions"]
        .iter()
        .any(|key| value.get(key).and_then(|v| v.as_array()).is_some_and(|a| !a.is_empty()))
}

fn artifact_present(root: &Path, layer: &str, prose_count: usize) -> bool {
    match layer {
        "L0" => root.join("立意.md").exists(),
        "L1" => world_graph_present(root),
        "L2" => root.join("大纲").join("卷纲.md").exists(),
        "L3" => count_files(&root.join("大纲").join("事件链"), ".json") > 0,
        "L4" => list_chapters(&root.join("章节").join("章纲"), ".md")
            .map(|files| !files.is_empty())
            .unwrap_or(false),
        "L5" => prose_count > 0,
        _ => false,
    }
}

/// 概览投影。只读：不写任何文件，不改 mtime。
pub fn overview(root: &Path) -> BookResult<Overview> {
    let opened = open_book(root)?;
    let root = opened.root;
    let id = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    let prose = list_chapters(&root.join("章节").join("正文"), ".md")?;
    let summaries = list_chapters(&root.join("账本").join("摘要"), ".json")?;
    let outlines = list_chapters(&root.join("章节").join("章纲"), ".md")?;

    let mut words: u64 = 0;
    for (_, path) in &prose {
        let bytes = fs::read(path).map_err(io_error)?;
        let text = String::from_utf8_lossy(&bytes);
        words += text.chars().filter(|c| !c.is_whitespace()).count() as u64;
    }

    let max_chapter = prose.last().map(|(num, _)| *num).unwrap_or(0);
    let chapter = max_chapter;

    let prose_nums: Vec<u32> = prose.iter().map(|(num, _)| *num).collect();
    let summary_nums: Vec<u32> = summaries.iter().map(|(num, _)| *num).collect();
    let prose_set: std::collections::HashSet<u32> = prose_nums.iter().copied().collect();
    let summary_set: std::collections::HashSet<u32> = summary_nums.iter().copied().collect();

    let gaps: Vec<u32> = (1..=max_chapter)
        .filter(|num| !prose_set.contains(num))
        .collect();
    let missing_summaries: Vec<u32> = prose_nums
        .iter()
        .copied()
        .filter(|num| !summary_set.contains(num))
        .collect();
    let extra_summaries: Vec<u32> = summary_nums
        .iter()
        .copied()
        .filter(|num| !prose_set.contains(num))
        .collect();

    let phases = LAYERS
        .iter()
        .map(|(layer, name)| {
            let has_artifact = artifact_present(&root, layer, prose.len());
            LayerInfo {
                layer: (*layer).to_string(),
                name: (*name).to_string(),
                status: if has_artifact { "in_progress" } else { "locked" }.to_string(),
                has_artifact,
            }
        })
        .collect();

    let mut todos = Vec::new();
    if !gaps.is_empty() {
        todos.push(TodoItem {
            level: "hard".to_string(),
            text: format!("正文断档：缺第 {} 章", join_nums(&gaps)),
        });
    }
    if !missing_summaries.is_empty() {
        todos.push(TodoItem {
            level: "hard".to_string(),
            text: format!("第 {} 章有正文无摘要", join_nums(&missing_summaries)),
        });
    }
    if !extra_summaries.is_empty() {
        todos.push(TodoItem {
            level: "hard".to_string(),
            text: format!("第 {} 章有摘要无正文", join_nums(&extra_summaries)),
        });
    }

    let generated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    Ok(Overview {
        book: BookInfo {
            id,
            name: opened.manifest.title,
            has_manifest: true,
        },
        chapter,
        max_chapter,
        phases,
        progress: Progress {
            chapters: prose.len(),
            summaries: summaries.len(),
            outlines: outlines.len(),
            words,
            today_words: None,
            daily: Vec::new(),
        },
        gate: None,
        todos,
        generated_at,
    })
}

fn join_nums(nums: &[u32]) -> String {
    nums.iter()
        .map(|num| num.to_string())
        .collect::<Vec<_>>()
        .join("、")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::test_support::temp_book;

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, text).unwrap();
    }

    #[test]
    fn bad_manifest_is_error() {
        let dir = temp_book();
        fs::write(dir.join(crate::book::MANIFEST_FILE), "not json").unwrap();
        assert_eq!(overview(&dir).unwrap_err().code, "E_NO_BOOK");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn empty_book_has_no_chapters_and_locked_layers() {
        let dir = temp_book();
        let state = overview(&dir).unwrap();
        assert_eq!(state.progress.chapters, 0);
        assert_eq!(state.progress.words, 0);
        assert!(state.phases.iter().all(|layer| layer.status == "locked"));
        assert!(state.todos.is_empty());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn counts_words_and_finds_gaps() {
        let dir = temp_book();
        write(&dir, "章节/正文/第001章.md", "一二 三\n四");
        write(&dir, "章节/正文/第003章.md", "五六");
        write(&dir, "账本/摘要/第001章.json", "{}");
        write(&dir, "账本/摘要/第004章.json", "{}");
        write(&dir, "章节/章纲/第001章.md", "# 一");
        let state = overview(&dir).unwrap();
        assert_eq!(state.max_chapter, 3);
        assert_eq!(state.progress.chapters, 2);
        assert_eq!(state.progress.summaries, 2);
        assert_eq!(state.progress.outlines, 1);
        assert_eq!(state.progress.words, 6);
        assert!(state.todos.iter().any(|todo| todo.text.contains("缺第 2 章")));
        assert!(state.todos.iter().any(|todo| todo.text.contains("第 3 章有正文无摘要")));
        assert!(state.todos.iter().any(|todo| todo.text.contains("第 4 章有摘要无正文")));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn layers_follow_artifacts() {
        let dir = temp_book();
        write(&dir, "立意.md", "立意");
        write(&dir, "设定/world-graph.json", r#"{"characters":[{"id":"a"}]}"#);
        write(&dir, "大纲/卷纲.md", "卷纲");
        write(&dir, "大纲/事件链/卷一.json", "{}");
        write(&dir, "章节/章纲/第001章.md", "章纲");
        write(&dir, "章节/正文/第001章.md", "正文");
        let state = overview(&dir).unwrap();
        assert!(state.phases.iter().all(|layer| layer.has_artifact));
        assert!(state.phases.iter().all(|layer| layer.status == "in_progress"));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn bundled_sample_book_is_readable() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("fixtures")
            .join("示例小说");
        let state = overview(&root).unwrap();
        assert_eq!(state.progress.chapters, 2);
        assert_eq!(state.progress.summaries, 2);
        assert_eq!(state.progress.outlines, 2);
        assert!(state.progress.words > 0);
    }

    #[test]
    fn p95_1000_chapters_under_300ms() {
        use std::time::{Duration, Instant};
        let dir = temp_book();
        let prose = dir.join("章节").join("正文");
        fs::create_dir_all(&prose).unwrap();
        let body = "字".repeat(200);
        for n in 1..=1000 {
            fs::write(prose.join(format!("第{n:03}章.md")), &body).unwrap();
        }
        let _ = overview(&dir).unwrap();
        let mut timings = Vec::new();
        for _ in 0..15 {
            let start = Instant::now();
            let state = overview(&dir).unwrap();
            timings.push(start.elapsed());
            assert_eq!(state.max_chapter, 1000);
            assert_eq!(state.progress.chapters, 1000);
        }
        timings.sort();
        let index = ((timings.len() as f64 * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(timings.len() - 1);
        let p95 = timings[index];
        println!("1000章 overview p95 = {:.1} ms", p95.as_secs_f64() * 1000.0);
        assert!(
            p95 < Duration::from_millis(300),
            "p95 {p95:?} 超过 300ms"
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn read_model_does_not_touch_files() {
        let dir = temp_book();
        write(&dir, "章节/正文/第001章.md", "一二三");
        let path = dir.join("章节/正文/第001章.md");
        let before = fs::read(&path).unwrap();
        let mtime = fs::metadata(&path).unwrap().modified().unwrap();
        let _ = overview(&dir).unwrap();
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), mtime);
        fs::remove_dir_all(dir).ok();
    }
}