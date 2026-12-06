//! Alt+左键拖拽移动 / Alt+右键拖拽调整大小（与托盘版一致）。
//!
//! 结构照抄托盘版的成熟做法：**低层鼠标钩子只负责起点和吞事件**，
//! 真正移动/改大小放在独立的轮询线程里（约 8ms 一次）。
//! 不在钩子回调里直接 SetWindowPos —— 那里做窗口操作容易和系统拖动打架。
//!
//! 吸附统一用 DWM 可视矩形（排除不可见边框），并且**两个开关都真的生效**：
//! - 屏幕吸附：贴屏幕四边，阈值 7px，拖离 30px 才脱开（防抖）。
//! - 窗口吸附：贴其它可见窗口的边（相邻对齐 + 同向对齐）。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MENU, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, GetWindowLongPtrW, GetWindowRect, IsIconic, IsZoomed, MSG,
    MSLLHOOKSTRUCT, SetWindowsHookExW, ShowWindow, GWL_STYLE, SW_RESTORE, WH_MOUSE_LL,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WS_CAPTION,
};

use crate::win32;

/// 贴边触发距离（像素）
const SNAP: i32 = 7;
/// 贴边后拖离此距离才脱开（防抖）
const SNAP_ESCAPE: i32 = 30;
const MIN_W: i32 = 100;
const MIN_H: i32 = 100;

#[derive(Clone, Copy, Default)]
struct Drag {
    active: bool,
    /// 1 = 移动，2 = 调整大小
    mode: u8,
    hwnd: isize,
    start_x: i32,
    start_y: i32,
    /// 拖拽开始时的可视矩形
    vx: i32,
    vy: i32,
    vw: i32,
    vh: i32,
    /// 可视矩形相对帧矩形的偏移（DWM 不可见边框）
    off_l: i32,
    off_t: i32,
    /// 帧矩形四边（缩放用）
    l: i32,
    t: i32,
    r: i32,
    b: i32,
    /// 缩放方向（10..17，同托盘版）
    ht: u32,
    /// 当前已吸附的锚点（可视目标坐标），用于 30px 脱开防抖
    anchor_x: Option<i32>,
    anchor_y: Option<i32>,
    /// 最大化窗口需要先还原：还原放到轮询线程，避免在钩子里睡 100ms 冻住鼠标
    restore_pending: bool,
}

static DRAG: Mutex<Drag> = Mutex::new(Drag {
    active: false,
    mode: 0,
    hwnd: 0,
    start_x: 0,
    start_y: 0,
    vx: 0,
    vy: 0,
    vw: 0,
    vh: 0,
    off_l: 0,
    off_t: 0,
    l: 0,
    t: 0,
    r: 0,
    b: 0,
    ht: 0,
    anchor_x: None,
    anchor_y: None,
    restore_pending: false,
});

/// 屏幕吸附开关（设置里的「屏幕吸附」）
static SCREEN_SNAP: AtomicBool = AtomicBool::new(true);
/// 窗口吸附开关（设置里的「窗口吸附」）
static WINDOW_SNAP: AtomicBool = AtomicBool::new(false);
static RELEASED: AtomicBool = AtomicBool::new(false);

/// 窗口吸附候选（拖拽开始时收集一次，拖拽中只刷新矩形）
struct Cand {
    hwnd: isize,
}

static CANDS: Mutex<Vec<Cand>> = Mutex::new(Vec::new());

/// 调试日志只在 WINSNAP_DRAG_LOG=1 时写盘（轮询 8ms 一次，常驻写日志会拖慢拖拽）。
fn log(msg: &str) {
    if std::env::var_os("WINSNAP_DRAG_LOG").is_none() {
        return;
    }
    let Some(dir) = std::env::var_os("TEMP") else {
        return;
    };
    let mut p = std::path::PathBuf::from(dir);
    p.push("winsnap-drag.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        use std::io::Write;
        let _ = writeln!(f, "{msg}");
    }
}

/// 屏幕吸附开关。
pub fn set_enabled(on: bool) {
    SCREEN_SNAP.store(on, Ordering::Relaxed);
}

