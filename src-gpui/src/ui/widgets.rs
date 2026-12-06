//! 界面公共件：调色板、标题、卡片、表格单元。

use gpui_kit::prelude::*;

use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

/// 从主题拷出的颜色（Hsla 是 Copy，拷出来后就不必再借 `cx`）。
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub sidebar: Hsla,
    pub selection: Hsla,
    pub accent: Hsla,
    pub primary: Hsla,
    pub danger: Hsla,
    pub success: Hsla,
}

impl Palette {
    pub fn of(cx: &App) -> Self {
        let t = cx.theme();
        Self {
            bg: t.background,
            fg: t.foreground,
            muted: t.muted_foreground,
            border: t.border,
            sidebar: t.sidebar,
            selection: t.selection,
            accent: t.accent,
            primary: t.primary,
            danger: t.danger,
            success: t.success,
        }
    }
}

/// 「大标题 + 副标题」
pub fn title(main: &str, sub: &str, p: &Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(main.to_string()))
        .child(div().text_sm().text_color(p.muted).child(sub.to_string()))
}

/// 卡片容器
pub fn card(p: &Palette, child: impl IntoElement) -> impl IntoElement {
    div()
        .p_4()
        .rounded(px(10.))
        .bg(p.sidebar)
        .border_1()
        .border_color(p.border)
        .child(child)
}

/// 固定宽度的表格单元
pub fn cell_w(text: impl Into<String>, width: f32, p: &Palette) -> impl IntoElement {
    div()
        .w(px(width))
        .flex_shrink_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_color(p.muted)
        .child(text.into())
}

/// 占据剩余宽度的表格单元
pub fn cell_flex(text: impl Into<String>, p: &Palette) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_color(p.muted)
        .child(text.into())
}

/// 一行设置项：标题 + 说明 + 右侧控件
pub fn setting_row(
    name: &str,
    desc: &str,
    p: &Palette,
    control: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .py_3()
        .border_b_1()
        .border_color(p.border)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_sm().child(name.to_string()))
                .child(div().text_xs().text_color(p.muted).child(desc.to_string())),
        )
        .child(control)
}

/// 数字加减控件
pub fn stepper(
    value: i32,
    on_minus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_plus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    p: &Palette,
) -> impl IntoElement {
    let btn = |label: &'static str, p: &Palette| {
        div()
            .id(SharedString::from(format!("step-{label}-{value}")))
            .flex()
            .items_center()
            .justify_center()
            .w(px(28.))
            .h(px(28.))
            .rounded(px(6.))
            .border_1()
            .border_color(p.border)
            .cursor_pointer()
            .text_sm()
            .child(label)
    };
    let minus = btn("−", p).hover(|d| d.bg(p.accent)).on_click(on_minus);
    let plus = btn("+", p).hover(|d| d.bg(p.accent)).on_click(on_plus);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(minus)
        .child(div().w(px(40.)).text_center().child(value.to_string()))
        .child(plus)
}