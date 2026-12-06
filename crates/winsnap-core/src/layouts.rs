//! 布局预设：一块显示器上的归一化区域集合（FancyZones 式）。
//!
//! 区域用 0..1 的相对坐标描述，应用时再映射到目标窗口所在显示器的工作区，
//! 因此同一份预设可跨分辨率、跨显示器复用。
//!
//! 内置预设写死在代码里（始终可用）；用户预设存于
//! `%APPDATA%\winsnap\layouts.json`，同名时覆盖内置。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 布局文件格式版本（结构变化时递增，读取处按版本转换）。
pub const STORE_VERSION: u32 = 1;

/// 一个区域：相对工作区的归一化坐标（0..1）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Zone {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// 校验：完全落在 0..1 内且非空。
    pub fn validate(&self) -> Result<(), String> {
        let eps = 1e-6;
        if !(0.0..=1.0).contains(&self.x) || !(0.0..=1.0).contains(&self.y) {
            return Err(format!("区域起点越界: ({}, {})", self.x, self.y));
        }
        if self.w <= 0.0 || self.h <= 0.0 {
            return Err("区域宽高必须大于 0".to_string());
        }
        if self.x + self.w > 1.0 + eps || self.y + self.h > 1.0 + eps {
            return Err(format!("区域超出工作区: ({}, {}, {}, {})", self.x, self.y, self.w, self.h));
        }
        Ok(())
    }

    /// 解析 `--zones "0,0,0.5,1;0.5,0,0.5,1"` 形式的区域列表。
    pub fn parse_list(spec: &str) -> Result<Vec<Zone>, String> {
        let mut zones = Vec::new();
        for part in spec.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            let nums: Vec<f64> = part
                .split(',')
                .map(|n| n.trim().parse::<f64>().map_err(|_| format!("无法解析数值: {n}")))
                .collect::<Result<_, _>>()?;
            if nums.len() != 4 {
                return Err(format!("每个区域需要 4 个数值 (x,y,w,h)，实际: {part}"));
            }
            let z = Zone::new(nums[0], nums[1], nums[2], nums[3]);
            z.validate()?;
            zones.push(z);
        }
        if zones.is_empty() {
            return Err("未提供任何区域".to_string());
        }
        Ok(zones)
    }
}

/// 一份布局预设。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub zones: Vec<Zone>,
}

impl Layout {
    pub fn new(name: &str, zones: Vec<Zone>) -> Self {
        Self { name: name.trim().to_string(), zones }
    }

    /// 校验名称非空、至少一个区域、每个区域合法。
    pub fn validate(&self) -> Result<(), String> {
        if self.name.is_empty() {
            return Err("布局名称不能为空".to_string());
        }
        if self.zones.is_empty() {
            return Err("布局至少需要一个区域".to_string());
        }
        for z in &self.zones {
            z.validate()?;
        }
        Ok(())
    }
}

/// 内置预设（不写入用户文件）。
pub fn builtin() -> Vec<Layout> {
    vec![
        Layout::new("左右两分", vec![Zone::new(0.0, 0.0, 0.5, 1.0), Zone::new(0.5, 0.0, 0.5, 1.0)]),
        Layout::new("三分", vec![
            Zone::new(0.0, 0.0, 1.0 / 3.0, 1.0),
            Zone::new(1.0 / 3.0, 0.0, 1.0 / 3.0, 1.0),
            Zone::new(2.0 / 3.0, 0.0, 1.0 / 3.0, 1.0),
        ]),
        Layout::new("四宫格", vec![
            Zone::new(0.0, 0.0, 0.5, 0.5),
            Zone::new(0.5, 0.0, 0.5, 0.5),
            Zone::new(0.0, 0.5, 0.5, 0.5),
            Zone::new(0.5, 0.5, 0.5, 0.5),
        ]),
        Layout::new("主次", vec![
            Zone::new(0.0, 0.0, 0.6, 1.0),
            Zone::new(0.6, 0.0, 0.4, 0.5),
            Zone::new(0.6, 0.5, 0.4, 0.5),
        ]),
        Layout::new("居中", vec![Zone::new(0.15, 0.1, 0.7, 0.8)]),
    ]
}

/// 用户布局集合（文件内容）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutStore {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub layouts: Vec<Layout>,
}

fn default_version() -> u32 {
    STORE_VERSION
}

impl Default for LayoutStore {
    fn default() -> Self {
        Self { version: STORE_VERSION, layouts: Vec::new() }
    }
}

