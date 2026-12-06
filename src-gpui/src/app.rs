//! 应用状态与动作：窗口列表刷新、选中、设置与布局的应用。
//!
//! 所有窗口操作都走 `winsnap-core::ops`（托盘版同一套实现），GUI 不直接拼 Win32。

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
gpui_kit::actions!(
    winsnap,
    [
        NextTab,
        PrevTab,
        Page1,
        Page2,
        Page3,
        FocusSearch,
        ClearSearch,
        SelectNext,
        SelectPrev,
        ActivateSelected
    ]
);

use winsnap_core::layouts::{Layout, LayoutStore, Zone};
use winsnap_core::paths;
use winsnap_core::settings::Settings;
use winsnap_core::shortcuts::Hotkey;
use winsnap_core::{hotkey_win, ops, tray_icon, win32, windows};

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

#[derive(Clone, Copy)]
pub struct MenuPos {
    pub x: f32,
    pub y: f32,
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
    /// 数据目录编辑框（点「修改」后才出现）
    pub path_edit: Option<Entity<InputState>>,
    /// 顶栏搜索框
    pub search: Entity<InputState>,
    /// 当前搜索词（小写比较）
    pub query: String,
    /// 正在编辑的快捷键（字段 + 输入框）
    pub hotkey_edit: Option<(HotkeyField, Entity<InputState>)>,
    _search_sub: Subscription,
    pub rows: Vec<WindowRow>,
    /// 完整的 pid → 父 pid 快照（进程树只认有可见窗口的直接父子关系）
    pub proc_parents: std::collections::HashMap<u32, u32>,
    /// 进程树里被折叠的 pid（默认全部展开；Argus 用展开集合，默认折叠）
    pub tree_collapsed: std::collections::HashSet<u32>,
    pub selected: Option<isize>,
    pub settings: Settings,
    pub layouts: Vec<Layout>,
    pub layout_sel: usize,
    pub status: String,
    /// 列宽（应用 / 位置 / 尺寸；标题自适应）
    pub col_app: f32,
    pub col_pos: f32,
    pub col_size: f32,
    /// 正在拖动的列宽：哪一列、起点鼠标 x、起点宽度
    pub col_drag: Option<(u8, f32, f32)>,

    /// 排序：列（0 应用 / 1 标题 / 2 位置 / 3 尺寸）+ 是否降序
    pub sort: Option<(u8, bool)>,

    /// 当前选中的分区（布局编辑）
    pub zone_sel: Option<usize>,

    /// 右键菜单位置（窗口坐标）
    pub menu: Option<MenuPos>,
    /// 状态栏「刷新频率」菜单是否打开（Argus `open_interval_menu`）
    pub rate_menu: bool,
    /// 窗口列表展示方式：0 分组 / 1 列表 / 2 树
    pub view_mode: u8,
    /// 设置页滚动句柄（导航跳转用）
    pub settings_scroll: gpui_kit::ScrollHandle,
    /// 设置页当前分类
    pub settings_tab: usize,
    /// 关闭确认对话框是否打开
    pub close_ask: bool,
    /// 对话框里「记住选择」
    pub close_remember: bool,
    /// 布局绘制模式（拖拽画分区）
    pub drawing: bool,
    pub draw_start: Option<(f32, f32)>,
    pub draw_now: Option<(f32, f32)>,
    /// 折叠的分组（按应用名）
    pub collapsed: std::collections::HashSet<String>,
}

pub(crate) fn dlog(msg: &str) {
    if std::env::var_os("WINSNAP_DRAW_LOG").is_none() {
        return;
    }
    let Some(dir) = std::env::var_os("TEMP") else {
        return;
    };
    let mut p = std::path::PathBuf::from(dir);
    p.push("winsnap-draw.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        use std::io::Write;
        let _ = writeln!(f, "{msg}");
    }
}

/// 检测间隔的秒数（Argus `regional::seconds`：0.5 / 1 / 2 / 5）。
pub fn interval_seconds(ms: u64) -> String {
    if ms % 1000 == 0 {
        format!("{}", ms / 1000)
    } else {
        format!("{:.1}", ms as f32 / 1000.0)
    }
}

/// Argus 的检测间隔档位（`layout.rs:49`）。
pub const INTERVALS: [u64; 4] = [500, 1000, 2000, 5000];

/// 常见系统窗口（隐藏系统窗口时过滤掉）。
fn is_system_app(app: &str) -> bool {
    const SYSTEM: [&str; 10] = [
        "TextInputHost",
        "Windows 输入体验",
        "Program Manager",
        "ShellExperienceHost",
        "StartMenuExperienceHost",
        "SearchHost",
        "LockApp",
        "ApplicationFrameHost",
        "SystemSettings",
        "SecHealthUI",
    ];
    SYSTEM.iter().any(|s| s.eq_ignore_ascii_case(app))
}

