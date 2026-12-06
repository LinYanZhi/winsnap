//! Alt+左键拖拽移动 / Alt+右键拖拽调整大小（与托盘版一致）。
//!
//! 结构照抄托盘版的成熟做法：**低层鼠标钩子只负责起点和吞事件**，
//! 真正移动/改大小放在独立的轮询线程里（约 8ms 一次）。
//! 不在钩子回调里直接 SetWindowPos —— 那里做窗口操作容易和系统拖动打架。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MENU, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, GetWindowRect, MSG, MSLLHOOKSTRUCT,
    SetWindowsHookExW, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN,
    WM_RBUTTONUP,
};

use crate::win32;

const SNAP: i32 = 7;
const MIN_W: i32 = 100;
const MIN_H: i32 = 100;

#[derive(Clone, Default)]
struct Drag {
    active: bool,
    /// 1 = 移动，2 = 调整大小
    mode: u8,
    hwnd: isize,
    start_x: i32,
    start_y: i32,
    l: i32,
    t: i32,
    r: i32,
    b: i32,
    /// 缩放方向（10..17，同托盘版）
    ht: u32,
    /// 窗口吸附候选（拖拽开始时收集一次）
    cands: Vec<(i32, i32, i32, i32)>
}

static DRAG: Mutex<Drag> = Mutex::new(Drag {
    active: false,
    mode: 0,
    hwnd: 0,
    start_x: 0,
    start_y: 0,
    l: 0,
    t: 0,
    r: 0,
    b: 0,
    ht: 0,
    cands: Vec::new(),
});
static ENABLED: Mutex<bool> = Mutex::new(true);
static WINDOW_SNAP: Mutex<bool> = Mutex::new(false);
static RELEASED: AtomicBool = AtomicBool::new(false);

/// 调试日志（仅当设置了 WINSNAP_DRAG_LOG=1）：写 %TEMP%\winsnap-drag.log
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

/// 拖动/缩放开关（对应设置里的「屏幕吸附」）。
pub fn set_enabled(on: bool) {
    *ENABLED.lock().unwrap() = on;
}

/// 窗口吸附开关（贴其它窗口边缘）。
pub fn set_window_snap(on: bool) {
    *WINDOW_SNAP.lock().unwrap() = on;
}

/// 安装鼠标钩子 + 轮询线程。
pub fn spawn() -> bool {
    let ok = std::thread::Builder::new()
        .name("winsnap-drag-hook".into())
        .spawn(|| unsafe {
            let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), None, 0);
            log(&format!("hook install ok={}", hook.is_ok()));
            if hook.is_err() {
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
        })
        .is_ok();
    std::thread::Builder::new()
        .name("winsnap-drag-poll".into())
        .spawn(|| {
            let mut tick: u32 = 0;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(8));
                tick = tick.wrapping_add(1);
                if tick % 120 == 0 {
                    log(&format!("poll heartbeat tick={tick}"));
                }
                poll_once();
            }
        })
        .ok();
    ok
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code < 0 {
            return CallNextHookEx(None, code, wparam, lparam);
        }
        log(&format!("hook wparam={} alt={}", wparam.0 as u32, alt_down()));
        let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        let (x, y) = (info.pt.x, info.pt.y);
        match wparam.0 as u32 {
            WM_LBUTTONDOWN => {
                let started = alt_down() && *ENABLED.lock().unwrap() && begin(x, y, 1);
                log(&format!("lbutton alt={} started={}", alt_down(), started));
                if started {
                    return LRESULT(1);
                }
            }
            WM_RBUTTONDOWN => {
                if alt_down() && *ENABLED.lock().unwrap() && begin(x, y, 2) {
                    return LRESULT(1);
                }
            }
            WM_MOUSEMOVE => {
                // 不能吞移动：WH_MOUSE_LL 返回非 0 会连光标一起冻住（用户反馈「鼠标动不了」）。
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

    let mut rect = Default::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return false;
    }
    let (l, t, r, b) = (rect.left, rect.top, rect.right, rect.bottom);
    if r - l <= 0 || b - t <= 0 {
        return false;
    }
    let ht = if mode == 2 {
        win32::resize_direction(x, y, l, t, r, b)
    } else {
        0
    };
    let mut d = DRAG.lock().unwrap();
    *d = Drag {
        active: true,
        mode,
        hwnd: hwnd.0 as isize,
        start_x: x,
        start_y: y,
        l,
        t,
        r,
        b,
        ht,
        cands: Vec::new(),
    };
    if *WINDOW_SNAP.lock().unwrap() {
        d.cands = collect_cands(d.hwnd);
    }
    RELEASED.store(false, Ordering::Relaxed);
    true
}

