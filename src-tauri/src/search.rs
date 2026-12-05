//! 只读搜索：正文/章纲/摘要线性扫描；不建索引、不写任何文件。
use crate::book::{BookError, BookResult};
use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub chapter: u32,
    pub kind: String,
    pub title: String,
    pub snippet: String,
}

fn chapter_of(name: &str) -> u32 {
    name.trim_start_matches('第')
        .split('章')
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

fn snippet(text: &str, query: &str) -> String {
    let Some(byte_pos) = text.find(query) else {
        return String::new();
    };
    let chars: Vec<char> = text.chars().collect();
    let char_pos = text[..byte_pos].chars().count();
    let start = char_pos.saturating_sub(30);
    let end = (char_pos + query.chars().count() + 30).min(chars.len());
    chars[start..end]
        .iter()
        .collect::<String>()
        .replace(['\n', '\r'], " ")
}

/// 线性扫描活动书；查询至少 2 个字；结果按章号/类型排序。
pub fn search(root: &Path, query: &str, limit: usize) -> BookResult<Vec<SearchHit>> {
    let query = query.trim();
    if query.chars().count() < 2 {
        return Err(BookError::new("E_ARGS", "搜索词至少 2 个字"));
    }
    let limit = limit.clamp(1, 50);
    let mut hits = Vec::new();
    for (rel, kind, ext) in [
        ("章节/正文", "正文", "md"),
        ("章节/章纲", "章纲", "md"),
        ("账本/摘要", "摘要", "json"),
    ] {
        let dir = root.join(rel);
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some(ext) {
                continue;
            }
            let text = match fs::read_to_string(&path) {
                Ok(text) => text,
                Err(_) => continue,
            };
            if !text.contains(query) {
                continue;
            }
            let chapter = path
                .file_stem()
                .and_then(|value| value.to_str())
                .map(chapter_of)
                .unwrap_or(0);
            let title = path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("")
                .to_string();
            hits.push(SearchHit {
                chapter,
                kind: kind.to_string(),
                title,
                snippet: snippet(&text, query),
            });
        }
    }
    hits.sort_by(|a, b| a.chapter.cmp(&b.chapter).then(a.kind.cmp(&b.kind)));
    hits.truncate(limit);
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::test_support::temp_book;
    use std::fs;

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn finds_prose_outline_and_summary() {
        let dir = temp_book();
        write(&dir, "章节/正文/第001章.md", "旧钟停在十一点十三分。");
        write(&dir, "章节/章纲/第001章.md", "{\"hook\":\"旧钟\"}");
        write(&dir, "账本/摘要/第001章.json", "{\"summary\":\"旧钟出现\"}");
        let hits = search(&dir, "旧钟", 20).unwrap();
        assert_eq!(hits.len(), 3);
        assert_eq!(hits[0].chapter, 1);
        assert!(hits.iter().any(|hit| hit.kind == "正文"));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn short_query_is_rejected() {
        let dir = temp_book();
        assert_eq!(search(&dir, "一", 20).unwrap_err().code, "E_ARGS");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn search_does_not_write_book() {
        let dir = temp_book();
        let rel = "章节/正文/第001章.md";
        write(&dir, rel, "旧钟停在十一点十三分。");
        let before = fs::read(dir.join(rel)).unwrap();
        let _ = search(&dir, "旧钟", 20).unwrap();
        let after = fs::read(dir.join(rel)).unwrap();
        assert_eq!(before, after);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn thousand_chapters_under_300ms() {
        let dir = temp_book();
        let prose = dir.join("章节/正文");
        fs::create_dir_all(&prose).unwrap();
        for index in 1..=1000 {
            let text = if index % 100 == 0 {
                "这一章有针。".to_string()
            } else {
                "普通正文。".to_string()
            };
            fs::write(prose.join(format!("第{:03}章.md", index)), text).unwrap();
        }
        let start = std::time::Instant::now();
        let hits = search(&dir, "有针", 20).unwrap();
        let elapsed = start.elapsed();
        assert_eq!(hits.len(), 10);
        assert!(elapsed.as_millis() < 300, "search took {elapsed:?}");
        fs::remove_dir_all(dir).ok();
    }
}
