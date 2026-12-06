//! 用例层：把「查找窗口 → 计算矩形 → 移动」串成一次操作。
//!
//! 托盘 CLI、GUI、将来的 MCP 都只调这里，不直接拼 Win32 调用序列。

use std::fmt;

use windows::Win32::Foundation::HWND;

use crate::geometry;
use crate::layouts::{Layout, Zone};
use crate::model::{FrameOffsets, Rect};
use crate::win32;
use crate::windows::{self as win, WindowInfo};

/// 操作失败（窗口找不到、布局区域越界等）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpsError {
    pub message: String,
}

impl OpsError {
    pub fn new(message: impl Into<String>) -> Self {
        Self { message: message.into() }
    }
}

impl fmt::Display for OpsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for OpsError {}

/// 一次摆位的结果。
#[derive(Debug, Clone)]
pub struct Placed {
    pub window: WindowInfo,
    /// 目标帧矩形
    pub rect: Rect,
    /// Win32 调用是否全部成功
    pub ok: bool,
}

/// 置顶操作的结果。
#[derive(Debug, Clone)]
pub struct TopmostOutcome {
    pub hwnd: isize,
    pub title: String,
    pub topmost: bool,
    pub ok: bool,
}

fn null_hwnd() -> HWND {
    HWND(std::ptr::null_mut())
}

fn as_hwnd(h: isize) -> HWND {
    HWND(h as *mut core::ffi::c_void)
}

/// 屏幕与工作区尺寸（供 `--cmd screen` 与 GUI 概览使用）。
pub fn screen() -> (Rect, Rect) {
    let (sw, sh) = win32::screen_size();
    let wa = win32::get_monitor_work_area(null_hwnd());
    (Rect::new(0, 0, sw, sh), Rect::from_tuple(wa))
}

/// 列出可见窗口，按 pid / 标题过滤，最多 `limit` 个。
pub fn list(pid: Option<u32>, title: Option<&str>, limit: usize) -> Vec<WindowInfo> {
    let tl = title.map(|t| t.to_lowercase());
    win::list()
        .into_iter()
        .filter(|w| pid.is_none_or(|p| w.pid == p))
        .filter(|w| tl.as_ref().is_none_or(|t| w.title.to_lowercase().contains(t)))
        .filter(|w| w.w > 50 && w.h > 50)
        .take(limit)
        .collect()
}

/// 按 pid/标题找窗口，找不到时返回带上下文的错误。
pub fn require_window(pid: Option<u32>, title: Option<&str>) -> Result<WindowInfo, OpsError> {
    win::find(pid, title)
        .ok_or_else(|| OpsError::new(format!("window not found (pid={pid:?} title={title:?})")))
}

/// 按句柄摆位（GUI 直接持有 HWND 时用这个，免去按 pid/标题二次查找）。
pub fn snap_hwnd(hwnd: isize, align: &str, scale: f64, gap: i32) -> Result<(Rect, bool), OpsError> {
    let h = as_hwnd(hwnd);
    win::restore_if_minimized(h);
    let work = Rect::from_tuple(win32::get_monitor_work_area(h));
    let frame = FrameOffsets::from_tuple(win32::get_dwm_frame_offsets(h));
    let rect = geometry::place(align, work, scale, gap, frame);
    let ok = win32::move_window_to(h, rect.x, rect.y)
        && win32::set_window_pos(h, rect.x, rect.y, rect.w, rect.h);
    Ok((rect, ok))
}

/// 按句柄把窗口套进归一化区域。
pub fn apply_zone_hwnd(hwnd: isize, zone: Zone) -> Result<(Rect, bool), OpsError> {
    let h = as_hwnd(hwnd);
    win::restore_if_minimized(h);
    let work = Rect::from_tuple(win32::get_monitor_work_area(h));
    let frame = FrameOffsets::from_tuple(win32::get_dwm_frame_offsets(h));
    let rect = geometry::zone_rect(zone.x, zone.y, zone.w, zone.h, work, frame);
    let ok = win32::move_window_to(h, rect.x, rect.y)
        && win32::set_window_pos(h, rect.x, rect.y, rect.w, rect.h);
    Ok((rect, ok))
}

/// 把窗口切到前台（双击列表行用）：先还原，再激活。
/// 读窗口矩形（GUI 记录自身位置用）。
pub fn window_rect(hwnd: isize) -> (i32, i32, i32, i32) {
    win32::get_window_rect(as_hwnd(hwnd))
}

