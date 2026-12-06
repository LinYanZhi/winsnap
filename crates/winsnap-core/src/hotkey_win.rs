//! 全局「显示 / 隐藏窗口」热键（GUI 版用）。
//!
//! 在独立线程里 `RegisterHotKey` + 消息循环：按下热键时切换 winsnap 窗口的可见性，
//! 不再依赖托盘版。热键在启动时读取一次，改动后重启 GUI 生效。

use std::ffi::c_void;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{HOT_KEY_MODIFIERS, RegisterHotKey};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, IsWindowVisible, MSG, SW_HIDE, SW_SHOW, SetForegroundWindow, ShowWindow, WM_HOTKEY,
};

use crate::shortcuts::{Hotkey, vk_code};

const HOTKEY_ID: i32 = 0x5753; // 'WS'

/// 在后台线程注册显示/隐藏热键；窗口句柄必须已经创建。
pub fn spawn_show_hide(hwnd: isize, spec: &str) -> bool {
    let Some(hk) = Hotkey::parse(spec) else {
        return false;
    };
    if !hk.has_modifier() {
        return false;
    }
    let Some(vk) = vk_code(&hk.key) else {
        return false;
    };
    // MOD_ALT=1, MOD_CONTROL=2, MOD_SHIFT=4, MOD_WIN=8
    let mut mods = 0u32;
    if hk.alt {
        mods |= 0x0001;
    }
    if hk.ctrl {
        mods |= 0x0002;
    }
    if hk.shift {
        mods |= 0x0004;
    }
    if hk.win {
        mods |= 0x0008;
    }

    std::thread::spawn(move || unsafe {
        if RegisterHotKey(None, HOTKEY_ID, HOT_KEY_MODIFIERS(mods), vk).is_err() {
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_HOTKEY && msg.wParam.0 == HOTKEY_ID as usize {
                let h = HWND(hwnd as *mut c_void);
                if IsWindowVisible(h).as_bool() {
                    let _ = ShowWindow(h, SW_HIDE);
                } else {
                    let _ = ShowWindow(h, SW_SHOW);
                    let _ = SetForegroundWindow(h);
                }
            }
        }
    });

    true
}
