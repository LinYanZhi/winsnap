//! 窗口页：实时列表 + 选中 + 摆位动作。

use gpui_kit::prelude::*;

use super::widgets::{self, Palette};
use crate::app::{AppState, WindowRow};
use gpui_kit::component::button::Button;
use gpui_kit::*;

pub fn render(state: &mut AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let count = state.rows.len();
    let rows = state.rows.clone();
    let selected = state.selected;
    let status = state.status.clone();
    let selected_label = state
        .selected_row()
        .map(|r| format!("{} — {}", r.app, r.title))
        .unwrap_or_else(|| "未选中窗口".to_string());

    let header = div()
        .flex()
        .flex_row()
        .items_end()
        .justify_between()
        .child(widgets::title(
            "窗口",
            &format!("{count} 个可见窗口 · 每秒自动刷新"),
            p,
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    Button::new("btn-restore")
                        .compact()
                        .label("还原")
                        .on_click(state.click(cx, |s, _| s.restore())),
                )
                .child(
                    Button::new("btn-topmost")
                        .compact()
                        .label("置顶")
                        .on_click(state.click(cx, |s, _| s.toggle_topmost())),
                )
                .child(
                    Button::new("btn-reload")
                        .compact()
                        .label("重读设置")
                        .on_click(state.click(cx, |s, _| s.refresh_config())),
                ),
        );

    let head = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .text_xs()
        .text_color(p.muted)
        .border_b_1()
        .border_color(p.border)
        .child(widgets::cell_w("应用", 150., p))
        .child(div().flex_1().min_w_0().child("标题"))
        .child(widgets::cell_w("位置", 140., p))
        .child(widgets::cell_w("尺寸", 110., p))
        .child(widgets::cell_w("状态", 70., p));

    let mut list = div()
        .id("window-rows")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll();
    for row in &rows {
        list = list.child(row_el(state, cx, p, row, selected == Some(row.hwnd)));
    }

    let actions = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .flex_wrap()
        .child(action("左半", "left", state, cx))
        .child(action("右半", "right", state, cx))
        .child(action("左 1/4", "left-edge", state, cx))
        .child(action("右 1/4", "right-edge", state, cx))
        .child(action("整屏", "full", state, cx))
        .child(action("居中 70%", "center", state, cx))
        .child(action("等比 80%", "proportional", state, cx));

    div()
        .flex()
        .flex_col()
        .size_full()
        .gap_3()
        .child(header)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .rounded(px(10.))
                .border_1()
                .border_color(p.border)
                .child(head)
                .child(list),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().text_xs().text_color(p.muted).child(selected_label))
                .child(actions),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .child(format!("{status}  ·  {count} 个窗口")),
        )
}

fn action(
    label: &'static str,
    align: &'static str,
    state: &AppState,
    cx: &mut Context<AppState>,
) -> impl IntoElement {
    Button::new(SharedString::from(format!("align-{align}")))
        .compact()
        .label(label)
        .on_click(state.click(cx, move |s, _| s.apply_align(align)))
}

fn row_el(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    row: &WindowRow,
    is_selected: bool,
) -> impl IntoElement {
    let hwnd = row.hwnd;
    div()
        .id(SharedString::from(format!("row-{hwnd}")))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_3()
        .h(px(38.))
        .flex_shrink_0()
        .border_b_1()
        .border_color(p.border)
        .cursor_pointer()
        .when(is_selected, |d| d.bg(p.selection))
        .hover(|d| d.bg(p.accent))
        .on_click(state.click(cx, move |s, _| s.select(hwnd)))
        .child(
            div()
                .w(px(150.))
                .flex_shrink_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .child(div().text_sm().child(row.app.clone()))
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(format!("pid {}", row.pid)),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_sm()
                .child(row.title.clone()),
        )
        .child(widgets::cell_w(format!("{}, {}", row.x, row.y), 140., p))
        .child(widgets::cell_w(format!("{}×{}", row.w, row.h), 110., p))
        .child(
            div()
                .w(px(70.))
                .flex_shrink_0()
                .flex()
                .gap_1()
                .text_xs()
                .when(row.topmost, |d| d.child(tag("置顶", p.primary)))
                .when(row.minimized, |d| d.child(tag("最小化", p.muted))),
        )
}

fn tag(label: &str, color: Hsla) -> impl IntoElement {
    div()
        .px_1()
        .rounded(px(4.))
        .border_1()
        .border_color(color)
        .text_color(color)
        .child(label.to_string())
}