/// 把窗口藏起来（关闭按钮选「最小化到托盘」时用）。
pub fn hide_hwnd(hwnd: isize) {
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
    unsafe {
        let _ = ShowWindow(as_hwnd(hwnd), SW_HIDE);
    }
}

pub fn activate_hwnd(hwnd: isize) {
    use windows::Win32::UI::WindowsAndMessaging::{SW_SHOW, SetForegroundWindow, ShowWindow};
    let h = as_hwnd(hwnd);
    win::restore_if_minimized(h);
    unsafe {
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
    }
}
/// 按句柄还原最小化窗口。
pub fn restore_hwnd(hwnd: isize) {
    win::restore_if_minimized(as_hwnd(hwnd));
}

/// 按句柄设置置顶状态（true = 置顶），返回设置后的真实状态。
pub fn set_topmost_hwnd(hwnd: isize, on: bool) -> bool {
    let h = as_hwnd(hwnd);
    let _ = win32::set_topmost(h, on);
    win32::is_topmost(h)
}

/// 按句柄切换置顶，返回操作后的状态。
pub fn toggle_topmost_hwnd(hwnd: isize) -> bool {
    let h = as_hwnd(hwnd);
    let target = !win32::is_topmost(h);
    let _ = win32::set_topmost(h, target);
    win32::is_topmost(h)
}

/// 按对齐方式摆放窗口。
pub fn snap(
    pid: Option<u32>,
    title: Option<&str>,
    align: &str,
    scale: f64,
    gap: i32,
) -> Result<Placed, OpsError> {
    let window = require_window(pid, title)?;
    let (rect, ok) = snap_hwnd(window.hwnd, align, scale, gap)?;
    Ok(Placed { window, rect, ok })
}

/// 还原最小化窗口。
pub fn restore(pid: Option<u32>, title: Option<&str>) -> Result<WindowInfo, OpsError> {
    let window = require_window(pid, title)?;
    restore_hwnd(window.hwnd);
    Ok(window)
}

/// 切换/设置窗口置顶。`action` 为 `on` / `off` / 其它（视为 toggle）。
pub fn topmost(
    hwnd: Option<isize>,
    pid: Option<u32>,
    title: Option<&str>,
    action: &str,
) -> Result<TopmostOutcome, OpsError> {
    let (handle, win_title) = match hwnd {
        Some(h) => (as_hwnd(h), win32::get_window_title(as_hwnd(h))),
        None => {
            let w = require_window(pid, title)?;
            (w.hwnd(), w.title)
        }
    };
    let target = match action {
        "on" => true,
        "off" => false,
        _ => !win32::is_topmost(handle),
    };
    let ok = win32::set_topmost(handle, target);
    let final_state = win32::is_topmost(handle);
    Ok(TopmostOutcome {
        hwnd: handle.0 as isize,
        title: if win_title.is_empty() { win32::get_window_title(handle) } else { win_title },
        topmost: final_state,
        ok,
    })
}

/// 把窗口套进一个归一化区域。
pub fn apply_zone(pid: Option<u32>, title: Option<&str>, zone: Zone) -> Result<Placed, OpsError> {
    let window = require_window(pid, title)?;
    let (rect, ok) = apply_zone_hwnd(window.hwnd, zone)?;
    Ok(Placed { window, rect, ok })
}

/// 按布局 + 区域序号摆放窗口。
pub fn apply_layout_zone(
    pid: Option<u32>,
    title: Option<&str>,
    layout: &Layout,
    index: usize,
) -> Result<Placed, OpsError> {
    let zone = *layout.zones.get(index).ok_or_else(|| {
        OpsError::new(format!(
            "布局「{}」只有 {} 个区域，没有第 {} 个",
            layout.name,
            layout.zones.len(),
            index
        ))
    })?;
    apply_zone(pid, title, zone)
}

/// 用资源管理器打开目录（设置页「打开数据目录」）。
pub fn open_dir(path: &std::path::Path) -> std::io::Result<()> {
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_window_reports_context() {
        // pid 0 不存在任何窗口
        let err = require_window(Some(0), None).unwrap_err();
        assert!(err.message.contains("pid=Some(0)"), "{}", err.message);
    }

    #[test]
    fn layout_index_out_of_range() {
        let layout = Layout::new("单区", vec![Zone::new(0.0, 0.0, 1.0, 1.0)]);
        let err = apply_layout_zone(Some(0), None, &layout, 1).unwrap_err();
        assert!(err.message.contains("单区"));
    }
}
