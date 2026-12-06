//! 界面公共件：Argus 深色令牌、卡片、图标按钮、应用徽标、状态点。
//!
//! 数值来源固定为 `docs/argus-ui-reference.md`：字号 11/12/13/14/20，圆角 8/4，
//! 底色 #202020，卡片 #282828，强调 #4cc2ff。

use gpui_kit::component::{ActiveTheme, Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;

use std::sync::atomic::{AtomicU32, Ordering};

static FONT_SCALE: AtomicU32 = AtomicU32::new(1000);

/// 设置里调的字号倍率（1.0 = 100%）。
pub fn set_font_scale(scale: f32) {
    FONT_SCALE.store((scale * 1000.0) as u32, Ordering::Relaxed);
}

pub fn font_scale() -> f32 {
    FONT_SCALE.load(Ordering::Relaxed) as f32 / 1000.0
}

/// 按倍率放大字号。
pub fn fs(base: f32) -> f32 {
    base * font_scale()
}

/// 列宽随字号小幅增长（字号翻倍时不至于把标题列挤没）。
pub fn wscale(v: f32) -> f32 {
    v * (1.0 + (font_scale() - 1.0) * 0.5)
}

/// 固定高度的行随字号一起长（Argus 的 text_growth）。
pub fn grow(height: f32, font: f32) -> f32 {
    height + (fs(font) - font) * 1.4
}

/// Argus 等宽字体链（§1）：Cascadia Mono → Cascadia Code → Consolas。
pub fn mono_font() -> Font {
    Font {
        family: "Cascadia Mono".into(),
        fallbacks: Some(FontFallbacks::from_fonts(vec![
            "Cascadia Code".to_string(),
            "Consolas".to_string(),
        ])),
        ..Font::default()
    }
}

/// 字号（Argus 阶梯）
pub const FONT_TINY: f32 = 11.;
pub const FONT_SMALL: f32 = 12.;
pub const FONT_BASE: f32 = 13.;
pub const FONT_TITLE: f32 = 14.;
pub const FONT_METRIC: f32 = 20.;

/// 圆角（Argus：卡片 8 / 控件 4 / 指示条 2）
pub const RADIUS_CARD: f32 = 8.;
pub const RADIUS_CONTROL: f32 = 4.;

/// Argus 深色令牌（`resources/theme.json` 的 dark 段）
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Hsla,
    pub panel: Hsla,
    pub panel_alt: Hsla,
    pub control: Hsla,
    /// 控件选中底（Argus control-checked：dark 白 12%）
    pub control_checked: Hsla,
    /// 控件 hover 底（Argus control-hover：dark 白 8.5%）
    pub control_hover: Hsla,
    pub hover: Hsla,
    pub press: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub primary: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_faint: Hsla,
    pub on_accent: Hsla,
    pub danger: Hsla,
    pub on_danger: Hsla,
    pub window_red: Hsla,
    /// 弹出菜单底色（Argus 用实色 #282930，避免半透明叠层）
    pub popover: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub transparent: Hsla,
}

impl Palette {
    pub fn of(cx: &App) -> Self {
        let dark = cx.theme().mode.is_dark();
        if dark {
            let primary: Hsla = rgb(0x4cc2ff).into();
            Self {
                bg: rgb(0x282828).into(),
                panel: Hsla { a: 0.035, ..rgb(0xffffff).into() },
                panel_alt: Hsla { a: 0.07, ..rgb(0xffffff).into() },
                control: Hsla { a: 0.06, ..rgb(0xffffff).into() },
                control_checked: Hsla { a: 0.12, ..rgb(0xffffff).into() },
                control_hover: Hsla { a: 0.085, ..rgb(0xffffff).into() },
                hover: Hsla { a: 0.045, ..rgb(0xffffff).into() },
                press: Hsla { a: 0.03, ..rgb(0xffffff).into() },
                border: Hsla { a: 0.07, ..rgb(0xffffff).into() },
                border_strong: Hsla { a: 0.12, ..rgb(0xffffff).into() },
                fg: rgb(0xf1f2f6).into(),
                muted: rgb(0xa9adbb).into(),
                faint: rgb(0x6f7384).into(),
                primary,
                accent: rgb(0x2a2a2a).into(),
                accent_soft: Hsla { a: 0.15, ..primary },
                accent_faint: Hsla { a: 0.30, ..primary },
                on_accent: rgb(0x00213b).into(),
                danger: rgb(0xff6a5c).into(),
                on_danger: rgb(0x2a0400).into(),
                window_red: rgb(0xc42b1c).into(),
                popover: rgb(0x282930).into(),
                success: rgb(0x4fd18b).into(),
                warning: rgb(0xf4b446).into(),
                transparent: Hsla { a: 0.0, ..rgb(0xffffff).into() },
            }
        } else {
            let primary: Hsla = rgb(0x0067c0).into();
            Self {
                bg: rgb(0xf3f3f3).into(),
                panel: Hsla { a: 0.50, ..rgb(0xffffff).into() },
                panel_alt: Hsla { a: 0.78, ..rgb(0xffffff).into() },
                control: Hsla { a: 0.72, ..rgb(0xffffff).into() },
                control_checked: rgb(0xffffff).into(),
                control_hover: rgb(0xfafafa).into(),
                hover: Hsla { a: 0.04, ..rgb(0x000000).into() },
                press: Hsla { a: 0.07, ..rgb(0x000000).into() },
                border: Hsla { a: 0.075, ..rgb(0x000000).into() },
                border_strong: Hsla { a: 0.14, ..rgb(0x000000).into() },
                fg: rgb(0x1b1c22).into(),
                muted: rgb(0x5b5f6d).into(),
                faint: rgb(0x8e92a0).into(),
                primary,
                accent: rgb(0xededed).into(),
                accent_soft: Hsla { a: 0.15, ..primary },
                accent_faint: Hsla { a: 0.30, ..primary },
                on_accent: rgb(0xffffff).into(),
                danger: rgb(0xc42b1c).into(),
                on_danger: rgb(0xffffff).into(),
                window_red: rgb(0xc42b1c).into(),
                popover: rgb(0xfafafc).into(),
                success: rgb(0x1f9d55).into(),
                warning: rgb(0xc27a00).into(),
                transparent: Hsla { a: 0.0, ..rgb(0x000000).into() },
            }
        }
    }
}