/// 进程树一行前面的展开控件：可折叠节点，或与折叠键等宽的占位。
#[derive(Clone, Copy)]
pub enum TreeLead {
    Fold { pid: u32, expanded: bool },
    Spacer,
}

/// 进程树的一行：窗口行 + 缩进深度 + 前导控件。
pub struct TreeRow {
    pub depth: u8,
    pub row: WindowRow,
    pub lead: TreeLead,
}

/// 标记一个节点及其所有后代（不管是否折叠）。
fn mark_reachable(
    pid: u32,
    children: &std::collections::HashMap<u32, Vec<u32>>,
    seen: &mut std::collections::HashSet<u32>,
) {
    if !seen.insert(pid) {
        return;
    }
    if let Some(kids) = children.get(&pid) {
        for kid in kids {
            mark_reachable(*kid, children, seen);
        }
    }
}

/// 深度优先展开进程树：先本进程的窗口，再（未折叠时）子进程。
fn walk_tree_node(
    pid: u32,
    depth: u8,
    by_pid: &std::collections::HashMap<u32, Vec<WindowRow>>,
    children: &std::collections::HashMap<u32, Vec<u32>>,
    collapsed: &std::collections::HashSet<u32>,
    out: &mut Vec<TreeRow>,
    seen: &mut std::collections::HashSet<u32>,
) {
    if !seen.insert(pid) {
        return;
    }
    let expanded = !collapsed.contains(&pid);
    let has_children = children.get(&pid).is_some_and(|kids| !kids.is_empty());
    if let Some(rows) = by_pid.get(&pid) {
        for (index, row) in rows.iter().enumerate() {
            let lead = if index == 0 && has_children {
                TreeLead::Fold { pid, expanded }
            } else {
                TreeLead::Spacer
            };
            out.push(TreeRow { depth, row: row.clone(), lead });
        }
    }
    if expanded && let Some(kids) = children.get(&pid) {
        for kid in kids {
            walk_tree_node(*kid, depth.saturating_add(1), by_pid, children, collapsed, out, seen);
        }
    }
}