/// 窗口吸附开关。
pub fn set_window_snap(on: bool) {
    WINDOW_SNAP.store(on, Ordering::Relaxed);
}

/// 安装鼠标钩子 + 轮询线程。
pub fn spawn() -> bool {
    let ok = std::thread::Builder::new()
        .name("winsnap-drag-hook".into())
        .spawn(|| unsafe {
            let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), None, 0);
            if hook.is_err() {
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
        })
        .is_ok();
    std::thread::Builder::new()
        .name("winsnap-drag-poll".into())
        .spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_millis(8));
            poll_once();
        })
        .ok();
    ok
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code < 0 {
            return CallNextHookEx(None, code, wparam, lparam);
        }
        let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        let (x, y) = (info.pt.x, info.pt.y);
        match wparam.0 as u32 {
            WM_LBUTTONDOWN => {
                if alt_down() && begin(x, y, 1) {
                    return LRESULT(1);
                }
            }
            WM_RBUTTONDOWN => {
                if alt_down() && begin(x, y, 2) {
                    return LRESULT(1);
                }
            }
            WM_MOUSEMOVE => {
                // 不能吞移动：WH_MOUSE_LL 返回非 0 会连光标一起冻住。
                // 光标照常走，窗口位置由轮询线程跟着改。
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let mode = DRAG.lock().unwrap().mode;
                let is_match = (wparam.0 as u32 == WM_LBUTTONUP && mode == 1)
                    || (wparam.0 as u32 == WM_RBUTTONUP && mode == 2);
                if is_match && DRAG.lock().unwrap().active {
                    RELEASED.store(true, Ordering::Relaxed);
                }
            }
            _ => {}
        }
        CallNextHookEx(None, code, wparam, lparam)
    }
}

fn alt_down() -> bool {
    unsafe { (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 }
}

fn button_down(left: bool) -> bool {
    let vk = if left { VK_LBUTTON } else { VK_RBUTTON };
    unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 }
}

/// 命中窗口并记录起点；命中自己的窗口时返回 false。
fn begin(x: i32, y: i32, mode: u8) -> bool {
    let hwnd = win32::get_root_window(win32::window_from_point(x, y));
    if hwnd.0.is_null() {
        return false;
    }
    if unsafe { IsZoomed(hwnd).as_bool() } {
        // 最大化窗口要先还原；还原放到轮询线程做，钩子线程不能睡（会冻住鼠标）。
        let mut d = DRAG.lock().unwrap();
        *d = Drag {
            active: true,
            mode,
            hwnd: hwnd.0 as isize,
            start_x: x,
            start_y: y,
            restore_pending: true,
            ..Drag::default()
        };
        RELEASED.store(false, Ordering::Relaxed);
        return true;
    }
    setup_drag(hwnd, x, y, mode)
}

/// 记录拖拽起点与可视矩形；`restore_pending` 为 true 时先还原最大化窗口。
fn setup_drag(hwnd: HWND, x: i32, y: i32, mode: u8) -> bool {
    let mut rect = Default::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return false;
    }
    let (l, t, r, b) = (rect.left, rect.top, rect.right, rect.bottom);
    if r - l <= 0 || b - t <= 0 {
        return false;
    }
    let (vl, vt, vr, vb) = win32::get_visual_rect(hwnd);
    let (vx, vy, vw, vh) = if vr - vl > 0 && vb - vt > 0 {
        (vl, vt, vr - vl, vb - vt)
    } else {
        (l, t, r - l, b - t)
    };
    let ht = if mode == 2 {
        win32::resize_direction(x, y, l, t, r, b)
    } else {
        0
    };
    if mode == 1 && WINDOW_SNAP.load(Ordering::Relaxed) {
        collect_candidates(hwnd);
    } else {
        CANDS.lock().unwrap().clear();
    }
    let mut d = DRAG.lock().unwrap();
    *d = Drag {
        active: true,
        mode,
        hwnd: hwnd.0 as isize,
        start_x: x,
        start_y: y,
        vx,
        vy,
        vw,
        vh,
        off_l: vx - l,
        off_t: vy - t,
        l,
        t,
        r,
        b,
        ht,
        anchor_x: None,
        anchor_y: None,
        restore_pending: false,
    };
    RELEASED.store(false, Ordering::Relaxed);
    log(&format!("drag start hwnd={} mode={mode} visual=({vx},{vy},{vw}x{vh})", hwnd.0 as isize));
    true
}

