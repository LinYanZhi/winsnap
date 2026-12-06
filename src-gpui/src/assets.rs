//! 图标资源：在 gpui-kit 默认图标之外，额外嵌入 winsnap 需要的图钉图标。
//!
//! 只有被 `icon_assets!` 点名的图标会进二进制（约 +2 KB），其余仍然回落到默认集。

use std::borrow::Cow;

use gpui_kit::assets::__private::{AssetSource, Result, SharedString};

gpui_kit::assets::icon_assets!(ExtraAssets, [Pin, PinOff, LayoutList, ListTree, Rows3, EyeOff, PanelLeft, PanelRight, LayoutTemplate, LayoutGrid, List, Settings]);

#[derive(Clone, Copy, Debug, Default)]
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = ExtraAssets.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = ExtraAssets.list(path)?;
        paths.extend(gpui_kit::assets::Assets.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extras_and_fallback_both_resolve() {
        // 图钉（额外嵌入）
        assert!(AppAssets.load("icons/pin.svg").unwrap().is_some());
        assert!(AppAssets.load("icons/pin-off.svg").unwrap().is_some());
        // 组件默认图标（回落）
        assert!(AppAssets.load("icons/settings.svg").unwrap().is_some());
        // 不存在的路径：底层 Assets 返回 Err，组合源同样透传
        assert!(AppAssets.load("icons/not-a-real-icon.svg").is_err());
    }
}
