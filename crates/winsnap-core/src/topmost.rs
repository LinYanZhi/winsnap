//! 「置顶列表」：记录被本工具置顶的窗口，供托盘菜单计数与清理。
//!
//! 不持久化（进程退出即清空）。存 isize 而非 HWND（HWND 非 Send/Sync）；
//! Vec 而非 HashSet 是因为 `HashSet::new` 不是 const fn，而窗口数 < 50 时 O(n) 足够。

use std::sync::Mutex;

use windows::Win32::Foundation::HWND;

/// 当前被置顶的窗口句柄列表（用户视角的「置顶列表」）。
pub static TOPMOST_HWNDS: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// 标记 hwnd 为置顶（已在列表中则跳过）。
pub fn track_topmost(hwnd: HWND) {
    let h = hwnd.0 as isize;
    let mut v = TOPMOST_HWNDS.lock().unwrap();
    if !v.contains(&h) {
        v.push(h);
    }
}

/// 取消标记。
pub fn untrack_topmost(hwnd: HWND) {
    let h = hwnd.0 as isize;
    TOPMOST_HWNDS.lock().unwrap().retain(|&x| x != h);
}

/// 当前置顶窗口数。
pub fn topmost_count() -> usize {
    TOPMOST_HWNDS.lock().unwrap().len()
}

/// 看门狗调用：清理已关闭的窗口句柄，返回清理数量。
pub fn cleanup_stale_topmost() -> usize {
    use windows::Win32::UI::WindowsAndMessaging::IsWindow;
    let mut v = TOPMOST_HWNDS.lock().unwrap();
    let before = v.len();
    v.retain(|&h| unsafe { IsWindow(HWND(h as *mut _)).as_bool() });
    before - v.len()
}
