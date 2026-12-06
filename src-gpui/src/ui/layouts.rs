//! 布局页：内置/自定义布局列表 + 区域预览（点区域即套用到选中窗口）。

use gpui_kit::prelude::*;

use super::widgets::{self, Palette};
use crate::app::AppState;
use gpui_kit::*;
use winsnap_core::layouts::Layout;

pub fn render(state: &mut AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let layouts = state.layouts.clone();
    let selected = state.layout_sel;
    let target = state
        .selected_row()
        .map(|r| format!("{} — {}", r.app, r.title))
        .unwrap_or_else(|| "未选中窗口".to_string());

    let mut list = div()
        .id("layout-list")
        .flex()
        .flex_col()
        .gap_2()
        .w(px(232.))
        .flex_shrink_0()
        .h_full()
        .overflow_y_scroll();
    for (i, layout) in layouts.iter().enumerate() {
        let active = i == selected;
        list = list.child(
            div()
                .id(SharedString::from(format!("layout-{i}")))
                .flex()
                .flex_col()
                .gap_1()
                .px_3()
                .py_3()
                .rounded(px(10.))
                .border_1()
                .border_color(if active { p.primary } else { p.border })
                .bg(if active { p.selection } else { p.sidebar })
                .cursor_pointer()
                .hover(|d| d.bg(p.accent))
                .on_click(state.click(cx, move |s, _| s.layout_sel = i))
                .child(div().text_sm().child(layout.name.clone()))
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(format!("{} 个区域", layout.zones.len())),
                ),
        );
    }

    let preview: AnyElement = match layouts.get(selected) {
        Some(layout) => canvas(layout, state, cx, p).into_any_element(),
        None => div()
            .text_sm()
            .text_color(p.muted)
            .child("没有可选布局")
            .into_any_element(),
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .gap_3()
        .child(widgets::title("布局", "区域预设 · 点区域把选中窗口套进去", p))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h_0()
                .gap_4()
                .child(list)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .child(preview),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .child(format!("当前目标：{target}")),
        )
}

fn canvas(
    layout: &Layout,
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
) -> impl IntoElement {
    let mut canvas = div()
        .relative()
        .w_full()
        .h(px(380.))
        .overflow_hidden()
        .rounded(px(12.))
        .bg(p.bg)
        .border_1()
        .border_color(p.border);

    for (i, zone) in layout.zones.iter().enumerate() {
        let zone = *zone;
        canvas = canvas.child(
            div()
                .id(SharedString::from(format!("zone-{i}")))
                .absolute()
                .left(relative(zone.x as f32))
                .top(relative(zone.y as f32))
                .w(relative(zone.w as f32))
                .h(relative(zone.h as f32))
                .border_1()
                .border_color(p.primary)
                .bg(p.sidebar)
                .cursor_pointer()
                .hover(|d| d.bg(p.accent))
                .on_click(state.click(cx, move |s, _| s.apply_zone(zone)))
                .child(
                    div()
                        .p_2()
                        .text_xs()
                        .text_color(p.muted)
                        .child(format!("区域 {}", i + 1)),
                ),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_sm()
                .child(format!("{} · 共 {} 个区域", layout.name, layout.zones.len())),
        )
        .child(canvas)
}