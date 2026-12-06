//! 启动恢复：清掉崩溃留下的临时写入文件；书清单必须仍可开。
use crate::book::{open_book, BookError, BookResult};
use std::fs;
use std::path::Path;

fn walk(dir: &Path, removed: &mut usize) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            walk(&path, removed)?;
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(".noval-tmp-")
            || name.ends_with(".noval-tmp")
            || (name.starts_with('.') && name.contains(".tmp-"))
        {
            fs::remove_file(&path)?;
            *removed += 1;
        }
    }
    Ok(())
}

/// 清理书内崩溃临时文件；返回删除数量。不碰正文/清单/审计。
pub fn cleanup_temp(root: &Path) -> BookResult<usize> {
    open_book(root)?;
    let mut removed = 0;
    walk(root, &mut removed).map_err(|e| BookError::new("E_IO", e.to_string()))?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::test_support::temp_book;

    #[test]
    fn removes_temp_but_keeps_manifest_and_prose() {
        let dir = temp_book();
        fs::create_dir_all(dir.join("章节/正文")).unwrap();
        fs::create_dir_all(dir.join("账本")).unwrap();
        fs::write(dir.join("章节/正文/第001章.md"), "正文").unwrap();
        fs::write(dir.join("章节/正文/.noval-tmp-1"), "半截").unwrap();
        fs::write(dir.join("账本/.noval-tmp-x"), "半截").unwrap();
        assert_eq!(cleanup_temp(&dir).unwrap(), 2);
        assert!(dir.join("noval-book.json").exists());
        assert_eq!(fs::read_to_string(dir.join("章节/正文/第001章.md")).unwrap(), "正文");
        fs::remove_dir_all(dir).ok();
    }
}
