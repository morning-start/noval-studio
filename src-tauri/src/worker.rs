//! Agent 物理隔离：独立工作目录 + 稿件只读快照。
//!
//! 这里做的是「进程级隔离的准备」：给 Agent 一个与书目录分离的 cwd，并把要读的稿件
//! 复制成一份只读快照。它不声称是 OS 级沙箱——真正的 ACL 由系统账户实施，本轮不做。
use crate::book::{open_book, BookError, BookResult};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkerWorkspace {
    pub root: String,
    pub scratch: String,
    pub snapshot: String,
    pub files: usize,
    pub readonly: bool,
}

fn readable_layers() -> [&'static str; 4] {
    ["章节/正文", "章节/章纲", "设定", "大纲"]
}

fn copy_tree(src: &Path, dest: &Path, count: &mut usize) -> BookResult<()> {
    if !src.exists() {
        return Ok(());
    }
    fs::create_dir_all(dest).map_err(|e| BookError::new("E_IO", e.to_string()))?;
    for entry in fs::read_dir(src).map_err(|e| BookError::new("E_IO", e.to_string()))? {
        let entry = entry.map_err(|e| BookError::new("E_IO", e.to_string()))?;
        let path = entry.path();
        let target = dest.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target, count)?;
        } else {
            fs::copy(&path, &target).map_err(|e| BookError::new("E_IO", e.to_string()))?;
            *count += 1;
        }
    }
    Ok(())
}

fn mark_readonly(path: &Path) {
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let child = entry.path();
            if child.is_dir() {
                mark_readonly(&child);
            } else if let Ok(meta) = child.metadata() {
                let mut perms = meta.permissions();
                perms.set_readonly(true);
                let _ = fs::set_permissions(&child, perms);
            }
        }
    }
}

/// 为 Agent 建（或重建）一个与书目录分离的工作区；旧工作区整体删除后再建。
pub fn prepare(book_root: &Path, workers_root: &Path, run_id: &str) -> BookResult<WorkerWorkspace> {
    if run_id.trim().is_empty() || run_id.contains('/') || run_id.contains('\\') || run_id.contains("..") {
        return Err(BookError::new("E_ARGS", "run id 不合法"));
    }
    open_book(book_root)?;
    let root = workers_root.join(run_id);
    if root.exists() {
        let _ = fs::remove_dir_all(&root);
    }
    let scratch = root.join("scratch");
    let snapshot = root.join("snapshot");
    fs::create_dir_all(&scratch).map_err(|e| BookError::new("E_IO", e.to_string()))?;
    let mut files = 0;
    for layer in readable_layers() {
        let from = book_root.join(layer);
        let to = snapshot.join(layer);
        copy_tree(&from, &to, &mut files)?;
    }
    mark_readonly(&snapshot);
    if root.starts_with(book_root) {
        return Err(BookError::new("E_BOUNDARY", "工作区不能放在书目录里"));
    }
    // strip_prefix 去掉 Windows canonicalize 带的 \\\\?\\ 前缀，返回可展示的普通路径。
    let plain = root.canonicalize().unwrap_or_else(|_| root.clone());
    let plain = plain
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();
    let base = PathBuf::from(&plain);
    Ok(WorkerWorkspace {
        root: plain,
        scratch: base.join("scratch").to_string_lossy().into_owned(),
        snapshot: base.join("snapshot").to_string_lossy().into_owned(),
        files,
        readonly: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::test_support::temp_book;

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn worker_gets_separate_scratch_and_readonly_snapshot() {
        let book = temp_book();
        write(&book, "章节/正文/第001章.md", "正文");
        write(&book, "设定/世界.md", "世界");
        write(&book, "追踪/audit.jsonl", "不该进快照");
        let workers = book.parent().unwrap().join("workers");
        let ws = prepare(&book, &workers, "run-1").unwrap();
        assert_eq!(ws.files, 2);
        assert!(!ws.root.starts_with(book.to_string_lossy().as_ref()));
        let snap = PathBuf::from(&ws.snapshot);
        assert!(snap.join("章节/正文/第001章.md").exists());
        assert!(!snap.join("追踪/audit.jsonl").exists());
        let meta = fs::metadata(snap.join("章节/正文/第001章.md")).unwrap();
        assert!(meta.permissions().readonly());
        let scratch = PathBuf::from(&ws.scratch);
        fs::write(scratch.join("out.md"), "可写").unwrap();
        let _ = fs::remove_dir_all(&book);
        let _ = fs::remove_dir_all(&workers);
    }

    #[test]
    fn worker_cannot_live_inside_book() {
        let book = temp_book();
        assert_eq!(prepare(&book, &book, "run-2").unwrap_err().code, "E_BOUNDARY");
        let _ = fs::remove_dir_all(&book);
    }
}