impl AppState {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, start_page: Page) -> Self {
        let scale = std::env::args()
            .position(|a| a == "--font-scale")
            .and_then(|i| std::env::args().nth(i + 1))
            .and_then(|s| s.parse::<f32>().ok())
            .map(|p| p / 100.0)
            .unwrap_or(Settings::load().font_scale_percent as f32 / 100.0);
        crate::ui::widgets::set_font_scale(scale.clamp(0.9, 1.6));
        let search = cx.new(|cx| {
            InputState::new(window, cx).placeholder("搜索窗口、应用或 PID")
        });
        let sub = cx.subscribe(&search, |this, _input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.query = this.search.read(cx).value().to_string();
                cx.notify();
            }
        });

        let saved = Settings::load();
        let mut state = Self {
            page: start_page,
            page_from: start_page.index() as f32,
            search,
            query: String::new(),
            hotkey_edit: None,
            _search_sub: sub,
            icons: HashMap::new(),
            logo: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!(concat!(env!("OUT_DIR"), "/logo.png")).to_vec(),
            )),
            path_edit: None,
            rows: Vec::new(),
            proc_parents: std::collections::HashMap::new(),
            tree_collapsed: std::collections::HashSet::new(),
            selected: None,
            settings: saved.clone(),
            layouts: LayoutStore::load().effective(),
            layout_sel: 0,
            status: "选中一个窗口，再用底部按钮摆位".to_string(),
            menu: None,
            rate_menu: false,
            col_app: saved.col_app as f32,
            col_pos: saved.col_pos as f32,
            col_size: saved.col_size as f32,
            col_drag: None,
            sort: if saved.sort_col >= 0 {
                Some((saved.sort_col as u8, saved.sort_desc))
            } else {
                None
            },
            zone_sel: None,
            collapsed: std::collections::HashSet::new(),
            view_mode: 0,
            settings_scroll: gpui_kit::ScrollHandle::new(),
            settings_tab: 0,
            close_ask: false,
            close_remember: false,
            drawing: false,
            draw_start: None,
            draw_now: None,
        };
        state.reload_windows();

        // 每秒刷新窗口列表（设置里可关）；托盘/其它工具改了设置时，切到设置页会重新读文件。
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this
                    .update(cx, |this, cx| {
                        if this.settings.auto_refresh {
                            this.reload_windows();
                        }
                        this.save_window_bounds();
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();

        // 启动时按设置把窗口置顶（等窗口真正创建出来再设）
        if state.settings.gui_on_top {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(600)).await;
                let _ = this.update(cx, |this, _cx| this.apply_own_topmost(true));
            })
            .detach();
        }

        // 系统托盘图标（等窗口创建出来再挂）
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(1000)).await;
            let _ = this.update(cx, |this, _cx| {
                if let Some(win) = windows::own() {
                    tray_icon::spawn(win.hwnd);
                }
                // GUI 必须自己能用：不依赖托盘版是否在跑
                winsnap_core::hotkeys::spawn(this.settings.shortcuts.clone());
                winsnap_core::drag::set_enabled(this.settings.snap_screen);
                winsnap_core::drag::set_window_snap(this.settings.snap_window);
                winsnap_core::drag::spawn();
                this.status = "Alt+拖拽 / 方向键 / 数字 / 滚轮 由 GUI 接管".to_string();
                }
            );
        })
        .detach();

        // 注册「显示 / 隐藏窗口」全局热键（等窗口创建出来再注册）
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(900)).await;
            let _ = this.update(cx, |this, _cx| {
                if let Some(win) = windows::own() {
                    let spec = this.settings.shortcuts.show.clone();
                    if hotkey_win::spawn_show_hide(win.hwnd, &spec) {
                        this.status = format!("显示/隐藏热键：{spec}");
                    }
                }
            });
        })
        .detach();

        state
    }

    fn reload_windows(&mut self) {
        let show_minimized = self.settings.show_minimized;
        let parents = winsnap_core::windows::parent_pids();
        let mut rows = Vec::new();
        for w in windows::list() {
            if w.title.is_empty() {
                continue;
            }
            let h = w.hwnd();
            let minimized = windows::is_minimized(h);
            if minimized && !show_minimized {
                continue;
            }
            // 最小化窗口的 rect 不可信（-32000），只在使用时展示
            if !minimized && (w.w < 80 || w.h < 60) {
                continue;
            }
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
                minimized,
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
        self.proc_parents = parents;

    }

    pub fn selected_row(&self) -> Option<&WindowRow> {
        self.selected.and_then(|h| self.rows.iter().find(|r| r.hwnd == h))
    }

    /// 只按搜索词过滤（不受折叠影响），用于渲染分组头。
    pub fn filtered_rows(&self) -> Vec<&WindowRow> {
        let q = self.query.trim().to_lowercase();
        let hide_system = self.settings.hide_system;
        let mut rows: Vec<&WindowRow> = self
            .rows
            .iter()
            .filter(|r| !hide_system || !is_system_app(&r.app))
            .filter(|r| {
                q.is_empty()
                    || r.app.to_lowercase().contains(&q)
                    || r.title.to_lowercase().contains(&q)
                    || r.pid.to_string().contains(&q)
            })
            .collect();
        if let Some((col, desc)) = self.sort {
            rows.sort_by(|a, b| {
                let ord = match col {
                    0 => a.app.to_lowercase().cmp(&b.app.to_lowercase()).then(a.title.cmp(&b.title)),
                    1 => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
                    2 => (a.x, a.y, a.hwnd).cmp(&(b.x, b.y, b.hwnd)),
                    _ => (a.w * a.h, a.hwnd).cmp(&(b.w * b.h, b.hwnd)),
                };
                if desc { ord.reverse() } else { ord }
            });
        }
        rows
    }

    /// 按应用分组（保持出现顺序），附带是否折叠。
    pub fn groups(&self) -> Vec<(String, Vec<WindowRow>, bool)> {
        let mut out: Vec<(String, Vec<WindowRow>, bool)> = Vec::new();
        for row in self.filtered_rows() {
            match out.iter_mut().find(|(app, _, _)| app == &row.app) {
                Some((_, rows, _)) => rows.push(row.clone()),
                None => out.push((row.app.clone(), vec![row.clone()], self.collapsed.contains(&row.app))),
            }
        }
        out
    }

    /// 进程树：每个进程只出现一次（第一行带折叠键），同进程的其余窗口紧随其后；
    /// 子进程排在父进程所有窗口之后。折叠只隐藏子进程，不隐藏已有窗口。
    pub fn tree_rows(&self) -> Vec<TreeRow> {
        use std::collections::{HashMap, HashSet};
        let mut by_pid: HashMap<u32, Vec<WindowRow>> = HashMap::new();
        let mut order: Vec<u32> = Vec::new();
        for row in self.filtered_rows() {
            if !by_pid.contains_key(&row.pid) {
                order.push(row.pid);
            }
            by_pid.entry(row.pid).or_default().push(row.clone());
        }
        let pids: HashSet<u32> = by_pid.keys().copied().collect();
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut roots = Vec::new();
        for pid in &order {
            let parent = self.proc_parents.get(pid).copied().unwrap_or(0);
            if parent != 0 && parent != *pid && pids.contains(&parent) {
                children.entry(parent).or_default().push(*pid);
            } else {
                roots.push(*pid);
            }
        }
        let mut out = Vec::new();
        // 先按结构标出所有可达 pid（折叠只影响画不画，不影响归属），
        // 再把没被任何根连到的环当作根，避免折叠后子树被当成根重复显示。
        let mut reachable = HashSet::new();
        for root in &roots {
            mark_reachable(*root, &children, &mut reachable);
        }
        for pid in &order {
            if !reachable.contains(pid) {
                roots.push(*pid);
                mark_reachable(*pid, &children, &mut reachable);
            }
        }
        let mut seen = HashSet::new();
        for root in roots {
            walk_tree_node(root, 0, &by_pid, &children, &self.tree_collapsed, &mut out, &mut seen);
        }
        out
    }

    /// 折叠 / 展开进程树的一个节点（只影响子进程，不影响本进程的其它窗口）。
    pub fn toggle_tree(&mut self, pid: u32) {
        if !self.tree_collapsed.remove(&pid) {
            self.tree_collapsed.insert(pid);
        }
    }

    /// 经过搜索过滤 + 分组折叠 + 排序后的窗口（应用名 / 标题 / PID）
    pub fn visible_rows(&self) -> Vec<&WindowRow> {
        let q = self.query.trim().to_lowercase();
        let mut rows: Vec<&WindowRow> = self
            .rows
            .iter()
            .filter(|r| !self.collapsed.contains(&r.app))
            .filter(|r| {
                q.is_empty()
                    || r.app.to_lowercase().contains(&q)
                    || r.title.to_lowercase().contains(&q)
                    || r.pid.to_string().contains(&q)
            })
            .collect();
        if let Some((col, desc)) = self.sort {
            rows.sort_by(|a, b| {
                let ord = match col {
                    0 => a
                        .app
                        .to_lowercase()
                        .cmp(&b.app.to_lowercase())
                        .then(a.title.cmp(&b.title)),
                    1 => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
                    2 => (a.x, a.y, a.hwnd).cmp(&(b.x, b.y, b.hwnd)),
                    _ => (a.w * a.h, a.hwnd).cmp(&(b.w * b.h, b.hwnd)),
                };
                if desc { ord.reverse() } else { ord }
            });
        }
        rows
    }

    /// 点列头排序：同一列再点一次反向；写入 settings，下次启动沿用（Argus 表格偏好）。
    pub fn toggle_sort(&mut self, col: u8) {
        self.sort = match self.sort {
            Some((c, desc)) if c == col => Some((c, !desc)),
            _ => Some((col, false)),
        };
        let (col, desc) = match self.sort {
            Some((col, desc)) => (col, desc),
            None => return,
        };
        self.settings.sort_col = i32::from(col);
        self.settings.sort_desc = desc;
        self.save_settings();
    }

    /// 折叠 / 展开一个应用分组。
    pub fn toggle_group(&mut self, app: &str) {
        if !self.collapsed.remove(app) {
            self.collapsed.insert(app.to_string());
            if self.selected_row().map(|r| r.app == app).unwrap_or(false) {
                self.selected = None;
            }
        }
    }


    /// 切换「当前窗口」详情面板。
    pub fn toggle_details(&mut self) {
        self.settings.show_details = !self.settings.show_details;
        self.save_settings();
    }

    /// 选中一档刷新频率（Argus 菜单里勾选当前项）：写回 settings 并立即生效。
    pub fn set_interval(&mut self, ms: u64) {
        if !INTERVALS.contains(&ms) {
            return;
        }
        self.settings.refresh_ms = ms;
        self.rate_menu = false;
        self.save_settings();
        self.status = format!("刷新频率：每 {} 秒", interval_seconds(ms));
    }

    /// 打状态栏的刷新频率菜单（再点一次关闭）。
    pub fn toggle_rate_menu(&mut self) {
        self.menu = None;
        self.rate_menu = !self.rate_menu;
    }

    pub fn close_rate_menu(&mut self) {
        self.rate_menu = false;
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

    /// 右键：选中该行并在光标处打开菜单。
    pub fn open_menu(&mut self, x: f32, y: f32, hwnd: isize) {
        self.selected = Some(hwnd);
        self.rate_menu = false;
        self.menu = Some(MenuPos { x, y });
    }

    pub fn close_menu(&mut self) {
        self.menu = None;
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

    // ── 键盘交互（对齐 Argus 的 Ctrl+Tab / Ctrl+1-9 / Ctrl+F / 方向键 / Enter） ──

    pub fn next_tab(&mut self, delta: isize) {
        let n = Page::ALL.len() as isize;
        let next = (self.page.index() as isize + delta).rem_euclid(n) as usize;
        self.page_from = self.page.index() as f32;
        self.page = Page::ALL[next];
    }

    pub fn go_page(&mut self, page: Page) {
        if self.page != page {
            self.page_from = self.page.index() as f32;
            self.page = page;
        }
    }

    pub fn move_selection(&mut self, delta: isize) {
        let rows = self.visible_rows();
        if rows.is_empty() {
            return;
        }
        let idx = rows
            .iter()
            .position(|r| Some(r.hwnd) == self.selected)
            .map(|i| i as isize)
            .unwrap_or(-1);
        let n = rows.len() as isize;
        let next = (idx + delta).rem_euclid(n) as usize;
        self.selected = Some(rows[next].hwnd);
    }

    pub fn activate_selected(&mut self) {
        if let Some(row) = self.selected_row().cloned() {
            ops::activate_hwnd(row.hwnd);
            self.status = format!("切到 {}", row.app);
        }
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |state, cx| state.focus(window, cx));
    }

    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.query.is_empty() {
            return;
        }
        self.query.clear();
        self.search.update(cx, |state, cx| state.set_value("", window, cx));
    }

    /// 把 winsnap 自己的窗口设为置顶 / 取消置顶。
    pub fn apply_own_topmost(&mut self, on: bool) {        match windows::own() {
            Some(win) => {
                let actual = ops::set_topmost_hwnd(win.hwnd, on);
                self.status = format!("窗口置顶：{}", if actual { "开" } else { "关" });
            }
            None => self.status = "找不到 winsnap 自己的窗口".to_string(),
        }
    }

    pub fn set_flag(&mut self, key: Flag, value: bool) {
        match key {
            Flag::Animate => self.settings.animate = value,
            Flag::SnapScreen => self.settings.snap_screen = value,
            Flag::SnapWindow => self.settings.snap_window = value,
            Flag::GuiOnTop => self.settings.gui_on_top = value,
            Flag::AutoRefresh => self.settings.auto_refresh = value,
            Flag::ShowMinimized => self.settings.show_minimized = value,
            Flag::Edge => self.settings.shortcuts.edge = value,
            Flag::Grid => self.settings.shortcuts.grid = value,
            Flag::Wheel => self.settings.shortcuts.wheel = value,
        }
        self.save_settings();
        // 开关要能实时生效：拖拽/热键模块持有的是启动时的快照，这里主动推一次
        match key {
            Flag::GuiOnTop => self.apply_own_topmost(value),
            Flag::ShowMinimized => self.reload_windows(),
            Flag::SnapScreen => winsnap_core::drag::set_enabled(value),
            Flag::SnapWindow => winsnap_core::drag::set_window_snap(value),
            Flag::Edge | Flag::Grid | Flag::Wheel => {
                winsnap_core::hotkeys::set_spec(self.settings.shortcuts.clone())
            }
            _ => {}
        }
    }

    /// 当前窗口宽度（物理像素，用于窄窗适配）。
    #[allow(dead_code)]
    pub fn window_width(&self) -> f32 {
        windows::own().map(|w| w.w as f32).unwrap_or(1200.0)
    }

    /// 记住窗口位置与大小（最大化时不记）。
    pub fn save_window_bounds(&mut self) {
        let Some(win) = windows::own() else {
            return;
        };
        let (l, t, r, b) = winsnap_core::ops::window_rect(win.hwnd);
        let (sw, _) = winsnap_core::win32::screen_size();
        if r - l >= sw {
            return;
        }
        let (w, h) = (r - l, b - t);
        if (l, t, w, h) == (self.settings.win_x, self.settings.win_y, self.settings.win_w, self.settings.win_h) {
            return;
        }
        self.settings.win_x = l;
        self.settings.win_y = t;
        self.settings.win_w = w;
        self.settings.win_h = h;
        self.save_settings();
    }

    pub fn adjust_gap(&mut self, delta: i32) {
        self.settings.gap = (self.settings.gap + delta).clamp(0, 64);
        self.save_settings();
    }

    // ── 布局分区编辑（数值微调，替代 Argus 的拖拽画区；先保证能用） ──

    /// 调整选中分区的 x / y / w / h（0=x 1=y 2=w 3=h，步进 0.05）。
    pub fn bump_zone(&mut self, part: usize, delta: f64) {
        let Some(layout) = self.layouts.get(self.layout_sel).cloned() else {
            return;
        };
        let Some(idx) = self.zone_sel else {
            return;
        };
        let mut layout = layout;
        if idx >= layout.zones.len() {
            return;
        }
        {
            let z = &mut layout.zones[idx];
            match part {
                0 => z.x = (z.x + delta).clamp(0.0, 0.95),
                1 => z.y = (z.y + delta).clamp(0.0, 0.95),
                2 => z.w = (z.w + delta).clamp(0.05, 1.0 - z.x),
                _ => z.h = (z.h + delta).clamp(0.05, 1.0 - z.y),
            }
        }
        if layout.validate().is_err() {
            return;
        }
        let mut store = LayoutStore::load();
        if store.upsert(layout.clone()).is_ok() {
            let _ = store.save();
        }
        self.layouts[self.layout_sel] = layout;
        self.status = "分区已保存到布局".to_string();
    }

    /// 进入绘制模式：在画布上拖拽画分区。
    pub fn start_draw(&mut self) {
        dlog("start_draw");
        self.drawing = true;
        self.draw_start = None;
        self.draw_now = None;
        self.status = "在画布上拖拽出一个分区".to_string();
    }

    // ── 关闭行为 ────────────────────────────────────

    /// 点关闭按钮：按设置决定退出、收进托盘，或先问一次。
    pub fn request_close(&mut self, cx: &mut Context<Self>) {
        match self.settings.close_action.as_str() {
            "tray" => self.close_to_tray(cx),
            "exit" => cx.quit(),
            _ => {
                self.close_ask = true;
                cx.notify();
            }
        }
    }

    /// 收进托盘（窗口隐藏，托盘菜单/热键可再打开）。
    pub fn close_to_tray(&mut self, _cx: &mut App) {
        if self.close_remember {
            self.settings.close_action = "tray".to_string();
            self.save_settings();
        }
        if let Some(win) = windows::own() {
            winsnap_core::ops::hide_hwnd(win.hwnd);
        }
        self.close_ask = false;
        self.status = "已收进托盘（托盘图标里可再打开）".to_string();
    }

    /// 退出应用。
    pub fn close_exit(&mut self, cx: &mut App) {
        if self.close_remember {
            self.settings.close_action = "exit".to_string();
            self.save_settings();
        }
        cx.quit();
    }

    /// 设置页直接改关闭行为。
    pub fn set_close_action(&mut self, value: &str) {
        self.settings.close_action = value.to_string();
        self.save_settings();
        self.status = format!(
            "关闭行为：{}",
            match value {
                "tray" => "最小化到托盘",
                "exit" => "退出程序",
                _ => "每次询问",
            }
        );
    }

    /// 两点绘制：第一次点击定起点，第二次点击定终点并落库。
    pub fn draw_click(&mut self, x: f32, y: f32) {
        if !self.drawing {
            return;
        }
        if self.draw_start.is_none() {
            self.draw_start = Some((x, y));
            self.draw_now = Some((x, y));
            self.status = "再点一下分区的对角".to_string();
        } else {
            self.draw_now = Some((x, y));
            self.finish_draw();
        }
    }

    /// 记录拖拽点（窗口坐标）。
    pub fn draw_point(&mut self, x: f32, y: f32) {
        dlog(&format!("draw_point {x},{y}"));
        if !self.drawing {
            return;
        }
        if self.draw_start.is_none() {
            self.draw_start = Some((x, y));
        }
        self.draw_now = Some((x, y));
    }

    /// 松手：把拖出来的矩形存成分区。
    pub fn finish_draw(&mut self) {
        // 点按钮后松手时还没在画布上按下，继续等绘制
        if !self.drawing || self.draw_start.is_none() {
            return;
        }
        dlog(&format!(
            "finish start={:?} now={:?} bounds={:?}",
            self.draw_start,
            self.draw_now,
            crate::ui::layouts::canvas_bounds()
        ));
        self.drawing = false;
        let (Some(a), Some(b)) = (self.draw_start.take(), self.draw_now.take()) else {
            return;
        };
        let Some((cx, cy, cw, ch)) = crate::ui::layouts::canvas_bounds() else {
            self.status = "画布还没准备好，再试一次".to_string();
            return;
        };
        let clamp = |v: f32| v.clamp(0.0, 1.0) as f64;
        let x0 = clamp((a.0.min(b.0) - cx) / cw);
        let y0 = clamp((a.1.min(b.1) - cy) / ch);
        let x1 = clamp((a.0.max(b.0) - cx) / cw);
        let y1 = clamp((a.1.max(b.1) - cy) / ch);
        let (w, h) = (x1 - x0, y1 - y0);
        if w < 0.05 || h < 0.05 {
            self.status = "分区太小，已忽略".to_string();
            return;
        }
        let Some(layout) = self.layouts.get(self.layout_sel).cloned() else {
            return;
        };
        let mut layout = layout;
        layout.zones.push(Zone { x: x0, y: y0, w, h });
        if layout.validate().is_err() {
            return;
        }
        let mut store = LayoutStore::load();
        if store.upsert(layout.clone()).is_ok() {
            let _ = store.save();
        }
        self.zone_sel = Some(layout.zones.len() - 1);
        self.layouts[self.layout_sel] = layout;
        self.status = format!("新增分区 {}×{}", (w * 100.0).round(), (h * 100.0).round());
    }

    /// 删除选中分区（至少保留一个）。
    pub fn del_zone(&mut self) {
        let Some(layout) = self.layouts.get(self.layout_sel).cloned() else {
            return;
        };
        let Some(idx) = self.zone_sel else {
            return;
        };
        let mut layout = layout;
        if layout.zones.len() <= 1 || idx >= layout.zones.len() {
            return;
        }
        layout.zones.remove(idx);
        if layout.validate().is_err() {
            return;
        }
        let mut store = LayoutStore::load();
        if store.upsert(layout.clone()).is_ok() {
            let _ = store.save();
        }
        self.zone_sel = Some(idx.min(layout.zones.len() - 1));
        self.layouts[self.layout_sel] = layout;
        self.status = "已删除分区".to_string();
    }

    /// 开始拖动列宽（col：0 应用 / 1 位置 / 2 尺寸）。
    pub fn begin_col_drag(&mut self, col: u8, x: f32) {
        let w = match col {
            0 => self.col_app,
            1 => self.col_pos,
            _ => self.col_size,
        };
        self.col_drag = Some((col, x, w));
    }

    /// 拖动中：按鼠标位移改列宽（夹在 80..600）。
    pub fn drag_col(&mut self, x: f32) {
        let Some((col, start_x, start_w)) = self.col_drag else {
            return;
        };
        let dx = (x - start_x) / crate::ui::widgets::font_scale();
        let w = match col {
            0 => (start_w + dx).clamp(80.0, 600.0),
            1 => (start_w - dx).clamp(60.0, 400.0),
            _ => (start_w - dx).clamp(60.0, 400.0),
        };
        match col {
            0 => self.col_app = w,
            1 => self.col_pos = w,
            _ => self.col_size = w,
        }
    }

    pub fn end_col_drag(&mut self) {
        if self.col_drag.is_some() {
            self.settings.col_app = self.col_app.round() as u32;
            self.settings.col_pos = self.col_pos.round() as u32;
            self.settings.col_size = self.col_size.round() as u32;
            self.save_settings();
        }
        self.col_drag = None;
    }

    /// 隐藏/显示系统窗口。
    pub fn toggle_hide_system(&mut self) {
        self.settings.hide_system = !self.settings.hide_system;
        self.save_settings();
        self.status = if self.settings.hide_system {
            "已隐藏系统窗口".to_string()
        } else {
            "已显示系统窗口".to_string()
        };
    }

    /// 调整标签指示条宽度百分比（40–100，步进 5）。
    pub fn bump_tab_indicator(&mut self, delta: i32) {
        let next = (self.settings.tab_indicator_percent as i32 + delta).clamp(40, 100) as u32;
        self.settings.tab_indicator_percent = next;
        self.save_settings();
        self.status = format!("标签指示条：{next}%");
    }

    /// 调整界面字号（90%–160%，步进 10%）。
    pub fn bump_font_scale(&mut self, delta: i32) {
        let next = (self.settings.font_scale_percent as i32 + delta).clamp(90, 160) as u32;
        self.settings.font_scale_percent = next;
        self.save_settings();
        crate::ui::widgets::set_font_scale(next as f32 / 100.0);
        self.status = format!("字号 {next}%");
    }

    /// 切换主题：system / light / dark，立即生效并写回 settings.json。
    pub fn set_theme(&mut self, value: &str, cx: &mut Context<Self>) {
        self.settings.theme = value.to_string();
        self.save_settings();
        crate::theme_setup::apply(cx, crate::theme_setup::is_dark(value));
        winsnap_core::win_theme::apply(winsnap_core::win_theme::mode_of(value));
        self.status = format!(
            "主题：{}",
            match value {
                "light" => "浅色",
                "dark" => "深色",
                _ => "跟随系统",
            }
        );
    }

    fn save_settings(&mut self) {
        self.status = match self.settings.save() {
            Ok(()) => "已保存到 settings.json".to_string(),
            Err(e) => format!("保存失败：{e}"),
        };
    }

    // ── 数据目录 ──────────────────────────────────────

    pub fn begin_path_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = paths::data_dir().display().to_string();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(current));
        input.update(cx, |state, cx| state.focus(window, cx));
        self.path_edit = Some(input);
    }

    pub fn cancel_path_edit(&mut self) {
        self.path_edit = None;
    }

    pub fn save_path_edit(&mut self, cx: &mut Context<Self>) {
        let Some(input) = self.path_edit.clone() else {
            return;
        };
        let value = input.read(cx).value().trim().to_string();
        if value.is_empty() {
            self.status = "路径不能为空".to_string();
            return;
        }
        match paths::set_data_dir(Path::new(&value)) {
            Ok(()) => {
                self.path_edit = None;
                self.settings = Settings::load();
                self.layouts = LayoutStore::load().effective();
                self.status = format!("数据目录已改为 {value}");
            }
            Err(e) => self.status = format!("改目录失败：{e}"),
        }
    }

    pub fn reset_data_dir(&mut self) {
        match paths::reset_data_dir() {
            Ok(()) => {
                self.path_edit = None;
                self.settings = Settings::load();
                self.layouts = LayoutStore::load().effective();
                self.status = "数据目录已恢复默认".to_string();
            }
            Err(e) => self.status = format!("恢复默认失败：{e}"),
        }
    }

    /// 在外壳里打开数据目录（Argus 设置「保存位置 → 打开」的同构操作）。
    pub fn open_data_dir(&mut self) {
        let dir = paths::data_dir();
        match winsnap_core::ops::open_dir(&dir) {
            Ok(()) => self.status = format!("已打开 {}", dir.display()),
            Err(e) => self.status = format!("打开数据目录失败：{e}"),
        }
    }

    /// 外观恢复默认（Argus `settings.appearance.reset`）：主题跟随系统、字号 100%、指示条 75%。
    pub fn reset_appearance(&mut self, cx: &mut Context<Self>) {
        self.settings.font_scale_percent = 100;
        self.settings.tab_indicator_percent = 75;
        crate::ui::widgets::set_font_scale(1.0);
        self.set_theme("system", cx);
        self.status = "外观已恢复默认".to_string();
    }

    // ── 快捷键 ──────────────────────────────────────

    pub fn begin_hotkey_edit(
        &mut self,
        field: HotkeyField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = match field {
            HotkeyField::Show => self.settings.shortcuts.show.clone(),
            HotkeyField::Topmost => self.settings.shortcuts.topmost.clone(),
            HotkeyField::Pause => self.settings.shortcuts.pause.clone(),
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(current));
        input.update(cx, |state, cx| state.focus(window, cx));
        self.hotkey_edit = Some((field, input));
    }

    pub fn cancel_hotkey_edit(&mut self) {
        self.hotkey_edit = None;
    }

    pub fn save_hotkey_edit(&mut self, cx: &mut Context<Self>) {
        let Some((field, input)) = self.hotkey_edit.clone() else {
            return;
        };
        let raw = input.read(cx).value().trim().to_string();
        let Some(hk) = Hotkey::parse(&raw) else {
            self.status = format!("无法识别快捷键：{raw}");
            return;
        };
        if field == HotkeyField::Show && !hk.has_modifier() {
            self.status = "显示/隐藏热键必须带修饰键（如 Ctrl+Alt+W）".to_string();
            return;
        }
        let display = hk.display();
        match field {
            HotkeyField::Show => self.settings.shortcuts.show = display.clone(),
            HotkeyField::Topmost => self.settings.shortcuts.topmost = display.clone(),
            HotkeyField::Pause => self.settings.shortcuts.pause = display.clone(),
        }
        self.hotkey_edit = None;
        self.save_settings();
        self.status = format!("{display} 已保存（重启对应进程后生效）");
    }

    /// 点击回调（需要 `&mut Context`，比如保存设置后要重读文件）
    pub fn click_ctx<F>(&self, cx: &Context<Self>, f: F) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static
    where
        F: Fn(&mut Self, &mut Context<Self>) + 'static,
    {
        let entity = cx.entity();
        move |_, _, cx| {
            entity.update(cx, |this, cx| {
                f(this, cx);
                cx.notify();
            });
        }
    }

    /// 点击回调（需要 `&mut Window`，比如创建输入框并聚焦）
    pub fn click_window<F>(&self, cx: &Context<Self>, f: F) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let entity = cx.entity();
        move |_, window, cx| {
            entity.update(cx, |this, cx| {
                f(this, window, cx);
                cx.notify();
            });
        }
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
    GuiOnTop,
    AutoRefresh,
    ShowMinimized,
    Edge,
    Grid,
    Wheel,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HotkeyField {
    Show,
    Topmost,
    Pause,
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
