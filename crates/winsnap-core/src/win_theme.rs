//! 原生外壳的深色/浅色：Win32 菜单、对话框跟随主题。
//!
//! Windows 没有公开 API 让经典菜单变深色，需要 uxtheme 的两个未公开导出：
//! 135 = SetPreferredAppMode，136 = FlushMenuThemes（都是按序号导出）。

use std::ffi::c_void;

use windows::core::PCSTR;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};

/// 主题模式
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    System,
    Dark,
    Light,
}

fn uxtheme() -> Option<isize> {
    unsafe {
        if let Ok(m) = GetModuleHandleW(windows::core::w!("uxtheme.dll")) {
            return Some(m.0 as isize);
        }
        LoadLibraryW(windows::core::w!("uxtheme.dll"))
            .ok()
            .map(|m| m.0 as isize)
    }
}

/// 让本进程的经典菜单/对话框按主题绘制。
pub fn apply(mode: Mode) {
    unsafe {
        let Some(module) = uxtheme() else {
            return;
        };
        let module = windows::Win32::Foundation::HMODULE(module as *mut c_void);
        // SetPreferredAppMode：0 默认 / 1 允许深色 / 2 强制深色 / 3 强制浅色
        let pref = match mode {
            Mode::System => 1,
            Mode::Dark => 2,
            Mode::Light => 3,
        };
        if let Some(f) = GetProcAddress(module, PCSTR(135 as *const u8)) {
            let f: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            let _ = f(pref);
        }
        // 已经画过的菜单要刷新一次才换色
        if let Some(f) = GetProcAddress(module, PCSTR(136 as *const u8)) {
            let f: unsafe extern "system" fn() = std::mem::transmute(f);
            f();
        }
    }
}

/// settings 里的 theme 字符串 → 模式（system / light / dark）。
pub fn mode_of(setting: &str) -> Mode {
    match setting {
        "dark" => Mode::Dark,
        "light" => Mode::Light,
        _ => Mode::System,
    }
}
