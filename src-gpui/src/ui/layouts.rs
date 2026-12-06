//! 布局页：左侧布局卡（带缩略图）+ 大区域预览，点区域套用到选中窗口。

use super::widgets::{self, Palette};
use crate::app::AppState;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;
use winsnap_core::layouts::Layout;

pub fn render(state: &mut AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let layouts = state.layouts.clone();
    let selected = state.layout_sel;
    let target = state
        .selected_row()
        .map(|r| format!("{} — {}", r.app, r.title))
        .unwrap_or_else(|| "未选中窗口".to_string());
    let has_target = state.selected_row().is_some();

    let mut list = div()
        .id("layout-list")
        .flex()
        .flex_col()
        .gap_2()
        .w(px(280.))
        .flex_shrink_0()
        .h_full()
        .overflow_y_scroll();
    for (i, layout) in layouts.iter().enumerate() {
        let active = i == selected;
        list = list.child(
            div()
                .id(SharedString::from(format!("layout-{i}")))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .p_2()
                .rounded(px(widgets::RADIUS_CARD))
                .border_1()
                .border_color(if active { p.primary } else { p.border })
                .bg(if active { p.accent_soft } else { p.panel })
                .cursor_pointer()
                .hover(|d| d.bg(p.accent))
                .on_click(state.click(cx, move |s, _| s.layout_sel = i))
                .child(mini_map(layout, p))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(widgets::FONT_BASE))
                                .font_weight(FontWeight::MEDIUM)
                                .child(layout.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(widgets::FONT_SMALL))
                                .text_color(p.muted)
                                .child(format!("{} 个区域", layout.zones.len())),
                        ),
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
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::MEDIUM)
                                .child("布局"),
                        )
                        .child(
                            div()
                                .text_size(px(widgets::FONT_SMALL))
                                .text_color(p.muted)
                                .child("内置预设与应用 · 点区域把选中窗口套进去"),
                        ),
                )
                .child(widgets::chip(
                    if has_target { "已选中窗口" } else { "先在窗口页选一个窗口" },
                    if has_target { p.success } else { p.warning },
                    p,
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h_0()
                .gap_3()
                .child(list)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap_3()
                        .child(preview),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(Icon::new(IconName::Info).size(px(12.)).text_color(p.muted))
                .child(
                    div()
                        .text_size(px(widgets::FONT_SMALL))
                        .text_color(p.muted)
                        .child(format!("当前目标：{target}")),
                ),
        )
}

/// 布局卡左侧的小缩略图
fn mini_map(layout: &Layout, p: &Palette) -> impl IntoElement {
    let mut map = div()
        .relative()
        .w(px(64.))
        .h(px(40.))
        .flex_shrink_0()
        .rounded(px(5.))
        .bg(p.bg)
        .border_1()
        .border_color(p.border);
    for zone in &layout.zones {
        map = map.child(
            div()
                .absolute()
                .left(relative(zone.x as f32))
                .top(relative(zone.y as f32))
                .w(relative(zone.w as f32))
                .h(relative(zone.h as f32))
                .border_1()
                .border_color(p.primary),
        );
    }
    map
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
        .flex_1()
        .min_h(px(240.))
        .overflow_hidden()
        .rounded(px(widgets::RADIUS_CARD))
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
                .bg(p.panel)
                .cursor_pointer()
                .hover(|d| d.bg(p.accent))
                .on_click(state.click(cx, move |s, _| s.apply_zone(zone)))
                .child(
                    div()
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(widgets::FONT_SMALL))
                                .text_color(p.muted)
                                .child(format!("区域 {}", i + 1)),
                        )
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(widgets::FONT_SMALL))
                                .text_color(p.muted)
                                .child(format!(
                                    "{:.0}% × {:.0}%",
                                    zone.w * 100.0,
                                    zone.h * 100.0
                                )),
                        ),
                ),
        );
    }

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(widgets::FONT_BASE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(format!("{} · {} 个区域", layout.name, layout.zones.len())),
                )
                .child(
                    div()
                        .text_size(px(widgets::FONT_SMALL))
                        .text_color(p.muted)
                        .child("点任意区域应用"),
                ),
        )
        .child(canvas)
}
