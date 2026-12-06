//! 主界面：照 Argus 的窗口顶栏（品牌 / 居中搜索 / 图钉 + 三个系统按钮）、
//! 横向标签页、内容区、状态栏。
//!
//! 顶栏按钮簇参照 Argus `caption.rs`：四个 46×32 的按钮贴着右上角，
//! 图钉在最左（置顶时实心高亮），最小化 / 最大化和关闭走原生窗口控制区。

pub mod layouts;
pub mod settings;
pub mod widgets;
pub mod windows;

use std::time::Duration;

use crate::app::{AppState, Flag, Page};
use gpui_kit::component::input::Input;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;

use widgets::Palette;

/// 与 Argus 一致的标题栏按钮尺寸
const CAPTION_W: f32 = 46.;
const CAPTION_H: f32 = 32.;
/// 顶栏总高（Argus：48）
const TITLE_H: f32 = 48.;

impl Render for AppState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::of(cx);
        let page = self.page;
        let count = self.rows.len();
        let pinned = self.rows.iter().filter(|r| r.topmost).count();
        let minimized = self.rows.iter().filter(|r| r.minimized).count();
        let maximized = window.is_maximized();
        let page_idx = page.index();
        let menu = self.menu;
        let rate_menu = self.rate_menu;

        let body = match page {
            Page::Windows => windows::render(self, cx, &p).into_any_element(),
            Page::Layouts => layouts::render(self, cx, &p).into_any_element(),
            Page::Settings => settings::render(self, cx, &p).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .relative()
            .bg(p.bg)
            .text_color(p.fg)
            // §1 字体族：正文 Segoe UI Variable Text → Segoe UI → Microsoft YaHei UI
            .font(Font {
                family: "Segoe UI Variable Text".into(),
                fallbacks: Some(FontFallbacks::from_fonts(vec![
                    "Segoe UI".to_string(),
                    "Microsoft YaHei UI".to_string(),
                ])),
                ..Font::default()
            })
            .on_action(cx.listener(|this, _: &crate::app::NextTab, _, cx| {
                this.next_tab(1);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &crate::app::PrevTab, _, cx| {
                this.next_tab(-1);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &crate::app::Page1, _, cx| {
                this.go_page(Page::Windows);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &crate::app::Page2, _, cx| {
                this.go_page(Page::Layouts);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &crate::app::Page3, _, cx| {
                this.go_page(Page::Settings);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &crate::app::FocusSearch, window, cx| {
                this.focus_search(window, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::app::ClearSearch, window, cx| {
                if this.close_ask {
                    this.close_ask = false;
                } else if this.menu.is_some() {
                    this.close_menu();
                } else if this.rate_menu {
                    this.close_rate_menu();
                } else {
                    this.clear_search(window, cx);
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &crate::app::SelectNext, _, cx| {
                this.move_selection(1);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &crate::app::SelectPrev, _, cx| {
                this.move_selection(-1);
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.col_drag.is_some() {
                    this.drag_col(f32::from(ev.position.x));
                    cx.notify();
                } else if this.drawing {
                    this.draw_point(f32::from(ev.position.x), f32::from(ev.position.y));
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, cx| {
                this.end_col_drag();
                this.finish_draw();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &crate::app::ActivateSelected, _, cx| {
                this.activate_selected();
                cx.notify();
            }))
            .child(title_row(self, cx, &p, maximized))
            .child(tab_bar(self, cx, &p, count, pinned, minimized))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .px_4()
                            .py_3()
                            // Argus 页面入场：250 ms ease_enter，从右侧 32 px 滑入
                            .with_animation(
                                SharedString::from(format!("page-{page_idx}")),
                                Animation::new(if cx.reduce_motion() {
                                    Duration::ZERO
                                } else {
                                    Duration::from_millis(250)
                                })
                                .with_easing(widgets::ease_enter()),
                                |el, t| el.ml(px(32.0 * (1.0 - t))),
                            )
                            .child(body),
                    ),
            )
            .child(status_bar(self, cx, &p, count))
            .when(rate_menu, |d| d.child(rate_menu_overlay(self, cx, &p)))
            .when_some(menu, |d, pos| d.child(context_menu(self, cx, &p, pos)))
            .when(self.close_ask, |d| d.child(close_dialog(self, cx, &p)))
    }
}

/// 顶栏：左侧品牌、居中搜索、右侧按钮簇（图钉 + 最小化/最大化/关闭）。
fn title_row(
    state: &mut AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    maximized: bool,
) -> impl IntoElement {
    div()
        .id("title-row")
        .flex()
        .flex_row()
        .w_full()
        .h(px(widgets::grow(TITLE_H, widgets::FONT_TITLE)))
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .h_full()
                        .px_4()
                        // 品牌区整块可拖动窗口
                        .window_control_area(WindowControlArea::Drag)
                        .child(img(state.logo.clone()).w(px(24.)).h(px(24.)))
                        .child(
                            div()
                                .text_size(px(widgets::FONT_TITLE))
                                .child("winsnap"),
                        ),
                )
                .child(drag_fill())
                .child(search_box(state, p))
                .child(drag_fill()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .h_full()
                .flex_shrink_0()
                .child(caption_buttons(state, cx, p, maximized))
                // 按钮下方留一条可拖拽的带子（Argus 同款）
                .child(
                    div()
                        .w_full()
                        .flex_grow(1.)
                        .window_control_area(WindowControlArea::Drag),
                ),
        )
}

fn drag_fill() -> Div {
    div()
        .flex_grow(1.)
        .h_full()
        .window_control_area(WindowControlArea::Drag)
}

/// 顶栏中间的搜索框：图标 + 输入框 + Ctrl+F 提示
fn search_box(state: &AppState, p: &Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .w(px(440.))
        .h(px(32.))
        .px_3()
        .rounded(px(widgets::RADIUS_CONTROL))
        .bg(p.control)
        .border_1()
        .border_color(p.border)
        .child(Icon::new(IconName::Search).size(px(13.)).text_color(p.muted))
        .child(
            div().flex_1().min_w_0().child(
                Input::new(&state.search)
                    .appearance(false)
                    .bordered(false)
                    .h(px(26.))
                    .w_full(),
            ),
        )
        .child(
            div()
                .px_2()
                .py_1()
                .rounded(px(5.))
                .bg(p.panel_alt)
                .text_size(px(widgets::FONT_TINY))
                .text_color(p.muted)
                .child("Ctrl+F"),
        )
}

/// 图钉 + 最小化 + 最大化/还原 + 关闭，四个 46×32
fn caption_buttons(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    maximized: bool,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .h(px(CAPTION_H))
        .flex_shrink_0()
        .child(pin_button(state, cx, p))
        .child(caption_button(
            "caption-min",
            WindowControlArea::Min,
            IconName::WindowMinimize,
            p.accent,
            p.fg,
            p.fg,
        ))
        .child(caption_button(
            "caption-max",
            WindowControlArea::Max,
            if maximized {
                IconName::WindowRestore
            } else {
                IconName::WindowMaximize
            },
            p.accent,
            p.fg,
            p.fg,
        ))
        .child(close_button(state, cx, p))
}

fn caption_button(
    id: &'static str,
    area: WindowControlArea,
    glyph: IconName,
    hover_bg: Hsla,
    hover_fg: Hsla,
    ink: Hsla,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_shrink_0()
        .w(px(CAPTION_W))
        .h(px(CAPTION_H))
        .flex()
        .items_center()
        .justify_center()
        .text_color(ink)
        .hover(move |d| d.bg(hover_bg).text_color(hover_fg))
        .window_control_area(area)
        .tooltip(move |window, cx| {
            let text = match id {
                "caption-min" => "最小化",
                "caption-close" => "关闭",
                _ => "最大化 / 还原",
            };
            Tooltip::new(text).build(window, cx)
        })
        .child(Icon::new(glyph).size(px(14.)))
}

fn pin_button(state: &AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    use gpui_kit::assets::IconName as AssetIcon;
    let on = state.settings.gui_on_top;
    let flash = Hsla { a: 0.30, ..p.primary };
    div()
        .id("caption-on-top")
        .flex_shrink_0()
        .w(px(CAPTION_W))
        .h(px(CAPTION_H))
        .flex()
        .items_center()
        .justify_center()
        .text_color(p.fg)
        .cursor_pointer()
        .hover(move |d| d.bg(p.accent))
        .tooltip(|window, cx| Tooltip::new("置顶 winsnap 窗口").build(window, cx))
        .on_click(state.click(cx, |this, _| {
            this.set_flag(Flag::GuiOnTop, !this.settings.gui_on_top);
        }))
        .child(
            Icon::new(AssetIcon::Pin)
                .size(px(14.))
                .text_color(if on { p.primary } else { p.fg }),
        )
        // 切换瞬间的强调色脉冲（250 ms，和 Argus 的图标动效同量级）
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .rounded(px(widgets::RADIUS_CONTROL))
                .with_animation(
                    SharedString::from(format!("pin-flash-{on}")),
            Animation::new(if cx.reduce_motion() { Duration::ZERO } else { Duration::from_millis(250) }).with_easing(widgets::ease_move()),
                    move |el, t| el.bg(Hsla { a: 0.30 * (1.0 - t), ..flash }),
                ),
        )
}

const TAB_PAD: f32 = 12.0;

fn tab_bar(
    state: &mut AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    _count: usize,
    _pinned: usize,
    _minimized: usize,
) -> impl IntoElement {
    let current = state.page;
    let from_idx = (state.page_from.round() as usize).min(Page::ALL.len() - 1);
    let to_idx = current.index();

    // 标签宽度自适应：图标 16 + 间距 8 + 文字 + 左右内边距 24
    let widths: Vec<f32> = Page::ALL
        .iter()
        .map(|pg| 16.0 + 8.0 + pg.label().chars().count() as f32 * 13.0 + 24.0)
        .collect();
    let mut offsets = vec![0.0f32; widths.len() + 1];
    for i in 0..widths.len() {
        offsets[i + 1] = offsets[i] + widths[i];
    }

    let mut bar = div()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .pl(px(12.))
        .pr(px(12.))
        .h(px(38.))
        .w_full();
    for (i, page) in Page::ALL.iter().copied().enumerate() {
        let active = current == page;
        bar = bar.child(
            div()
                .id(SharedString::from(format!("tab-{}", page.label())))
                .w(px(widths[i]))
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
                .child(Icon::new(page.icon()).size(px(16.)))
                .child(
                    div()
                        .text_size(px(widgets::fs(widgets::FONT_BASE)))
                        .when(active, |d| d.font_weight(FontWeight::MEDIUM))
                        .child(page.label()),
                ),
        );
    }

    // 指示条：内容宽度 × 用户百分比，居中，250 ms ease_move 滑动
    let pct = state.settings.tab_indicator_percent as f32 / 100.0;
    let from_content = (widths[from_idx] - 24.0).max(20.0);
    let to_content = (widths[to_idx] - 24.0).max(20.0);
    let from_w = (from_content * pct).max(16.0);
    let to_w = (to_content * pct).max(16.0);
    let from_left = TAB_PAD + offsets[from_idx] + 12.0 + (from_content - from_w) / 2.0;
    let to_left = TAB_PAD + offsets[to_idx] + 12.0 + (to_content - to_w) / 2.0;
    let indicator = div()
        .absolute()
        .bottom_0()
        .left(px(to_left))
        .h(px(3.))
        .w(px(to_w))
        .rounded(px(2.))
        .bg(p.primary)
        .with_animation(
            SharedString::from(format!("tab-slide-{to_idx}")),
            Animation::new(if cx.reduce_motion() { Duration::ZERO } else { Duration::from_millis(250) })
                .with_easing(widgets::ease_move()),
            move |el, t| {
                el.left(px(from_left + (to_left - from_left) * t))
                    .w(px(from_w + (to_w - from_w) * t))
            },
        );

    bar.child(div().flex_1())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_4()
                .pr_2()
                .child(view_toggle(state, cx, p))
                .child(hide_system_toggle(state, cx, p))

                .child(bar_button(
                    "bar-details",
                    AssetIcon::PanelRight,
                    !state.settings.show_details,
                    "显示/隐藏详情面板",
                    state.click(cx, |this, _| this.toggle_details()),
                    p,
                ))
        )
        .child(indicator)
}


fn status_bar(state: &AppState, cx: &mut Context<AppState>, p: &Palette, count: usize) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px_4()
        .h(px(26.))
        .border_t_1()
        .border_color(p.border)
        .text_size(px(widgets::fs(widgets::FONT_SMALL)))
        .text_color(p.faint)
        .child(format!(
            "winsnap v{} · winsnap-core · {count} 个窗口",
            env!("CARGO_PKG_VERSION")
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                // 刷新频率是状态栏右端最后一个控件（Argus RATE 的位置）
                .child("Alt+方向键 / Alt+数字 / Alt+滚轮：GUI 与托盘版任一生效")
                .child(status_rate_button(state, cx, p)),
        )
}

/// 右键菜单：绝对定位在光标处；外层透明层负责点击任意处关闭。
fn context_menu(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
    pos: crate::app::MenuPos,
) -> impl IntoElement {
    let panel = div()
        .absolute()
        .left(px(pos.x.min(1000.)))
        .top(px(pos.y.min(700.)))
        .w(px(184.))
        .p_1()
        .rounded(px(8.))
        .bg(p.popover)
        .border_1()
        .border_color(p.border_strong)
                .occlude()
        .flex()
        .flex_col()
        .child(menu_item("ctx-center", "居中", p, state.click(cx, |this, _| {
            this.apply_align("center");
            this.close_menu();
        })))
        .child(menu_item("ctx-full", "整屏", p, state.click(cx, |this, _| {
            this.apply_align("full");
            this.close_menu();
        })))
        .child(menu_item("ctx-left", "贴左半屏", p, state.click(cx, |this, _| {
            this.apply_align("left");
            this.close_menu();
        })))
        .child(menu_item("ctx-right", "贴右半屏", p, state.click(cx, |this, _| {
            this.apply_align("right");
            this.close_menu();
        })))
        .child(div().h(px(1.)).my_1().bg(p.border))
        .child(menu_item("ctx-top", "切换置顶", p, state.click(cx, |this, _| {
            this.toggle_topmost();
            this.close_menu();
        })))
        .child(menu_item("ctx-restore", "还原窗口", p, state.click(cx, |this, _| {
            this.restore();
            this.close_menu();
        })));

    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            // 点击空白处关闭
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this: &mut AppState, _ev: &MouseDownEvent, _w, cx| {
                        this.close_menu();
                        cx.notify();
                    }),
                ),
        )
        .child(panel)
}

fn menu_item(
    id: &'static str,
    label: &'static str,
    p: &Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover = p.hover;
    div()
        .id(id)
        .px_3()
        .h(px(30.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(px(widgets::fs(widgets::FONT_BASE)))
        .hover(move |d| d.bg(hover))
        .on_click(on_click)
        .child(label)
}
/// 自定义关闭按钮：不直接关窗，交给 settings.close_action（退出 / 收进托盘 / 询问）。
fn close_button(_state: &AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let danger = p.danger;
    div()
        .id("caption-close")
        .flex_shrink_0()
        .w(px(CAPTION_W))
        .h(px(CAPTION_H))
        .flex()
        .items_center()
        .justify_center()
        .text_color(p.fg)
        .cursor_pointer()
        .hover(move |d| d.bg(danger).text_color(white()))
        .tooltip(|window, cx| Tooltip::new("关闭").build(window, cx))
        .on_click(cx.listener(|this: &mut AppState, _e: &ClickEvent, _w, cx| {
            this.request_close(cx);
        }))
        .child(Icon::new(IconName::WindowClose).size(px(14.)))
}

/// 关闭确认框：最小化到托盘 / 退出 / 取消，可记住选择。
fn close_dialog(
    state: &mut AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
) -> impl IntoElement {
    let remember = state.close_remember;
    let check_fg = if remember { p.on_accent } else { p.transparent };
    let check_bg = if remember { p.primary } else { p.control };

    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .bg(Hsla { a: 0.45, ..rgb(0x000000).into() }),
        )
        .child(
            div()
                .absolute()
                .left(px(360.))
                .top(px(250.))
                .w(px(440.))
                .p_5()
                .rounded(px(widgets::RADIUS_CARD))
                .bg(p.popover)
                .border_1()
                .border_color(p.border_strong)
                .occlude()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .text_size(px(widgets::fs(widgets::FONT_TITLE)))
                        .font_weight(FontWeight::MEDIUM)
                        .child("关闭 winsnap"),
                )
                .child(
                    div()
                        .text_size(px(widgets::fs(widgets::FONT_BASE)))
                        .text_color(p.muted)
                        .child("最小化到托盘后，仍可用托盘图标或热键再打开。"),
                )
                .child(
                    div()
                        .id("close-remember")
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .cursor_pointer()
                        .on_click(state.click(cx, |this, _| {
                            this.close_remember = !this.close_remember;
                        }))
                        .child(
                            div()
                                .w(px(16.))
                                .h(px(16.))
                                .rounded(px(4.))
                                .bg(check_bg)
                                .border_1()
                                .border_color(p.border_strong)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(check_fg)
                                        .child("✓"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                                .text_color(p.muted)
                                .child("记住我的选择（可在设置里改）"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .gap_2()
                        .child(widgets::icon_button(
                            "close-cancel",
                            IconName::Close,
                            "取消",
                            false,
                            p,
                            state.click(cx, |this, _| {
                                this.close_ask = false;
                            }),
                        ))
                        .child(widgets::icon_button(
                            "close-tray",
                            IconName::Minimize,
                            "最小化到托盘",
                            false,
                            p,
                            state.click(cx, |this, cx| this.close_to_tray(cx)),
                        ))
                        .child(widgets::icon_button(
                            "close-exit",
                            IconName::WindowClose,
                            "退出",
                            true,
                            p,
                            state.click(cx, |this, cx| this.close_exit(cx)),
                        )),
                ),
        )
}

use gpui_kit::assets::IconName as AssetIcon;

/// 右侧的视图切换：按应用 / 进程树 / 列表（Argus 放在导航栏右侧）
fn view_toggle(state: &AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let items = [
        (AssetIcon::LayoutGrid, "按应用分组"),
        (AssetIcon::ListTree, "按进程树"),
        (AssetIcon::List, "列表"),
    ];
    // Argus segments：轨道 gap 2 / p 2 / 1px stroke / radius 6 / bg layer；
    // 选项 26 高、图标两侧 8，选中是 control-checked 灰块（半径 4）
    let mut track = div()
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(2.))
        .flex_shrink_0()
        .border_1()
        .border_color(p.border)
        .rounded(px(6.))
        .bg(p.panel);
    for (i, (icon, tip)) in items.into_iter().enumerate() {
        let chosen = state.view_mode as usize == i;
        let color = if chosen { p.fg } else { p.muted };
        track = track.child(
            div()
                .id(SharedString::from(format!("view-{i}")))
                .flex()
                .items_center()
                .justify_center()
                .h(px(26.))
                .px(px(8.))
                .rounded(px(4.))
                .cursor_pointer()
                .text_color(color)
                .when(chosen, |d| d.bg(p.control_checked))
                .when(!chosen, |d| {
                    d.hover(move |d| d.bg(p.hover).text_color(p.fg))
                })
                .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
                .on_click(state.click(cx, move |s, _| s.view_mode = i as u8))
                .child(Icon::new(icon).size(px(16.))),
        );
    }
    track
}
/// 隐藏系统窗口的开关（眼睛图标）
fn hide_system_toggle(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
) -> impl IntoElement {
    let on = state.settings.hide_system;
    // Argus visibility_controls：图标固定 EyeOff；开启时强调色 14% 底 + 50% 边，图标用强调色
    div()
        .id("hide-system")
        .flex()
        .items_center()
        .justify_center()
        .w(px(32.))
        .h(px(32.))
        .flex_shrink_0()
        .rounded(px(4.))
        .border_1()
        .when(on, |d| {
            d.bg(Hsla { a: 0.14, ..p.primary })
                .border_color(Hsla { a: 0.5, ..p.primary })
        })
        .when(!on, |d| d.bg(p.control).border_color(p.border))
        .text_color(if on { p.primary } else { p.muted })
        .hover(move |d| {
            if on {
                d.bg(Hsla { a: 0.18, ..p.primary })
            } else {
                d.bg(p.control_hover).text_color(p.fg)
            }
        })
        .tooltip(move |window, cx| {
            Tooltip::new(if on {
                "显示系统窗口"
            } else {
                "隐藏系统窗口"
            })
            .build(window, cx)
        })
        .on_click(state.click(cx, |this, _| this.toggle_hide_system()))
        .cursor_pointer()
        .child(Icon::new(AssetIcon::EyeOff).size(px(16.)))
}

/// 顶栏 32px 工具按钮（Argus tool_face：h32、radius4、1px stroke、control 底）
fn bar_button(
    id: &'static str,
    icon: AssetIcon,
    dimmed: bool,
    tip: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    p: &Palette,
) -> impl IntoElement {
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .justify_center()
        .w(px(32.))
        .h(px(32.))
        .flex_shrink_0()
        .rounded(px(4.))
        .border_1()
        .border_color(p.border)
        .bg(p.control)
        .text_color(if dimmed { p.muted } else { p.fg })
        .hover(move |d| d.bg(p.control_hover))
        .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
        .on_click(on_click)
        .cursor_pointer()
        .child(Icon::new(icon).size(px(16.)))
}

/// 状态栏右端的刷新频率控件（Argus RATE：20 高胶囊，点开上方菜单）。
fn status_rate_button(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
) -> impl IntoElement {
    let seconds = crate::app::interval_seconds(state.settings.refresh_ms);
    div()
        .id("status-rate")
        .flex()
        .items_center()
        .justify_center()
        .h(px(20.))
        .pl(px(7.))
        .pr(px(6.))
        .gap(px(6.))
        .rounded_full()
        .border_1()
        .border_color(p.border)
        .text_color(p.muted)
        .hover(move |d| d.bg(p.hover).text_color(p.fg))
        .tooltip(move |window, cx| Tooltip::new("刷新频率").build(window, cx))
        .on_click(state.click(cx, |this, _| this.toggle_rate_menu()))
        .cursor_pointer()
        .child(format!("每 {seconds} 秒"))
        .child(Icon::new(AssetIcon::ChevronUp).size(px(12.)))
}

/// 刷新频率菜单：挂在 RATE 上方、右对齐；当前档位前打勾（Argus `open_interval_menu`）。
fn rate_menu_overlay(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
) -> impl IntoElement {
    let current = state.settings.refresh_ms;
    let mut panel = div()
        .absolute()
        .right(px(16.))
        // RATE 高 20、状态栏高 26 → 按钮上沿距窗口底 27；菜单再留 Argus 的 4 px 间距
        .bottom(px(27.))
        .w(px(220.))
        .p(px(4.))
        .rounded(px(8.))
        .bg(p.popover)
        .border_1()
        .border_color(p.border_strong)
        .occlude()
        .flex()
        .flex_col();
    for ms in crate::app::INTERVALS {
        let checked = ms == current;
        panel = panel.child(rate_menu_item(ms, checked, state, cx, p));
    }

    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this: &mut AppState, _ev: &MouseDownEvent, _w, cx| {
                        this.close_rate_menu();
                        cx.notify();
                    }),
                ),
        )
        .child(panel)
}

/// 菜单项：16 的勾选槽 + 10 间距 + 文案（Argus menus.rs:1186-1199）。
fn rate_menu_item(
    ms: u64,
    checked: bool,
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
) -> impl IntoElement {
    let slot = div().flex().flex_shrink_0().w(px(16.)).h(px(16.));
    let slot = if checked {
        slot.child(Icon::new(AssetIcon::Check).size(px(16.)))
    } else {
        slot
    };
    div()
        .id(SharedString::from(format!("rate-{ms}")))
        .flex()
        .flex_row()
        .items_center()
        .flex_shrink_0()
        .h(px(30.))
        .px(px(10.))
        .gap(px(10.))
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(px(widgets::fs(widgets::FONT_BASE)))
        .hover(move |d| d.bg(p.hover))
        .on_click(state.click(cx, move |this, _| this.set_interval(ms)))
        .child(slot)
        .child(format!("每 {} 秒", crate::app::interval_seconds(ms)))
}
