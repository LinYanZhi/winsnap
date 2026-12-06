//! 应用状态与动作：窗口列表刷新、选中、设置与布局的应用。
//!
//! 所有窗口操作都走 `winsnap-core::ops`（托盘版同一套实现），GUI 不直接拼 Win32。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::*;
use winsnap_core::layouts::{Layout, LayoutStore, Zone};
use winsnap_core::settings::Settings;
use winsnap_core::{ops, win32, windows};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Windows,
    Layouts,
    Settings,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Windows, Page::Layouts, Page::Settings];

    pub fn label(self) -> &'static str {
        match self {
            Page::Windows => "窗口",
            Page::Layouts => "布局",
            Page::Settings => "设置",
        }
    }


    /// `--page windows|layouts|settings`（也用于截图核对）
    pub fn from_arg(s: &str) -> Option<Page> {
        match s.to_lowercase().as_str() {
            "windows" | "window" | "窗口" => Some(Page::Windows),
            "layouts" | "layout" | "布局" => Some(Page::Layouts),
            "settings" | "设置" => Some(Page::Settings),
            _ => None,
        }
    }

    /// 标签页图标
    /// 标签页序号（滑块动画按它插值）
    pub fn index(self) -> usize {
        match self {
            Page::Windows => 0,
            Page::Layouts => 1,
            Page::Settings => 2,
        }
    }

    pub fn icon(self) -> gpui_kit::component::IconName {
        use gpui_kit::component::IconName;
        match self {
            Page::Windows => IconName::LayoutDashboard,
            Page::Layouts => IconName::GalleryVerticalEnd,
            Page::Settings => IconName::Settings,
        }
    }
}

#[derive(Clone)]
pub struct WindowRow {
    pub hwnd: isize,
    pub pid: u32,
    pub app: String,
    pub title: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub topmost: bool,
    pub minimized: bool,
}

pub struct AppState {
    pub page: Page,
    /// 上一次所在的标签页序号，标签滑块从这里滑到 page
    pub page_from: f32,
    /// 窗口/进程图标缓存（按应用名，None = 该应用取不到图标）
    pub icons: HashMap<String, Option<Arc<Image>>>,
    /// 标题栏 logo（由 winsnap.ico 在构建时转成 PNG）
    pub logo: Arc<Image>,
    pub rows: Vec<WindowRow>,
    pub selected: Option<isize>,
    pub settings: Settings,
    pub layouts: Vec<Layout>,
    pub layout_sel: usize,
    pub status: String,
}

