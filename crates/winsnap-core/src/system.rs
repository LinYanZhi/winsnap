//! 系统外观：读注册表判断系统是浅色还是深色（用于「跟随系统」主题）。

use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW,
};

/// 系统应用主题是否为浅色；读不到时按深色处理（与 Argus 默认深色一致）。
pub fn prefers_light() -> bool {
    let key = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
    let value = "AppsUseLightTheme";
    let key_w: Vec<u16> = key.encode_utf16().chain(std::iter::once(0)).collect();
    let value_w: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key_w.as_ptr()),
            PCWSTR(value_w.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut _ as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return false;
    }
    data != 0
}
