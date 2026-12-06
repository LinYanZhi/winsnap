//! winsnap 核心：窗口模型、Win32 封装、几何计算、设置与布局。
//!
//! 本 crate 不依赖任何 UI 框架，托盘版（winsnap.exe）与 GUI 版（winsnap-gui.exe）
//! 共用同一套窗口操作与持久化逻辑，避免两套后端。

#[cfg(windows)]
pub mod daemon;
#[cfg(windows)]
pub mod drag;
pub mod geometry;
#[cfg(windows)]
pub mod hotkey_win;
#[cfg(windows)]
pub mod hotkeys;
#[cfg(feature = "icons")]
pub mod icons;
pub mod json;
pub mod layouts;
pub mod model;
pub mod ops;
pub mod paths;
pub mod settings;
pub mod shortcuts;
pub mod system;
pub mod topmost;
#[cfg(windows)]
pub mod tray_icon;
#[cfg(windows)]
pub mod win_theme;
pub mod win32;
pub mod windows;
