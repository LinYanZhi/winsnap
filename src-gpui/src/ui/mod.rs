//! 主界面：标题栏 + 左侧导航 + 内容区。

use gpui_kit::prelude::*;

pub mod layouts;
pub mod settings;
pub mod widgets;
pub mod windows;

use crate::app::{AppState, Page};
use gpui_kit::component::TitleBar;
use gpui_kit::*;

use widgets::Palette;

impl Render for AppState {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::of(cx);
        let page = self.page;
        let count = self.rows.len();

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
                TitleBar::new().child(
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .px_3()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("winsnap"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.muted)
                                        .child(format!("{count} 个窗口")),
                                ),
                        ),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .child(sidebar(self, cx, &p))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .p_5()
                            .gap_4()
                            .child(body),
                    ),
            )
    }
}

fn sidebar(state: &mut AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let mut nav = div().flex().flex_col().gap_1().px_2();
    for page in Page::ALL {
        let active = state.page == page;
        nav = nav.child(
            div()
                .id(SharedString::from(format!("nav-{}", page.label())))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .cursor_pointer()
                .when(active, |d| d.bg(p.selection))
                .hover(|d| d.bg(p.accent))
                .on_click(state.click(cx, move |this, _| this.page = page))
                .child(div().text_sm().child(page.label()))
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(if active { "•" } else { "" }),
                ),
        );
    }

    div()
        .flex()
        .flex_col()
        .justify_between()
        .w(px(196.))
        .h_full()
        .flex_shrink_0()
        .py_3()
        .bg(p.sidebar)
        .border_r_1()
        .border_color(p.border)
        .child(nav)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .px_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child("与托盘版共用 core 与配置"),
                )
                .child(
                    div()
                        .id("reload-config")
                        .px_3()
                        .py_2()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(p.border)
                        .cursor_pointer()
                        .hover(|d| d.bg(p.accent))
                        .on_click(state.click(cx, |this, _| this.refresh_config()))
                        .child(div().text_xs().child("重新读取设置/布局")),
                ),
        )
}