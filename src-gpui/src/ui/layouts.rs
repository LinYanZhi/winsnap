//! 布局页：左侧布局卡（带缩略图）+ 大区域预览，点区域套用到选中窗口。

use super::widgets::{self, Palette};
use crate::app::AppState;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::sync::Mutex;
use winsnap_core::layouts::Layout;

/// 画布在窗口里的位置（由 prepaint 回调写入）
static CANVAS: Mutex<Option<(f32, f32, f32, f32)>> = Mutex::new(None);

/// 供拖拽画分区读取画布矩形。
pub fn canvas_bounds() -> Option<(f32, f32, f32, f32)> {
    *CANVAS.lock().unwrap()
}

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
                                .text_size(px(widgets::fs(widgets::FONT_BASE)))
                                .font_weight(FontWeight::MEDIUM)
                                .child(layout.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(widgets::fs(widgets::FONT_SMALL)))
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
                                .text_size(px(widgets::fs(widgets::FONT_SMALL)))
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
                        .child(preview)
                        .child(zone_editor(layouts.get(selected), state, cx, p)),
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
                        .text_size(px(widgets::fs(widgets::FONT_SMALL)))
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
        .child(div().absolute().top_0().left_0().size_full())
        .on_children_prepainted(|children, _window, _cx| {
            if let Some(b) = children.first() {
                *CANVAS.lock().unwrap() = Some((
                    f32::from(b.origin.x),
                    f32::from(b.origin.y),
                    f32::from(b.size.width),
                    f32::from(b.size.height),
                ));
            }
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this: &mut AppState, ev: &MouseDownEvent, _w, cx| {
                if this.drawing {
                    this.draw_start = Some((f32::from(ev.position.x), f32::from(ev.position.y)));
                    this.draw_now = this.draw_start;
                    cx.notify();
                }
            }),
        )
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
                .on_click(cx.listener(move |s: &mut AppState, ev: &ClickEvent, _w, cx| {
                    if s.drawing {
                        if let ClickEvent::Mouse(m) = ev {
                            s.draw_click(
                                f32::from(m.up.position.x),
                                f32::from(m.up.position.y),
                            );
                        }
                    } else {
                        s.apply_zone(zone);
                    }
                    cx.notify();
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this: &mut AppState, ev: &MouseDownEvent, _w, cx| {
                        if this.drawing {
                            this.draw_start =
                                Some((f32::from(ev.position.x), f32::from(ev.position.y)));
                            this.draw_now = this.draw_start;
                            cx.notify();
                        }
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this: &mut AppState, _ev: &MouseUpEvent, _w, cx| {
                        crate::app::dlog("zone mouse up");
                        this.finish_draw();
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                                .text_color(p.muted)
                                .child(format!("区域 {}", i + 1)),
                        )
                        .child(
                            div()
                                .font(widgets::mono_font())
                                .text_size(px(widgets::fs(widgets::FONT_SMALL)))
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

    // 绘制模式：把拖出来的矩形显示成预览
    if state.drawing {
        if let (Some(a), Some(b), Some((ox, oy, cw, ch))) =
            (state.draw_start, state.draw_now, canvas_bounds())
        {
            let x0 = ((a.0.min(b.0) - ox) / cw).clamp(0.0, 1.0);
            let y0 = ((a.1.min(b.1) - oy) / ch).clamp(0.0, 1.0);
            let w = ((a.0.max(b.0) - a.0.min(b.0)) / cw).clamp(0.0, 1.0);
            let h = ((a.1.max(b.1) - a.1.min(b.1)) / ch).clamp(0.0, 1.0);
            canvas = canvas.child(
                div()
                    .absolute()
                    .left(relative(x0))
                    .top(relative(y0))
                    .w(relative(w.max(0.01)))
                    .h(relative(h.max(0.01)))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(p.primary)
                    .bg(p.accent_soft),
            );
        }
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
                        .text_size(px(widgets::fs(widgets::FONT_BASE)))
                        .font_weight(FontWeight::MEDIUM)
                        .child(format!("{} · {} 个区域", layout.name, layout.zones.len())),
                )
                .child(
                    div()
                        .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                        .text_color(p.muted)
                        .child("点任意区域应用"),
                ),
        )
        .child(canvas)
}

/// 分区编辑：选中分区 → 数值微调 / 新增 / 删除（存回 layouts.json）
fn zone_editor(
    layout: Option<&Layout>,
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
) -> AnyElement {
    let Some(layout) = layout else {
        return div().into_any_element();
    };
    let sel = state.zone_sel.unwrap_or(0).min(layout.zones.len().saturating_sub(1));

    let mut chips = div().flex().flex_row().flex_wrap().gap_2();
    for (i, z) in layout.zones.iter().enumerate() {
        let active = i == sel;
        chips = chips.child(
            div()
                .id(SharedString::from(format!("zone-chip-{i}")))
                .px_2()
                .py_1()
                .rounded(px(widgets::RADIUS_CONTROL))
                .border_1()
                .border_color(if active { p.primary } else { p.border })
                .when(active, |d| d.bg(p.accent_soft))
                .cursor_pointer()
                .hover(move |d| d.bg(p.hover))
                .on_click(state.click(cx, move |s, _| s.zone_sel = Some(i)))
                .child(
                    div()
                        .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                        .child(format!(
                            "区域 {}  {}×{}",
                            i + 1,
                            pct(z.w),
                            pct(z.h)
                        )),
                ),
        );
    }

    let zone = layout.zones.get(sel).cloned();
    let mut steps = div().flex().flex_row().flex_wrap().items_center().gap_4();
    for (label, part) in [("左", 0usize), ("上", 1), ("宽", 2), ("高", 3)] {
        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                    .text_color(p.muted)
                    .child(label),
            )
            .child(div().w(px(40.)).text_size(px(widgets::fs(widgets::FONT_SMALL))).child(
                zone.map(|z| match part {
                    0 => pct(z.x),
                    1 => pct(z.y),
                    2 => pct(z.w),
                    _ => pct(z.h),
                })
                .unwrap_or_else(|| "-".to_string()),
            ));
        for (sign, text) in [(-1.0f64, "−"), (1.0, "+")] {
            row = row.child(
                div()
                    .id(SharedString::from(format!("zone-{part}-{text}")))
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(22.))
                    .h(px(22.))
                    .rounded(px(widgets::RADIUS_CONTROL))
                    .border_1()
                    .border_color(p.border)
                    .cursor_pointer()
                    .hover(move |d| d.bg(p.hover))
                    .on_click(state.click(cx, move |s, _| s.bump_zone(part, sign * 0.05)))
                    .child(div().text_size(px(widgets::fs(widgets::FONT_SMALL))).child(text)),
            );
        }
        steps = steps.child(row);
    }

    let panel = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded(px(widgets::RADIUS_CARD))
        .bg(p.panel)
        .border_1()
        .border_color(p.border)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(widgets::fs(widgets::FONT_TITLE)))
                        .font_weight(FontWeight::MEDIUM)
                        .child("分区编辑"),
                )
                .child(
                    div()
                        .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                        .text_color(p.muted)
                        .child("步进 5%，修改即时存进 layouts.json"),
                ),
        )
        .child(chips)
        .child(steps)
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(widgets::icon_button(
                    "zone-add",
                    IconName::Plus,
                    "拖拽画分区",
                    false,
                    p,
                    state.click(cx, |this, _| this.start_draw()),
                ))
                .child(widgets::icon_button(
                    "zone-del",
                    IconName::Minus,
                    "删除分区",
                    false,
                    p,
                    state.click(cx, |this, _| this.del_zone()),
                )),
        );
    panel.into_any_element()
}

fn pct(v: f64) -> String {
    format!("{:.0}%", v * 100.0)
}
