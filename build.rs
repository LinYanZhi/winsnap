use std::env;
use std::fs;
use std::path::Path;

fn main() {
    // 图标变更时重新编译资源
    println!("cargo:rerun-if-changed=winsnap.ico");

    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let out_dir = env::var("OUT_DIR").unwrap();

    let src = Path::new(&manifest_dir).join("winsnap.ico");
    let dst = Path::new(&out_dir).join("winsnap.ico");
    let _ = fs::copy(&src, &dst);

    // 版本号以 Cargo.toml 为准，避免二进制与包元数据各说各话。
    // FILEVERSION / PRODUCTVERSION 是四个 16 位字：MAJOR << 48 | MINOR << 32 | PATCH << 16 | BUILD。
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut parts = version.split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    let (major, minor, patch) = (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    );
    let packed = ((major as u64) << 48) | ((minor as u64) << 32) | ((patch as u64) << 16);

    let mut res = winres::WindowsResource::new();
    res.set_icon("winsnap.ico").set_language(0x0804); // 简体中文
    res.set_version_info(winres::VersionInfo::FILEVERSION, packed);
    res.set_version_info(winres::VersionInfo::PRODUCTVERSION, packed);
    res.set_version_info(winres::VersionInfo::FILETYPE, 1); // 1 = EXE
    res.set("FileVersion", &version);
    res.set("ProductVersion", &version);
    res.set("ProductName", "winsnap");
    res.set("FileDescription", "winsnap 托盘版 - Windows 窗口管理工具");
    res.set("OriginalFilename", "winsnap.exe");
    res.set("InternalName", "winsnap-tray");
    res.set("LegalCopyright", "MIT License");
    res.set(
        "Comments",
        "tray build (Alt+鼠标/键盘, 托盘, --cmd)；GUI 版为 winsnap-gui.exe，与本构建共用 winsnap-core",
    );
    res.compile().unwrap();
}
