//! winsnap GUI：窗口总览 / 布局 / 设置。
//!
//! 与托盘版共用 `winsnap-core`（窗口枚举、几何、设置、布局），GUI 不另起后端；
//! 配置改动写回同一份 `%APPDATA%\winsnap\settings.json`。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod theme_setup;
mod ui;

use app::AppState;
use gpui_kit::component::TitleBar;
use gpui_kit::*;
use winsnap_core::settings::Settings;

fn main() {
    // 图标资源必须显式注册，否则 Icon 渲染为空白（gpui-kit 不会自动挂载）
    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            // 主题：settings 里的 system / light / dark；--theme 可临时覆盖（不落盘）
            let saved = Settings::load();
            let theme_setting = std::env::args()
                .position(|a| a == "--theme")
                .and_then(|i| std::env::args().nth(i + 1))
                .unwrap_or_else(|| saved.theme.clone());
            theme_setup::apply(cx, theme_setup::is_dark(&theme_setting));
            // 托盘菜单是原生菜单，跟着同一份主题走
            winsnap_core::win_theme::apply(winsnap_core::win_theme::mode_of(&theme_setting));

            // 键盘交互（对齐 Argus：Ctrl+Tab 切页、Ctrl+1-3、Ctrl+F 搜索、方向键、Enter）
            cx.bind_keys([
                KeyBinding::new("ctrl-tab", app::NextTab, None),
                KeyBinding::new("ctrl-shift-tab", app::PrevTab, None),
                KeyBinding::new("ctrl-1", app::Page1, None),
                KeyBinding::new("ctrl-2", app::Page2, None),
                KeyBinding::new("ctrl-3", app::Page3, None),
                KeyBinding::new("ctrl-f", app::FocusSearch, None),
                KeyBinding::new("escape", app::ClearSearch, None),
                KeyBinding::new("down", app::SelectNext, None),
                KeyBinding::new("up", app::SelectPrev, None),
                KeyBinding::new("enter", app::ActivateSelected, None),
            ]);

            let start_page = std::env::args()
                .position(|a| a == "--page")
                .and_then(|i| std::env::args().nth(i + 1))
                .as_deref()
                .and_then(app::Page::from_arg)
                .unwrap_or(app::Page::Windows);

            // --no-activate：以不抢焦点的方式出现（用于自动启动/截图核对）；
            // --title：覆盖窗口标题，便于同机开多个实例做对照。
            let no_activate = std::env::args().any(|a| a == "--no-activate");
            let window_title = std::env::args()
                .position(|a| a == "--title")
                .and_then(|i| std::env::args().nth(i + 1))
                .unwrap_or_else(|| "winsnap".to_string());

            let options = WindowOptions {
                focus: !no_activate,
                window_min_size: Some(size(px(980.), px(640.))),
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(saved.win_x as f32), px(saved.win_y as f32)),
                    size: size(px(saved.win_w as f32), px(saved.win_h as f32)),
                })),
                window_background: WindowBackgroundAppearance::Blurred,
                titlebar: Some(TitlebarOptions {
                    title: Some(window_title.clone().into()),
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
