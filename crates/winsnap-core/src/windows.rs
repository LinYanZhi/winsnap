//! 可见窗口枚举与查找。
//!
//! 托盘版 `--cmd list/snap/...` 与 GUI 的窗口页共用这一份实现，保证两边看到的
//! 窗口集合、过滤规则完全一致。

use std::cell::RefCell;

use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetAncestor, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, ShowWindow, GA_ROOT, SW_RESTORE,
};

/// 一个可见顶层窗口。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub pid: u32,
    pub title: String,
    /// 帧矩形（GetWindowRect，物理像素）
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl WindowInfo {
    pub fn hwnd(&self) -> HWND {
        HWND(self.hwnd as *mut core::ffi::c_void)
    }
}

thread_local! {
    static ACC: RefCell<Vec<WindowInfo>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn enum_proc(hwnd: HWND, _lp: LPARAM) -> BOOL {
    let mut pid: u32 = 0;
    let title: String;
    let mut r = windows::Win32::Foundation::RECT::default();
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        // 取根窗口（避免子窗口/工具窗口重复）
        if GetAncestor(hwnd, GA_ROOT) != hwnd {
            return BOOL(1);
        }
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut buf);
        title = String::from_utf16_lossy(&buf[..n.max(0) as usize]).trim().to_string();
        let _ = GetWindowRect(hwnd, &mut r);
    }
    ACC.with(|acc| {
        acc.borrow_mut().push(WindowInfo {
            hwnd: hwnd.0 as isize,
            pid,
            title,
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        });
    });
    BOOL(1)
}

/// 枚举当前所有可见顶层窗口（含最小化，尺寸可能很小）。
pub fn list() -> Vec<WindowInfo> {
    ACC.with(|acc| acc.borrow_mut().clear());
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(0));
    }
    ACC.with(|acc| (*acc.borrow()).clone())
}

/// 进程表：pid → 父 pid（GUI 的「按进程树」用一次快照，不逐行查）。
pub fn parent_pids() -> std::collections::HashMap<u32, u32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut map = std::collections::HashMap::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return map;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                if entry.th32ProcessID != 0 {
                    map.insert(entry.th32ProcessID, entry.th32ParentProcessID);
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }
    map
}

/// 有标题且尺寸有意义的窗口（排除浏览器「还原页面」之类的占位页）。
fn meaningful(w: &WindowInfo) -> bool {
    w.w > 100
        && w.h > 100
        && !w.title.is_empty()
        && !matches!(
            w.title.as_str(),
            "还原页面" | "Restore pages" | "新标签页" | "New Tab"
        )
}

/// 按 pid 或标题查找窗口。pid 优先；同 pid 多窗口时取面积最大的有效窗口。
pub fn find(pid: Option<u32>, title: Option<&str>) -> Option<WindowInfo> {
    let wins = list();
    if let Some(p) = pid {
        // 按 pid 找：不滤尺寸（最小化窗口可能 <50px），用 meaningful（有标题）优先
        let cands: Vec<&WindowInfo> = wins.iter().filter(|w| w.pid == p).collect();
        let good: Vec<&WindowInfo> = cands.iter().copied().filter(|w| meaningful(w)).collect();
        let pool = if good.is_empty() { cands } else { good };
        return pool.into_iter().max_by_key(|w| w.w * w.h).cloned();
    }
    if let Some(t) = title {
        let tl = t.to_lowercase();
        return wins
            .iter()
            .find(|w| meaningful(w) && w.title.to_lowercase().contains(&tl))
            .cloned();
    }
    None
}

/// 最小化的窗口先还原。
pub fn restore_if_minimized(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
    }
}

/// 本进程自己的可见窗口（GUI 用它给自己置顶）。
pub fn own() -> Option<WindowInfo> {
    let me = std::process::id();
    list()
        .into_iter()
        .find(|w| w.pid == me && !w.title.is_empty())
}

/// 窗口是否最小化。
pub fn is_minimized(hwnd: HWND) -> bool {
    unsafe { IsIconic(hwnd).as_bool() }
}
