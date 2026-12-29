//! Places things one under another, and one after another.

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::platform::gfx::rect;

/// Whether a point is inside a rectangle.
pub(crate) fn contains(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// Goes down a column of things.
pub(crate) struct Down {
    pub left: f32,
    pub right: f32,
    pub y: f32,
}

impl Down {
    pub(crate) fn take(&mut self, height: f32) -> D2D_RECT_F {
        let r = rect(self.left, self.y, self.right, self.y + height);
        self.y += height;
        r
    }
}

/// Places things one after another, and on another line when they do not fit.
pub(crate) struct Flow {
    left: f32,
    right: f32,
    pub x: f32,
    y: f32,
    height: f32,
    gap: f32,
}

impl Flow {
    pub(crate) fn new((left, right): (f32, f32), y: f32, height: f32, gap: f32) -> Self {
        Self { left, right, x: left, y, height, gap }
    }

    pub(crate) fn next(&mut self, width: f32) -> D2D_RECT_F {
        if self.x > self.left && self.x + width > self.right {
            self.x = self.left;
            self.y += self.height + self.gap.min(6.0);
        }
        let r = rect(self.x, self.y, (self.x + width).min(self.right), self.y + self.height);
        self.x += width + self.gap;
        r
    }

    pub(crate) fn bottom(&self) -> f32 {
        self.y + self.height
    }
}