/// 布局文件位置：`%APPDATA%\winsnap\layouts.json`。
pub fn path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("winsnap").join("layouts.json")
}

impl LayoutStore {
    pub fn load() -> Self {
        Self::load_from(&path())
    }

    pub fn load_from(p: &Path) -> Self {
        let Ok(text) = fs::read_to_string(p) else {
            return Self::default();
        };
        let mut store: Self = serde_json::from_str(&text).unwrap_or_default();
        // 剔除损坏条目（手改文件后仍可用），而不是整份丢弃
        store.layouts.retain(|l| l.validate().is_ok());
        store
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&path())
    }

    pub fn save_to(&self, p: &Path) -> io::Result<()> {
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir)?;
        }
        let body = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let tmp = p.with_extension("json.tmp");
        fs::write(&tmp, body.as_bytes())?;
        fs::rename(&tmp, p)
    }

    /// 内置 + 用户（同名时用户覆盖内置）。
    pub fn effective(&self) -> Vec<Layout> {
        let mut out = builtin();
        for user in &self.layouts {
            match out.iter_mut().find(|l| l.name == user.name) {
                Some(slot) => *slot = user.clone(),
                None => out.push(user.clone()),
            }
        }
        out
    }

    /// 按名称查找（用户优先）。
    pub fn find(&self, name: &str) -> Option<Layout> {
        self.layouts
            .iter()
            .find(|l| l.name == name)
            .cloned()
            .or_else(|| builtin().into_iter().find(|l| l.name == name))
    }

    /// 新增或覆盖用户布局。
    pub fn upsert(&mut self, layout: Layout) -> Result<(), String> {
        layout.validate()?;
        match self.layouts.iter_mut().find(|l| l.name == layout.name) {
            Some(slot) => *slot = layout,
            None => self.layouts.push(layout),
        }
        Ok(())
    }

    /// 删除用户布局；内置预设不可删除。
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.layouts.len();
        self.layouts.retain(|l| l.name != name);
        self.layouts.len() != before
    }

    /// 是否为内置预设。
    pub fn is_builtin(name: &str) -> bool {
        builtin().iter().any(|l| l.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("winsnap-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn builtin_names_are_unique_and_valid() {
        let b = builtin();
        let mut names: Vec<&str> = b.iter().map(|l| l.name.as_str()).collect();
        names.sort_unstable();
        let n = names.len();
        names.dedup();
        assert_eq!(names.len(), n, "内置布局有重名");
        for l in &b {
            l.validate().unwrap();
        }
    }

    #[test]
    fn parse_zone_list() {
        let z = Zone::parse_list("0,0,0.5,1;0.5,0,0.5,1").unwrap();
        assert_eq!(z.len(), 2);
        assert_eq!(z[1], Zone::new(0.5, 0.0, 0.5, 1.0));
        assert!(Zone::parse_list("0,0,2,1").is_err());
        assert!(Zone::parse_list("0,0,0.5").is_err());
        assert!(Zone::parse_list("").is_err());
    }

    #[test]
    fn user_layout_overrides_builtin_of_same_name() {
        let mut s = LayoutStore::default();
        s.upsert(Layout::new("三分", vec![Zone::new(0.0, 0.0, 0.5, 1.0)])).unwrap();
        let eff = s.effective();
        let s3 = eff.iter().find(|l| l.name == "三分").unwrap();
        assert_eq!(s3.zones.len(), 1);

        let mut s = LayoutStore::default();
        s.upsert(Layout::new("三分", vec![Zone::new(0.0, 0.0, 0.5, 1.0)])).unwrap();
        assert!(s.remove("三分"));
        assert!(s.find("三分").is_some()); // 回落到内置
        assert!(!s.remove("三分"));
    }

    #[test]
    fn roundtrip_and_bad_entries_dropped() {
        let d = tempdir("layouts");
        let p = d.join("layouts.json");
        let mut s = LayoutStore::default();
        s.upsert(Layout::new("我的布局", vec![Zone::new(0.0, 0.0, 0.4, 1.0)])).unwrap();
        s.save_to(&p).unwrap();
        let loaded = LayoutStore::load_from(&p);
        assert_eq!(loaded, s);

        fs::write(&p, r#"{"version":1,"layouts":[{"name":"坏","zones":[]}]}"#).unwrap();
        assert_eq!(LayoutStore::load_from(&p).layouts.len(), 0);
        let _ = fs::remove_dir_all(&d);
    }
}
