//! 数据目录：默认 `%APPDATA%\winsnap`，可在设置里改到任意路径。
//!
//! 引导文件固定在 `%APPDATA%\winsnap\paths.json`（不随自定义目录移动），
//! 记录 `data_dir`；`settings.json` 与 `layouts.json` 都放在数据目录下。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Paths {
    /// 自定义数据目录；None = 默认目录
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_dir: Option<String>,
}

/// 默认数据目录：`%APPDATA%\winsnap`。
pub fn default_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("winsnap")
}

/// 引导文件：`%APPDATA%\winsnap\paths.json`（固定位置）。
pub fn bootstrap_path() -> PathBuf {
    default_dir().join("paths.json")
}

fn load_bootstrap() -> Option<Paths> {
    let text = fs::read_to_string(bootstrap_path()).ok()?;
    serde_json::from_str(&text).ok()
}

/// 当前数据目录。
pub fn data_dir() -> PathBuf {
    load_bootstrap()
        .and_then(|p| p.data_dir)
        .map(PathBuf::from)
        .unwrap_or_else(default_dir)
}

/// 改数据目录：建目录 → 把现有 settings/layouts 复制过去 → 写引导文件。
///
/// 不删除旧文件（用户改回去还能用）；同名文件以当前内容覆盖。
pub fn set_data_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let from = data_dir();
    for name in ["settings.json", "layouts.json"] {
        let src = from.join(name);
        if src.is_file() {
            let _ = fs::copy(&src, dir.join(name));
        }
    }
    fs::create_dir_all(default_dir())?;
    let paths = Paths {
        data_dir: Some(dir.display().to_string()),
    };
    let body = serde_json::to_string_pretty(&paths).map_err(io::Error::other)?;
    fs::write(bootstrap_path(), body)
}

/// 恢复默认目录（同样复制现有文件回去）。
pub fn reset_data_dir() -> io::Result<()> {
    set_data_dir(&default_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bootstrap_roundtrip() {
        let dir = std::env::temp_dir().join(format!("winsnap-paths-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        // 直接验证序列化结构，不碰真实 %APPDATA%
        let p = Paths {
            data_dir: Some(dir.display().to_string()),
        };
        let text = serde_json::to_string(&p).unwrap();
        let back: Paths = serde_json::from_str(&text).unwrap();
        assert_eq!(p, back);
        assert!(text.contains("data_dir"));
        let empty: Paths = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.data_dir, None);
        assert_eq!(serde_json::to_string(&empty).unwrap(), "{}");
    }
}
