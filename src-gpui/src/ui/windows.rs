//! 窗口页：指标卡 + 窗口表格 + 右侧详情/动作面板。

use super::widgets::{self, Palette};
use crate::app::{AppState, TreeLead, WindowRow};
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;

pub fn render(state: &mut AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let rows: Vec<WindowRow> = state.visible_rows().into_iter().cloned().collect();
    let selected = state.selected;
    let status = state.status.clone();
    let selected_row = state.selected_row().cloned();
    let total = rows.len();
    let all = state.rows.len();
    let filtered = !state.query.trim().is_empty();
    let pinned = rows.iter().filter(|r| r.topmost).count();
    let minimized = rows.iter().filter(|r| r.minimized).count();

    div()
        .flex()
        .flex_col()
        .size_full()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(stat(
                    p,
                    p.primary,
                    "可见窗口",
                    total.to_string(),
                    &if filtered {
                        format!("匹配 {total} / {all}")
                    } else {
                        "每秒自动刷新".to_string()
                    },
                ))
                .child(stat(p, p.warning, "已置顶", pinned.to_string(), "Alt+T 切换"))
                .child(stat(p, p.success, "最小化", minimized.to_string(), "可一键还原"))
                .child(stat(
                    p,
                    p.muted,
                    "已选中",
                    if selected_row.is_some() { "1" } else { "0" }.to_string(),
                    "用于摆位",
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .flex_1()
                .min_h_0()
                .child(table(state, cx, p, &rows, selected))
                // 字号 ≥140% 或窗口较窄时收起详情面板，把宽度让给列表
                .when(state.settings.show_details && widgets::font_scale() < 1.4, |d| {
                    d.child(detail(state, cx, p, selected_row))
                }),
        )
        .child(div().text_size(px(widgets::fs(widgets::FONT_SMALL))).text_color(p.faint).child(status))
}

fn stat(p: &Palette, color: Hsla, label: &str, value: String, caption: &str) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .flex_1()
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
                .gap_2()
                .child(widgets::dot(color))
                .child(div().text_size(px(widgets::fs(widgets::FONT_SMALL))).text_color(p.muted).child(label.to_string())),
        )
        .child(
            div()
                .text_size(px(widgets::fs(widgets::FONT_METRIC)))
                .font_weight(FontWeight::MEDIUM)
                .child(value),
        )
        .child(div().text_size(px(widgets::fs(widgets::FONT_SMALL))).text_color(p.faint).child(caption.to_string()))
}

fn table(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    _rows: &[WindowRow],
    selected: Option<isize>,
) -> impl IntoElement {
    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px(px(10.))
        .h(px(34.))
        .flex_shrink_0()
        .border_b_1()
        .border_color(p.border)
        .text_size(px(widgets::fs(widgets::FONT_SMALL)))
        .text_color(p.muted)
        .child(header_cell(state, cx, p, "应用", 0, Some(widgets::wscale(state.col_app)), Some(0), false))
        .child(header_cell(state, cx, p, "标题", 1, None, Some(1), false))
        .child(header_cell(state, cx, p, "位置", 2, Some(widgets::wscale(state.col_pos)), None, true))
        .child(header_cell(state, cx, p, "尺寸", 3, Some(widgets::wscale(state.col_size)), Some(2), true))
        .child(div().w(px(80.)).flex_shrink_0().child("状态"));

    let mut list = div()
        .id("win-rows")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll();
    // 0 按应用分组 / 1 进程树 / 2 平铺列表
    match state.view_mode {
        0 => {
            for (app, group_rows, collapsed) in state.groups() {
                let color = widgets::app_color(&app);
                list = list.child(group_header(
                    state,
                    cx,
                    p,
                    &app,
                    group_rows.len(),
                    collapsed,
                    color,
                ));
                if !collapsed {
                    for row in &group_rows {
                        list = list.child(row_el(state, cx, p, row, selected == Some(row.hwnd), None, None));
                    }
                }
            }
        }
        1 => {
            for tree_row in state.tree_rows() {
                list = list.child(row_el(
                    state,
                    cx,
                    p,
                    &tree_row.row,
                    selected == Some(tree_row.row.hwnd),
                    Some(tree_row.depth),
                    Some(tree_row.lead),
                ));
            }
        }
        _ => {
            for row in state.filtered_rows() {
                list = list.child(row_el(state, cx, p, row, selected == Some(row.hwnd), None, None));
            }
        }
    }

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .rounded(px(widgets::RADIUS_CARD))
        .bg(p.panel)
        .border_1()
        .border_color(p.border)
        .child(header)
        .child(list)
}