/// 收集可见的顶层候选窗口（带标题、非最小化、非系统隐藏、尺寸正常）。
fn collect_candidates(exclude: HWND) {
    let mut out = Vec::new();
    for info in win32::enum_visible_windows() {
        let hwnd = HWND(info.hwnd as *mut _);
        if hwnd == exclude || unsafe { IsIconic(hwnd).as_bool() } {
            continue;
        }
        if win32::is_system_hidden(hwnd) {
            continue;
        }
        let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
        if style & WS_CAPTION.0 as u32 == 0 {
            continue;
        }
        out.push(Cand { hwnd: info.hwnd });
    }
    *CANDS.lock().unwrap() = out;
}

fn poll_once() {
    let mut d = *DRAG.lock().unwrap();
    if !d.active {
        // 兜底：钩子没装成功时也能拖（与托盘版的轮询检测同构）
        if alt_down() {
            let (mx, my) = win32::get_cursor_pos();
            if button_down(true) {
                begin(mx, my, 1);
            } else if button_down(false) {
                begin(mx, my, 2);
            }
        }
        return;
    }
    if d.restore_pending {
        // 在轮询线程还原最大化窗口（不阻塞输入），然后把起点重置到当前光标，
        // 避免还原瞬间窗口跳到光标相对位置。
        let hwnd = HWND(d.hwnd as *mut _);
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
        let (mx, my) = win32::get_cursor_pos();
        setup_drag(hwnd, mx, my, d.mode);
        return;
    }
    // 只用钩子的「按键松开」事件 + Alt 状态判断结束，不依赖 GetAsyncKeyState：
    // 钩子吞掉左键后，注入/某些环境下的按键状态不可靠，会误判为已松开。
    let released = RELEASED.load(Ordering::Relaxed) || !alt_down();
    if released {
        d.active = false;
        *DRAG.lock().unwrap() = d;
        CANDS.lock().unwrap().clear();
        log("drag end");
        return;
    }
    let (mx, my) = win32::get_cursor_pos();
    let dx = mx - d.start_x;
    let dy = my - d.start_y;
    if dx.abs() < 2 && dy.abs() < 2 {
        return;
    }
    let hwnd = HWND(d.hwnd as *mut _);
    if d.mode == 1 {
        let (screen, windows) = (
            SCREEN_SNAP.load(Ordering::Relaxed),
            WINDOW_SNAP.load(Ordering::Relaxed),
        );
        let mut x_anchors = Vec::new();
        let mut y_anchors = Vec::new();
        if screen {
            let (sw, sh) = win32::screen_size();
            x_anchors.push(0);
            x_anchors.push(sw - d.vw);
            y_anchors.push(0);
            y_anchors.push(sh - d.vh);
        }
        if windows {
            for cand in CANDS.lock().unwrap().iter() {
                let ch = HWND(cand.hwnd as *mut _);
                let (cl, ct, cr, cb) = win32::get_visual_rect(ch);
                if cr - cl <= 0 || cb - ct <= 0 || ch == hwnd {
                    continue;
                }
                // 垂直范围重叠才参与水平吸附，水平范围重叠才参与垂直吸附
                if d.vy <= cb && ct <= d.vy + d.vh {
                    x_anchors.push(cr); // 左贴候选右
                    x_anchors.push(cl - d.vw); // 右贴候选左
                    x_anchors.push(cl); // 左对左
                    x_anchors.push(cr - d.vw); // 右对右
                }
                if d.vx <= cr && cl <= d.vx + d.vw {
                    y_anchors.push(cb);
                    y_anchors.push(ct - d.vh);
                    y_anchors.push(ct);
                    y_anchors.push(cb - d.vh);
                }
            }
        }
        let vx = d.vx + dx;
        let vy = d.vy + dy;
        let ax = pick_anchor(vx, d.anchor_x, &x_anchors);
        let ay = pick_anchor(vy, d.anchor_y, &y_anchors);
        d.anchor_x = ax;
        d.anchor_y = ay;
        let target_vx = ax.unwrap_or(vx);
        let target_vy = ay.unwrap_or(vy);
        let fx = target_vx - d.off_l;
        let fy = target_vy - d.off_t;
        win32::move_window_to(hwnd, fx, fy);
    } else {
        let (nl, nt, nr, nb) = resize_edges(d.ht, d.l, d.t, d.r, d.b, dx, dy);
        win32::set_window_pos(hwnd, nl, nt, nr - nl, nb - nt);
    }
    *DRAG.lock().unwrap() = d;
}

