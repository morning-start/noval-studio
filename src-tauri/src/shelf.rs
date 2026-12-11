//! 书架与活动书：扫描、单例、切书事务。
//!
//! 活动书是进程内单例；切书是显式命令，写请求必须带 bookId 与 epoch，
//! 旧 epoch 或别书的写请求一律拒绝，零字节落盘。

use crate::book::{open_book, BookError, BookManifest, BookResult};
use crate::store::write_managed;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfBook {
    pub id: String,
    pub name: String,
    pub has_manifest: bool,
    /// ok | missing-manifest | blocked
    pub status: String,
    pub chapter_count: usize,
    pub words: u64,
    pub revision: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveInfo {
    pub id: String,
    pub title: String,
    pub epoch: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootInfo {
    pub shelf_root: String,
    pub books: Vec<ShelfBook>,
    pub active: Option<ActiveInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditOutcome {
    pub path: String,
    pub bytes: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadOutcome {
    pub content: String,
    pub revision: String,
}

#[allow(dead_code)] // 批 4 接写入命令后使用
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteOutcome {
    pub revision: String,
    pub epoch: u64,
}

#[allow(dead_code)] // root 在批 4 的 write_active 里使用
#[derive(Clone)]
struct ActiveBook {
    id: String,
    root: PathBuf,
    manifest: BookManifest,
}

struct Inner {
    shelf_root: PathBuf,
    active: Option<ActiveBook>,
    epoch: u64,
    switching: bool,
}

pub struct AppState {
    inner: Mutex<Inner>,
    /// 用户按下「中断」：Agent 循环在轮次之间检查它。
    /// 放在 AppState 而不是 store：它属于「这次运行」，不属于书。
    cancel: std::sync::atomic::AtomicBool,
}

fn io_error(e: std::io::Error) -> BookError {
    BookError::new("E_IO", e.to_string())
}

/// Windows canonicalize 会带 \\?\ 前缀；界面只显示普通路径。
fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

pub fn default_shelf_root() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("NovalStudio").join("books")
}

impl AppState {
    /// 请求中断当前运行。幂等；下一次运行开始时会清掉。
    pub fn request_cancel(&self) {
        self.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// 读并清空：运行开始时调用，避免上一次的中断影响这一次。
    pub fn take_cancel(&self) -> bool {
        self.cancel.swap(false, std::sync::atomic::Ordering::SeqCst)
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                shelf_root: default_shelf_root(),
                active: None,
                epoch: 0,
                switching: false,
            }),
            cancel: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// 应用启动：确定书架根、建目录、扫描、返回活动书（重启后为空）。
    pub fn boot(&self, shelf_root: Option<String>) -> BookResult<BootInfo> {
        let mut inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        let root = shelf_root
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(default_shelf_root);
        fs::create_dir_all(&root).map_err(io_error)?;
        inner.shelf_root = root.canonicalize().map_err(io_error)?;
        // 换书架根（含首次启动）回到“没有活动书”；旧 epoch 的写请求随之失效。
        inner.active = None;
        inner.epoch += 1;
        let books = scan_dir(&inner.shelf_root)?;
        let active = inner.active.as_ref().map(|book| active_info(book, inner.epoch));
        Ok(BootInfo {
            shelf_root: display_path(&inner.shelf_root),
            books,
            active,
        })
    }

    /// 新建空书：只写清单与标准空目录，不写任何正文/示例。
    pub fn create(&self, title: &str) -> BookResult<ActiveInfo> {
        let title = title.trim();
        if title.is_empty() {
            return Err(BookError::new("E_ARGS", "书名不能为空"));
        }
        if title.chars().count() > 60 {
            return Err(BookError::new("E_ARGS", "书名最多 60 个字"));
        }
        if title == "." || title == ".." || title.chars().any(|c| c.is_control() || "<>:/\\|?*\"".contains(c)) {
            return Err(BookError::new("E_ARGS", "书名不能含路径或控制字符"));
        }
        if title.ends_with('.') || title.ends_with(' ') {
            return Err(BookError::new("E_ARGS", "书名不能以点或空格结尾"));
        }
        let mut inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        let root = inner.shelf_root.join(title);
        if root.exists() {
            return Err(BookError::new("E_ARGS", "同名书已存在"));
        }
        if inner.switching {
            return Err(BookError::new("E_SWITCHING", "正在切书"));
        }
        inner.switching = true;
        let result = (|| {
            fs::create_dir_all(&root).map_err(io_error)?;
            for rel in [
                "章节/正文",
                "章节/章纲",
                "设定",
                "大纲/事件链",
                "账本/摘要",
                "审读",
                "门禁",
                "追踪",
            ] {
                fs::create_dir_all(root.join(rel)).map_err(io_error)?;
            }
            let manifest = BookManifest {
                format: "noval-book/1".to_string(),
                title: title.to_string(),
                created_at: None,
            };
            let text = serde_json::to_string_pretty(&manifest)
                .map_err(|e| BookError::new("E_IO", e.to_string()))?;
            fs::write(root.join(crate::book::MANIFEST_FILE), text + "\n").map_err(io_error)?;
            let opened = open_book(&root)?;
            inner.epoch += 1;
            inner.active = Some(ActiveBook {
                id: title.to_string(),
                root: opened.root,
                manifest: opened.manifest,
            });
            Ok(active_info(inner.active.as_ref().expect("刚写入"), inner.epoch))
        })();
        inner.switching = false;
        if result.is_err() {
            fs::remove_dir_all(&root).ok();
        }
        result
    }

    pub fn scan(&self) -> BookResult<Vec<ShelfBook>> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        scan_dir(&inner.shelf_root)
    }

    /// 切书：quiesce 由锁保证；epoch 自增让旧请求失效；失败时活动书不变。
    pub fn switch(&self, id: &str) -> BookResult<ActiveInfo> {
        if id.trim().is_empty() || id.contains('/') || id.contains('\\') || id == "." || id == ".." {
            return Err(BookError::new("E_ARGS", "书 id 不合法"));
        }
        let mut inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        if inner.switching {
            return Err(BookError::new("E_SWITCHING", "正在切书"));
        }
        inner.switching = true;
        let result = (|| {
            let root = inner.shelf_root.join(id);
            let opened = open_book(&root)?;
            inner.epoch += 1;
            inner.active = Some(ActiveBook {
                id: id.to_string(),
                root: opened.root,
                manifest: opened.manifest,
            });
            Ok(active_info(inner.active.as_ref().expect("刚写入"), inner.epoch))
        })();
        inner.switching = false;
        result
    }

    pub fn active(&self) -> Option<ActiveInfo> {
        let inner = self.inner.lock().ok()?;
        inner.active.as_ref().map(|book| active_info(book, inner.epoch))
    }

    /// 概览读模型：只读活动书目录，不写任何文件。
    pub fn overview(&self) -> BookResult<crate::state::Overview> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        let active = inner
            .active
            .as_ref()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        crate::state::overview(&active.root)
    }

    /// 每次运行一个独立沙箱：书外 cwd、稿件只读快照、独立 scratch、拒绝写 ACL。
    pub fn prepare_sandbox(&self, run_id: &str) -> BookResult<crate::sandbox::AgentSandbox> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        let active = inner.active.as_ref().ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        // 沙箱放书架之外的兄弟目录，否则会被书架扫描当成一本书。
        let roots = inner
            .shelf_root
            .parent()
            .map(|p| p.join(".agent-sandboxes"))
            .unwrap_or_else(|| inner.shelf_root.join(".agent"));
        crate::sandbox::prepare(&active.root, &roots, run_id, &["章节/正文", "章节/章纲", "设定", "大纲"])
    }

    /// 为 Agent 准备隔离工作区（书外 cwd + 只读稿件快照）。
    pub fn prepare_worker(&self, run_id: &str) -> BookResult<crate::worker::WorkerWorkspace> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        let active = inner.active.as_ref().ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        let workers = inner.shelf_root.join(".workers");
        crate::worker::prepare(&active.root, &workers, run_id)
    }

    /// 列出活动书里的版本快照：layers/<层>/<版本>/<rel>。
    pub fn versions(&self) -> BookResult<Vec<String>> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        let active = inner.active.as_ref().ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        let root = active.root.join("versions");
        if !root.exists() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for layer in fs::read_dir(&root).map_err(io_error)? {
            let layer = layer.map_err(io_error)?;
            if !layer.path().is_dir() {
                continue;
            }
            let layer_name = layer.file_name().to_string_lossy().into_owned();
            for version in fs::read_dir(layer.path()).map_err(io_error)? {
                let version = version.map_err(io_error)?;
                if version.path().is_dir() {
                    out.push(format!("{}/{}", layer_name, version.file_name().to_string_lossy()));
                }
            }
        }
        out.sort();
        Ok(out)
    }

    /// 启动/开书恢复：只清崩溃临时文件，返回删除数。
    pub fn recover(&self) -> BookResult<usize> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        let active = inner.active.as_ref().ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        crate::recovery::cleanup_temp(&active.root)
    }

    pub fn pack_export(&self, path: &str) -> BookResult<crate::pack::PackInfo> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        let active = inner.active.as_ref().ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        crate::pack::export(&active.root, Path::new(path))
    }

    pub fn pack_import(&self, path: &str) -> BookResult<crate::pack::PackInfo> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        crate::pack::import(Path::new(path), &inner.shelf_root)
    }

    /// 只读搜索活动书；不建索引、不写文件。
    pub fn search(&self, query: &str, limit: usize) -> BookResult<Vec<crate::search::SearchHit>> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        let active = inner
            .active
            .as_ref()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        crate::search::search(&active.root, query, limit)
    }

    /// 追加一条审计事件到活动书的 追踪/audit.jsonl；失败零字节。
    pub fn append_audit(
        &self,
        book_id: &str,
        epoch: u64,
        event: serde_json::Value,
    ) -> BookResult<AuditOutcome> {
        if !event.is_object() || event.get("action").and_then(|v| v.as_str()).is_none() {
            return Err(BookError::new("E_ARGS", "审计事件必须是对象且带 action"));
        }
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        if inner.switching {
            return Err(BookError::new("E_SWITCHING", "正在切书，审计未写入"));
        }
        let active = inner
            .active
            .as_ref()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        if active.id != book_id {
            return Err(BookError::new(
                "E_NOT_ACTIVE_BOOK",
                format!("活动书是 {}，不是 {book_id}", active.id),
            ));
        }
        if epoch != inner.epoch {
            return Err(BookError::new("E_SWITCHING", "审计来自旧 epoch"));
        }
        append_event(&active.root, &event)
    }

    /// 阶段状态：从 audit 回放；只读。
    pub fn phase_state(&self, book_id: &str) -> BookResult<Vec<crate::phase::PhaseLayer>> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        let active = inner
            .active
            .as_ref()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        if active.id != book_id {
            return Err(BookError::new("E_NOT_ACTIVE_BOOK", "不是当前活动书"));
        }
        crate::phase::state(&active.root)
    }

    /// L5（或任一层）送审：只在 in_progress 且有产物时写一条 submit。
    pub fn phase_submit(
        &self,
        book_id: &str,
        epoch: u64,
        layer: &str,
    ) -> BookResult<Vec<crate::phase::PhaseLayer>> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        if inner.switching {
            return Err(BookError::new("E_SWITCHING", "正在切书，送审未执行"));
        }
        let active = inner
            .active
            .as_ref()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        if active.id != book_id {
            return Err(BookError::new("E_NOT_ACTIVE_BOOK", "不是当前活动书"));
        }
        if epoch != inner.epoch {
            return Err(BookError::new("E_SWITCHING", "送审来自旧 epoch"));
        }
        let layers = crate::phase::state(&active.root)?;
        let current = layers
            .iter()
            .find(|item| item.layer == layer)
            .ok_or_else(|| BookError::new("E_ARGS", format!("未知层：{layer}")))?;
        if !current.has_artifact {
            return Err(BookError::new("E_ARGS", "这一层还没有产物，不能送审"));
        }
        if current.status != "in_progress" {
            return Err(BookError::new(
                "E_ARGS",
                format!("当前状态是 {}，只有 in_progress 能送审", current.status),
            ));
        }
        append_event(&active.root, &crate::phase::submit_event(layer)?)?;
        crate::phase::state(&active.root)
    }

    /// 批准 L0–L4；L5 必须走 finalize（这里由 approve_event 拒绝）。
    pub fn phase_approve(
        &self,
        book_id: &str,
        epoch: u64,
        layer: &str,
    ) -> BookResult<Vec<crate::phase::PhaseLayer>> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        if inner.switching {
            return Err(BookError::new("E_SWITCHING", "正在切书，批准未执行"));
        }
        let active = inner
            .active
            .as_ref()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        if active.id != book_id {
            return Err(BookError::new("E_NOT_ACTIVE_BOOK", "不是当前活动书"));
        }
        if epoch != inner.epoch {
            return Err(BookError::new("E_SWITCHING", "批准来自旧 epoch"));
        }
        let layers = crate::phase::state(&active.root)?;
        let current = layers
            .iter()
            .find(|item| item.layer == layer)
            .ok_or_else(|| BookError::new("E_ARGS", format!("未知层：{layer}")))?;
        if layer == "L5" {
            return Err(BookError::new(
                "E_PERM",
                "L5 只能走定稿入口（finalize），不能直接 approve",
            ));
        }
        if current.status != "review" {
            return Err(BookError::new(
                "E_ARGS",
                format!("当前状态是 {}，只有 review 能批准", current.status),
            ));
        }
        append_event(&active.root, &crate::phase::approve_event(layer)?)?;
        crate::phase::state(&active.root)
    }

    /// 门禁报告落盘；只校验结构与 proseRevision，不重算。
    pub fn gate_save(
        &self,
        book_id: &str,
        epoch: u64,
        report: &serde_json::Value,
    ) -> BookResult<crate::gate::GateOutcome> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        if inner.switching {
            return Err(BookError::new("E_SWITCHING", "正在切书，门禁报告未写入"));
        }
        let active = inner
            .active
            .as_ref()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        if active.id != book_id {
            return Err(BookError::new("E_NOT_ACTIVE_BOOK", "不是当前活动书"));
        }
        if epoch != inner.epoch {
            return Err(BookError::new("E_SWITCHING", "门禁报告来自旧 epoch"));
        }
        crate::gate::save_report(&active.root, report)
    }

    /// 审读报告落盘；只校验结构，不做 pass/fail 的额外判断。
    pub fn review_save(
        &self,
        book_id: &str,
        epoch: u64,
        report: &serde_json::Value,
    ) -> BookResult<crate::review::ReviewOutcome> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        if inner.switching {
            return Err(BookError::new("E_SWITCHING", "正在切书，审读报告未写入"));
        }
        let active = inner
            .active
            .as_ref()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        if active.id != book_id {
            return Err(BookError::new("E_NOT_ACTIVE_BOOK", "不是当前活动书"));
        }
        if epoch != inner.epoch {
            return Err(BookError::new("E_SWITCHING", "审读报告来自旧 epoch"));
        }
        crate::review::save_report(&active.root, report)
    }

    /// 只读活动书当前章；返回正文与 revision。
    pub fn read_active(&self, book_id: &str, rel: &str) -> BookResult<ReadOutcome> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        if inner.switching {
            return Err(BookError::new("E_SWITCHING", "正在切书，读请求未执行"));
        }
        let active = inner
            .active
            .as_ref()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        if active.id != book_id {
            return Err(BookError::new(
                "E_NOT_ACTIVE_BOOK",
                format!("活动书是 {}，不是 {book_id}", active.id),
            ));
        }
        let content = crate::book::read_text(&active.root, rel)?;
        let revision = crate::book::file_revision(&active.root, rel)?
            .ok_or_else(|| BookError::new("E_NOT_FOUND", format!("文件不存在：{rel}")))?;
        Ok(ReadOutcome { content, revision })
    }

    /// 回滚：把 versions/<layer>/<version>/<rel> 的旧内容写回，产生新 revision；旧快照不删。
    pub fn rollback(
        &self,
        book_id: &str,
        epoch: u64,
        layer: &str,
        version: &str,
        rel: &str,
        base_revision: &str,
    ) -> BookResult<WriteOutcome> {
        if !layer.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            || !version.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(BookError::new("E_ARGS", "版本路径不合法"));
        }
        let snapshot = format!("versions/{layer}/{version}/{rel}");
        let content = self.read_active(book_id, &snapshot)?;
        self.write_active(book_id, rel, &content.content, Some(base_revision), epoch, false)
    }

    /// 只允许写活动书；bookId 或 epoch 不符一律拒绝。
    #[allow(dead_code)] // 批 4 接写入命令
    pub fn write_active(
        &self,
        book_id: &str,
        rel: &str,
        content: &str,
        base_revision: Option<&str>,
        epoch: u64,
        force: bool,
    ) -> BookResult<WriteOutcome> {
        let inner = self.inner.lock().map_err(|_| BookError::new("E_IO", "状态锁中毒"))?;
        if inner.switching {
            return Err(BookError::new("E_SWITCHING", "正在切书，写请求未执行"));
        }
        let active = inner
            .active
            .as_ref()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        if active.id != book_id {
            return Err(BookError::new(
                "E_NOT_ACTIVE_BOOK",
                format!("活动书是 {}，不是 {book_id}", active.id),
            ));
        }
        if epoch != inner.epoch {
            return Err(BookError::new("E_SWITCHING", "写请求来自旧 epoch"));
        }
        // 强制覆盖只在作者明确确认后使用：以“当前磁盘 revision”为新基线再走一次 CAS，
        // 不是无条件直写，避免覆盖期间又被别人改过。
        let base = if force {
            crate::book::file_revision(&active.root, rel)?
        } else {
            base_revision.map(str::to_string)
        };
        let layer = layer_of(rel);
        if let Some(current) = crate::book::file_revision(&active.root, rel)? {
            crate::store::snapshot(&active.root, layer, &current, rel)?;
        }
        let revision = write_managed(&active.root, rel, content, base.as_deref())?;
        Ok(WriteOutcome { revision, epoch: inner.epoch })
    }
}

