//! 基础几何类型：窗口/工作区/区域矩形。
//!
//! 全部为物理像素（进程已声明 Per-Monitor V2）。帧矩形（GetWindowRect）与
//! 可视矩形（DWM EXTENDED_FRAME_BOUNDS）的换算也在这里，避免各模块重复扣边框。

/// 矩形（左上角 + 宽高），单位物理像素。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn from_tuple(t: (i32, i32, i32, i32)) -> Self {
        Self { x: t.0, y: t.1, w: t.2, h: t.3 }
    }

    pub fn to_tuple(self) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.w, self.h)
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }
}

/// DWM 不可见边框：可视矩形相对帧矩形每边的内缩量。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameOffsets {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl FrameOffsets {
    pub fn from_tuple(t: (i32, i32, i32, i32)) -> Self {
        Self { left: t.0, top: t.1, right: t.2, bottom: t.3 }
    }

    /// 可视矩形 → 帧矩形（加回不可见边框）。
    pub fn to_frame(&self, visual: Rect) -> Rect {
        Rect::new(
            visual.x - self.left,
            visual.y - self.top,
            visual.w + self.left + self.right,
            visual.h + self.top + self.bottom,
        )
    }

    /// 帧矩形 → 可视矩形（扣掉不可见边框）。
    pub fn to_visual(&self, frame: Rect) -> Rect {
        Rect::new(
            frame.x + self.left,
            frame.y + self.top,
            frame.w - self.left - self.right,
            frame.h - self.top - self.bottom,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_and_visual_are_inverse() {
        let off = FrameOffsets { left: 8, top: 0, right: 8, bottom: 8 };
        let visual = Rect::new(100, 100, 800, 600);
        let frame = off.to_frame(visual);
        assert_eq!(frame, Rect::new(92, 100, 816, 608));
        assert_eq!(off.to_visual(frame), visual);
    }

    #[test]
    fn rect_edges() {
        let r = Rect::new(10, 20, 100, 50);
        assert_eq!(r.right(), 110);
        assert_eq!(r.bottom(), 70);
        assert_eq!(r.center(), (60, 45));
        assert!(!r.is_empty());
        assert!(Rect::new(0, 0, 0, 10).is_empty());
    }
}
