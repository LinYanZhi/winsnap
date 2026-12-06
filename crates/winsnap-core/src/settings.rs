//! 用户设置：托盘开关与默认间距。
//!
//! 借鉴 Argus 的做法：文件里只存与默认值不同的项（`skip_serializing_if`），
//! 缺键/损坏时一律回落到默认值——旧版本写下的文件在新版本里仍然可用。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::shortcuts::Shortcuts;

/// 与工作区边缘的默认间距（像素）。
pub const DEFAULT_GAP: i32 = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Alt+数字/方向键移动是否使用平滑动画
    #[serde(skip_serializing_if = "is_false")]
    pub animate: bool,
    /// Alt+左键拖拽时是否贴屏幕边缘
    #[serde(skip_serializing_if = "is_true")]
    pub snap_screen: bool,
    /// Alt+左键拖拽时是否贴其它窗口边缘
    #[serde(skip_serializing_if = "is_false")]
    pub snap_window: bool,
    /// --cmd snap 的默认间距
    #[serde(skip_serializing_if = "is_default_gap")]
    pub gap: i32,
    /// GUI 窗口启动时置顶
    #[serde(skip_serializing_if = "is_false")]
    pub gui_on_top: bool,
    /// 窗口列表每秒自动刷新
    #[serde(skip_serializing_if = "is_true")]
    pub auto_refresh: bool,
    /// 列表里显示最小化窗口
    #[serde(skip_serializing_if = "is_false")]
    pub show_minimized: bool,
    /// 快捷键（显示/隐藏、置顶、暂停，以及方向键/九宫格/滚轮开关）
    #[serde(skip_serializing_if = "Shortcuts::is_default")]
    pub shortcuts: Shortcuts,
    /// 界面主题：system / light / dark
    #[serde(skip_serializing_if = "is_system_theme")]
    pub theme: String,
    /// 界面字号百分比（100 = 默认）
    #[serde(skip_serializing_if = "is_hundred")]
    pub font_scale_percent: u32,
    /// 检测间隔（毫秒，500/1000/2000/5000）
    #[serde(skip_serializing_if = "is_interval_default")]
    pub refresh_ms: u64,
    /// 显示设置左侧导航
    #[serde(skip_serializing_if = "is_true")]
    pub show_sidebar: bool,
    /// 显示「当前窗口」详情面板
    #[serde(skip_serializing_if = "is_true")]
    pub show_details: bool,
    /// 隐藏系统窗口（TextInputHost / Program Manager 等）
    #[serde(skip_serializing_if = "is_false")]
    pub hide_system: bool,
    /// 标签指示条占内容宽度的百分比（默认 75）
    #[serde(skip_serializing_if = "is_75")]
    pub tab_indicator_percent: u32,
    /// 窗口表列宽（应用 / 位置 / 尺寸，像素）
    #[serde(skip_serializing_if = "is_200")]
    pub col_app: u32,
    #[serde(skip_serializing_if = "is_100")]
    pub col_pos: u32,
    #[serde(skip_serializing_if = "is_92")]
    pub col_size: u32,
    /// 排序：-1 不排序，否则列号；sort_desc = 降序
    #[serde(skip_serializing_if = "is_no_sort")]
    pub sort_col: i32,
    #[serde(skip_serializing_if = "is_false")]
    pub sort_desc: bool,
    /// 点关闭按钮时：ask / tray / exit
    #[serde(skip_serializing_if = "is_ask")]
    pub close_action: String,
    /// 上次的窗口位置与大小
    #[serde(skip_serializing_if = "is_240")]
    pub win_x: i32,
    #[serde(skip_serializing_if = "is_120")]
    pub win_y: i32,
    #[serde(skip_serializing_if = "is_1180")]
    pub win_w: i32,
    #[serde(skip_serializing_if = "is_780")]
    pub win_h: i32,
}

fn is_ask(v: &String) -> bool {
    v == "ask"
}

fn is_240(v: &i32) -> bool {
    *v == 240
}

fn is_120(v: &i32) -> bool {
    *v == 120
}

fn is_1180(v: &i32) -> bool {
    *v == 1180
}

fn is_780(v: &i32) -> bool {
    *v == 780
}

