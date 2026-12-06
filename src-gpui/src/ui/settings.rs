//! 设置页：分组卡片（交互 / 窗口 / 摆位 / 文件），改动即时写回 settings.json。

use super::widgets::{self, Palette};
use crate::app::{AppState, Flag, HotkeyField};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;

pub fn render(state: &mut AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let s = state.settings.clone();
    let gap = s.gap;
    let status = state.status.clone();
    let data_dir = winsnap_core::paths::data_dir().display().to_string();
    let settings_path = winsnap_core::settings::path().display().to_string();
    let layouts_path = winsnap_core::layouts::path().display().to_string();

    // 数据目录编辑状态
    let editor: Option<AnyElement> = state.path_edit.clone().map(|input| {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .pt_2()
            .child(
                div()
                    .text_size(px(widgets::FONT_SMALL))
                    .text_color(p.muted)
                    .child("输入新路径后保存；现有的 settings.json / layouts.json 会复制过去"),
            )
            .child(Input::new(&input).w_full())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap_2()
                    .child(widgets::icon_button(
                        "path-save",
                        IconName::Check,
                        "保存",
                        true,
                        p,
                        state.click_ctx(cx, |this, cx| this.save_path_edit(cx)),
                    ))
                    .child(widgets::icon_button(
                        "path-cancel",
                        IconName::Close,
                        "取消",
                        false,
                        p,
                        state.click(cx, |this, _| this.cancel_path_edit()),
                    )),
            )
            .into_any_element()
    });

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
                        .text_size(px(widgets::fs(widgets::FONT_METRIC)))
                        .font_weight(FontWeight::MEDIUM)
                        .child("设置"),
                )
                .child(
                    div()
                        .text_size(px(widgets::FONT_SMALL))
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
                    IconName::Palette,
                    "外观",
                    "主题立即切换，不需要重启",
                    div()
                        .flex()
                        .flex_col()
                        .child(row(
                            p,
                            IconName::Palette,
                            "主题",
                            "跟随系统 / 浅色 / 深色",
                            theme_segment(state, cx, p),
                        ))
                        .child(row(
                            p,
                            IconName::Settings2,
                            "字号",
                            "90% – 160%，界面文字整体缩放",
                            widgets::stepper(
                                s.font_scale_percent as i32,
                                state.click(cx, |st, _| st.bump_font_scale(-10)),
                                state.click(cx, |st, _| st.bump_font_scale(10)),
                                p,
                            ),
                        )),
                ))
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
                        ))
                        .child(row(
                            p,
                            IconName::Close,
                            "关闭按钮",
                            "点右上角关闭时：询问 / 收进托盘 / 退出",
                            close_segment(state, cx, p),
                        )),
                ))
                .child(section(
                    p,
                    IconName::LayoutDashboard,
                    "窗口",
                    "窗口列表与 winsnap 自己的窗口",
                    div()
                        .flex()
                        .flex_col()
                        .child(row(
                            p,
                            IconName::RefreshCw,
                            "自动刷新",
                            "每秒重新枚举窗口（关闭后手动刷新）",
                            Switch::new("sw-refresh")
                                .checked(s.auto_refresh)
                                .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::AutoRefresh, v))),
                        ))
                        .child(row(
                            p,
                            IconName::Minimize,
                            "显示最小化窗口",
                            "列表里也显示已最小化的窗口",
                            Switch::new("sw-minimized")
                                .checked(s.show_minimized)
                                .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::ShowMinimized, v))),
                        ))
                        .child(row(
                            p,
                            IconName::Star,
                            "启动时置顶",
                            "winsnap 窗口启动后保持在其他窗口之上（标题栏图钉同款）",
                            Switch::new("sw-ontop")
                                .checked(s.gui_on_top)
                                .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::GuiOnTop, v))),
                        )),
                ))
                .child(section(
                    p,
                    IconName::SquareTerminal,
                    "快捷键",
                    "显示/隐藏与置顶热键可改；托盘版的动作热键重启后生效",
                    div()
                        .flex()
                        .flex_col()
                        .child(hotkey_row(
                            p,
                            state,
                            cx,
                            HotkeyField::Show,
                            "显示 / 隐藏窗口",
                            &s.shortcuts.show,
                            "GUI 全局热键，改后重启 winsnap 生效",
                        ))
                        .child(hotkey_row(
                            p,
                            state,
                            cx,
                            HotkeyField::Topmost,
                            "切换窗口置顶",
                            &s.shortcuts.topmost,
                            "与托盘版 Alt+T 同款，改后重启托盘版生效",
                        ))
                        .child(hotkey_row(
                            p,
                            state,
                            cx,
                            HotkeyField::Pause,
                            "暂停 / 恢复监听",
                            &s.shortcuts.pause,
                            "暂停全部动作热键与鼠标监听",
                        ))
                        .child(row(
                            p,
                            IconName::Maximize,
                            "Alt+方向键贴边",
                            "快速贴屏幕四边",
                            Switch::new("sw-edge")
                                .checked(s.shortcuts.edge)
                                .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::Edge, v))),
                        ))
                        .child(row(
                            p,
                            IconName::LayoutDashboard,
                            "Alt+小键盘九宫格",
                            "Alt+小键盘 1-9 定位",
                            Switch::new("sw-grid")
                                .checked(s.shortcuts.grid)
                                .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::Grid, v))),
                        ))
                        .child(row(
                            p,
                            IconName::Square,
                            "Alt+滚轮缩放",
                            "等比缩放前台窗口",
                            Switch::new("sw-wheel")
                                .checked(s.shortcuts.wheel)
                                .on_change(state.toggle(cx, |st, v| st.set_flag(Flag::Wheel, v))),
                        )),
                ))
                .child(section(
                    p,
                    IconName::Frame,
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
                    IconName::Info,
                    "关于",
                    "winsnap — 窗口管理 / 布局 / 热键",
                    div()
                        .flex()
                        .flex_col()
                        .child(row(
                            p,
                            IconName::Info,
                            "版本",
                            "GUI 版（与托盘版共用 winsnap-core）",
                            div()
                                .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                                .child(format!("v{} · 构建 {}", env!("CARGO_PKG_VERSION"), env!("BUILD_STAMP"))),
                        ))
                        .child(row(
                            p,
                            IconName::File,
                            "数据目录",
                            "settings.json / layouts.json",
                            div()
                                .text_size(px(widgets::fs(widgets::FONT_SMALL)))
                                .font_family("Consolas")
                                .child(winsnap_core::paths::data_dir().display().to_string()),
                        )),
                ))
                .child(section(
                    p,
                    IconName::File,
                    "文件",
                    "数据目录可改；删除文件即恢复默认",
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .py_3()
                                .border_b_1()
                                .border_color(Hsla { a: 0.5, ..p.border })
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_3()
                                        .child(icon_box(p, IconName::Folder))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(div().text_size(px(widgets::FONT_BASE)).child("数据目录"))
                                                .child(
                                                    div()
                                                        .font_family("Consolas")
                                                        .text_size(px(widgets::FONT_SMALL))
                                                        .text_color(p.muted)
                                                        .child(data_dir),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_2()
                                        .child(widgets::icon_button(
                                            "path-edit",
                                            IconName::Settings2,
                                            "修改",
                                            false,
                                            p,
                                            state.click_window(cx, |this, window, cx| {
                                                this.begin_path_edit(window, cx)
                                            }),
                                        ))
                                        .child(widgets::icon_button(
                                            "path-reset",
                                            IconName::RotateCw,
                                            "恢复默认",
                                            false,
                                            p,
                                            state.click(cx, |this, _| this.reset_data_dir()),
                                        )),
                                ),
                        )
                        .when_some(editor, |d, editor| d.child(editor))
                        .child(path_row(settings_path, p))
                        .child(path_row(layouts_path, p)),
                )),
        )
        .child(
            div()
                .text_size(px(widgets::FONT_SMALL))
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
        .gap_2()
        .px_4()
        .py_3()
        .rounded(px(6.))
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
                                .text_size(px(widgets::FONT_BASE))
                                .font_weight(FontWeight::MEDIUM)
                                .child(title.to_string()),
                        )
                        .child(div().text_size(px(widgets::FONT_SMALL)).text_color(p.muted).child(desc.to_string())),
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
        .min_h(px(42.))
        .py_2()
        .border_b_1()
        .border_color(Hsla { a: 0.5, ..p.border })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_4()
                .flex_1()
                .min_w_0()
                .child(icon_box(p, icon))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_size(px(widgets::FONT_BASE)).child(name.to_string()))
                        .child(div().text_size(px(widgets::FONT_SMALL)).text_color(p.muted).child(desc.to_string())),
                ),
        )
        .child(control)
}

