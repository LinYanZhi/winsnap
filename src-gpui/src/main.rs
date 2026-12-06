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
                origin: point(px(240.), px(120.)),
                size: size(px(1180.), px(780.)),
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

/// 参考 Argus 的深色调：近黑底 + 略亮的卡片 + 蓝色主色，避免默认主题的死黑。
fn apply_theme(cx: &mut App) {
    // 数值来自 docs/argus-ui-reference.md（Argus resources/theme.json 的 dark 段）
    let theme = cx.global_mut::<Theme>();
    theme.background = rgb(0x202020).into();
    theme.sidebar = rgb(0x282828).into();
    theme.title_bar = rgb(0x202020).into();
    theme.border = rgb(0x303030).into();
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
    // 字号与圆角：正文 13、控件 4、卡片/浮层 8
    theme.font_size = px(13.);
    theme.radius = px(4.);
    theme.radius_lg = px(8.);
}