/// Argus 的树行折叠键（`cells.rs:1100-1130,1255-1261`）：18 的按钮、右箭头 12，
/// 展开时转 90°；没有子进程的行用 14 的占位对齐。
fn tree_lead(
    lead: TreeLead,
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
) -> AnyElement {
    match lead {
        TreeLead::Spacer => div().w(px(14.)).flex_shrink_0().into_any_element(),
        TreeLead::Fold { pid, expanded } => {
            let hover = p.hover;
            let ink = p.fg;
            div()
                .id(SharedString::from(format!("tree-{pid}")))
                .flex_shrink_0()
                .w(px(18.))
                .h(px(18.))
                .mr(px(-4.))
                .rounded(px(3.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |d| d.bg(hover).text_color(ink))
                // 按下不传给行：折叠不会被行双击再翻一次（Argus 同款处理）
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(state.click(cx, move |this, _| this.toggle_tree(pid)))
                .child(
                    Icon::new(AssetIcon::ChevronRight)
                        .size(px(12.))
                        .text_color(p.muted)
                        .when(expanded, |i| {
                            i.rotate(gpui_kit::gpui::radians(std::f32::consts::FRAC_PI_2))
                        }),
                )
                .into_any_element()
        }
    }
}

fn row_el(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    row: &WindowRow,
    is_selected: bool,
    depth: Option<u8>,
    lead: Option<TreeLead>,
) -> impl IntoElement {
    let hwnd = row.hwnd;
    div()
        .id(SharedString::from(format!("row-{hwnd}")))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .pl(px(10. + f32::from(depth.unwrap_or(0)) * 20.))
        .pr(px(10.))
        .h(px(30.))
        .flex_shrink_0()
        .cursor_pointer()
        .when(is_selected, |d| d.bg(p.accent_soft).border_l_2().border_color(p.primary))
        .hover(|d| d.bg(p.hover))
        .active(move |d| d.bg(p.press))
        // 单击选中；双击把目标窗口切到前台（Argus 双击条目的同构交互）
        .on_click(cx.listener(move |this: &mut AppState, ev: &ClickEvent, _window, cx| {
            this.select(hwnd);
            if let ClickEvent::Mouse(m) = ev {
                if m.down.click_count == 2 {
                    winsnap_core::ops::activate_hwnd(hwnd);
                }
            }
            cx.notify();
        }))
        // 右键：选中该行并在光标处打开菜单
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this: &mut AppState, ev: &MouseDownEvent, _window, cx| {
                this.open_menu(f32::from(ev.position.x), f32::from(ev.position.y), hwnd);
                cx.notify();
            }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .w(px(widgets::wscale(state.col_app)))
                .flex_shrink_0()
                .when_some(lead, |d, lead| d.child(tree_lead(lead, state, cx, p)))
                .child(app_icon(state, &row.app, 18.))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(px(widgets::fs(widgets::FONT_BASE)))
                        .child(row.app.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                        .text_color(p.faint)
                        .child(row.pid.to_string()),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(widgets::fs(widgets::FONT_BASE)))
                .child(row.title.clone()),
        )
        .child(
            div()
                .w(px(widgets::wscale(state.col_pos)))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .font(widgets::mono_font())
                .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                .text_color(p.muted)
                .child(format!("{}, {}", row.x, row.y)),
        )
        .child(
            div()
                .w(px(widgets::wscale(state.col_size)))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .font(widgets::mono_font())
                .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                .text_color(p.muted)
                .child(format!("{}×{}", row.w, row.h)),
        )
        .child(
            div()
                .w(px(80.))
                .flex_shrink_0()
                .flex()
                .flex_row()
                .gap_1()
                .when(row.topmost, |d| {
                    d.child(widgets::chip("置顶", p.warning, p))
                })
                .when(row.minimized, |d| {
                    d.child(widgets::chip("最小化", p.muted, p))
                }),
        )
}

fn detail(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    row: Option<WindowRow>,
) -> impl IntoElement {
    let inner: AnyElement = match row {
        Some(row) => detail_body(state, cx, p, row).into_any_element(),
        None => div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .flex_1()
            .min_h(px(220.))
            .gap_3()
            .child(
                div()
                    .w(px(56.))
                    .h(px(56.))
                    .rounded_full()
                    .bg(p.panel_alt)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Icon::new(IconName::PanelRight).size(px(26.)).text_color(p.muted)),
            )
            .child(
                div()
                    .text_size(px(widgets::fs(widgets::FONT_BASE)))
                    .text_color(p.muted)
                    .child("在左侧点选一个窗口"),
            )
            .child(
                div()
                    .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                    .text_color(p.faint)
                    .child("选中后可置顶、还原、居中、整屏或贴左右半屏"),
            )
            .into_any_element(),
    };

    div()
        .flex()
        .flex_col()
        .gap_3()
        .w(px(320.))
        .flex_shrink_0()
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
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(Icon::new(IconName::PanelRight).size(px(16.)).text_color(p.muted))
                        .child(div().text_size(px(widgets::fs(widgets::FONT_SMALL))).text_color(p.muted).child("当前窗口")),
                ),
        )
        .child(inner)
}

