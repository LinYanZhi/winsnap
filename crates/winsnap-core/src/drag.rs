//! Alt+左键拖拽移动 / Alt+右键调整大小。
//!
//! 不再自己跟踪鼠标、也不再轮询移动窗口：钩子只做两件事——判断 Alt+按下、
//! 把物理按键吞掉，然后**调用窗口自己的原生移动/缩放循环**（WM_NCLBUTTONDOWN）。
//! 位置更新、边界吸附、最大化还原全交给系统，避免「光标不动 / 窗口不跟手」这类问题。

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};

use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, GetWindowRect, HTCAPTION, MSG, MSLLHOOKSTRUCT,
    SendMessageW, SetWindowsHookExW, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_NCLBUTTONDOWN,
    WM_RBUTTONDOWN,
};

use crate::win32;

static ENABLED: AtomicBool = AtomicBool::new(true);

/// 吸附开关（只影响吸附，不影响能否拖动；拖动本身永远可用）。
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// 拖拽是否启用：永远 true —— 之前把「屏幕吸附」开关当成拖拽总开关，
/// 用户关掉吸附后 Alt+拖拽整个失效。
fn drag_on() -> bool {
    let _ = ENABLED.load(Ordering::Relaxed);
    true
}

/// 窗口吸附开关（原生移动循环由系统处理吸附，这里保留接口）。
pub fn set_window_snap(_on: bool) {}

/// 安装鼠标钩子（阻塞在自己的消息循环里）。
pub fn spawn() -> bool {
    std::thread::Builder::new()
        .name("winsnap-drag-hook".into())
        .spawn(|| unsafe {
            let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), None, 0);
            log(&format!("hook install ok={}", hook.is_ok()));
            if hook.is_err() {
                return;
            }
            log("hook thread running");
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
        if !drag_on() || !alt_down() {
            return CallNextHookEx(None, code, wparam, lparam);
        }
        let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        let (x, y) = (info.pt.x, info.pt.y);
        match wparam.0 as u32 {
            WM_LBUTTONDOWN => {
                if let Some(hwnd) = root_under(x, y) {
                    log(&format!("down x={x} y={y} hwnd={hwnd}"));
                    start_native(hwnd, None, x, y);
                    return LRESULT(1);
                }
                log(&format!("down no-window x={x} y={y}"));
            }
            WM_RBUTTONDOWN => {
                if let Some(hwnd) = root_under(x, y) {
                    let (l, t, r, b) = win32::get_window_rect(HWND(hwnd as *mut _));
                    let ht = win32::resize_direction(x, y, l, t, r, b);
                    start_native(hwnd, Some(ht), x, y);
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

/// 调试日志：总是写 %TEMP%\winsnap-drag.log（每行一条，便于复现后定位）。
fn log(msg: &str) {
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

/// 光标下最外层的可见窗口。
fn root_under(x: i32, y: i32) -> Option<isize> {
    let hwnd = win32::get_root_window(win32::window_from_point(x, y));
    if hwnd.0.is_null() {
        return None;
    }
    let mut rect = Default::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return None;
    }
    if rect.right - rect.left <= 0 || rect.bottom - rect.top <= 0 {
        return None;
    }
    Some(hwnd.0 as isize)
}

/// 交给窗口自己的移动/缩放循环处理（系统会负责跟手、吸附、最大化还原）。
fn start_native(hwnd: isize, resize: Option<u32>, x: i32, y: i32) {
    std::thread::spawn(move || unsafe {
        let h = HWND(hwnd as *mut _);
        let _ = ReleaseCapture();
        let hit = resize.unwrap_or(HTCAPTION as u32);
        // lParam 必须是按下的屏幕坐标，否则原生移动会把抓取点当成 (0,0)
        let lp = LPARAM(((y as isize & 0xFFFF) << 16) | (x as isize & 0xFFFF));
        log(&format!("native hit={hit} x={x} y={y}"));
        let _ = SendMessageW(h, WM_NCLBUTTONDOWN, WPARAM(hit as usize), lp);
        log("native posted");
    });
}
