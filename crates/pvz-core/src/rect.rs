//! Integer rectangle. // ref: src/SexyAppFramework/misc/Rect.h subset

/// ref: class Rect
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Horizontal overlap extent (negative when separated).
    /// // ref: GetRectOverlap (Board.cpp:8939-8943)
    pub fn overlap(a: &Rect, b: &Rect) -> i32 {
        (a.x + a.width).min(b.x + b.width) - a.x.max(b.x)
    }

    /// Half-open point test, like the C++ `Rect::Contains`.
    /// // ref: Rect.h `Contains`
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }

    /// ref: GetCircleRectOverlap (Board.cpp:8945-8952)
    pub fn circle_overlaps(circle_x: i32, circle_y: i32, radius: i32, rect: &Rect) -> bool {
        let near_x = circle_x.clamp(rect.x, rect.x + rect.width);
        let near_y = circle_y.clamp(rect.y, rect.y + rect.height);
        let dx = circle_x - near_x;
        let dy = circle_y - near_y;
        dx * dx + dy * dy <= radius * radius
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlap_sign_convention() {
        // touching edges → 0; overlapping → positive; separated → negative
        let a = Rect::new(0, 0, 50, 80);
        let b = Rect::new(50, 0, 50, 80);
        assert_eq!(Rect::overlap(&a, &b), 0);
        let c = Rect::new(20, 0, 50, 80);
        assert_eq!(Rect::overlap(&a, &c), 30);
        let d = Rect::new(100, 0, 50, 80);
        assert_eq!(Rect::overlap(&a, &d), -50);
    }

    #[test]
    fn circle_rect_hit() {
        let r = Rect::new(0, 0, 10, 10);
        assert!(Rect::circle_overlaps(5, 5, 1, &r));
        assert!(Rect::circle_overlaps(11, 5, 2, &r));
        assert!(!Rect::circle_overlaps(20, 5, 2, &r));
    }
}