fn detail_body(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    row: WindowRow,
) -> impl IntoElement {
    let status = if row.topmost {
        "置顶"
    } else if row.minimized {
        "最小化"
    } else {
        "普通"
    };
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(app_icon(state, &row.app, 32.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(widgets::fs(widgets::FONT_TITLE)))
                                .font_weight(FontWeight::MEDIUM)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(row.app.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                                .text_color(p.faint)
                                .child(format!("PID {}", row.pid)),
                        ),
                ),
        )
        .child(
            div()
                .text_size(px(widgets::fs(widgets::FONT_BASE)))
                .text_color(p.muted)
                .overflow_hidden()
                .child(row.title.clone()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .child(widgets::kv("位置", format!("{}, {}", row.x, row.y), true, p))
                .child(widgets::kv("尺寸", format!("{}×{}", row.w, row.h), true, p))
                .child(widgets::kv("状态", status.to_string(), false, p)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(div().w(px(128.)).child(widgets::icon_button(
                    "d-topmost",
                    IconName::Star,
                    "置顶 / 取消",
                    false,
                    p,
                    state.click(cx, |s, _| s.toggle_topmost()),
                )))
                .child(div().w(px(128.)).child(widgets::icon_button(
                    "d-restore",
                    IconName::RotateCw,
                    "还原",
                    false,
                    p,
                    state.click(cx, |s, _| s.restore()),
                )))
                .child(div().w(px(128.)).child(widgets::icon_button(
                    "d-center",
                    IconName::Frame,
                    "居中",
                    false,
                    p,
                    state.click(cx, |s, _| s.apply_align("center")),
                )))
                .child(div().w(px(128.)).child(widgets::icon_button(
                    "d-full",
                    IconName::Maximize,
                    "整屏",
                    false,
                    p,
                    state.click(cx, |s, _| s.apply_align("full")),
                )))
                .child(div().w(px(128.)).child(widgets::icon_button(
                    "d-left",
                    IconName::PanelLeft,
                    "左半",
                    false,
                    p,
                    state.click(cx, |s, _| s.apply_align("left")),
                )))
                .child(div().w(px(128.)).child(widgets::icon_button(
                    "d-right",
                    IconName::PanelRight,
                    "右半",
                    false,
                    p,
                    state.click(cx, |s, _| s.apply_align("right")),
                ))),
        )
}

/// 有真实图标就画图标，取不到退回首字母色块
fn app_icon(state: &AppState, app: &str, size: f32) -> AnyElement {
    match state.icons.get(app).and_then(|cached| cached.clone()) {
        Some(image) => img(image)
            .w(px(size))
            .h(px(size))
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        None => widgets::app_badge(app, size).into_any_element(),
    }
}

/// 分组头：折叠箭头 + 应用名 + 窗口数
fn group_header(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    app: &str,
    count: usize,
    collapsed: bool,
    color: Hsla,
) -> impl IntoElement {
    let name = app.to_string();
    let chevron = if collapsed {
        IconName::ChevronRight
    } else {
        IconName::ChevronDown
    };
    div()
        .id(SharedString::from(format!("grp-{app}")))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px(px(10.))
        .h(px(28.))
        .flex_shrink_0()
        .bg(p.panel_alt)
        .border_b_1()
        .border_color(p.border)
        .cursor_pointer()
        .hover(move |d| d.bg(p.hover))
        .on_click(state.click(cx, move |this, _| this.toggle_group(&name)))
        .child(Icon::new(chevron).size(px(12.)).text_color(p.muted))
        .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(color))
        .child(
            div()
                .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.fg)
                .child(app.to_string()),
        )
        .child(
            div()
                .text_size(px(widgets::fs(widgets::FONT_TINY)))
                .text_color(p.faint)
                .child(count.to_string()),
        )
}

/// 可点击排序、右侧可拖动列宽的表头单元格
fn header_cell(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    label: &'static str,
    sort_col: u8,
    width: Option<f32>,
    drag_col: Option<u8>,
    right: bool,
) -> impl IntoElement {
    let active = state.sort.map(|(c, _)| c == sort_col).unwrap_or(false);
    let desc = state.sort.map(|(c, d)| c == sort_col && d).unwrap_or(false);
    let hover_bg = p.hover;
    let mut label_el = div()
        .id(SharedString::from(format!("sort-{sort_col}")))
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .flex_1()
        .min_w_0()
        .cursor_pointer()
        .text_color(if active { p.fg } else { p.muted })
        .hover(move |d| d.text_color(p.fg))
        .on_click(state.click(cx, move |s, _| s.toggle_sort(sort_col)))
        .child(label);
    if right {
        label_el = label_el.justify_end();
    }
    if active {
        label_el = label_el.child(
            Icon::new(if desc {
                IconName::ChevronDown
            } else {
                IconName::ChevronUp
            })
            .size(px(12.)),
        );
    }

    let mut cell = div()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .h_full()
        .child(label_el);
    if let Some(w) = width {
        cell = cell.w(px(w)).flex_shrink_0();
    } else {
        cell = cell.flex_1().min_w_0();
    }
    if let Some(col) = drag_col {
        cell = cell.child(
            div()
                .id(SharedString::from(format!("col-drag-{col}")))
                .absolute()
                .right_0()
                .top_0()
                .h_full()
                .w(px(6.))
                .cursor_pointer()
                .hover(move |d| d.bg(hover_bg))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this: &mut AppState, ev: &MouseDownEvent, _w, cx| {
                        this.begin_col_drag(col, f32::from(ev.position.x));
                        cx.notify();
                    }),
                ),
        );
    }
    cell
}
