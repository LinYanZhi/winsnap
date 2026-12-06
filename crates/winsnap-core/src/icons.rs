//! 窗口图标提取：HICON → RGBA → PNG，供 GUI 列表显示真实进程/窗口图标。
//!
//! 取图顺序与资源管理器一致：
//! 1. `WM_GETICON`（大图标 → 小图标）
//! 2. 窗口类的 `GCLP_HICON` / `GCLP_HICONSM`
//! 3. 进程 exe 的 shell 图标（`SHGetFileInfoW`）
//!
//! 只读操作，不需要管理员权限；图标句柄由本模块负责释放。

use std::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, ReleaseDC,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GCLP_HICON, GCLP_HICONSM, GetClassLongPtrW, GetIconInfo, HICON, ICONINFO, ICON_BIG,
    ICON_SMALL, SendMessageW, WM_GETICON,
};

/// 取窗口图标并编码成 PNG；拿不到时返回 None（GUI 回落为首字母色块）。
pub fn window_icon_png(hwnd: isize) -> Option<Vec<u8>> {
    let hwnd = HWND(hwnd as *mut c_void);
    if let Some(icon) = window_hicon(hwnd) {
        let png = hicon_to_png(icon);
        unsafe {
            let _ = DestroyIcon(icon);
        }
        if png.is_some() {
            return png;
        }
    }
    process_icon(hwnd).and_then(|icon| {
        let png = hicon_to_png(icon);
        unsafe {
            let _ = DestroyIcon(icon);
        }
        png
    })
}

/// 窗口自己的图标（不拥有句柄，不能 DestroyIcon）。
fn window_hicon(hwnd: HWND) -> Option<HICON> {
    unsafe {
        for kind in [ICON_BIG, ICON_SMALL] {
            let raw = SendMessageW(hwnd, WM_GETICON, WPARAM(kind as usize), LPARAM(0));
            if raw.0 != 0 {
                return Some(HICON(raw.0 as *mut c_void));
            }
        }
        for index in [GCLP_HICON, GCLP_HICONSM] {
            let raw = GetClassLongPtrW(hwnd, index);
            if raw != 0 {
                return Some(HICON(raw as *mut c_void));
            }
        }
    }
    None
}

/// 进程 exe 的 shell 图标（返回的是需要释放的句柄）。
fn process_icon(hwnd: HWND) -> Option<HICON> {
    let exe = process_exe_path(hwnd)?;
    let wide: Vec<u16> = exe.encode_utf16().chain(std::iter::once(0)).collect();
    let mut info = SHFILEINFOW::default();
    let flags = SHGFI_ICON | SHGFI_LARGEICON;
    let ok = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL,
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        )
    };
    if ok == 0 || info.hIcon.0.is_null() {
        return None;
    }
    Some(info.hIcon)
}

fn process_exe_path(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(process);
        if !ok || len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// HICON → RGBA 像素 + PNG 编码。
fn hicon_to_png(icon: HICON) -> Option<Vec<u8>> {
    let (w, h, rgba) = hicon_to_rgba(icon)?;
    if w == 0 || h == 0 || rgba.len() != (w as usize) * (h as usize) * 4 {
        return None;
    }
    let img = image::RgbaImage::from_raw(w, h, rgba)?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

fn hicon_to_rgba(icon: HICON) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut info = ICONINFO::default();
        GetIconInfo(icon, &mut info).ok()?;
        if info.hbmColor.is_invalid() {
            let _ = DeleteObject(info.hbmMask);
            return None;
        }

        let mut bmp = BITMAP::default();
        let got = GetObjectW(
            info.hbmColor,
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut c_void),
        );
        if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
            let _ = DeleteObject(info.hbmColor);
            let _ = DeleteObject(info.hbmMask);
            return None;
        }

        let (w, h) = (bmp.bmWidth as u32, bmp.bmHeight as u32);
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: bmp.bmWidth,
                // 负高度 = 自上而下，避免逐行翻转
                biHeight: -bmp.bmHeight,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let lines = GetDIBits(
            dc,
            info.hbmColor,
            0,
            h,
            Some(buf.as_mut_ptr() as *mut c_void),
            &mut bi,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        let _ = DeleteObject(info.hbmColor);

        // 老图标没有 alpha 通道：用掩码补（掩码为 1 表示透明）
        let mask_buf = if lines == 0 || buf.chunks_exact(4).all(|p| p[3] == 0) {
            read_mask(info.hbmMask, w, h)
        } else {
            None
        };
        let _ = DeleteObject(info.hbmMask);

        if lines == 0 {
            return None;
        }

        // BGRA → RGBA
        for (i, px) in buf.chunks_exact_mut(4).enumerate() {
            px.swap(0, 2);
            if px[3] == 0 {
                let transparent = mask_buf
                    .as_ref()
                    .map(|m| m.get(i).copied().unwrap_or(false))
                    .unwrap_or(false);
                px[3] = if transparent || (px[0] == 0 && px[1] == 0 && px[2] == 0) { 0 } else { 255 };
            }
        }
        Some((w, h, buf))
    }
}

/// 读取 1bpp 掩码，返回每个像素是否透明（true = 透明）。
fn read_mask(mask: windows::Win32::Graphics::Gdi::HBITMAP, w: u32, h: u32) -> Option<Vec<bool>> {
    if mask.is_invalid() {
        return None;
    }
    unsafe {
        let row_bytes = w.div_ceil(32) * 4;
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 1,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut raw = vec![0u8; (row_bytes * h) as usize];
        let dc = GetDC(None);
        let lines = GetDIBits(
            dc,
            mask,
            0,
            h,
            Some(raw.as_mut_ptr() as *mut c_void),
            &mut bi,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        if lines == 0 {
            return None;
        }
        let mut out = Vec::with_capacity((w * h) as usize);
        for y in 0..h as usize {
            for x in 0..w as usize {
                let byte = raw[y * row_bytes as usize + x / 8];
                let bit = (byte >> (7 - (x % 8))) & 1;
                out.push(bit == 1);
            }
        }
        Some(out)
    }
}
