//! 设置页：分组卡片（交互 / 摆位 / 文件），改动即时写回 settings.json。

use super::widgets::{self, Palette};
use crate::app::{AppState, Flag};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;

pub fn render(state: &mut AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let s = state.settings.clone();
    let gap = s.gap;
    let status = state.status.clone();
    let settings_path = winsnap_core::settings::path().display().to_string();
    let layouts_path = winsnap_core::layouts::path().display().to_string();

    div()
        .flex()
        .flex_col()
        .size_full()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("设置"),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(p.muted)
                        .child("与托盘版共用同一份 settings.json，改动立即生效"),
                ),
        )
        .child(
            div()
                .id("settings-scroll")
                .flex()
                .flex_col()
                .gap_3()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(section(
                    p,
                    IconName::Settings2,
                    "交互",
                    "Alt+鼠标与 Alt+方向键的行为",
                    div()
                        .flex()
                        .flex_col()
                        .child(row(
                            p,
                            IconName::Play,
                            "动画移动",
                            "摆位时使用平滑动画，而不是瞬移",
                            Switch::new("sw-animate")
                                .checked(s.animate)
                                .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::Animate, v))),
                        ))
                        .child(row(
                            p,
                            IconName::Maximize,
                            "屏幕吸附",
                            "Alt+左键拖拽时贴屏幕边缘",
                            Switch::new("sw-screen")
                                .checked(s.snap_screen)
                                .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::SnapScreen, v))),
                        ))
                        .child(row(
                            p,
                            IconName::Square,
                            "窗口吸附",
                            "Alt+左键拖拽时贴其它窗口边缘",
                            Switch::new("sw-window")
                                .checked(s.snap_window)
                                .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::SnapWindow, v))),
                        )),
                ))
                .child(section(
                    p,
                    IconName::LayoutDashboard,
                    "摆位",
                    "命令行与摆位动作的默认参数",
                    div().flex().flex_col().child(row(
                        p,
                        IconName::ResizeCorner,
                        "默认间距",
                        "工作区边缘留出的像素（0–64）",
                        widgets::stepper(
                            gap,
                            state.click(cx, |st, _| st.adjust_gap(-1)),
                            state.click(cx, |st, _| st.adjust_gap(1)),
                            p,
                        ),
                    )),
                ))
                .child(section(
                    p,
                    IconName::File,
                    "文件",
                    "删除即恢复默认；托盘版与 CLI 共用",
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(path_row(settings_path, p))
                        .child(path_row(layouts_path, p)),
                )),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(format!("{status}  ·  v{}", env!("CARGO_PKG_VERSION"))),
        )
}

fn section(
    p: &Palette,
    icon: IconName,
    title: &str,
    desc: &str,
    body: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .rounded(px(12.))
        .bg(p.panel)
        .border_1()
        .border_color(p.border)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon_box(p, icon))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title.to_string()),
                        )
                        .child(div().text_size(px(10.)).text_color(p.muted).child(desc.to_string())),
                ),
        )
        .child(body)
}

fn row(
    p: &Palette,
    icon: IconName,
    name: &str,
    desc: &str,
    control: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .py_3()
        .border_b_1()
        .border_color(Hsla { a: 0.5, ..p.border })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(icon_box(p, icon))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_size(px(12.)).child(name.to_string()))
                        .child(div().text_size(px(10.)).text_color(p.muted).child(desc.to_string())),
                ),
        )
        .child(control)
}

fn icon_box(p: &Palette, icon: IconName) -> impl IntoElement {
    div()
        .w(px(26.))
        .h(px(26.))
        .flex_shrink_0()
        .rounded(px(7.))
        .bg(p.accent_soft)
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(icon).size(px(13.)).text_color(p.primary))
}

fn path_row(path: String, p: &Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_2()
        .py_2()
        .rounded(px(6.))
        .bg(p.panel_alt)
        .child(Icon::new(IconName::File).size(px(12.)).text_color(p.muted))
        .child(
            div()
                .font_family("Consolas")
                .text_size(px(10.))
                .text_color(p.muted)
                .child(path),
        )
}
