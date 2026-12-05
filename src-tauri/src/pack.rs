//! 书包：导出/检查/导入。zip 只做搬运，书目录仍是真源。
use crate::book::{open_book, BookError, BookManifest, BookResult};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackInfo {
    pub title: String,
    pub chapters: usize,
    pub files: usize,
}

fn clean_rel(name: &str) -> BookResult<PathBuf> {
    let path = Path::new(name);
    if path.is_absolute() || path.components().any(|part| matches!(part, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
        return Err(BookError::new("E_ARGS", "书包里有越界路径"));
    }
    if path.as_os_str().is_empty() {
        return Err(BookError::new("E_ARGS", "书包里有空路径"));
    }
    Ok(path.to_path_buf())
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name == "缓存" || name == "versions" || name == ".git" {
                continue;
            }
            walk(root, &path, out)?;
        } else if path.is_file() {
            out.push(path.strip_prefix(root).unwrap_or(&path).to_path_buf());
        }
    }
    Ok(())
}

pub fn export(root: &Path, dest: &Path) -> BookResult<PackInfo> {
    if !root.join(crate::book::MANIFEST_FILE).exists() {
        return Err(BookError::new("E_NO_BOOK", "没有清单，不能导出"));
    }
    let file = File::create(dest).map_err(|e| BookError::new("E_IO", e.to_string()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut files = Vec::new();
    walk(root, root, &mut files).map_err(|e| BookError::new("E_IO", e.to_string()))?;
    for rel in &files {
        let name = rel.to_string_lossy().replace('\\', "/");
        zip.start_file(name, options).map_err(|e| BookError::new("E_IO", e.to_string()))?;
        let bytes = fs::read(root.join(rel)).map_err(|e| BookError::new("E_IO", e.to_string()))?;
        zip.write_all(&bytes).map_err(|e| BookError::new("E_IO", e.to_string()))?;
    }
    zip.finish().map_err(|e| BookError::new("E_IO", e.to_string()))?;
    inspect(dest)
}

pub fn inspect(src: &Path) -> BookResult<PackInfo> {
    let file = File::open(src).map_err(|e| BookError::new("E_IO", e.to_string()))?;
    let mut archive = ZipArchive::new(file).map_err(|e| BookError::new("E_ARGS", format!("不是合法书包：{e}")))?;
    let mut manifest_text = None;
    let mut chapters = 0;
    let mut files = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| BookError::new("E_ARGS", e.to_string()))?;
        let name = entry.name().to_string();
        if name == "noval-book.json" {
            let mut text = String::new();
            entry.read_to_string(&mut text).map_err(|e| BookError::new("E_ARGS", e.to_string()))?;
            manifest_text = Some(text);
        }
        if name.starts_with("章节/正文/") && name.ends_with(".md") {
            chapters += 1;
        }
        files += 1;
    }
    let text = manifest_text.ok_or_else(|| BookError::new("E_NO_BOOK", "书包没有 noval-book.json"))?;
    let manifest: BookManifest = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| BookError::new("E_NO_BOOK", format!("书包清单不是合法 JSON：{e}")))?;
    if !manifest.format.starts_with("noval-book/") || manifest.title.trim().is_empty() {
        return Err(BookError::new("E_NO_BOOK", "书包清单格式不对"));
    }
    Ok(PackInfo { title: manifest.title, chapters, files })
}

pub fn import(src: &Path, shelf: &Path) -> BookResult<PackInfo> {
    let info = inspect(src)?;
    if info.title == "." || info.title == ".." || info.title.chars().any(|c| c.is_control() || "<>:/\\|?*\"".contains(c)) {
        return Err(BookError::new("E_ARGS", "书包标题不能作为目录名"));
    }
    let dest = shelf.join(&info.title);
    if dest.exists() {
        return Err(BookError::new("E_ARGS", "同名书已存在，未导入"));
    }
    let staging = shelf.join(format!(".pack-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    fs::create_dir_all(&staging).map_err(|e| BookError::new("E_IO", e.to_string()))?;
    let result = (|| {
        let file = File::open(src).map_err(|e| BookError::new("E_IO", e.to_string()))?;
        let mut archive = ZipArchive::new(file).map_err(|e| BookError::new("E_ARGS", e.to_string()))?;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).map_err(|e| BookError::new("E_ARGS", e.to_string()))?;
            let rel = clean_rel(entry.name())?;
            let path = staging.join(&rel);
            if entry.is_dir() {
                fs::create_dir_all(&path).map_err(|e| BookError::new("E_IO", e.to_string()))?;
                continue;
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| BookError::new("E_IO", e.to_string()))?;
            }
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).map_err(|e| BookError::new("E_IO", e.to_string()))?;
            fs::write(&path, bytes).map_err(|e| BookError::new("E_IO", e.to_string()))?;
        }
        open_book(&staging)?;
        fs::rename(&staging, &dest).map_err(|e| BookError::new("E_IO", e.to_string()))?;
        Ok(info.clone())
    })();
    if result.is_err() {
        fs::remove_dir_all(&staging).ok();
    }
    result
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
    fn export_inspect_import_roundtrip() {
        let book = temp_book();
        write(&book, "章节/正文/第001章.md", "旧钟停在十一点十三分。");
        let out = std::env::temp_dir().join(format!("noval-pack-{}.zip", std::process::id()));
        let info = export(&book, &out).unwrap();
        assert_eq!(info.chapters, 1);
        let shelf = std::env::temp_dir().join(format!("noval-shelf-{}", std::process::id()));
        fs::create_dir_all(&shelf).unwrap();
        let imported = import(&out, &shelf).unwrap();
        assert_eq!(imported.title, info.title);
        let text = fs::read_to_string(shelf.join(&imported.title).join("章节/正文/第001章.md")).unwrap();
        assert_eq!(text, "旧钟停在十一点十三分。");
        fs::remove_dir_all(book).ok();
        fs::remove_dir_all(shelf).ok();
        fs::remove_file(out).ok();
    }

    #[test]
    fn empty_zip_is_not_a_pack() {
        let path = std::env::temp_dir().join(format!("noval-empty-{}.zip", std::process::id()));
        let file = File::create(&path).unwrap();
        let zip = ZipWriter::new(file);
        zip.finish().unwrap();
        assert_eq!(inspect(&path).unwrap_err().code, "E_NO_BOOK");
        fs::remove_file(path).ok();
    }
}