fn icon_box(p: &Palette, icon: IconName) -> impl IntoElement {
    div()
        .w(px(20.))
        .h(px(20.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(icon).size(px(20.)).text_color(p.muted))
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
                .text_size(px(widgets::FONT_SMALL))
                .text_color(p.muted)
                .child(path),
        )
}

/// 一行可编辑的快捷键：名称 + 说明 + 当前键帽 + 修改
fn hotkey_row(
    p: &Palette,
    state: &AppState,
    cx: &mut Context<AppState>,
    field: HotkeyField,
    name: &str,
    value: &str,
    desc: &str,
) -> impl IntoElement {
    let editing = matches!(state.hotkey_edit, Some((f, _)) if f == field);
    div()
        .flex()
        .flex_col()
        .child(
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
                        .child(icon_box(p, IconName::SquareTerminal))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(div().text_size(px(widgets::FONT_BASE)).child(name.to_string()))
                                .child(
                                    div()
                                        .text_size(px(widgets::FONT_SMALL))
                                        .text_color(p.muted)
                                        .child(desc.to_string()),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(keycap(p, value))
                        .child(widgets::icon_button(
                            "hk-edit",
                            IconName::Settings2,
                            "修改",
                            false,
                            p,
                            state.click_window(cx, move |this, window, cx| {
                                this.begin_hotkey_edit(field, window, cx)
                            }),
                        )),
                ),
        )
        .when(editing, |d| d.child(hotkey_editor(state, cx, p)))
}

