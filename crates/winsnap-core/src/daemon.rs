//! 检测托盘版是否在跑：在跑时 GUI 不再装全局热键，避免两边重复响应。

use windows::core::PCWSTR;
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

/// 托盘版是否在运行（它注册了 `winsnap_tray_window` 窗口类）。
pub fn tray_running() -> bool {
    let class: Vec<u16> = "winsnap_tray_window\0".encode_utf16().collect();
    matches!(
        unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) },
        Ok(h) if !h.is_invalid()
    )
}

