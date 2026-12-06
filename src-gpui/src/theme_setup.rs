//! 主题：跟随系统 / 浅色 / 深色。
//!
//! 数值来自 `docs/argus-ui-reference.md`（Argus resources/theme.json 的 light / dark 段）。
//! 组件（Switch/Input）走 gpui-component 的主题令牌；我们自己的界面走 `Palette`。

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

use winsnap_core::system;

/// 设置值 → 是否深色
pub fn is_dark(setting: &str) -> bool {
    match setting {
        "light" => false,
        "dark" => true,
        _ => !system::prefers_light(),
    }
}

/// 切到浅色 / 深色，并写入我们的令牌。
pub fn apply(cx: &mut App, dark: bool) {
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);

    let theme = cx.global_mut::<Theme>();
    if dark {
        theme.background = rgb(0x282828).into();
        theme.sidebar = rgb(0x2f2f2f).into();
        theme.title_bar = rgb(0x282828).into();
        theme.border = rgb(0x3a3a3a).into();
        theme.foreground = rgb(0xf1f2f6).into();
        theme.muted_foreground = rgb(0xa9adbb).into();
        theme.primary = rgb(0x4cc2ff).into();
        theme.accent = rgb(0x2a2a2a).into();
        theme.selection = Hsla { a: 0.15, ..rgb(0x4cc2ff).into() };
        theme.popover = rgb(0x282930).into();
        theme.danger = rgb(0xff6a5c).into();
        theme.success = rgb(0x4fd18b).into();
        theme.warning = rgb(0xf4b446).into();
        theme.info = rgb(0x4cc2ff).into();
        theme.ring = Hsla { a: 0.30, ..rgb(0x4cc2ff).into() };
    } else {
        theme.background = rgb(0xf3f3f3).into();
        theme.sidebar = rgb(0xfbfbfb).into();
        theme.title_bar = rgb(0xf3f3f3).into();
        theme.border = rgb(0xe2e2e2).into();
        theme.foreground = rgb(0x1b1c22).into();
        theme.muted_foreground = rgb(0x5b5f6d).into();
        theme.primary = rgb(0x0067c0).into();
        theme.accent = rgb(0xededed).into();
        theme.selection = Hsla { a: 0.15, ..rgb(0x0067c0).into() };
        theme.popover = rgb(0xfafafc).into();
        theme.danger = rgb(0xc42b1c).into();
        theme.success = rgb(0x1f9d55).into();
        theme.warning = rgb(0xc27a00).into();
        theme.info = rgb(0x0067c0).into();
        theme.ring = Hsla { a: 0.30, ..rgb(0x0067c0).into() };
    }
    theme.font_size = px(13.);
    theme.radius = px(4.);
    theme.radius_lg = px(8.);
    // §1 字体族：正文 Segoe UI Variable Text（回退 Segoe UI → Microsoft YaHei UI 在根节点上给）；
    // 等宽 Cascadia Mono → Cascadia Code → Consolas。
    theme.font_family = "Segoe UI Variable Text".into();
    theme.mono_font_family = "Cascadia Mono".into();
}