fn hotkey_editor(state: &AppState, cx: &mut Context<AppState>, p: &Palette) -> impl IntoElement {
    let input = state
        .hotkey_edit
        .as_ref()
        .map(|(_, input)| input.clone())
        .expect("editor only rendered while editing");
    div()
        .flex()
        .flex_col()
        .gap_2()
        .pt_2()
        .child(
            div()
                .text_size(px(widgets::FONT_SMALL))
                .text_color(p.muted)
                .child("示例：Ctrl+Alt+W、Alt+T、`"),
        )
        .child(Input::new(&input).appearance(false).bordered(true).h(px(28.)).w_full())
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(widgets::icon_button(
                    "hk-save",
                    IconName::Check,
                    "保存",
                    true,
                    p,
                    state.click_ctx(cx, |this, cx| this.save_hotkey_edit(cx)),
                ))
                .child(widgets::icon_button(
                    "hk-cancel",
                    IconName::Close,
                    "取消",
                    false,
                    p,
                    state.click(cx, |this, _| this.cancel_hotkey_edit()),
                )),
        )
}

fn keycap(p: &Palette, text: &str) -> impl IntoElement {
    div()
        .px_2()
        .py_1()
        .rounded(px(5.))
        .bg(p.panel_alt)
        .border_1()
        .border_color(p.border)
        .font_family("Consolas")
        .text_size(px(widgets::FONT_SMALL))
        .text_color(p.fg)
        .child(text.to_string())
}
/// 主题分段控件：跟随系统 / 浅色 / 深色
fn theme_segment(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
) -> impl IntoElement {
    let current = state.settings.theme.clone();
    let mut seg = div()
        .flex()
        .flex_row()
        .gap_1()
        .p_1()
        .rounded(px(6.))
        .bg(p.control)
        .border_1()
        .border_color(p.border);
    for (value, label) in [("system", "跟随系统"), ("light", "浅色"), ("dark", "深色")] {
        let active = current == value;
        seg = seg.child(
            div()
                .id(SharedString::from(format!("theme-{value}")))
                .px_2()
                .py_1()
                .rounded(px(4.))
                .cursor_pointer()
                .when(active, |d| d.bg(p.primary).text_color(p.on_accent))
                .when(!active, |d| d.text_color(p.muted))
                .hover(move |d| d.bg(if active { p.primary } else { p.hover }))
                .on_click(state.click_ctx(cx, move |this, cx| this.set_theme(value, cx)))
                .child(div().text_size(px(widgets::FONT_SMALL)).child(label)),
        );
    }
    seg
}
/// 关闭行为分段控件：询问 / 收进托盘 / 退出
fn close_segment(
    state: &AppState,
    cx: &mut Context<AppState>,
    p: &Palette,
) -> impl IntoElement {
    let current = state.settings.close_action.clone();
    let mut seg = div()
        .flex()
        .flex_row()
        .gap_1()
        .p_1()
        .rounded(px(6.))
        .bg(p.control)
        .border_1()
        .border_color(p.border);
    for (value, label) in [("ask", "询问"), ("tray", "收进托盘"), ("exit", "退出")] {
        let active = current == value;
        seg = seg.child(
            div()
                .id(SharedString::from(format!("close-{value}")))
                .px_2()
                .py_1()
                .rounded(px(4.))
                .cursor_pointer()
                .when(active, |d| d.bg(p.primary).text_color(p.on_accent))
                .when(!active, |d| d.text_color(p.muted))
                .hover(move |d| d.bg(if active { p.primary } else { p.hover }))
                .on_click(state.click(cx, move |this, _| this.set_close_action(value)))
                .child(div().text_size(px(widgets::fs(widgets::FONT_SMALL))).child(label)),
        );
    }
    seg
}