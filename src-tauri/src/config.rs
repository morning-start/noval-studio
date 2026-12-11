//! 用户级配置：网关、协议、模型、生成参数。
//!
//! 三条边界：
//!   - **不存密钥**。密钥只在内存或环境变量（见 `src/stores/llm.ts`）；
//!     写进磁盘就等于交给任何拿到这个文件的进程。
//!   - **不写进书**。配置属于用户，不属于某一本书；换书不该换配置。
//!   - **坏了不崩**。缺文件、坏 JSON、字段缺失都退回默认值，并带回一句原因，
//!     让界面能说「配置读不出来」，而不是启动就炸。

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::book::{BookError, BookResult};

/// 落盘字段。故意不含 apiKey —— 见模块文档。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    /// openai | response | anthropic
    pub provider: String,
    /// 网关根地址（含 /v1）；空表示用官方端点
    pub gateway: String,
    pub model: String,
    pub max_tokens: u32,
    /// 用 f64：f32 会在 JSON 里漏出 0.699999988 这种尾巴。
    pub temperature: f64,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            provider: "openai".into(),
            gateway: String::new(),
            model: String::new(),
            max_tokens: 1024,
            temperature: 0.7,
        }
    }
}

impl AppConfig {
    /// 把明显不合法的值收回默认，避免「存了打不开的设置」。
    pub fn normalized(mut self) -> Self {
        if !matches!(self.provider.as_str(), "openai" | "response" | "anthropic") {
            self.provider = "openai".into();
        }
        if self.max_tokens == 0 {
            self.max_tokens = 1024;
        }
        if !(0.0..=2.0).contains(&self.temperature) {
            self.temperature = 0.7;
        }
        self
    }
}

/// 默认配置位置：`%APPDATA%\Noval Studio\config.json`。
/// 拿不到 APPDATA（非 Windows / 精简环境）就退到当前目录，且不 panic。
pub fn default_path() -> PathBuf {
    match std::env::var("APPDATA") {
        Ok(dir) if !dir.trim().is_empty() => PathBuf::from(dir).join("Noval Studio").join("config.json"),
        _ => PathBuf::from("config.json"),
    }
}

/// 读配置。第二个返回值是「读不出来时的原因」，成功时为空。
/// 永远返回一份可用配置：调用方不需要处理 Option。
pub fn load(path: &Path) -> (AppConfig, Option<String>) {
    let raw = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            // 文件不存在是首次启动的正常情况，不算错误。
            if err.kind() == std::io::ErrorKind::NotFound {
                return (AppConfig::default(), None);
            }
            return (AppConfig::default(), Some(format!("读配置失败：{err}")));
        }
    };
    match serde_json::from_str::<AppConfig>(&raw) {
        Ok(config) => (config.normalized(), None),
        Err(err) => (AppConfig::default(), Some(format!("配置文件不是合法 JSON：{err}"))),
    }
}

/// 原子写：先写同目录临时文件，再改名覆盖。
/// 中途断电时旧配置仍完整，不会留下半个 JSON。
pub fn save(path: &Path, config: &AppConfig) -> BookResult<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| BookError::new("E_IO", format!("建配置目录失败：{e}")))?;
        }
    }
    let text = serde_json::to_string_pretty(&config.clone().normalized())
        .map_err(|e| BookError::new("E_IO", format!("配置序列化失败：{e}")))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text).map_err(|e| BookError::new("E_IO", format!("写临时配置失败：{e}")))?;
    fs::rename(&tmp, path).map_err(|e| {
        // 改名失败时别留下临时文件。
        let _ = fs::remove_file(&tmp);
        BookError::new("E_IO", format!("替换配置失败：{e}"))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("noval-config-{tag}-{stamp}"));
        fs::create_dir_all(&dir).expect("建临时目录");
        dir
    }

    #[test]
    fn missing_file_returns_defaults_without_error() {
        let dir = temp_dir("missing");
        let path = dir.join("config.json");
        let (config, reason) = load(&path);
        assert_eq!(config, AppConfig::default());
        assert!(reason.is_none(), "首次启动不该报错：{reason:?}");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn broken_json_falls_back_and_reports_reason() {
        let dir = temp_dir("broken");
        let path = dir.join("config.json");
        fs::write(&path, "{oops").unwrap();
        let (config, reason) = load(&path);
        assert_eq!(config, AppConfig::default(), "坏配置要退回默认，不能崩");
        assert!(reason.unwrap_or_default().contains("不是合法 JSON"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn save_round_trips_and_overwrites() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("config.json");
        let first = AppConfig {
            provider: "anthropic".into(),
            gateway: "http://127.0.0.1:18080/v1".into(),
            model: "mock-model".into(),
            max_tokens: 2048,
            temperature: 0.3,
        };
        save(&path, &first).expect("首次保存");
        let (loaded, reason) = load(&path);
        assert!(reason.is_none());
        assert_eq!(loaded, first);
        assert!(!fs::read_to_string(&path).unwrap().contains("apiKey"), "配置里不许出现密钥字段");

        let second = AppConfig { model: "another".into(), ..first };
        save(&path, &second).expect("覆盖保存");
        let (reloaded, _) = load(&path);
        assert_eq!(reloaded.model, "another", "第二次保存要覆盖第一次");
        assert!(!dir.join("config.json.tmp").exists(), "不该留下临时文件");
        fs::remove_dir_all(&dir).ok();
    }
}
