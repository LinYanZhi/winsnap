//! 设置页：托盘开关、默认间距、配置文件位置。

use gpui_kit::prelude::*;

use super::widgets::{self, Palette};
use crate::app::{AppState, Flag};
use gpui_kit::component::switch::Switch;
use gpui_kit::*;

pub fn render(state: &mut AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let s = state.settings.clone();
    let gap = s.gap;
    let settings_path = winsnap_core::settings::path().display().to_string();
    let layouts_path = winsnap_core::layouts::path().display().to_string();
    let status = state.status.clone();

    let toggles = widgets::card(
        p,
        div()
            .flex()
            .flex_col()
            .child(widgets::setting_row(
                "动画移动",
                "Alt+数字/方向键摆位时使用平滑动画",
                p,
                Switch::new("sw-animate")
                    .checked(s.animate)
                    .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::Animate, v))),
            ))
            .child(widgets::setting_row(
                "屏幕吸附",
                "Alt+左键拖拽时贴屏幕边缘",
                p,
                Switch::new("sw-screen")
                    .checked(s.snap_screen)
                    .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::SnapScreen, v))),
            ))
            .child(widgets::setting_row(
                "窗口吸附",
                "Alt+左键拖拽时贴其它窗口边缘",
                p,
                Switch::new("sw-window")
                    .checked(s.snap_window)
                    .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::SnapWindow, v))),
            ))
            .child(widgets::setting_row(
                "默认间距",
                "--cmd snap 与摆位动作在工作区边缘留出的像素",
                p,
                widgets::stepper(
                    gap,
                    state.click(cx, |st, _| st.adjust_gap(-1)),
                    state.click(cx, |st, _| st.adjust_gap(1)),
                    p,
                ),
            )),
    );

    let files = widgets::card(
        p,
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_sm().child("配置文件"))
                    .child(div().text_xs().text_color(p.muted).child(settings_path))
                    .child(div().text_xs().text_color(p.muted).child(layouts_path)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(p.muted)
                    .child("只保存与默认值不同的项；删掉文件即恢复默认。托盘版与 CLI 共用同一份。"),
            ),
    );

    div()
        .flex()
        .flex_col()
        .size_full()
        .gap_3()
        .child(widgets::title("设置", "与托盘版共用 settings.json", p))
        .child(
            div()
                .id("settings-scroll")
                .flex()
                .flex_col()
                .gap_3()
                .overflow_y_scroll()
                .child(toggles)
                .child(files)
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(format!("{status}  ·  v{}", env!("CARGO_PKG_VERSION"))),
                ),
        )
}