/// 选锚点：已吸附的锚点在 30px 内保持（防抖），否则取阈值内最近的锚点。
fn pick_anchor(pos: i32, current: Option<i32>, anchors: &[i32]) -> Option<i32> {
    if let Some(anchor) = current {
        if (pos - anchor).abs() <= SNAP_ESCAPE {
            return Some(anchor);
        }
    }
    let mut best: Option<i32> = None;
    let mut best_dist = SNAP + 1;
    for &anchor in anchors {
        let dist = (pos - anchor).abs();
        if dist <= SNAP && dist < best_dist {
            best = Some(anchor);
            best_dist = dist;
        }
    }
    best
}

/// 按缩放方向（10..17）算新的四边。
fn resize_edges(
    ht: u32,
    l: i32,
    t: i32,
    r: i32,
    b: i32,
    dx: i32,
    dy: i32,
) -> (i32, i32, i32, i32) {
    let (mut nl, mut nt, mut nr, mut nb) = (l, t, r, b);
    match ht {
        10 => nl = l + dx,
        11 => nr = r + dx,
        12 => nt = t + dy,
        13 => {
            nl = l + dx;
            nt = t + dy;
        }
        14 => {
            nr = r + dx;
            nt = t + dy;
        }
        15 => nb = b + dy,
        16 => {
            nl = l + dx;
            nb = b + dy;
        }
        17 => {
            nr = r + dx;
            nb = b + dy;
        }
        _ => {}
    }
    if nr - nl < MIN_W {
        nr = nl + MIN_W;
    }
    if nb - nt < MIN_H {
        nb = nt + MIN_H;
    }
    (nl, nt, nr, nb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_snaps_only_within_threshold() {
        let anchors = [0, 500];
        assert_eq!(pick_anchor(3, None, &anchors), Some(0));
        assert_eq!(pick_anchor(20, None, &anchors), None);
        assert_eq!(pick_anchor(497, None, &anchors), Some(500));
    }

    #[test]
    fn snapped_anchor_holds_until_escape() {
        let anchors = [0];
        // 已吸附在 0，拖到 29px 仍保持，31px 才脱开
        assert_eq!(pick_anchor(29, Some(0), &anchors), Some(0));
        assert_eq!(pick_anchor(31, Some(0), &anchors), None);
        // 脱开后回到阈值判定：33px 不会重新吸上
        assert_eq!(pick_anchor(33, None, &anchors), None);
    }

    #[test]
    fn picks_nearest_anchor() {
        let anchors = [0, 10];
        assert_eq!(pick_anchor(7, None, &anchors), Some(10));
    }

    #[test]
    fn resize_moves_only_the_grabbed_edge() {
        assert_eq!(resize_edges(11, 100, 100, 500, 400, 30, 0), (100, 100, 530, 400));
        assert_eq!(resize_edges(10, 100, 100, 500, 400, 30, 0), (130, 100, 500, 400));
        assert_eq!(resize_edges(15, 100, 100, 500, 400, 0, 30), (100, 100, 500, 430));
        assert_eq!(resize_edges(13, 100, 100, 500, 400, 10, 10), (110, 110, 500, 400));
    }

    #[test]
    fn resize_keeps_minimum_size() {
        let (l, t, r, b) = resize_edges(11, 100, 100, 150, 150, -200, 0);
        assert_eq!(r - l, MIN_W);
        assert_eq!(b - t, MIN_H);
    }
}