/// 小圆点（指标卡左侧的状态色）
pub fn dot(color: Hsla) -> impl IntoElement {
    div().w(px(7.)).h(px(7.)).rounded_full().bg(color)
}

/// 胶囊标签（Argus tag：11 px / 500 / 语义色）
pub fn chip(text: impl Into<String>, color: Hsla, p: &Palette) -> impl IntoElement {
    div()
        .px_2()
        .py_1()
        .rounded_full()
        .bg(Hsla { a: 0.16, ..color })
        .text_size(px(FONT_TINY))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .border_1()
        .border_color(Hsla { a: 0.25, ..p.transparent })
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
        .child(
            div()
                .text_size(px(FONT_SMALL))
                .text_color(p.muted)
                .child(label.to_string()),
        )
        .child(
            div()
                .text_size(px(FONT_BASE))
                .when(mono, |d| d.font(mono_font()))
                .child(value),
        )
}

/// 应用分组色（Argus 的 group 色板）。
pub fn app_color(name: &str) -> Hsla {
    const COLORS: [u32; 7] = [0x4cc2ff, 0xf28cb8, 0x9aabbf, 0x45c8b4, 0xb5d64c, 0x9fb4ff, 0xf4b446];
    let mut h: usize = 5381;
    for b in name.bytes() {
        h = h.wrapping_mul(33) ^ b as usize;
    }
    rgb(COLORS[h % COLORS.len()]).into()
}

/// 应用徽标：按名称哈希取色，显示首字母（行内用 16，详情用 32）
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
        .rounded(px(size * 0.22))
        .bg(rgb(color))
        .flex()
        .items_center()
        .justify_center()
        .text_color(white())
        .text_size(px(size * 0.55))
        .font_weight(FontWeight::MEDIUM)
        .child(letter)
}

/// 图标按钮（Argus 按钮：32 高、圆角 4、13 px 文字）
pub fn icon_button(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    primary: bool,
    p: &Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (bg, fg, border) = if primary {
        (p.primary, p.on_accent, p.primary)
    } else {
        (p.control, p.fg, p.border)
    };
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .h(px(32.))
        .rounded(px(RADIUS_CONTROL))
        .bg(bg)
        .text_color(fg)
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .hover(move |d| d.bg(if primary { p.primary } else { p.hover }))
        .on_click(on_click)
        .child(Icon::new(icon).size(px(16.)).text_color(fg))
        .child(div().text_size(px(FONT_BASE)).child(label))
}

/// 数字加减控件（24 px 小按钮）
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
            .w(px(24.))
            .h(px(24.))
            .rounded(px(RADIUS_CONTROL))
            .border_1()
            .border_color(p.border)
            .cursor_pointer()
            .text_size(px(FONT_BASE))
            .child(label)
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(btn("−", p).hover(move |d| d.bg(p.hover)).on_click(on_minus))
        .child(
            div()
                .w(px(36.))
                .flex()
                .justify_center()
                .font(mono_font())
                .text_size(px(FONT_BASE))
                .child(value.to_string()),
        )
        .child(btn("+", p).hover(move |d| d.bg(p.hover)).on_click(on_plus))
}

/// Argus 的 `ease_enter`：cubic-bezier(0.33, 1, 0.68, 1)，用于页面入场。
pub fn ease_enter() -> impl Fn(f32) -> f32 + 'static {
    cubic_bezier(0.33, 1.0, 0.68, 1.0)
}

/// Argus 的 `ease_move`：cubic-bezier(0.33, 0, 0.1, 1)，用于指示条与滑块位移。
pub fn ease_move() -> impl Fn(f32) -> f32 + 'static {
    cubic_bezier(0.33, 0.0, 0.1, 1.0)
}

fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> impl Fn(f32) -> f32 {
    move |t: f32| {
        let t = t.clamp(0.0, 1.0);
        let bx = |u: f32| {
            let v = 1.0 - u;
            3.0 * v * v * u * x1 + 3.0 * v * u * u * x2 + u * u * u
        };
        let dbx = |u: f32| {
            let v = 1.0 - u;
            3.0 * v * v * x1 + 6.0 * v * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2)
        };
        let mut u = t;
        for _ in 0..5 {
            let d = dbx(u);
            if d.abs() < 1e-4 {
                break;
            }
            u = (u - (bx(u) - t) / d).clamp(0.0, 1.0);
        }
        let v = 1.0 - u;
        3.0 * v * v * u * y1 + 3.0 * v * u * u * y2 + u * u * u
    }
}
