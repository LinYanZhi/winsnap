//! 主界面：标题栏（品牌 + 概览）、顶部标签页、内容区、状态栏。
//!
//! 版式参考 Argus：顶栏 + 横向标签 + 内容 + 状态栏，标签选中用主色下划线。

pub mod layouts;
pub mod settings;
pub mod widgets;
pub mod windows;

use std::time::Duration;
use crate::app::{AppState, Flag, Page};
use gpui_kit::component::{Icon, IconName, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::*;

use widgets::Palette;

impl Render for AppState {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::of(cx);
        let page = self.page;
        let count = self.rows.len();
        let pinned = self.rows.iter().filter(|r| r.topmost).count();
        let minimized = self.rows.iter().filter(|r| r.minimized).count();

        let body = match page {
            Page::Windows => windows::render(self, cx, &p).into_any_element(),
            Page::Layouts => layouts::render(self, cx, &p).into_any_element(),
            Page::Settings => settings::render(self, cx, &p).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(p.bg)
            .text_color(p.fg)
            .child(
                TitleBar::new().child(title_bar(self, cx, &p, count, pinned, minimized)),
            )
            .child(tab_bar(self, cx, &p))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .px_4()
                    .py_3()
                    .child(body),
            )
            .child(status_bar(&p, count))
    }
}

fn title_bar(
    state: &mut AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    count: usize,
    pinned: usize,
    minimized: usize,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .w_full()
        .px_3()
        .h(px(36.))
        .items_center()
        .gap_3()
        .child(
            img(state.logo.clone())
                .w(px(22.))
                .h(px(22.))
                .flex_shrink_0(),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .gap_2()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("winsnap"))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(p.muted)
                        .child("Window Manager"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_4()
                .child(overview("可见", count, p.muted, p))
                .child(overview("置顶", pinned, p.warning, p))
                .child(overview("最小化", minimized, p.success, p)),
        )
        // 重读配置 + Argus 式「钉住」按钮（图钉在最右，贴近系统窗口按钮）
        .child(
            div()
                .id("titlebar-reload")
                .flex()
                .items_center()
                .justify_center()
                .w(px(28.))
                .h(px(28.))
                .rounded(px(7.))
                .cursor_pointer()
                .hover(|d| d.bg(p.accent))
                .on_click(state.click(cx, |this, _| this.refresh_config()))
                .child(Icon::new(IconName::RefreshCw).size(px(15.)).text_color(p.muted)),
        )
        .child(pin_button(state, cx, p))
        // 右侧留给系统窗口按钮
        .child(div().w(px(132.)).flex_shrink_0())
}

fn pin_button(state: &AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    use gpui_kit::assets::IconName as AssetIcon;
    let on = state.settings.gui_on_top;
    // Argus 的图钉：置顶时实心高亮，取消时灰色（资源见 src/assets.rs）
    let icon = if on { AssetIcon::Pin } else { AssetIcon::PinOff };
    div()
        .id("titlebar-pin")
        .flex()
        .items_center()
        .justify_center()
        .w(px(28.))
        .h(px(28.))
        .rounded(px(7.))
        .cursor_pointer()
        .when(on, |d| d.bg(p.accent))
        .hover(|d| d.bg(p.accent))
        .on_click(state.click(cx, |this, _| {
            this.set_flag(Flag::GuiOnTop, !this.settings.gui_on_top);
        }))
        .child(
            Icon::new(icon)
                .size(px(15.))
                .text_color(if on { p.primary } else { p.muted }),
        )
}

fn overview(label: &str, value: usize, color: Hsla, p: &Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(widgets::dot(color))
        .child(
            div()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(format!("{label} {value}")),
        )
}

const TAB_W: f32 = 96.0;
const TAB_PAD: f32 = 12.0;

fn tab_bar(state: &mut AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let current = state.page;
    let from = state.page_from;
    let to = current.index() as f32;

    let mut bar = div()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .px_3()
        .h(px(40.))
        .border_b_1()
        .border_color(p.border);

    for page in Page::ALL {
        let active = current == page;
        bar = bar.child(
            div()
                .id(SharedString::from(format!("tab-{}", page.label())))
                .w(px(TAB_W))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_2()
                .h_full()
                .cursor_pointer()
                .text_color(if active { p.fg } else { p.muted })
                .hover(|d| d.text_color(p.fg))
                .on_click(state.click(cx, move |this, _| {
                    this.page_from = this.page.index() as f32;
                    this.page = page;
                }))
                .child(Icon::new(page.icon()).size(px(14.)))
                .child(
                    div()
                        .text_sm()
                        .when(active, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .child(page.label()),
                ),
        );
    }

    // 底部滑块：换页时从旧位置滑到新位置
    let indicator = div()
        .absolute()
        .bottom_0()
        .left(px(TAB_PAD + from * TAB_W))
        .h(px(2.))
        .w(px(TAB_W))
        .rounded(px(1.))
        .bg(p.primary)
        .with_animation(
            SharedString::from(format!("tab-slide-{to}")),
            Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
            move |el, t| el.left(px(TAB_PAD + (from + (to - from) * t) * TAB_W)),
        );

    bar.child(div().flex_1())
        .child(
            div()
                .text_size(px(11.))
                .text_color(p.muted)
                .child("每秒刷新"),
        )
        .child(indicator)
}


fn status_bar(p: &Palette, count: usize) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px_4()
        .h(px(26.))
        .border_t_1()
        .border_color(p.border)
        .text_size(px(11.))
        .text_color(p.muted)
        .child(format!(
            "winsnap v{} · winsnap-core · {count} 个窗口",
            env!("CARGO_PKG_VERSION")
        ))
        .child("Alt+鼠标 / Alt+方向键 由托盘版提供 · GUI 不占用热键")
}