fn layer_of(rel: &str) -> &'static str {
    if rel.starts_with("章节/正文") || rel.starts_with("账本/") {
        "L5"
    } else if rel.starts_with("章节/章纲") {
        "L4"
    } else if rel.starts_with("大纲/事件链") {
        "L3"
    } else if rel.starts_with("大纲/") {
        "L2"
    } else if rel.starts_with("设定/") {
        "L1"
    } else if rel.starts_with("立意") {
        "L0"
    } else {
        "L5"
    }
}

fn append_event(root: &std::path::Path, event: &serde_json::Value) -> BookResult<AuditOutcome> {
    let rel = std::path::Path::new("追踪").join("audit.jsonl");
    let path = root.join(&rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| BookError::new("E_IO", format!("建审计目录失败：{e}")))?;
    }
    let mut line = serde_json::to_string(event)
        .map_err(|e| BookError::new("E_ARGS", format!("审计事件序列化失败：{e}")))?;
    line.push('\n');
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| BookError::new("E_IO", format!("打开审计文件失败：{e}")))?;
    file.write_all(line.as_bytes())
        .and_then(|_| file.flush())
        .map_err(|e| BookError::new("E_IO", format!("写审计失败：{e}")))?;
    Ok(AuditOutcome {
        path: "追踪/audit.jsonl".to_string(),
        bytes: line.len(),
    })
}

