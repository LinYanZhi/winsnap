//! 纯几何：把「对齐方式 / 归一化区域」换算成窗口帧矩形。
//!
//! 不调用任何 Win32 API，输入输出都是普通整数，便于单元测试与 GUI 复用。
//! 规则与托盘版的滚轮缩放保持一致：先按可视区域计算，再加回 DWM 不可见边框。

use crate::model::{FrameOffsets, Rect};

/// 滚轮缩放步长（10%）。
pub const SCALE_STEP: f64 = 0.1;

/// 对齐方式。
pub const ALIGNS: [&str; 7] = [
    "left",
    "right",
    "left-edge",
    "right-edge",
    "center",
    "full",
    "proportional",
];

/// 按对齐方式计算目标帧矩形。
///
/// - `work`：窗口所在显示器的工作区（物理像素）
/// - `scale`：center / proportional 的比例，`<= 0` 时用默认值（0.7 / 0.8）
/// - `gap`：与工作区边缘的间距
/// - `frame`：DWM 不可见边框
pub fn place(align: &str, work: Rect, scale: f64, gap: i32, frame: FrameOffsets) -> Rect {
    let (wx, wy, ww, wh) = work.to_tuple();
    let mut visual = Rect::new(wx + gap, wy + gap, ww - gap * 2, wh - gap * 2);

    match align {
        "left" => visual.w = (visual.w as f64 * 0.5) as i32,
        "right" => {
            visual.w = (visual.w as f64 * 0.5) as i32;
            visual.x = wx + gap + ((ww - gap * 2) - visual.w);
        }
        "left-edge" => visual.w = (visual.w as f64 * 0.25) as i32,
        "right-edge" => {
            visual.w = (visual.w as f64 * 0.25) as i32;
            visual.x = wx + gap + ((ww - gap * 2) - visual.w);
        }
        "center" => {
            let r = if scale > 0.0 { scale } else { 0.7 };
            visual.w = (visual.w as f64 * r) as i32;
            visual.h = (visual.h as f64 * r) as i32;
            visual.x = wx + gap + ((ww - gap * 2) - visual.w) / 2;
            visual.y = wy + gap + ((wh - gap * 2) - visual.h) / 2;
        }
        "proportional" => {
            // 内容 = 工作区 × scale（无 gap，与滚轮 100%×0.9 一致），frame 加 DWM 边框
            let s = if scale > 0.0 { scale } else { 0.8 };
            visual.w = (ww as f64 * s) as i32;
            visual.h = (wh as f64 * s) as i32;
            visual.x = wx + (ww - visual.w) / 2;
            visual.y = wy + (wh - visual.h) / 2;
        }
        // "full" 与未知值都落在整块工作区
        _ => {}
    }

    frame.to_frame(visual)
}

/// 归一化区域（0..1）→ 工作区内的帧矩形。
///
/// 区域定义的是「可视区域」，因此同样要加回 DWM 不可见边框。
pub fn zone_rect(x: f64, y: f64, w: f64, h: f64, work: Rect, frame: FrameOffsets) -> Rect {
    let vx = work.x + (work.w as f64 * x).round() as i32;
    let vy = work.y + (work.h as f64 * y).round() as i32;
    let vw = (work.w as f64 * w).round() as i32;
    let vh = (work.h as f64 * h).round() as i32;
    frame.to_frame(Rect::new(vx, vy, vw, vh))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> Rect {
        Rect::new(0, 0, 1920, 1040)
    }

    #[test]
    fn full_fills_work_area_with_gap() {
        let r = place("full", work(), -1.0, 8, FrameOffsets::default());
        assert_eq!(r, Rect::new(8, 8, 1904, 1024));
    }

    #[test]
    fn left_and_right_are_halves() {
        let l = place("left", work(), -1.0, 0, FrameOffsets::default());
        let r = place("right", work(), -1.0, 0, FrameOffsets::default());
        assert_eq!(l.w, 960);
        assert_eq!(r.w, 960);
        assert_eq!(l.x, 0);
        assert_eq!(r.x, 960);
    }

    #[test]
    fn edges_are_quarters() {
        let l = place("left-edge", work(), -1.0, 0, FrameOffsets::default());
        assert_eq!(l.w, 480);
        let r = place("right-edge", work(), -1.0, 0, FrameOffsets::default());
        assert_eq!(r.x, 1440);
        assert_eq!(r.w, 480);
    }

    #[test]
    fn proportional_uses_scale_of_work_area() {
        let r = place("proportional", work(), 0.5, 0, FrameOffsets::default());
        assert_eq!(r, Rect::new(480, 260, 960, 520));
    }

    #[test]
    fn center_defaults_to_seventy_percent() {
        let r = place("center", work(), -1.0, 0, FrameOffsets::default());
        assert_eq!(r.w, (1920.0 * 0.7) as i32);
        assert_eq!(r.h, (1040.0 * 0.7) as i32);
        assert_eq!(r.x, (1920 - r.w) / 2);
    }

    #[test]
    fn frame_offsets_are_added_back() {
        let off = FrameOffsets { left: 8, top: 0, right: 8, bottom: 8 };
        let r = place("full", Rect::new(0, 0, 1000, 800), -1.0, 0, off);
        assert_eq!(r, Rect::new(-8, 0, 1016, 808));
        // 可视区域仍是工作区大小
        assert_eq!(off.to_visual(r), Rect::new(0, 0, 1000, 800));
    }

    #[test]
    fn zone_rect_maps_into_work_area() {
        let off = FrameOffsets::default();
        let r = zone_rect(0.5, 0.0, 0.5, 1.0, work(), off);
        assert_eq!(r, Rect::new(960, 0, 960, 1040));
        let quarter = zone_rect(0.0, 0.0, 0.5, 0.5, work(), off);
        assert_eq!(quarter, Rect::new(0, 0, 960, 520));
    }
}
