//! GUI 版的系统托盘图标：独立消息窗口 + Shell_NotifyIcon。
//!
//! 托盘在单独线程里跑自己的消息循环，只做三件事：左键显示/隐藏主窗口、
//! 右键弹出菜单（打开 / 显示隐藏 / 退出）、退出时给主窗口发 WM_CLOSE。
//! 不依赖 GPUI，也不需要在 GPUI 的窗口过程里加钩子。

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetMessageW, HMENU, IMAGE_ICON, IsWindowVisible, LR_DEFAULTCOLOR, LoadImageW, MF_SEPARATOR, MF_STRING,
    MSG, PostMessageW, PostQuitMessage, RegisterClassW, SW_HIDE, SW_SHOW, SetForegroundWindow,
    ShowWindow, TrackPopupMenu, TranslateMessage, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE, WM_COMMAND,
    WM_DESTROY, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW, WS_OVERLAPPED,
};

/// 托盘回调消息
const WM_TRAY: u32 = WM_APP + 1;
/// 主窗口句柄（托盘线程里读）
static MAIN: AtomicIsize = AtomicIsize::new(0);

/// NIM_ADD 是否成功（GUI 可据此提示）
pub static READY: AtomicBool = AtomicBool::new(false);

const MENU_OPEN: usize = 1;
const MENU_TOGGLE: usize = 2;
const MENU_QUIT: usize = 3;

/// 启动托盘图标；`main` 是 winsnap 主窗口句柄。
pub fn spawn(main: isize) -> bool {
    MAIN.store(main, Ordering::Relaxed);
    std::thread::Builder::new()
        .name("winsnap-tray".into())
        .spawn(|| unsafe { run() })
        .is_ok()
}

unsafe fn run() {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class_name: Vec<u16> = "winsnap_gui_tray\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(class_name.as_ptr()),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            HWND::default(),
            HMENU::default(),
            instance,
            None,
        )
        .unwrap_or_default();
        if hwnd.0.is_null() {
            return;
        }

        // 图标直接取 exe 内嵌的 winsnap.ico（资源 ID 1）
        // 注意：这里的指针本身就是资源 ID（MAKEINTRESOURCEW），不会被解引用。
        // 用 without_provenance(1) 而不是 ptr::dangling()——后者给的是对齐地址(2)，
        // 会把资源 ID 变成 2。
        let icon = LoadImageW(
            instance,
            PCWSTR(std::ptr::without_provenance(1)),
            IMAGE_ICON,
            16,
            16,
            LR_DEFAULTCOLOR,
        )
        .unwrap_or_default();

        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: windows::Win32::UI::WindowsAndMessaging::HICON(icon.0),
            ..Default::default()
        };
        let tip: Vec<u16> = "winsnap\0".encode_utf16().collect();
        let n = tip.len().min(data.szTip.len());
        data.szTip[..n].copy_from_slice(&tip[..n]);
        if Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
            READY.store(true, Ordering::Relaxed);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        let _ = DestroyMenu(current_menu());
        let _ = hwnd;
    }
}

/// 当前弹出的菜单（关闭时释放）
static MENU: AtomicIsize = AtomicIsize::new(0);

fn current_menu() -> windows::Win32::UI::WindowsAndMessaging::HMENU {
    windows::Win32::UI::WindowsAndMessaging::HMENU(MENU.load(Ordering::Relaxed) as *mut c_void)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TRAY => {
                let event = (lparam.0 as u32) & 0xFFFF;
                match event {
                    WM_LBUTTONUP => toggle_main(),
                    WM_RBUTTONUP => show_menu(hwnd),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                let id = wparam.0 & 0xFFFF;
                match id {
                    MENU_OPEN => show_main(),
                    MENU_TOGGLE => toggle_main(),
                    MENU_QUIT => {
                        let main = MAIN.load(Ordering::Relaxed);
                        if main != 0 {
                            let _ = PostMessageW(HWND(main as *mut c_void), WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

unsafe fn show_menu(hwnd: HWND) {
    unsafe {
        // 原生菜单跟随 winsnap 的深浅色主题
        crate::win_theme::apply(crate::win_theme::mode_of(
            &crate::settings::Settings::load().theme,
        ));
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let open: Vec<u16> = "打开 winsnap\0".encode_utf16().collect();
        let toggle: Vec<u16> = "显示 / 隐藏\0".encode_utf16().collect();
        let quit: Vec<u16> = "退出\0".encode_utf16().collect();
        let _ = AppendMenuW(menu, MF_STRING, MENU_OPEN, PCWSTR(open.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, MENU_TOGGLE, PCWSTR(toggle.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, PCWSTR(quit.as_ptr()));

        let mut point = windows::Win32::Foundation::POINT::default();
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut point);
        let _ = SetForegroundWindow(hwnd);
        MENU.store(menu.0 as isize, Ordering::Relaxed);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, point.x, point.y, 0, hwnd, None);
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        MENU.store(0, Ordering::Relaxed);
    }
}

fn main_window() -> Option<HWND> {
    let h = MAIN.load(Ordering::Relaxed);
    if h == 0 {
        None
    } else {
        Some(HWND(h as *mut c_void))
    }
}

unsafe fn show_main() {
    unsafe {
        if let Some(h) = main_window() {
            let _ = ShowWindow(h, SW_SHOW);
            let _ = SetForegroundWindow(h);
        }
    }
}

unsafe fn toggle_main() {
    unsafe {
        if let Some(h) = main_window() {
            if IsWindowVisible(h).as_bool() {
                let _ = ShowWindow(h, SW_HIDE);
            } else {
                let _ = ShowWindow(h, SW_SHOW);
                let _ = SetForegroundWindow(h);
            }
        }
    }
}
