//! Agent 与 Agent 之间的物理隔离（同一用户账户内）：
//! 每次运行一个独立目录，稿件只读快照 + 独立可写 scratch，
//! 并在快照上写一条拒绝写入的 ACL 规则作为第二道闸。
//!
//! 边界：这不是账户级沙箱——同一账户的 Agent 理论上能改掉这条 ACL。
//! 账户级隔离需要管理员建低权账户/AppContainer，当前不在本仓能力内。

use crate::book::{BookError, BookResult};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSandbox {
    pub run_id: String,
    pub cwd: String,
    pub scratch: String,
    pub snapshot: String,
    pub files: usize,
    pub deny_acl: bool,
}

fn check_run_id(run_id: &str) -> BookResult<()> {
    let ok = !run_id.trim().is_empty()
        && run_id.len() <= 64
        && run_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(BookError::new("E_ARGS", "run id 只允许字母数字与 -_"))
    }
}

fn copy_into(src: &Path, dest: &Path, count: &mut usize) -> BookResult<()> {
    // Windows 上是否读得到取决于路径形态：先归一化再走一次。
    if !src.exists() {
        return Ok(());
    }
    if !src.exists() {
        return Ok(());
    }
    fs::create_dir_all(dest).map_err(|e| BookError::new("E_IO", e.to_string()))?;
    for entry in fs::read_dir(src).map_err(|e| BookError::new("E_IO", e.to_string()))? {
        let entry = entry.map_err(|e| BookError::new("E_IO", e.to_string()))?;
        let path = entry.path();
        let target = dest.join(entry.file_name());
        if path.is_dir() {
            copy_into(&path, &target, count)?;
        } else {
            let bytes = fs::read(&path).map_err(|e| BookError::new("E_IO", format!("读 {:?} 失败：{e}", path)))?;
            fs::write(&target, bytes).map_err(|e| BookError::new("E_IO", format!("写 {:?} 失败：{e}", target)))?;
            *count += 1;
        }
    }
    Ok(())
}

/// Windows：给快照加「拒绝当前用户改写」的 ACL。
/// 目录不加拒绝（加 D 会连 list 一起挡掉，实测）；文件逐个拒写（WD,D）。
/// 不加继承标志：实测 (OI)(CI) 会把 list 一起挡掉。
#[cfg(windows)]
fn deny_write(path: &Path) -> bool {
    let user = std::env::var("USERNAME").unwrap_or_default();
    if user.is_empty() {
        return false;
    }
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let who = if domain.is_empty() { user } else { format!("{domain}\\{user}") };
    // deny 项刻意不含 RD(=READ_CONTROL)、D(删除)：不拒绝读，代理才能把内容交出去。
    let mut ok = true;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let child = entry.path();
            if child.is_dir() {
                stack.push(child);
            } else {
                ok &= apply(&child, &format!("{who}:(WD,AD,X,DC)"));
            }
        }
    }
    ok
}

#[cfg(windows)]
fn apply(target: &Path, entry: &str) -> bool {
    match std::process::Command::new("icacls")
        .arg(target)
        .args(["/deny", entry, "/C", "/Q"])
        .output()
    {
        Ok(out) if out.status.success() => true,
        Ok(out) => {
            eprintln!("icacls 失败：{:?} {}", target, String::from_utf8_lossy(&out.stdout));
            false
        }
        Err(e) => {
            eprintln!("icacls 启动失败：{e}");
            false
        }
    }
}

pub fn prepare(
    book_root: &Path,
    sandboxes_root: &Path,
    run_id: &str,
    layers: &[&str],
) -> BookResult<AgentSandbox> {
    check_run_id(run_id)?;
    let root = sandboxes_root.join(run_id);
    if !root.starts_with(sandboxes_root) {
        return Err(BookError::new("E_BOUNDARY", "沙箱越界"));
    }
    if root.exists() {
        #[allow(clippy::permissions_set_readonly_false)]
        {
            // 之前可能被标了只读/拒绝写，先恢复再删，否则删不掉。
            let _ = restore_write(&root);
        }
        let _ = fs::remove_dir_all(&root);
    }
    let scratch = root.join("scratch");
    let snapshot = root.join("snapshot");
    fs::create_dir_all(&scratch).map_err(|e| BookError::new("E_IO", e.to_string()))?;
    fs::create_dir_all(&snapshot).map_err(|e| BookError::new("E_IO", e.to_string()))?;
    let mut files = 0;
    for layer in layers {
        copy_into(&book_root.join(layer), &snapshot.join(layer), &mut files)?;
    }
    eprintln!("DEBUG files={files}");
    // 必须先拷完再上拒绝 ACL：目录级 deny 会挡掉自己的写入。
    // 必须先拷完再上拒绝 ACL：目录级 deny 会挡掉自己的写入。
    let deny_acl = deny_write(&snapshot);
    Ok(AgentSandbox {
        run_id: run_id.to_string(),
        cwd: plain(root),
        scratch: plain(scratch),
        snapshot: plain(snapshot),
        files,
        deny_acl,
    })
}

