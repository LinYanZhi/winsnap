//! 主界面：标题栏（品牌 + 概览）、顶部标签页、内容区、状态栏。
//!
//! 版式参考 Argus：顶栏 + 横向标签 + 内容 + 状态栏，标签选中用主色下划线。

pub mod layouts;
pub mod settings;
pub mod widgets;
pub mod windows;

use crate::app::{AppState, Page};
use gpui_kit::component::{Icon, TitleBar};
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
                TitleBar::new().child(title_bar(self, &p, count, pinned, minimized)),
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

fn title_bar(state: &AppState, p: &Palette, count: usize, pinned: usize, minimized: usize) -> impl IntoElement {
    let _ = state;
    div()
        .flex()
        .flex_row()
        .w_full()
        .px_3()
        .h(px(36.))
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(20.))
                .h(px(20.))
                .rounded(px(6.))
                .bg(p.primary)
                .flex()
                .items_center()
                .justify_center()
                .text_color(white())
                .text_size(px(11.))
                .font_weight(FontWeight::BOLD)
                .child("W"),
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
        // 右侧留给系统窗口按钮
        .child(div().w(px(140.)).flex_shrink_0())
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

fn tab_bar(state: &mut AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let current = state.page;
    let mut bar = div()
        .flex()
        .flex_row()
        .items_center()
        .px_4()
        .h(px(40.))
        .gap_1()
        .border_b_1()
        .border_color(p.border);

    for page in Page::ALL {
        let active = current == page;
        bar = bar.child(
            div()
                .id(SharedString::from(format!("tab-{}", page.label())))
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .px_3()
                .h_full()
                .cursor_pointer()
                .border_b_2()
                .border_color(if active { p.primary } else { p.transparent })
                .text_color(if active { p.fg } else { p.muted })
                .hover(|d| d.text_color(p.fg))
                .on_click(state.click(cx, move |this, _| this.page = page))
                .child(Icon::new(page.icon()).size(px(14.)))
                .child(
                    div()
                        .text_sm()
                        .when(active, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .child(page.label()),
                ),
        );
    }

    bar.child(div().flex_1()).child(
        div()
            .text_size(px(11.))
            .text_color(p.muted)
            .child("每秒刷新"),
    )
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
