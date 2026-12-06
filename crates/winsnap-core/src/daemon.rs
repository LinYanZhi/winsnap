//! 确保托盘版在跑：Alt+鼠标 / Alt+方向键 / Alt+6 这类热键都由托盘版提供，
//! 只开 GUI 时它们不生效，所以 GUI 启动时补拉起托盘版（单例，已有则不动）。

use std::path::PathBuf;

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

/// 托盘版没跑就拉起同目录的那个 exe；返回是否已经在跑（或刚拉起）。
pub fn ensure_tray() -> bool {
    if tray_running() {
        return true;
    }
    let Some(exe) = sibling_tray() else {
        return false;
    };
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new(&exe)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| true)
        .unwrap_or(false)
}

/// 同目录下的托盘版：`winsnap.exe` 或 `winsnap-<version>-tray.exe`。
fn sibling_tray() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let direct = dir.join("winsnap.exe");
    if direct.exists() {
        return Some(direct);
    }
    let mut found: Option<PathBuf> = None;
    for entry in std::fs::read_dir(&dir).ok()? {
        let path = entry.ok()?.path();
        let Some(name) = path.file_name() else {
            continue;
        };
        let name = name.to_string_lossy().to_ascii_lowercase();
        if name.starts_with("winsnap") && name.ends_with("-tray.exe") {
            found = Some(path);
            break;
        }
    }
    found
}