fn is_interval_default(v: &u64) -> bool {
    *v == 1000
}

fn is_75(v: &u32) -> bool {
    *v == 75
}

fn is_hundred(v: &u32) -> bool {
    *v == 100
}

fn is_200(v: &u32) -> bool {
    *v == 200
}

fn is_100(v: &u32) -> bool {
    *v == 100
}

fn is_92(v: &u32) -> bool {
    *v == 92
}

fn is_no_sort(v: &i32) -> bool {
    *v < 0
}

fn is_system_theme(v: &String) -> bool {
    v == "system"
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            animate: false,
            snap_screen: true,
            snap_window: false,
            gap: DEFAULT_GAP,
            gui_on_top: false,
            auto_refresh: true,
            show_minimized: false,
            shortcuts: Shortcuts::default(),
            theme: "system".to_string(),
            font_scale_percent: 100,
            refresh_ms: 1000,
            show_sidebar: true,
            show_details: true,
            hide_system: false,
            tab_indicator_percent: 75,
            col_app: 200,
            col_pos: 100,
            col_size: 92,
            sort_col: -1,
            sort_desc: false,
            close_action: "ask".to_string(),
            win_x: 240,
            win_y: 120,
            win_w: 1180,
            win_h: 780,
        }
    }
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_true(v: &bool) -> bool {
    *v
}

fn is_default_gap(v: &i32) -> bool {
    *v == DEFAULT_GAP
}

/// 设置文件位置：`%APPDATA%\winsnap\settings.json`。
pub fn path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("winsnap").join("settings.json")
}

impl Settings {
    /// 读取设置；文件不存在、无法解析时返回默认值（不报错，也不中断托盘启动）。
    pub fn load() -> Self {
        Self::load_from(&path())
    }

    pub fn load_from(p: &Path) -> Self {
        let Ok(text) = fs::read_to_string(p) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&path())
    }

    pub fn save_to(&self, p: &Path) -> io::Result<()> {
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir)?;
        }
        let body = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        // 先写临时文件再替换，避免中途崩溃留下半个文件
        let tmp = p.with_extension("json.tmp");
        fs::write(&tmp, body.as_bytes())?;
        fs::rename(&tmp, p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tempdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "winsnap-test-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn defaults_when_missing_or_broken() {
        let d = tempdir("settings-missing");
        let p = d.join("settings.json");
        assert_eq!(Settings::load_from(&p), Settings::default());

        let mut f = fs::File::create(&p).unwrap();
        f.write_all(b"{ this is not json").unwrap();
        assert_eq!(Settings::load_from(&p), Settings::default());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn only_non_default_fields_are_written() {
        let d = tempdir("settings-diff");
        let p = d.join("settings.json");
        Settings::default().save_to(&p).unwrap();
        let text = fs::read_to_string(&p).unwrap();
        assert_eq!(text.trim(), "{}");

        let custom = Settings { animate: true, snap_window: true, gap: 12, ..Default::default() };
        custom.save_to(&p).unwrap();
        let text = fs::read_to_string(&p).unwrap();
        assert!(text.contains("\"animate\": true"));
        assert!(text.contains("\"snap_window\": true"));
        assert!(text.contains("\"gap\": 12"));
        assert!(!text.contains("snap_screen"), "默认值不应写入: {text}");
        assert_eq!(Settings::load_from(&p), custom);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn partial_file_uses_defaults_for_missing_keys() {
        let d = tempdir("settings-partial");
        let p = d.join("settings.json");
        fs::write(&p, r#"{"gap": 20}"#).unwrap();
        let s = Settings::load_from(&p);
        assert_eq!(s.gap, 20);
        assert!(s.snap_screen);
        assert!(!s.animate);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn column_widths_and_sort_round_trip() {
        let mut s = Settings::default();
        s.col_app = 240;
        s.col_pos = 130;
        s.sort_col = 2;
        s.sort_desc = true;
        let text = serde_json::to_string(&s).unwrap();
        assert!(text.contains("col_app"));
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.col_app, 240);
        assert_eq!(back.col_pos, 130);
        assert_eq!(back.sort_col, 2);
        assert!(back.sort_desc);
    }
}