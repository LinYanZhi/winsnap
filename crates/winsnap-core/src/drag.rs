//! Alt+鼠标拖拽（GUI 与托盘版一致的交互）：
//! 低层鼠标钩子在 Alt 按住时吞掉左键，由我们自己移动窗口，并在松手时贴屏幕边缘。
//!
//! 为什么必须吞掉左键：不吞的话窗口会同时被系统原生拖动，出现「拖一下跳两下」。

use std::sync::Mutex;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, GetWindowRect, GetWindowThreadProcessId, MSG, MSLLHOOKSTRUCT,
    SetWindowsHookExW, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
};

use crate::win32;

const SNAP: i32 = 7;

#[derive(Clone, Copy, Default)]
struct Drag {
    active: bool,
    hwnd: isize,
    start_x: i32,
    start_y: i32,
    win_l: i32,
    win_t: i32,
    win_w: i32,
    win_h: i32,
}

static DRAG: Mutex<Drag> = Mutex::new(Drag {
    active: false,
    hwnd: 0,
    start_x: 0,
    start_y: 0,
    win_l: 0,
    win_t: 0,
    win_w: 0,
    win_h: 0,
});

static ENABLED: Mutex<bool> = Mutex::new(true);

/// 开关拖拽（设置里的「Alt+拖拽」项）。
pub fn set_enabled(on: bool) {
    *ENABLED.lock().unwrap() = on;
}

/// 安装低层鼠标钩子（阻塞在自己的消息循环里）。
pub fn spawn() -> bool {
    std::thread::Builder::new()
        .name("winsnap-drag".into())
        .spawn(|| unsafe {
            let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), None, 0);
            if hook.is_err() {
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
        })
        .is_ok()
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
                if alt_down() && *ENABLED.lock().unwrap() && begin(x, y) {
                    return LRESULT(1);
                }
            }
            WM_MOUSEMOVE => {
                let d = DRAG.lock().unwrap();
                if d.active {
                    let nx = d.win_l + (x - d.start_x);
                    let ny = d.win_t + (y - d.start_y);
                    let (nx, ny) = snap(nx, ny, d.win_w, d.win_h);
                    win32::move_window_to(HWND(d.hwnd as *mut _), nx, ny);
                    drop(d);
                    return LRESULT(1);
                }
            }
            WM_LBUTTONUP => {
                let mut d = DRAG.lock().unwrap();
                if d.active {
                    let nx = d.win_l + (x - d.start_x);
                    let ny = d.win_t + (y - d.start_y);
                    let (nx, ny) = snap(nx, ny, d.win_w, d.win_h);
                    win32::move_window_to(HWND(d.hwnd as *mut _), nx, ny);
                    *d = Drag::default();
                    drop(d);
                    return LRESULT(1);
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

/// 命中窗口、记录起点；命中自己的窗口或桌面时返回 false（不接管）。
fn begin(x: i32, y: i32) -> bool {
    let hwnd = win32::get_root_window(win32::window_from_point(x, y));
    if hwnd.0.is_null() {
        return false;
    }
    // 不接管 winsnap 自己的窗口
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == std::process::id() {
        return false;
    }
    let mut rect = Default::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return false;
    }
    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    if w <= 0 || h <= 0 {
        return false;
    }
    let mut d = DRAG.lock().unwrap();
    *d = Drag {
        active: true,
        hwnd: hwnd.0 as isize,
        start_x: x,
        start_y: y,
        win_l: rect.left,
        win_t: rect.top,
        win_w: w,
        win_h: h,
    };
    true
}

/// 贴屏幕四边（阈值 7px，与托盘版一致）。
fn snap(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let (sw, sh) = win32::screen_size();
    let mut nx = x;
    let mut ny = y;
    if (x).abs() <= SNAP {
        nx = 0;
    } else if (sw - (x + w)).abs() <= SNAP {
        nx = sw - w;
    }
    if (y).abs() <= SNAP {
        ny = 0;
    } else if (sh - (y + h)).abs() <= SNAP {
        ny = sh - h;
    }
    (nx, ny)
}


