//! 兼容层：Win32 封装已迁到 `winsnap-core`。
//!
//! 保留 `crate::config` 这个路径，托盘侧的既有调用点（`use crate::config as cfg;`）
//! 无需改动；新代码应直接依赖 `winsnap_core::win32`。

pub use winsnap_core::win32::*;
