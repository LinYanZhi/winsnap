use std::env;
use std::fs;
use std::path::Path;

fn main() {
    // 构建时间戳：界面上能看出跑的是哪一版，避免对着旧实例排障
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    println!("cargo:rustc-env=BUILD_STAMP={}", stamp(secs));
    println!("cargo:rerun-if-changed=../winsnap.ico");

    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let out_dir = env::var("OUT_DIR").unwrap();

    let src = Path::new(&manifest_dir).join("..").join("winsnap.ico");
    let dst = Path::new(&out_dir).join("winsnap.ico");
    let _ = fs::copy(&src, &dst);

    // 标题栏 logo：把 winsnap.ico 的图标转成 PNG，供 include_bytes! 读取
    if let Ok(bytes) = fs::read(&src) {
        if let Ok(img) = image::load_from_memory_with_format(&bytes, image::ImageFormat::Ico) {
            let _ = img.save(Path::new(&out_dir).join("logo.png"));
        }
    }
    println!("cargo:rerun-if-changed=../winsnap.ico");

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut parts = version.split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    let (major, minor, patch) = (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    );
    let packed = ((major as u64) << 48) | ((minor as u64) << 32) | ((patch as u64) << 16);

    let mut res = winres::WindowsResource::new();
    res.set_icon(dst.to_str().unwrap()).set_language(0x0804);
    res.set_version_info(winres::VersionInfo::FILEVERSION, packed);
    res.set_version_info(winres::VersionInfo::PRODUCTVERSION, packed);
    res.set_version_info(winres::VersionInfo::FILETYPE, 1);
    res.set("FileVersion", &version);
    res.set("ProductVersion", &version);
    res.set("ProductName", "winsnap");
    res.set("FileDescription", "winsnap GUI - Windows 窗口管理器");
    res.set("OriginalFilename", "winsnap-gui.exe");
    res.set("InternalName", "winsnap-gui");
    res.set("LegalCopyright", "MIT License");
    res.set(
        "Comments",
        "GUI build (窗口总览 / 布局 / 设置)；托盘版为 winsnap.exe，两者共用 winsnap-core 与 settings.json",
    );
    res.compile().unwrap();
}

/// UTC+8 的可读时间戳（不引第三方依赖）。
fn stamp(secs: u64) -> String {
    let secs = secs + 8 * 3600;
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let (h, m) = (rem / 3600, (rem % 3600) / 60);
    let (y, mo, d) = civil_from_days(days);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}