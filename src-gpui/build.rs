use std::env;
use std::fs;
use std::path::Path;

fn main() {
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
