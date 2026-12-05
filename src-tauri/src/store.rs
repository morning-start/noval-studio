//! 受管写入：CAS、原子写、版本快照。
//!
//! 程序写入书目录只有这一条路：`write_managed`。
//! 人直接改文件是合法的外部写入，靠 revision 冲突发现。

use crate::book::{resolve_in_book, revision_of, BookError, BookResult};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn io_error(e: io::Error) -> BookError {
    BookError::new("E_IO", e.to_string())
}

/// 写一个书内文件。
///
/// - 文件不存在 + base=None：create；
/// - 文件已存在 + base=Some(revision)：覆盖，revision 不符则 E_CONFLICT，一个字节不改；
/// - 文件已存在 + base=None：E_ARGS（覆盖必须显式给 revision）；
/// - 文件不存在 + base=Some：E_CONFLICT。
pub fn write_managed(
    root: &Path,
    rel: &str,
    content: &str,
    base_revision: Option<&str>,
) -> BookResult<String> {
    let path = resolve_in_book(root, rel)?;
    let existing = if path.exists() {
        Some(fs::read(&path).map_err(io_error)?)
    } else {
        None
    };

    match (&existing, base_revision) {
        (Some(_), None) => {
            return Err(BookError::new("E_ARGS", "覆盖已有文件必须带 baseRevision"));
        }
        (None, Some(_)) => {
            return Err(BookError::new("E_CONFLICT", "文件不存在，baseRevision 不匹配"));
        }
        _ => {}
    }

    if let (Some(bytes), Some(base)) = (&existing, base_revision) {
        let actual = revision_of(bytes);
        if actual != base {
            return Err(BookError::new(
                "E_CONFLICT",
                format!("正文已被外部修改（当前 revision {actual}）"),
            ));
        }
    }

    let parent = path.parent().ok_or_else(|| BookError::new("E_BOUNDARY", "没有父目录"))?;
    fs::create_dir_all(parent).map_err(io_error)?;
    let canonical_parent = parent.canonicalize().map_err(io_error)?;
    if !canonical_parent.starts_with(root) {
        return Err(BookError::new("E_BOUNDARY", "写入目录解析后越界"));
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("file"));
    let tmp = parent.join(format!(".{file_name}.tmp-{}-{stamp}", std::process::id()));

    let written = (|| -> io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, &path)?;
        Ok(())
    })();

    if let Err(e) = written {
        fs::remove_file(&tmp).ok();
        return Err(io_error(e));
    }

    Ok(revision_of(content.as_bytes()))
}

/// 覆盖前把当前文件复制到 versions/<layer>/<version>/<rel>。
/// 文件不存在返回 Ok(None)；回滚由后续批次实现，且回滚必须产生新版本。
pub fn snapshot(
    root: &Path,
    layer: &str,
    version: &str,
    rel: &str,
) -> BookResult<Option<PathBuf>> {
    const LAYERS: [&str; 6] = ["L0", "L1", "L2", "L3", "L4", "L5"];
    if !LAYERS.contains(&layer) {
        return Err(BookError::new("E_ARGS", "未知的层"));
    }
    if version.is_empty() || version.contains('/') || version.contains('\\') || version.contains("..") {
        return Err(BookError::new("E_ARGS", "版本号不合法"));
    }
    let source = resolve_in_book(root, rel)?;
    if !source.exists() {
        return Ok(None);
    }
    let dest_rel = format!("versions/{layer}/{version}/{rel}");
    let dest = resolve_in_book(root, &dest_rel)?;
    fs::create_dir_all(dest.parent().expect("快照目录")).map_err(io_error)?;
    let bytes = fs::read(&source).map_err(io_error)?;
    fs::write(&dest, bytes).map_err(io_error)?;
    Ok(Some(dest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::test_support::temp_book;

    const REL: &str = "章节/正文/第001章.md";

    #[test]
    fn create_then_update_with_revision() {
        let dir = temp_book();
        let root = dir.canonicalize().unwrap();
        let r1 = write_managed(&root, REL, "第一版", None).expect("create");
        assert_eq!(crate::book::read_text(&root, REL).unwrap(), "第一版");
        let r2 = write_managed(&root, REL, "第二版", Some(&r1)).expect("update");
        assert_ne!(r1, r2);
        assert_eq!(crate::book::read_text(&root, REL).unwrap(), "第二版");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn stale_revision_changes_nothing() {
        let dir = temp_book();
        let root = dir.canonicalize().unwrap();
        let r1 = write_managed(&root, REL, "第一版", None).unwrap();
        let err = write_managed(&root, REL, "第二版", Some("deadbeef")).unwrap_err();
        assert_eq!(err.code, "E_CONFLICT");
        assert_eq!(crate::book::read_text(&root, REL).unwrap(), "第一版");
        assert_eq!(crate::book::file_revision(&root, REL).unwrap().as_deref(), Some(r1.as_str()));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn overwrite_without_revision_is_refused() {
        let dir = temp_book();
        let root = dir.canonicalize().unwrap();
        write_managed(&root, REL, "第一版", None).unwrap();
        let err = write_managed(&root, REL, "第二版", None).unwrap_err();
        assert_eq!(err.code, "E_ARGS");
        assert_eq!(crate::book::read_text(&root, REL).unwrap(), "第一版");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn write_outside_book_is_refused() {
        let dir = temp_book();
        let root = dir.canonicalize().unwrap();
        let err = write_managed(&root, "../逃逸.md", "x", None).unwrap_err();
        assert_eq!(err.code, "E_BOUNDARY");
        assert!(!dir.parent().unwrap().join("逃逸.md").exists());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn snapshot_keeps_old_bytes() {
        let dir = temp_book();
        let root = dir.canonicalize().unwrap();
        let r1 = write_managed(&root, REL, "第一版", None).unwrap();
        let snap = snapshot(&root, "L5", "v1", REL).expect("snapshot").expect("file");
        assert_eq!(fs::read_to_string(&snap).unwrap(), "第一版");
        write_managed(&root, REL, "第二版", Some(&r1)).unwrap();
        assert_eq!(fs::read_to_string(&snap).unwrap(), "第一版");
        assert_eq!(crate::book::read_text(&root, REL).unwrap(), "第二版");
        fs::remove_dir_all(dir).ok();
    }
}