#[cfg(windows)]
fn restore_write(path: &Path) -> bool {
    let user = std::env::var("USERNAME").unwrap_or_default();
    if user.is_empty() {
        return false;
    }
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let who = if domain.is_empty() { user } else { format!("{domain}\\{user}") };
    std::process::Command::new("icacls")
        .arg(path)
        .args(["/remove:d", &who, "/T", "/C", "/Q"])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

/// 清掉沙箱根目录下的所有运行；返回删除个数。
pub fn cleanup_all(sandboxes_root: &Path) -> BookResult<usize> {
    if !sandboxes_root.exists() {
        return Ok(0);
    }
    let mut removed = 0;
    for entry in fs::read_dir(sandboxes_root).map_err(|e| BookError::new("E_IO", e.to_string()))? {
        let entry = entry.map_err(|e| BookError::new("E_IO", e.to_string()))?;
        if entry.path().is_dir() {
            #[allow(clippy::permissions_set_readonly_false)]
            {
                let _ = restore_write(&entry.path());
            }
            fs::remove_dir_all(entry.path()).map_err(|e| BookError::new("E_IO", e.to_string()))?;
            removed += 1;
        }
    }
    Ok(removed)
}

fn plain(path: PathBuf) -> String {
    let full = path.to_string_lossy().to_string();
    match full.strip_prefix(r"\\?\") {
        Some(rest) => rest.to_string(),
        None => full,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::test_support::temp_book;

    fn walk_names(root: &Path) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    out.push(path.to_string_lossy().to_string());
                    if path.is_dir() {
                        stack.push(path);
                    }
                }
            }
        }
        out
    }

    fn unique_dir(tag: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("noval-sb-{tag}-{stamp}"))
    }

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn sandbox_keeps_snapshot_outside_book_and_scratch_writable() {
        let book = temp_book();
        write(&book, "章节/正文/第001章.md", "正文");
        write(&book, "追踪/audit.jsonl", "不进快照");
        let sandboxes = unique_dir("sb-a");
        eprintln!("DEBUG1 exists={}", book.join("章节/正文/第001章.md").exists());
        let sandbox = prepare(&book, &sandboxes, "run-a", &["章节/正文"]).unwrap();
        eprintln!("DEBUG2 entries={:?}", std::fs::read_dir(book.join("章节/正文")).map(|d| d.flatten().map(|e| e.file_name()).collect::<Vec<_>>()));
        eprintln!("DEBUG3 startswith={}", book.join("章节").exists());
        println!("DEBUG cwd={} snap={} scratch={}", sandbox.cwd, sandbox.snapshot, sandbox.scratch);
        println!("DEBUG walk={:?}", walk_names(Path::new(&sandbox.snapshot)));
        println!("DEBUG book={:?}", walk_names(&book));
        assert_eq!(sandbox.files, 1);
        assert!(!sandbox.cwd.starts_with(book.to_string_lossy().as_ref()));
        assert!(Path::new(&sandbox.snapshot).join("章节/正文/第001章.md").exists());
        assert!(!Path::new(&sandbox.snapshot).join("追踪/audit.jsonl").exists());
        fs::write(Path::new(&sandbox.scratch).join("out.md"), "可写").unwrap();
        assert_eq!(cleanup_all(&sandboxes).unwrap(), 1);
        let _ = fs::remove_dir_all(&book);
    }


    #[test]
    fn deny_acl_blocks_write_on_windows() {
        let book = temp_book();
        write(&book, "章节/正文/第001章.md", "正文");
        let sandboxes = unique_dir("sb-b");
        let sandbox = prepare(&book, &sandboxes, "run-acl", &["章节/正文"]).unwrap();
        if !cfg!(windows) {
            let _ = fs::remove_dir_all(&book);
            return;
        }
        assert!(sandbox.deny_acl, "应写入拒绝 ACL");

        let target = Path::new(&sandbox.snapshot).join("章节/正文/第001章.md");
        let blocked = fs::OpenOptions::new().write(true).open(&target).is_err()
            || fs::write(&target, "篡改").is_err();
        assert!(blocked, "拒绝 ACL 生效时快照必须不可写");
        // 拒绝写不等于拒绝读：替身要靠 read 把快照内容交给不含权限的进程。
        assert_eq!(fs::read_to_string(&target).unwrap_or_default(), "正文", "快照必须仍可读");
        // 拒绝写不等于拒绝看：目录必须仍可列，否则 Agent 无法按路径找稿。
        let listed = std::fs::read_dir(Path::new(&sandbox.snapshot).join("章节/正文"))
            .map(|d| d.flatten().count())
            .unwrap_or(0);
        assert_eq!(listed, 1, "快照目录必须仍可列举");
        assert_eq!(cleanup_all(&sandboxes).unwrap(), 1);
        let _ = fs::remove_dir_all(&book);
    }


    #[test]
    fn bad_run_id_is_refused() {
        let book = temp_book();
        let sandboxes = unique_dir("sb-d");
        assert_eq!(prepare(&book, &sandboxes, "../escape", &[]).unwrap_err().code, "E_ARGS");
        let _ = fs::remove_dir_all(&book);
    }
}
