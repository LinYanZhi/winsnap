//! winsnap GUI：窗口总览 / 布局 / 设置。
//!
//! 与托盘版共用 `winsnap-core`（窗口枚举、几何、设置、布局），GUI 不另起后端；
//! 配置改动写回同一份 `%APPDATA%\winsnap\settings.json`。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod ui;

use app::AppState;
use gpui_kit::component::{Theme, ThemeMode, TitleBar};
use gpui_kit::*;

fn main() {
    // 图标资源必须显式注册，否则 Icon 渲染为空白（gpui-kit 不会自动挂载）
    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(|cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        apply_theme(cx);

        let start_page = std::env::args()
            .position(|a| a == "--page")
            .and_then(|i| std::env::args().nth(i + 1))
            .as_deref()
            .and_then(app::Page::from_arg)
            .unwrap_or(app::Page::Windows);

        // --no-activate：以不抢焦点的方式出现（用于自动启动/截图核对）
        let no_activate = std::env::args().any(|a| a == "--no-activate");

        let options = WindowOptions {
            focus: !no_activate,
            window_min_size: Some(size(px(980.), px(640.))),
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(240.), px(120.)),
                size: size(px(1180.), px(780.)),
            })),
            window_background: WindowBackgroundAppearance::Blurred,
            titlebar: Some(TitlebarOptions {
                title: Some("winsnap".into()),
                ..TitleBar::title_bar_options()
            }),
            ..TitleBar::window_options()
        };

        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(move |cx| AppState::new(window, cx, start_page))
        })
        .expect("打开 winsnap 窗口失败");
    });
}

/// 参考 Argus 的深色调：近黑底 + 略亮的卡片 + 蓝色主色，避免默认主题的死黑。
fn apply_theme(cx: &mut App) {
    let theme = cx.global_mut::<Theme>();
    theme.background = Hsla { h: 240.0 / 360.0, s: 0.06, l: 0.105, a: 1.0 };
    theme.sidebar = Hsla { h: 240.0 / 360.0, s: 0.05, l: 0.145, a: 1.0 };
    theme.title_bar = Hsla { h: 240.0 / 360.0, s: 0.05, l: 0.13, a: 1.0 };
    theme.border = Hsla { h: 240.0 / 360.0, s: 0.07, l: 0.22, a: 1.0 };
    theme.foreground = Hsla { h: 240.0 / 360.0, s: 0.04, l: 0.91, a: 1.0 };
    theme.muted_foreground = Hsla { h: 240.0 / 360.0, s: 0.04, l: 0.62, a: 1.0 };
    theme.primary = Hsla { h: 217.0 / 360.0, s: 0.91, l: 0.60, a: 1.0 };
    theme.accent = Hsla { h: 240.0 / 360.0, s: 0.06, l: 0.19, a: 1.0 };
    theme.selection = Hsla { h: 217.0 / 360.0, s: 0.91, l: 0.60, a: 0.22 };
    theme.popover = Hsla { h: 240.0 / 360.0, s: 0.05, l: 0.16, a: 1.0 };
    theme.danger = Hsla { h: 0.0, s: 0.72, l: 0.56, a: 1.0 };
    theme.success = Hsla { h: 142.0 / 360.0, s: 0.62, l: 0.46, a: 1.0 };
    theme.warning = Hsla { h: 38.0 / 360.0, s: 0.92, l: 0.53, a: 1.0 };
    theme.info = Hsla { h: 199.0 / 360.0, s: 0.89, l: 0.55, a: 1.0 };
    theme.ring = Hsla { h: 217.0 / 360.0, s: 0.91, l: 0.60, a: 0.6 };
}