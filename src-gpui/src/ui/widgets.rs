//! 界面公共件：调色板、卡片、图标按钮、应用徽标、状态点。

use gpui_kit::component::{ActiveTheme, Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;

/// 从主题拷出的颜色（Hsla 是 Copy，拷出来后就不必再借 `cx`）。
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub panel: Hsla,
    pub panel_alt: Hsla,
    pub primary: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub danger: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub transparent: Hsla,
}

impl Palette {
    pub fn of(cx: &App) -> Self {
        let t = cx.theme();
        let primary = t.primary;
        Self {
            bg: t.background,
            fg: t.foreground,
            muted: t.muted_foreground,
            border: t.border,
            panel: t.sidebar,
            panel_alt: t.title_bar,
            primary,
            accent: t.accent,
            accent_soft: Hsla { a: 0.14, ..primary },
            danger: t.danger,
            success: t.success,
            warning: t.warning,
            transparent: t.transparent,
        }
    }
}

/// 面板容器：圆角 + 细边框 + 卡片底色
pub fn panel(p: &Palette) -> Div {
    div()
        .rounded(px(12.))
        .bg(p.panel)
        .border_1()
        .border_color(p.border)
}

/// 小圆点（指标卡左侧的状态色）
pub fn dot(color: Hsla) -> impl IntoElement {
    div().w(px(7.)).h(px(7.)).rounded_full().bg(color)
}

/// 胶囊标签
pub fn chip(text: impl Into<String>, color: Hsla, p: &Palette) -> impl IntoElement {
    div()
        .px_2()
        .py_1()
        .rounded(px(6.))
        .bg(Hsla { a: 0.12, ..color })
        .text_xs()
        .text_color(color)
        .border_1()
        .border_color(Hsla { a: 0.25, ..p.primary })
        .child(text.into())
}

/// 一行「标签 + 值」
pub fn kv(label: &str, value: String, mono: bool, p: &Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .py_2()
        .border_b_1()
        .border_color(Hsla { a: 0.6, ..p.border })
        .child(div().text_xs().text_color(p.muted).child(label.to_string()))
        .child(
            div()
                .text_xs()
                .when(mono, |d| d.font_family("Consolas"))
                .child(value),
        )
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
            .w(px(26.))
            .h(px(26.))
            .rounded(px(6.))
            .border_1()
            .border_color(p.border)
            .cursor_pointer()
            .text_sm()
            .child(label)
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            btn("−", p)
                .hover(|d| d.bg(p.accent))
                .on_click(on_minus),
        )
        .child(
            div()
                .w(px(36.))
                .flex()
                .justify_center()
                .font_family("Consolas")
                .text_sm()
                .child(value.to_string()),
        )
        .child(
            btn("+", p)
                .hover(|d| d.bg(p.accent))
                .on_click(on_plus),
        )
}

pub fn app_badge(name: &str, size: f32) -> impl IntoElement {
    const COLORS: [u32; 8] = [
        0x3b82f6, 0x8b5cf6, 0xec4899, 0xf59e0b, 0x10b981, 0x06b6d4, 0xef4444, 0x84cc16,
    ];
    let mut h: usize = 5381;
    for b in name.bytes() {
        h = h.wrapping_mul(33) ^ b as usize;
    }
    let color = COLORS[h % COLORS.len()];
    let letter = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    div()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .rounded(px(size * 0.28))
        .bg(rgb(color))
        .flex()
        .items_center()
        .justify_center()
        .text_color(white())
        .text_size(px(size * 0.48))
        .font_weight(FontWeight::SEMIBOLD)
        .child(letter)
}

/// 图标按钮（工具栏 / 详情面板用）：图标 + 文案
pub fn icon_button(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    primary: bool,
    p: &Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (bg, fg, border) = if primary {
        (p.primary, white(), p.primary)
    } else {
        (p.transparent, p.fg, p.border)
    };
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .h(px(30.))
        .rounded(px(8.))
        .bg(bg)
        .text_color(fg)
        .when(!primary, |d| d.border_1().border_color(border))
        .cursor_pointer()
        .hover(|d| d.bg(if primary { p.primary } else { p.accent }))
        .on_click(on_click)
        .child(Icon::new(icon).size(px(14.)).text_color(fg))
        .child(div().text_xs().child(label))
}


