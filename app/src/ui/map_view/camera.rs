//! What part of the map is seen, and how large.

use maps::Terrain;
use replay::position::TILE_SIZE;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::platform::gfx::rect;

/// The largest size of a tile, in logical pixels: the one of the game's graphics.
const ZOOM_MAX: f32 = 64.0;
/// The size a tile takes at least when a building is looked for.
const ZOOM_NEAR: f32 = 20.0;
/// Room left around the whole map.
const MARGIN: f32 = 0.98;
/// Pixels of the map in a tile.
const TILE: f32 = TILE_SIZE as f32;

/// A point of the map, in its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) struct MapPoint {
    pub x: f32,
    pub y: f32,
}

/// Where the map is looked at from.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Camera {
    center: MapPoint,
    /// Logical pixels a tile takes; `None` shows the whole map.
    zoom: Option<f32>,
}

/// How the map falls on the window.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Projection {
    /// Window coordinates of the map's corner.
    pub left: f32,
    pub top: f32,
    /// Logical pixels per pixel of the map.
    pub scale: f32,
}

impl Projection {
    pub(crate) fn x(&self, x: f32) -> f32 {
        self.left + x * self.scale
    }

    pub(crate) fn y(&self, y: f32) -> f32 {
        self.top + y * self.scale
    }

    pub(crate) fn rect(&self, left: f32, top: f32, width: f32, height: f32) -> D2D_RECT_F {
        rect(self.x(left), self.y(top), self.x(left + width), self.y(top + height))
    }

    /// The point of the map under one of the window.
    pub(crate) fn to_map(self, x: f32, y: f32) -> MapPoint {
        MapPoint { x: (x - self.left) / self.scale, y: (y - self.top) / self.scale }
    }

    /// Logical pixels a tile takes.
    pub(crate) fn tile(&self) -> f32 {
        self.scale * TILE
    }
}

/// The size of a tile that shows the whole map.
fn whole(canvas: D2D_RECT_F, terrain: &Terrain) -> f32 {
    let (w, h) = (canvas.right - canvas.left, canvas.bottom - canvas.top);
    ((w / f32::from(terrain.width())).min(h / f32::from(terrain.height())) * MARGIN).max(0.5)
}

impl Camera {
    pub(crate) fn projection(&self, canvas: D2D_RECT_F, terrain: &Terrain) -> Projection {
        let zoom = self.zoom.unwrap_or(0.0).max(whole(canvas, terrain));
        let scale = zoom / TILE;
        // Never past the edges; a map smaller than the canvas stays in its middle.
        let place = |start: f32, end: f32, tiles: u16, center: f32| {
            let (room, size) = (end - start, f32::from(tiles) * zoom);
            if size <= room { start + (room - size) / 2.0 } else { start + (room / 2.0 - center * scale).clamp(room - size, 0.0) }
        };
        Projection {
            left: place(canvas.left, canvas.right, terrain.width(), self.center.x),
            top: place(canvas.top, canvas.bottom, terrain.height(), self.center.y),
            scale,
        }
    }

    /// Changes the size by a factor; what is under `at` (a point of the window) stays there.
    pub(crate) fn zoom_by(&mut self, factor: f32, at: (f32, f32), canvas: D2D_RECT_F, terrain: &Terrain) {
        let before = self.projection(canvas, terrain);
        let least = whole(canvas, terrain);
        let zoom = (before.tile() * factor).min(ZOOM_MAX.max(least));
        if zoom <= least * 1.001 {
            *self = Camera::default();
            return;
        }
        let under = before.to_map(at.0, at.1);
        let scale = zoom / TILE;
        let middle = (f32::midpoint(canvas.left, canvas.right), f32::midpoint(canvas.top, canvas.bottom));
        self.zoom = Some(zoom);
        self.center = MapPoint { x: under.x + (middle.0 - at.0) / scale, y: under.y + (middle.1 - at.1) / scale };
        self.settle(canvas, terrain);
    }

    /// Moves the map with the pointer.
    pub(crate) fn drag(&mut self, dx: f32, dy: f32, canvas: D2D_RECT_F, terrain: &Terrain) {
        let scale = self.projection(canvas, terrain).scale;
        self.center.x -= dx / scale;
        self.center.y -= dy / scale;
        self.settle(canvas, terrain);
    }

    /// Looks at a point of the map from near.
    pub(crate) fn look_at(&mut self, point: MapPoint, canvas: D2D_RECT_F, terrain: &Terrain) {
        self.zoom = Some(self.projection(canvas, terrain).tile().max(ZOOM_NEAR));
        self.center = point;
        self.settle(canvas, terrain);
    }

    /// Shows the whole map.
    pub(crate) fn fit(&mut self) {
        *self = Camera::default();
    }

    /// Takes the centre back to what is really seen, so that a drag past an edge leaves nothing to undo.
    fn settle(&mut self, canvas: D2D_RECT_F, terrain: &Terrain) {
        let middle = (f32::midpoint(canvas.left, canvas.right), f32::midpoint(canvas.top, canvas.bottom));
        self.center = self.projection(canvas, terrain).to_map(middle.0, middle.1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANVAS: D2D_RECT_F = D2D_RECT_F { left: 100.0, top: 50.0, right: 900.0, bottom: 650.0 };

    fn terrain() -> Terrain {
        Terrain::of_known(&maps::Table::builtin().maps()[0])
    }

    #[test]
    fn the_whole_map_is_in_the_middle() {
        let (terrain, camera) = (terrain(), Camera::default());
        let p = camera.projection(CANVAS, &terrain);
        let size = f32::from(terrain.width()) * TILE;
        assert!((p.x(size / 2.0) - 500.0).abs() < 0.01);
        assert!(p.y(0.0) >= CANVAS.top && p.y(f32::from(terrain.height()) * TILE) <= CANVAS.bottom);
    }

    #[test]
    fn zooming_keeps_what_is_under_the_pointer() {
        let (terrain, mut camera) = (terrain(), Camera::default());
        let at = (480.0, 333.0);
        camera.zoom_by(6.0, at, CANVAS, &terrain);
        let before = camera.projection(CANVAS, &terrain).to_map(at.0, at.1);
        camera.zoom_by(1.5, at, CANVAS, &terrain);
        let after = camera.projection(CANVAS, &terrain).to_map(at.0, at.1);
        assert!((before.x - after.x).abs() < 0.1 && (before.y - after.y).abs() < 0.1, "{before:?} {after:?}");
        for _ in 0..20 {
            camera.zoom_by(1.5, at, CANVAS, &terrain);
        }
        assert!((camera.projection(CANVAS, &terrain).tile() - ZOOM_MAX).abs() < 0.01);
    }

    #[test]
    fn the_map_does_not_leave_the_canvas() {
        let (terrain, mut camera) = (terrain(), Camera::default());
        camera.zoom_by(8.0, (500.0, 350.0), CANVAS, &terrain);
        camera.drag(1e6, 1e6, CANVAS, &terrain);
        let p = camera.projection(CANVAS, &terrain);
        assert!((p.left - CANVAS.left).abs() < 0.01 && (p.top - CANVAS.top).abs() < 0.01);
        // A drag back is seen at once.
        camera.drag(-10.0, 0.0, CANVAS, &terrain);
        assert!((camera.projection(CANVAS, &terrain).left - (CANVAS.left - 10.0)).abs() < 0.1);
    }
}
