//! 书目录：清单、路径边界、revision。
//!
//! 这一层只做数据不变量：所有路径必须先过 `resolve_in_book`，
//! 任何写到书目录外的尝试都返回 `E_BOUNDARY`。

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

pub const MANIFEST_FILE: &str = "noval-book.json";
pub const MANIFEST_FORMAT: &str = "noval-book/1";

#[derive(Debug, Clone, Serialize)]
pub struct BookError {
    pub code: String,
    pub message: String,
}

impl BookError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.to_string(), message: message.into() }
    }
}

impl fmt::Display for BookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for BookError {}

pub type BookResult<T> = Result<T, BookError>;

fn io_error(e: io::Error) -> BookError {
    BookError::new("E_IO", e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BookManifest {
    pub format: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct OpenedBook {
    pub root: PathBuf,
    pub manifest: BookManifest,
}

/// 开书：目录必须存在，必须有合法清单，format 必须是 noval-book/*。
pub fn open_book(root: impl AsRef<Path>) -> BookResult<OpenedBook> {
    let root = root.as_ref();
    let root = root.canonicalize().map_err(|_| {
        BookError::new("E_NO_BOOK", format!("书目录打不开：{}", root.display()))
    })?;
    if !root.is_dir() {
        return Err(BookError::new("E_NO_BOOK", "书路径不是目录"));
    }
    let manifest_path = root.join(MANIFEST_FILE);
    let raw = fs::read_to_string(&manifest_path).map_err(|_| {
        BookError::new("E_NO_BOOK", "缺少 noval-book.json，不能作为书打开")
    })?;
    // Windows 记事本/PowerShell 5 会写 UTF-8 BOM；手改清单不该因此判坏。
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let manifest: BookManifest = serde_json::from_str(raw).map_err(|e| {
        BookError::new("E_NO_BOOK", format!("清单不是合法 JSON：{e}"))
    })?;
    if !manifest.format.starts_with("noval-book/") {
        return Err(BookError::new("E_NO_BOOK", "清单 format 不是 noval-book/1"));
    }
    Ok(OpenedBook { root, manifest })
}

/// 内容 revision：sha256 十六进制。
pub fn revision_of(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// 把书内相对路径解析成绝对路径；越界一律 E_BOUNDARY。
pub fn resolve_in_book(root: &Path, rel: &str) -> BookResult<PathBuf> {
    let rel = rel.trim();
    if rel.is_empty() {
        return Err(BookError::new("E_BOUNDARY", "空路径"));
    }
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return Err(BookError::new("E_BOUNDARY", "不接受绝对路径"));
    }
    let mut out = root.to_path_buf();
    for component in rel_path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => {
                return Err(BookError::new("E_BOUNDARY", format!("路径越界：{rel}")));
            }
        }
    }
    if out == root {
        return Err(BookError::new("E_BOUNDARY", "路径指向书根目录"));
    }
    ensure_within(root, &out)?;
    Ok(out)
}

fn ensure_within(root: &Path, path: &Path) -> BookResult<()> {
    // Windows 上 root 与 canonicalize 结果可能一个带 \\?\ 前缀、一个不带；
    // 两边都先规范化，再按组件比较。
    let canonical_root = root.canonicalize().map_err(io_error)?;
    let mut probe = path.to_path_buf();
    loop {
        if probe.exists() {
            let canonical = probe.canonicalize().map_err(io_error)?;
            if !canonical.starts_with(&canonical_root) {
                return Err(BookError::new("E_BOUNDARY", format!("路径解析后越界：{}", path.display())));
            }
            return Ok(());
        }
        match probe.parent() {
            Some(parent) => probe = parent.to_path_buf(),
            None => return Err(BookError::new("E_BOUNDARY", "路径没有可解析的祖先")),
        }
    }
}

pub fn file_revision(root: &Path, rel: &str) -> BookResult<Option<String>> {
    let path = resolve_in_book(root, rel)?;
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(io_error)?;
    Ok(Some(revision_of(&bytes)))
}

pub fn read_text(root: &Path, rel: &str) -> BookResult<String> {
    let path = resolve_in_book(root, rel)?;
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            Err(BookError::new("E_NOT_FOUND", format!("文件不存在：{rel}")))
        }
        Err(e) => Err(io_error(e)),
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    pub fn temp_book() -> PathBuf {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("noval-book-test-{}-{stamp}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(MANIFEST_FILE),
            r#"{"format":"noval-book/1","title":"测试书"}"#,
        )
        .unwrap();
        dir
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::temp_book;
    use super::*;

    #[test]
    fn opens_book_with_manifest() {
        let dir = temp_book();
        let opened = open_book(&dir).expect("开书");
        assert_eq!(opened.manifest.title, "测试书");
        assert!(opened.manifest.format.starts_with("noval-book/"));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn manifest_with_bom_is_accepted() {
        let dir = temp_book();
        let manifest = dir.join(MANIFEST_FILE);
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(&manifest, format!("\u{feff}{text}")).unwrap();
        assert_eq!(open_book(&dir).unwrap().manifest.title, "测试书");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn missing_manifest_is_not_a_book() {
        let dir = temp_book();
        fs::remove_file(dir.join(MANIFEST_FILE)).unwrap();
        assert_eq!(open_book(&dir).unwrap_err().code, "E_NO_BOOK");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn revision_is_stable_sha256() {
        assert_eq!(revision_of(b"abc").len(), 64);
        assert_eq!(revision_of(b"abc"), revision_of(b"abc"));
        assert_ne!(revision_of(b"abc"), revision_of(b"abd"));
    }

    #[test]
    fn rejects_paths_outside_the_book() {
        let dir = temp_book();
        let root = dir.canonicalize().unwrap();
        for rel in ["../x.md", "章节/../../x.md", "", "."] {
            let err = resolve_in_book(&root, rel).expect_err(rel);
            assert_eq!(err.code, "E_BOUNDARY", "{rel}");
        }
        if let Ok(abs) = std::env::var("SystemDrive") {
            let err = resolve_in_book(&root, &format!("{abs}\\outside.md")).unwrap_err();
            assert_eq!(err.code, "E_BOUNDARY");
        }
        fs::remove_dir_all(dir).ok();
    }
}