fn poll_once() {
    let mut d = DRAG.lock().unwrap().clone();
    if !d.active {
        // 兜底：钩子没装成功时也能拖（与托盘版的轮询检测同构）
        if alt_down() {
            let (mx, my) = win32::get_cursor_pos();
            if button_down(true) && *ENABLED.lock().unwrap() {
                begin(mx, my, 1);
            } else if button_down(false) && *ENABLED.lock().unwrap() {
                begin(mx, my, 2);
            }
        }
        return;
    }
    // 只用钩子的「按键松开」事件 + Alt 状态判断结束，不依赖 GetAsyncKeyState：
    // 钩子吞掉左键后，注入/某些环境下的按键状态不可靠，会误判为已松开。
    let released = RELEASED.load(Ordering::Relaxed) || !alt_down();
    if released {
        d.active = false;
        *DRAG.lock().unwrap() = d;
        return;
    }
    let (mx, my) = win32::get_cursor_pos();
    let dx = mx - d.start_x;
    log(&format!(
        "poll active mode={} dx={} dy={}",
        d.mode,
        dx,
        my - d.start_y
    ));
    let dy = my - d.start_y;
    if dx.abs() < 2 && dy.abs() < 2 {
        return;
    }
    let hwnd = HWND(d.hwnd as *mut _);
    if d.mode == 1 {
        let (sw, sh) = win32::screen_size();
        let w = d.r - d.l;
        let h = d.b - d.t;
        let mut nx = d.l + dx;
        let mut ny = d.t + dy;
        if *ENABLED.lock().unwrap() {
            let (sx, sy) = snap_pos(nx, ny, w, h, sw, sh);
            nx = sx;
            ny = sy;
        }
        if !d.cands.is_empty() {
            let (wx, wy) = snap_windows(nx, ny, w, h, &d.cands);
            nx = wx;
            ny = wy;
        }
        let ok = win32::move_window_to(hwnd, nx, ny);
        log(&format!("move to {nx},{ny} ok={ok}"));
    } else {
        let (nl, nt, nr, nb) = resize_edges(d.ht, d.l, d.t, d.r, d.b, dx, dy);
        win32::set_window_pos(hwnd, nl, nt, nr - nl, nb - nt);
    }
}

/// 移动时贴屏幕四边：距边 ≤7px 就贴上去。
fn snap_pos(x: i32, y: i32, w: i32, h: i32, sw: i32, sh: i32) -> (i32, i32) {
    let mut nx = x;
    let mut ny = y;
    if nx.abs() <= SNAP {
        nx = 0;
    } else if (sw - (nx + w)).abs() <= SNAP {
        nx = sw - w;
    }
    if ny.abs() <= SNAP {
        ny = 0;
    } else if (sh - (ny + h)).abs() <= SNAP {
        ny = sh - h;
    }
    (nx, ny)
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
    fn move_snaps_within_seven_pixels_only() {
        assert_eq!(snap_pos(3, 3, 400, 300, 1920, 1080), (0, 0));
        assert_eq!(snap_pos(20, 20, 400, 300, 1920, 1080), (20, 20));
        assert_eq!(snap_pos(1920 - 400 - 5, 1080 - 300 - 5, 400, 300, 1920, 1080), (1520, 780));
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

/// 收集窗口吸附候选（排除自己进程的窗口）。
fn collect_cands(self_hwnd: isize) -> Vec<(i32, i32, i32, i32)> {
    let pid = std::process::id();
    crate::ops::list(None, None, 400)
        .into_iter()
        .filter(|w| w.hwnd != self_hwnd && w.pid != pid && w.w > 0 && w.h > 0)
        .map(|w| (w.x, w.y, w.x + w.w, w.y + w.h))
        .collect()
}

/// 贴其它窗口边缘：四个方向各自找 7px 内最近的一条边。
fn snap_windows(
    nx: i32,
    ny: i32,
    w: i32,
    h: i32,
    cands: &[(i32, i32, i32, i32)],
) -> (i32, i32) {
    let (mut best_dx, mut best_vx) = (SNAP + 1, nx);
    let (mut best_dy, mut best_vy) = (SNAP + 1, ny);
    for &(cl, ct, cr, cb) in cands {
        let d = (nx - cr).abs();
        if d <= SNAP && d < best_dx {
            best_dx = d;
            best_vx = cr;
        }
        let d = ((nx + w) - cl).abs();
        if d <= SNAP && d < best_dx {
            best_dx = d;
            best_vx = cl - w;
        }
        let d = (ny - cb).abs();
        if d <= SNAP && d < best_dy {
            best_dy = d;
            best_vy = cb;
        }
        let d = ((ny + h) - ct).abs();
        if d <= SNAP && d < best_dy {
            best_dy = d;
            best_vy = ct - h;
        }
    }
    (best_vx, best_vy)
}

#[cfg(test)]
mod window_snap_tests {
    use super::*;
    #[test]
    fn window_snap_aligns_edges_within_seven_pixels() {
        let c = [(100, 100, 500, 400)];
        // 左边缘贴候选右边缘
        assert_eq!(snap_windows(503, 50, 200, 100, &c).0, 500);
        // 右边缘贴候选左边缘
        assert_eq!(snap_windows(-97, 50, 200, 100, &c).0, -100);
        // 上边缘贴候选下边缘
        assert_eq!(snap_windows(50, 398, 200, 100, &c).1, 400);
        // 下边缘贴候选上边缘
        assert_eq!(snap_windows(50, 4, 200, 100, &c).1, 0);
        // 超过阈值不吸
        assert_eq!(snap_windows(600, 50, 200, 100, &c).0, 600);
    }
}
