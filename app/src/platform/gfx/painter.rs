//! The painter: everything a frame draws goes through it.

use replay::ids::UnitType;

use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_PROPERTIES1, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    D2D1_ROUNDED_RECT, ID2D1Bitmap1, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{IDWriteFactory, IDWriteTextFormat};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::ui::flags;

use super::{BitmapKey, ICON_DRAW, KeptPicture, Picture, PictureKey, Surface, TextCache, app_icon_bgra, rect};

/// Drawing helpers over a surface already inside `BeginDraw`.
pub(crate) struct Painter<'a> {
    pub s: &'a Surface,
    pub(super) dw: &'a IDWriteFactory,
    pub(super) texts: &'a std::cell::RefCell<TextCache>,
    pub(super) dash: &'a ID2D1StrokeStyle,
}

impl Painter<'_> {
    /// Fills a rectangle.
    pub(crate) fn fill(&self, r: D2D_RECT_F, color: D2D1_COLOR_F) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s.brush.SetColor(&raw const color);
            self.s.target.FillRectangle(&raw const r, &self.s.brush);
        }
    }

    /// Fills a rounded rectangle.
    pub(crate) fn fill_round(&self, r: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s.brush.SetColor(&raw const color);
            self.s.target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &self.s.brush);
        }
    }

    /// Draws a line.
    pub(crate) fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: D2D1_COLOR_F, width: f32) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s.brush.SetColor(&raw const color);
            self.s.target.DrawLine(
                windows_numerics::Vector2 { X: x0, Y: y0 },
                windows_numerics::Vector2 { X: x1, Y: y1 },
                &self.s.brush,
                width,
                None,
            );
        }
    }

    /// Draws a dashed line.
    pub(crate) fn dashed(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: D2D1_COLOR_F, width: f32) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s.brush.SetColor(&raw const color);
            self.s.target.DrawLine(
                windows_numerics::Vector2 { X: x0, Y: y0 },
                windows_numerics::Vector2 { X: x1, Y: y1 },
                &self.s.brush,
                width,
                self.dash,
            );
        }
    }

    /// Outlines a circle.
    pub(crate) fn ring(&self, x: f32, y: f32, radius: f32, color: D2D1_COLOR_F, width: f32) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s.brush.SetColor(&raw const color);
            self.s.target.DrawEllipse(
                &D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius },
                &self.s.brush,
                width,
                None,
            );
        }
    }

    /// The scouting step's icon: the worker in a dashed ring.
    pub(crate) fn scout_icon(&self, worker: UnitType, r: D2D_RECT_F, color: D2D1_COLOR_F, opacity: f32) {
        let (cx, cy) = (f32::midpoint(r.left, r.right), f32::midpoint(r.top, r.bottom));
        let radius = (r.right - r.left).min(r.bottom - r.top) / 2.0 - 1.0;
        let mut ring = color;
        ring.a *= opacity;
        self.dashed_ring(cx, cy, radius, ring, 1.5);
        let k = radius * 0.72;
        self.icon(replay::build_order::Item::Unit(worker), rect(cx - k, cy - k, cx + k, cy + k), opacity);
    }

    /// Outlines a circle with dashes.
    pub(crate) fn dashed_ring(&self, x: f32, y: f32, radius: f32, color: D2D1_COLOR_F, width: f32) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s.brush.SetColor(&raw const color);
            self.s.target.DrawEllipse(
                &D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius },
                &self.s.brush,
                width,
                self.dash,
            );
        }
    }

    /// Fills a circle.
    pub(crate) fn circle(&self, x: f32, y: f32, radius: f32, color: D2D1_COLOR_F) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s.brush.SetColor(&raw const color);
            self.s.target.FillEllipse(
                &D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius },
                &self.s.brush,
            );
        }
    }

    /// Fills a diamond (a square standing on a corner) centred at a point.
    pub(crate) fn diamond(&self, x: f32, y: f32, radius: f32, color: D2D1_COLOR_F) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            let mut previous = windows_numerics::Matrix3x2::default();
            self.s.target.GetTransform(&raw mut previous);
            // A 45° rotation about (x, y), then the current transform.
            let (c, s) = (std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2);
            let local = windows_numerics::Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: x - c * x + s * y, M32: y - s * x - c * y };
            self.s.target.SetTransform(&(local * previous));
            let h = radius * std::f32::consts::FRAC_1_SQRT_2;
            self.s.brush.SetColor(&raw const color);
            self.s.target.FillRectangle(&rect(x - h, y - h, x + h, y + h), &self.s.brush);
            self.s.target.SetTransform(&raw const previous);
        }
    }

    /// Where the origin is now, in window coordinates.
    pub(crate) fn origin(&self) -> (f32, f32) {
        let mut m = windows_numerics::Matrix3x2::default();
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe { self.s.target.GetTransform(&raw mut m) };
        (m.M31, m.M32)
    }

    /// Moves the origin of everything drawn next to (`dx`, `dy`).
    pub(crate) fn translate(&self, dx: f32, dy: f32) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe { self.s.target.SetTransform(&windows_numerics::Matrix3x2::translation(dx, dy)) };
    }

    /// Puts the origin back at the window's top-left corner.
    pub(crate) fn reset_transform(&self) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe { self.s.target.SetTransform(&windows_numerics::Matrix3x2::identity()) };
    }

    /// Clips drawing to a rectangle until [`Painter::unclip`].
    pub(crate) fn clip(&self, r: D2D_RECT_F) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe { self.s.target.PushAxisAlignedClip(&raw const r, D2D1_ANTIALIAS_MODE_ALIASED) };
    }

    /// Removes the last clip.
    pub(crate) fn unclip(&self) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe { self.s.target.PopAxisAlignedClip() };
    }

    /// Outlines a rounded rectangle.
    pub(crate) fn stroke_round(&self, r: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F, width: f32) {
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s.brush.SetColor(&raw const color);
            self.s.target.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius },
                &self.s.brush,
                width,
                None,
            );
        }
    }

    /// Draws a text in a box, using the layout cache.
    pub(crate) fn text(&self, s: &str, format: &IDWriteTextFormat, r: D2D_RECT_F, color: D2D1_COLOR_F) {
        if s.is_empty() || r.right <= r.left {
            return;
        }
        let Some(layout) = self.texts.borrow_mut().get(self.dw, s, format, r.right - r.left, r.bottom - r.top) else { return };
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s.brush.SetColor(&raw const color);
            self.s.target.DrawTextLayout(
                windows_numerics::Vector2 { X: r.left, Y: r.top },
                &layout,
                &self.s.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
    }

    /// Draws an item's icon; returns `false` if the item has none.
    /// Draws an item's icon tinted with a colour (`0xRRGGBB`).
    pub(crate) fn icon_tinted(&self, item: replay::build_order::Item, r: D2D_RECT_F, color: u32, opacity: f32) -> bool {
        let Some(src) = crate::ui::icons::source_rect(item) else { return false };
        let mut cache = self.s.tinted.borrow_mut();
        if !cache.iter().any(|(c, _)| *c == color) {
            let Some(bitmap) = self.tinted_atlas(color) else { return self.icon(item, r, opacity) };
            cache.push((color, bitmap));
        }
        let Some((_, bitmap)) = cache.iter().find(|(c, _)| *c == color) else { return false };
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s.target.DrawBitmap(
                bitmap,
                Some(&raw const r),
                opacity,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                Some(&raw const src),
                None,
            );
        }
        true
    }

    /// The atlas with every grey multiplied by a colour, lightened so the
    /// icon's shading stays visible.
    pub(super) fn tinted_atlas(&self, color: u32) -> Option<ID2D1Bitmap1> {
        let mut atlas = crate::ui::icons::decode()?;
        let light = |shift: u32| {
            let c = ((color >> shift) & 0xff) as f32;
            (c * 0.75 + 255.0 * 0.25) / 255.0
        };
        let (rf, gf, bf) = (light(16), light(8), light(0));
        for px in atlas.bgra.as_chunks_mut::<4>().0 {
            px[0] = (f32::from(px[0]) * bf) as u8;
            px[1] = (f32::from(px[1]) * gf) as u8;
            px[2] = (f32::from(px[2]) * rf) as u8;
        }
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s
                .target
                .CreateBitmap(
                    D2D_SIZE_U { width: atlas.width, height: atlas.height },
                    Some(atlas.bgra.as_ptr().cast()),
                    atlas.width * 4,
                    &raw const props,
                )
                .ok()
        }
    }

    /// Draws a unit's or building's sprite in a player's colour, fitted and
    /// centred in `r`; returns `false` if it has none.
    pub(crate) fn sprite(&self, item: replay::build_order::Item, r: D2D_RECT_F, color: u32, opacity: f32) -> bool {
        let (replay::build_order::Item::Unit(id) | replay::build_order::Item::Building(id)) = item else { return false };
        let Some(sp) = crate::ui::sprites::get(id) else { return false };
        let mut cache = self.s.sprites.borrow_mut();
        let bitmap = cache.entry(BitmapKey::Sprite(id, color)).or_insert_with(|| {
            let px = sp.bgra(color);
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
            unsafe {
                self.s
                    .target
                    .CreateBitmap(
                        D2D_SIZE_U { width: sp.width, height: sp.height },
                        Some(px.as_ptr().cast()),
                        sp.width * 4,
                        &raw const props,
                    )
                    .ok()
            }
        });
        let Some(bitmap) = bitmap else { return false };
        let (bw, bh) = (r.right - r.left, r.bottom - r.top);
        let k = (bw / sp.width as f32).min(bh / sp.height as f32);
        let (w, h) = (sp.width as f32 * k, sp.height as f32 * k);
        let (x, y) = (r.left + (bw - w) / 2.0, r.top + (bh - h) / 2.0);
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            self.s.target.DrawBitmap(
                &*bitmap,
                Some(&rect(x, y, x + w, y + h)),
                opacity,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                Some(&rect(0.0, 0.0, sp.width as f32, sp.height as f32)),
                None,
            );
        }
        true
    }

    /// Draws an alpha mask (`size` × `size`) in a colour, fitted in `r`.
    pub(crate) fn mask(&self, alpha: &[u8], size: u32, r: D2D_RECT_F, color: u32) {
        let mut cache = self.s.sprites.borrow_mut();
        let bitmap = cache.entry(BitmapKey::Mask(color)).or_insert_with(|| {
            let (cr, cg, cb) = ((color >> 16) & 255, (color >> 8) & 255, color & 255);
            let px: Vec<u8> = alpha
                .iter()
                .flat_map(|&a| {
                    let a = u32::from(a);
                    [(cb * a / 255) as u8, (cg * a / 255) as u8, (cr * a / 255) as u8, a as u8]
                })
                .collect();
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
            unsafe {
                self.s
                    .target
                    .CreateBitmap(D2D_SIZE_U { width: size, height: size }, Some(px.as_ptr().cast()), size * 4, &raw const props)
                    .ok()
            }
        });
        if let Some(b) = bitmap {
            // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
            unsafe { self.s.target.DrawBitmap(&*b, Some(&raw const r), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) };
        }
    }

    /// Draws a map from above, stretched to `r`.
    pub(crate) fn terrain(&self, terrain: &maps::Terrain, r: D2D_RECT_F) {
        self.terrain_of(terrain.id(), r, || terrain);
    }

    /// Like [`Self::terrain`], for a map that `make` gives the first time it is drawn.
    pub(crate) fn terrain_of<T: std::borrow::Borrow<maps::Terrain>>(&self, map: maps::MapId, r: D2D_RECT_F, make: impl FnOnce() -> T) {
        let mut cache = self.s.sprites.borrow_mut();
        let bitmap = cache.entry(BitmapKey::Terrain(map)).or_insert_with(|| {
            let made = make();
            let terrain = made.borrow();
            if terrain.pixels().is_empty() {
                return None;
            }
            let px: Vec<u8> = terrain.pixels().iter().flat_map(|&[red, green, blue]| [blue, green, red, 255]).collect();
            let (width, height) = (u32::from(terrain.width()), u32::from(terrain.height()));
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            // SAFETY: the device context is ours and alive; `px` holds `width` × `height` pixels of 4 bytes and outlives the call.
            unsafe { self.s.target.CreateBitmap(D2D_SIZE_U { width, height }, Some(px.as_ptr().cast()), width * 4, &raw const props).ok() }
        });
        if let Some(b) = bitmap {
            // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
            unsafe { self.s.target.DrawBitmap(&*b, Some(&raw const r), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) };
        }
    }

    /// Draws a picture kept from one frame to the next under `key`, made by `make` the first time.
    pub(crate) fn picture(&self, key: PictureKey, r: D2D_RECT_F, opacity: f32, make: impl FnOnce() -> Picture) {
        let mut cache = self.s.pictures.borrow_mut();
        let now = self.s.frame.get();
        let kept = cache.entry(key).or_insert_with(|| {
            let Picture { pixels, width, height } = make();
            debug_assert_eq!(pixels.len(), (width * height * 4) as usize);
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let size = D2D_SIZE_U { width, height };
            // SAFETY: the device context is ours and alive; `pixels` holds `width` × `height` pixels of 4 bytes and outlives the call.
            let bitmap = unsafe { self.s.target.CreateBitmap(size, Some(pixels.as_ptr().cast()), width * 4, &raw const props).ok() };
            KeptPicture { bitmap, bytes: pixels.len(), used: now }
        });
        kept.used = now;
        if let Some(b) = &kept.bitmap {
            // SAFETY: the device context and the bitmap are ours and alive; `r` is a local that outlives the call.
            unsafe { self.s.target.DrawBitmap(b, Some(&raw const r), opacity, D2D1_INTERPOLATION_MODE_LINEAR, None, None) };
        }
    }

    /// Physical pixels per logical pixel.
    pub(crate) fn scale(&self) -> f32 {
        self.s.scale
    }

    /// Draws the flag of a country `width` wide, from `left` on, with its centre at the height `middle`. Returns whether
    /// there is one.
    pub(crate) fn flag(&self, country: players::country::Country, (left, middle): (f32, f32), width: f32) -> bool {
        let Some(flag) = flags::get(country) else { return false };
        let mut cache = self.s.sprites.borrow_mut();
        let bitmap = cache.entry(BitmapKey::Flag(country)).or_insert_with(|| {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let size = D2D_SIZE_U { width: flags::WIDTH, height: flag.height };
            // SAFETY: the pixels, `size` rows of four bytes a pixel, outlive the call that copies them.
            unsafe { self.s.target.CreateBitmap(size, Some(flag.bgra.as_ptr().cast()), flags::WIDTH * 4, &raw const props).ok() }
        });
        let Some(bitmap) = bitmap else { return false };
        let half = width * flag.height as f32 / flags::WIDTH as f32 / 2.0;
        let r = rect(left, middle - half, left + width, middle + half);
        // SAFETY: the bitmap and the device context are ours and alive.
        unsafe { self.s.target.DrawBitmap(&*bitmap, Some(&raw const r), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) };
        true
    }

    /// Draws the app's own icon (from the executable's resources) in `r`.
    pub(crate) fn app_icon(&self, r: D2D_RECT_F) {
        const SIZE: u32 = 64;
        let mut cache = self.s.sprites.borrow_mut();
        let bitmap = cache.entry(BitmapKey::AppIcon).or_insert_with(|| {
            let px = app_icon_bgra(SIZE)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
            unsafe {
                self.s
                    .target
                    .CreateBitmap(D2D_SIZE_U { width: SIZE, height: SIZE }, Some(px.as_ptr().cast()), SIZE * 4, &raw const props)
                    .ok()
            }
        });
        if let Some(b) = bitmap {
            // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
            unsafe { self.s.target.DrawBitmap(&*b, Some(&raw const r), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) };
        }
    }

    pub(crate) fn icon(&self, item: replay::build_order::Item, r: D2D_RECT_F, opacity: f32) -> bool {
        let Some(slot) = crate::ui::icons::slot(item) else { return false };
        // Fast path: 1:1 copy from the scaled atlas, aligned to physical pixels.
        if let Some((bitmap, px)) = &self.s.icons_scaled
            && (r.right - r.left - ICON_DRAW).abs() < 0.01
        {
            let sc = self.s.scale;
            let cols = crate::ui::icon_map::COLUMNS;
            let (sx, sy) = ((slot % cols * px) as f32, (slot / cols * px) as f32);
            let x = (r.left * sc).round() / sc;
            let y = (r.top * sc).round() / sc;
            let side = *px as f32 / sc;
            // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
            unsafe {
                self.s.target.DrawBitmap(
                    bitmap,
                    Some(&rect(x, y, x + side, y + side)),
                    opacity,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    Some(&rect(sx, sy, sx + *px as f32, sy + *px as f32)),
                    None,
                );
            }
            return true;
        }
        let (Some(bitmap), Some(src)) = (&self.s.icons, crate::ui::icons::source_rect(item)) else { return false };
        // SAFETY: the device context, brush and bitmaps are ours and alive; every pointer passed is to a local that outlives the call.
        unsafe {
            // High-quality cubic: 64 px icons scale down without jagged edges.
            self.s.target.DrawBitmap(
                bitmap,
                Some(&raw const r),
                opacity,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                Some(&raw const src),
                None,
            );
        }
        true
    }
}
