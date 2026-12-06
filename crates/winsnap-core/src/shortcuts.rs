//! 快捷键配置与解析。
//!
//! 设置里存的是可读字符串（如 `Alt+T`、`Ctrl+Alt+W`、`` ` ``），
//! 托盘版把它映射成 `rdev::Key`，GUI 版把它映射成 Win32 虚拟键。

use serde::{Deserialize, Serialize};

/// 可配置的快捷键。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcuts {
    /// 显示 / 隐藏 winsnap 窗口
    pub show: String,
    /// Alt+T 同款：切换前台窗口置顶
    pub topmost: String,
    /// 暂停 / 恢复全部监听
    pub pause: String,
    /// Alt+方向键快速贴边
    pub edge: bool,
    /// Alt+小键盘 1-9 九宫格定位
    pub grid: bool,
    /// Alt+滚轮等比缩放
    pub wheel: bool,
}

fn d_show() -> String {
    "Ctrl+Alt+W".to_string()
}

fn d_topmost() -> String {
    "Alt+T".to_string()
}

fn d_pause() -> String {
    "`".to_string()
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            show: d_show(),
            topmost: d_topmost(),
            pause: d_pause(),
            edge: true,
            grid: true,
            wheel: true,
        }
    }
}

impl Shortcuts {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// 解析后的快捷键。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// 主键名，统一成 `T` / `F1` / `BackQuote` / `Space` 这类写法
    pub key: String,
}

impl Hotkey {
    /// 解析 `Ctrl+Alt+W` / `Alt+T` / `` ` ``。
    ///
    /// 修饰键不区分大小写；主键按下面的规则归一：
    /// - 单字符字母 → 大写（`t` → `T`）
    /// - `` ` `` → `BackQuote`，` ` → `Space`
    /// - 其余保留原写法（`F1`、`Left`、`Kp5`…）
    pub fn parse(spec: &str) -> Option<Self> {
        let spec = spec.trim();
        if spec.is_empty() {
            return None;
        }
        let mut hk = Hotkey {
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            key: String::new(),
        };
        let parts: Vec<&str> = spec.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
        if parts.is_empty() {
            return None;
        }
        for part in &parts[..parts.len() - 1] {
            match part.to_lowercase().as_str() {
                "ctrl" | "control" => hk.ctrl = true,
                "alt" => hk.alt = true,
                "shift" => hk.shift = true,
                "win" | "super" | "meta" => hk.win = true,
                _ => return None,
            }
        }
        hk.key = normalize_key(parts[parts.len() - 1]);
        if hk.key.is_empty() {
            return None;
        }
        Some(hk)
    }

    /// 至少需要一个修饰键（避免把普通按键变成全局热键）。
    pub fn has_modifier(&self) -> bool {
        self.ctrl || self.alt || self.shift || self.win
    }

    pub fn display(&self) -> String {
        let mut out = Vec::new();
        if self.ctrl {
            out.push("Ctrl".to_string());
        }
        if self.alt {
            out.push("Alt".to_string());
        }
        if self.shift {
            out.push("Shift".to_string());
        }
        if self.win {
            out.push("Win".to_string());
        }
        out.push(self.key.clone());
        out.join("+")
    }

    /// rdev 的主键名（`BackQuote` / `KeyT` / `Kp1` …），托盘版用。
    pub fn rdev_name(&self) -> String {
        match self.key.as_str() {
            "BackQuote" => "BackQuote".to_string(),
            "Space" => "Space".to_string(),
            k if k.len() == 1 && k.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) => {
                format!("Key{k}")
            }
            k => k.to_string(),
        }
    }
}

fn normalize_key(raw: &str) -> String {
    match raw {
        "`" | "BackQuote" => "BackQuote".to_string(),
        " " | "Space" => "Space".to_string(),
        _ if raw.len() == 1 => raw.to_uppercase(),
        _ => raw.to_string(),
    }
}

/// Win32 虚拟键码（GUI 注册全局热键用）；未知键返回 None。
pub fn vk_code(key: &str) -> Option<u32> {
    let up = key.to_uppercase();
    if up.len() == 1 {
        let c = up.chars().next()?;
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            return Some(c as u32);
        }
    }
    if up == "BACKQUOTE" {
        return Some(0xC0); // VK_OEM_3
    }
    if up == "SPACE" {
        return Some(0x20);
    }
    if let Some(n) = up.strip_prefix('F') {
        if let Ok(n) = n.parse::<u32>() {
            if (1..=24).contains(&n) {
                return Some(0x70 + n - 1);
            }
        }
    }
    match up.as_str() {
        "LEFT" | "LEFTARROW" => Some(0x25),
        "UP" | "UPARROW" => Some(0x26),
        "RIGHT" | "RIGHTARROW" => Some(0x27),
        "DOWN" | "DOWNARROW" => Some(0x28),
        "TAB" => Some(0x09),
        "ENTER" | "RETURN" => Some(0x0D),
        "ESC" | "ESCAPE" => Some(0x1B),
        "INSERT" => Some(0x2D),
        "DELETE" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" => Some(0x21),
        "PAGEDOWN" => Some(0x22),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modifiers_and_key() {
        let hk = Hotkey::parse("Ctrl+Alt+W").unwrap();
        assert!(hk.ctrl && hk.alt && !hk.shift && !hk.win);
        assert_eq!(hk.key, "W");
        assert_eq!(hk.display(), "Ctrl+Alt+W");

        let t = Hotkey::parse("alt+t").unwrap();
        assert!(t.alt && !t.ctrl);
        assert_eq!(t.key, "T");
        assert_eq!(t.rdev_name(), "KeyT");

        let bq = Hotkey::parse("`").unwrap();
        assert_eq!(bq.key, "BackQuote");
        assert!(!bq.has_modifier());

        assert!(Hotkey::parse("").is_none());
        assert!(Hotkey::parse("Hyper+T").is_none());
    }

    #[test]
    fn vk_codes() {
        assert_eq!(vk_code("W"), Some(0x57));
        assert_eq!(vk_code("5"), Some(0x35));
        assert_eq!(vk_code("F1"), Some(0x70));
        assert_eq!(vk_code("BackQuote"), Some(0xC0));
        assert_eq!(vk_code("Left"), Some(0x25));
        assert_eq!(vk_code("nope"), None);
    }

    #[test]
    fn defaults_are_stable() {
        let d = Shortcuts::default();
        assert_eq!(d.show, "Ctrl+Alt+W");
        assert_eq!(d.topmost, "Alt+T");
        assert_eq!(d.pause, "`");
        assert!(d.edge && d.grid && d.wheel);
        assert!(d.is_default());
    }
}