fn active_info(active: &ActiveBook, epoch: u64) -> ActiveInfo {
    ActiveInfo {
        id: active.id.clone(),
        title: active.manifest.title.clone(),
        epoch,
    }
}

fn scan_dir(root: &Path) -> BookResult<Vec<ShelfBook>> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut books = Vec::new();
    for entry in fs::read_dir(root).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        if !entry.file_type().map_err(io_error)?.is_dir() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let manifest_path = path.join(crate::book::MANIFEST_FILE);
        let (name, has_manifest, status) = if manifest_path.exists() {
            match open_book(&path) {
                Ok(opened) => (opened.manifest.title, true, "ok"),
                Err(_) => (id.clone(), true, "blocked"),
            }
        } else {
            (id.clone(), false, "missing-manifest")
        };
        books.push(ShelfBook {
            id,
            name,
            has_manifest,
            status: status.to_string(),
            chapter_count: 0,
            words: 0,
            revision: None,
        });
    }
    books.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(books)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::test_support::temp_book;
    use std::fs;

    fn shelf_with_two_books() -> PathBuf {
        let dir = temp_book();
        for name in ["A", "B"] {
            let book = dir.join(name);
            fs::create_dir_all(book.join("章节/正文")).unwrap();
            fs::write(
                book.join(crate::book::MANIFEST_FILE),
                format!(r#"{{"format":"noval-book/1","title":"{name}"}}"#),
            )
            .unwrap();
        }
        dir
    }

    #[test]
    fn boot_scans_shelf_and_starts_without_active_book() {
        let dir = shelf_with_two_books();
        let state = AppState::new();
        let boot = state.boot(Some(dir.to_string_lossy().into_owned())).unwrap();
        assert_eq!(boot.books.len(), 2);
        assert!(boot.active.is_none());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn switch_a_then_write_and_switch_b_keeps_a_untouched() {
        let dir = shelf_with_two_books();
        let state = AppState::new();
        state.boot(Some(dir.to_string_lossy().into_owned())).unwrap();
        let a = state.switch("A").unwrap();
        let out = state
            .write_active("A", "章节/正文/第001章.md", "A 的正文", None, a.epoch, false)
            .unwrap();
        assert_eq!(out.epoch, a.epoch);
        let b = state.switch("B").unwrap();
        let err = state
            .write_active("A", "章节/正文/第001章.md", "被串写", Some(&out.revision), a.epoch, false)
            .unwrap_err();
        assert_eq!(err.code, "E_NOT_ACTIVE_BOOK");
        let text = crate::book::read_text(&dir.join("A"), "章节/正文/第001章.md").unwrap();
        assert_eq!(text, "A 的正文");
        assert_eq!(b.epoch, a.epoch + 1);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn create_book_writes_manifest_and_empty_dirs_only() {
        let dir = temp_book();
        let state = AppState::new();
        state.boot(Some(dir.to_string_lossy().into_owned())).unwrap();
        let active = state.create("灯下长街").unwrap();
        assert_eq!(active.id, "灯下长街");
        let book = dir.join("灯下长街");
        assert!(book.join("noval-book.json").exists());
        assert!(book.join("章节/正文").is_dir());
        assert!(book.join("章节/章纲").is_dir());
        assert!(book.join("账本/摘要").is_dir());
        assert_eq!(fs::read_dir(book.join("章节/正文")).unwrap().count(), 0);
        assert_eq!(state.active().unwrap().title, "灯下长街");
        assert_eq!(state.scan().unwrap().len(), 1);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn create_rejects_empty_illegal_and_duplicate_titles() {
        let dir = temp_book();
        let state = AppState::new();
        state.boot(Some(dir.to_string_lossy().into_owned())).unwrap();
        for title in ["", "   ", "../x", "a/b", "a\\b", "a:b"] {
            assert_eq!(state.create(title).unwrap_err().code, "E_ARGS", "{title}");
        }
        assert!(!dir.join("x").exists());
        state.create("A").unwrap();
        assert_eq!(state.create("A").unwrap_err().code, "E_ARGS");
        assert_eq!(state.scan().unwrap().len(), 1);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rollback_restores_old_bytes_as_new_revision() {
        let dir = shelf_with_two_books();
        let state = AppState::new();
        state.boot(Some(dir.to_string_lossy().into_owned())).unwrap();
        let a = state.switch("A").unwrap();
        let v1 = state.write_active("A", "章节/正文/第001章.md", "第一版", None, a.epoch, false).unwrap();
        state.write_active("A", "章节/正文/第001章.md", "第二版", Some(&v1.revision), a.epoch, false).unwrap();
        let snap = dir.join("A/versions/L5").join(&v1.revision).join("章节/正文/第001章.md");
        assert_eq!(fs::read_to_string(&snap).unwrap(), "第一版");
        let current = state.read_active("A", "章节/正文/第001章.md").unwrap();
        let back = state
            .rollback("A", a.epoch, "L5", &v1.revision, "章节/正文/第001章.md", &current.revision)
            .unwrap();
        assert_eq!(state.read_active("A", "章节/正文/第001章.md").unwrap().content, "第一版");
        // revision 是内容 sha256：回滚回同一内容，hash 相同；这是一次新写入，不是旧快照被改写。
        assert_eq!(back.revision, v1.revision);
        assert!(snap.exists());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn old_epoch_write_is_refused() {
        let dir = shelf_with_two_books();
        let state = AppState::new();
        state.boot(Some(dir.to_string_lossy().into_owned())).unwrap();
        let first = state.switch("A").unwrap();
        state.switch("B").unwrap();
        let back = state.switch("A").unwrap();
        let err = state
            .write_active("A", "章节/正文/第001章.md", "旧请求", None, first.epoch, false)
            .unwrap_err();
        assert_eq!(err.code, "E_SWITCHING");
        assert!(back.epoch > first.epoch);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn read_active_and_force_overwrite() {
        let dir = shelf_with_two_books();
        let state = AppState::new();
        state.boot(Some(dir.to_string_lossy().into_owned())).unwrap();
        let a = state.switch("A").unwrap();
        let first = state
            .write_active("A", "章节/正文/第001章.md", "第一版", None, a.epoch, false)
            .unwrap();
        let read = state.read_active("A", "章节/正文/第001章.md").unwrap();
        assert_eq!(read.content, "第一版");
        assert_eq!(read.revision, first.revision);
        let err = state.read_active("B", "章节/正文/第001章.md").unwrap_err();
        assert_eq!(err.code, "E_NOT_ACTIVE_BOOK");

        let forced = state
            .write_active("A", "章节/正文/第001章.md", "覆盖版", Some("stale"), a.epoch, true)
            .unwrap();
        assert_ne!(forced.revision, first.revision);
        assert_eq!(
            state.read_active("A", "章节/正文/第001章.md").unwrap().content,
            "覆盖版"
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn audit_append_writes_one_line_and_rejects_wrong_book() {
        let dir = shelf_with_two_books();
        let state = AppState::new();
        state.boot(Some(dir.to_string_lossy().into_owned())).unwrap();
        let a = state.switch("A").unwrap();
        let event = serde_json::json!({
            "kind": "phase", "action": "approve", "layer": "L5", "chapter": 1, "actor": "author"
        });
        state.append_audit("A", a.epoch, event.clone()).unwrap();
        let path = dir.join("A").join("追踪").join("audit.jsonl");
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 1);
        state.append_audit("A", a.epoch, event).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 2);

        let err = state.append_audit("B", a.epoch, serde_json::json!({"action": "x"})).unwrap_err();
        assert_eq!(err.code, "E_NOT_ACTIVE_BOOK");
        assert!(!dir.join("B").join("追踪").join("audit.jsonl").exists());

        let b = state.switch("B").unwrap();
        let before = fs::read_to_string(&path).unwrap();
        let err = state.append_audit("B", a.epoch, serde_json::json!({"action": "x"})).unwrap_err();
        assert_eq!(err.code, "E_SWITCHING");
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
        let _ = b;
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rebooting_clears_active_book() {
        let dir = shelf_with_two_books();
        let state = AppState::new();
        state.boot(Some(dir.to_string_lossy().into_owned())).unwrap();
        let a = state.switch("A").unwrap();
        let reborn = state.boot(Some(dir.to_string_lossy().into_owned())).unwrap();
        assert!(reborn.active.is_none());
        let err = state
            .write_active("A", "章节/正文/第001章.md", "x", None, a.epoch, false)
            .unwrap_err();
        assert_eq!(err.code, "E_NOT_ACTIVE_BOOK");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn bad_manifest_fails_without_changing_active_book() {
        let dir = shelf_with_two_books();
        fs::write(dir.join("B/noval-book.json"), "not json").unwrap();
        let state = AppState::new();
        state.boot(Some(dir.to_string_lossy().into_owned())).unwrap();
        state.switch("A").unwrap();
        let err = state.switch("B").unwrap_err();
        assert_eq!(err.code, "E_NO_BOOK");
        assert_eq!(state.active().unwrap().id, "A");
        fs::remove_dir_all(dir).ok();
    }
}