impl AppState {
    pub fn new(cx: &mut Context<Self>, start_page: Page) -> Self {
        let mut state = Self {
            page: start_page,
            page_from: start_page.index() as f32,
            icons: HashMap::new(),
            logo: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!(concat!(env!("OUT_DIR"), "/logo.png")).to_vec(),
            )),
            rows: Vec::new(),
            selected: None,
            settings: Settings::load(),
            layouts: LayoutStore::load().effective(),
            layout_sel: 0,
            status: "选中一个窗口，再用底部按钮摆位".to_string(),
        };
        state.reload_windows();

        // 每秒刷新窗口列表；托盘/其它工具改了设置时，切到设置页会重新读文件。
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this
                    .update(cx, |this, cx| {
                        this.reload_windows();
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();

        state
    }

    fn reload_windows(&mut self) {
        let mut rows = Vec::new();
        for w in windows::list() {
            if w.w < 80 || w.h < 60 || w.title.is_empty() {
                continue;
            }
            let h = w.hwnd();
            rows.push(WindowRow {
                hwnd: w.hwnd,
                pid: w.pid,
                app: win32::get_process_name(h),
                title: truncate(&w.title, 72),
                x: w.x,
                y: w.y,
                w: w.w,
                h: w.h,
                topmost: win32::is_topmost(h),
                minimized: windows::is_minimized(h),
            });
        }
        rows.sort_by(|a, b| {
            a.app
                .to_lowercase()
                .cmp(&b.app.to_lowercase())
                .then_with(|| a.title.cmp(&b.title))
        });
        if let Some(sel) = self.selected {
            if !rows.iter().any(|r| r.hwnd == sel) {
                self.selected = None;
            }
        }
        // 新出现的应用才去取图标（取一次缓存住）
        for row in &rows {
            if !self.icons.contains_key(&row.app) {
                let png = winsnap_core::icons::window_icon_png(row.hwnd);
                let image = png.map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                self.icons.insert(row.app.clone(), image);
            }
        }
        self.rows = rows;
    }

    pub fn selected_row(&self) -> Option<&WindowRow> {
        self.selected.and_then(|h| self.rows.iter().find(|r| r.hwnd == h))
    }

    /// 重新读取设置与布局（托盘版可能刚改过）。
    pub fn refresh_config(&mut self) {
        self.settings = Settings::load();
        self.layouts = LayoutStore::load().effective();
        if self.layout_sel >= self.layouts.len() {
            self.layout_sel = 0;
        }
        self.status = "已重新读取设置与布局".to_string();
    }

    pub fn select(&mut self, hwnd: isize) {
        self.selected = Some(hwnd);
    }

    fn with_selected(&mut self, f: impl FnOnce(isize, &WindowRow) -> String) {
        match self.selected_row().cloned() {
            Some(row) => self.status = f(row.hwnd, &row),
            None => self.status = "先在列表里选中一个窗口".to_string(),
        }
    }

    pub fn apply_align(&mut self, align: &str) {
        let gap = self.settings.gap;
        self.with_selected(|hwnd, row| match ops::snap_hwnd(hwnd, align, -1.0, gap) {
            Ok((r, true)) => format!("{} → {}  ({},{} {}×{})", row.app, align, r.x, r.y, r.w, r.h),
            Ok((_, false)) => format!("{} 摆位失败（权限或被系统限制）", row.app),
            Err(e) => e.to_string(),
        });
    }

    pub fn apply_zone(&mut self, zone: Zone) {
        self.with_selected(|hwnd, row| match ops::apply_zone_hwnd(hwnd, zone) {
            Ok((r, true)) => format!("{} → 区域  ({},{} {}×{})", row.app, r.x, r.y, r.w, r.h),
            Ok((_, false)) => format!("{} 套用区域失败", row.app),
            Err(e) => e.to_string(),
        });
    }

    pub fn toggle_topmost(&mut self) {
        self.with_selected(|hwnd, row| {
            let on = ops::toggle_topmost_hwnd(hwnd);
            format!("{} 置顶：{}", row.app, if on { "开" } else { "关" })
        });
    }

    pub fn restore(&mut self) {
        self.with_selected(|hwnd, row| {
            ops::restore_hwnd(hwnd);
            format!("{} 已还原", row.app)
        });
    }

    pub fn set_flag(&mut self, key: Flag, value: bool) {
        match key {
            Flag::Animate => self.settings.animate = value,
            Flag::SnapScreen => self.settings.snap_screen = value,
            Flag::SnapWindow => self.settings.snap_window = value,
        }
        self.save_settings();
    }

    pub fn adjust_gap(&mut self, delta: i32) {
        self.settings.gap = (self.settings.gap + delta).clamp(0, 64);
        self.save_settings();
    }

    fn save_settings(&mut self) {
        self.status = match self.settings.save() {
            Ok(()) => "已保存到 settings.json".to_string(),
            Err(e) => format!("保存失败：{e}"),
        };
    }

    /// 把「修改 self」包成 GPUI 的点击回调。
    pub fn click<F>(&self, cx: &Context<Self>, f: F) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static
    where
        F: Fn(&mut Self, &mut App) + 'static,
    {
        let entity = cx.entity();
        move |_, _, cx| {
            entity.update(cx, |this, cx| {
                f(this, cx);
                cx.notify();
            });
        }
    }

    /// Switch 的值回调（`Fn(&bool, ...)`）。
    pub fn toggle<F>(&self, cx: &Context<Self>, f: F) -> impl Fn(&bool, &mut Window, &mut App) + 'static
    where
        F: Fn(&mut Self, bool) + 'static,
    {
        let entity = cx.entity();
        move |value, _, cx| {
            let value = *value;
            entity.update(cx, |this, cx| {
                f(this, value);
                cx.notify();
            });
        }
    }
}

#[derive(Clone, Copy)]
pub enum Flag {
    Animate,
    SnapScreen,
    SnapWindow,
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
