//! winsnap GUI：窗口总览 / 布局 / 设置。
//!
//! 与托盘版共用 `winsnap-core`（窗口枚举、几何、设置、布局），GUI 不另起后端；
//! 配置改动写回同一份 `%APPDATA%\winsnap\settings.json`。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod ui;

use app::AppState;
use gpui_kit::component::{Theme, ThemeMode, TitleBar};
use gpui_kit::*;

fn main() {
    // 图标资源必须显式注册，否则 Icon 渲染为空白（gpui-kit 不会自动挂载）
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);

        let start_page = std::env::args()
            .position(|a| a == "--page")
            .and_then(|i| std::env::args().nth(i + 1))
            .as_deref()
            .and_then(app::Page::from_arg)
            .unwrap_or(app::Page::Windows);

        let options = WindowOptions {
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

        gpui_kit::open_window(options, cx, move |_, cx| {
            cx.new(move |cx| AppState::new(cx, start_page))
        })
        .expect("打开 winsnap 窗口失败");
    });
}
