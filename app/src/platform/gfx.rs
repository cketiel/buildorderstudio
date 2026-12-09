//! Direct2D and DirectWrite: factories, the window surface, brushes, text
//! formats and icons.
//!
//! All drawing is expressed in logical pixels (96 DPI); Direct2D scales to the
//! monitor's DPI.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device};
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

use crate::ui::icons;

/// Builds a colour from `0xRRGGBB` and an opacity.
pub fn rgba(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: ((rgb >> 16) & 0xff) as f32 / 255.0, g: ((rgb >> 8) & 0xff) as f32 / 255.0, b: (rgb & 0xff) as f32 / 255.0, a }
}

/// Builds a rectangle from its edges.
pub fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F { left, top, right, bottom }
}

/// Text formats used by the interface.
pub struct Fonts {
    pub title: IDWriteTextFormat,
    pub body: IDWriteTextFormat,
    pub bold: IDWriteTextFormat,
    pub bold_right: IDWriteTextFormat,
    pub small: IDWriteTextFormat,
    pub small_right: IDWriteTextFormat,
    pub small_center: IDWriteTextFormat,
    pub mono: IDWriteTextFormat,
    pub mono_center: IDWriteTextFormat,
    /// Item numbers on the card icons.
    pub badge: IDWriteTextFormat,
    /// Panel titles ("EXPLORER").
    pub section: IDWriteTextFormat,
    /// Interface icons (Segoe MDL2 Assets), at two sizes.
    pub icons: IDWriteTextFormat,
    pub icons_big: IDWriteTextFormat,
}

/// Resources tied to the window surface, recreated if the device is lost.
///
/// Direct3D runs on WARP, its multithreaded CPU rasterizer. Creating a GPU
/// device costs about 170 ms on the development machine (driver start-up)
/// against about 15 ms for WARP, and WARP is more than enough for a 2D
/// interface. Setting `BO_GPU=1` forces the GPU, for diagnostics.
pub struct Surface {
    pub target: ID2D1DeviceContext,
    swap_chain: IDXGISwapChain1,
    pub brush: ID2D1SolidColorBrush,
    /// Original atlas (64 px per icon).
    pub icons: Option<ID2D1Bitmap1>,
    /// Copy scaled to the drawing size, and its icon size in physical pixels.
    icons_scaled: Option<(ID2D1Bitmap1, u32)>,
    /// Physical pixels per logical pixel.
    scale: f32,
    /// Copies of the atlas tinted with a player's colour, made when first
    /// needed (the palette of the editor).
    tinted: std::cell::RefCell<Vec<(u32, ID2D1Bitmap1)>>,
    /// Unit and building sprites in a player's colour, made when first drawn.
    sprites: std::cell::RefCell<std::collections::HashMap<(u16, u32), Option<ID2D1Bitmap1>>>,
}

/// Direct3D device created on a worker thread at the very start of the
/// process, in parallel with the window and DirectWrite.
///
/// The device travels as a raw pointer because the crate does not declare the
/// Direct3D COM interfaces `Send`. The same thread also decompresses the icon
/// atlas.
pub struct PendingDevice(std::thread::JoinHandle<(usize, Option<icons::Atlas>)>);

impl PendingDevice {
    /// Starts creating the device and decoding the atlas.
    pub fn spawn() -> Self {
        Self(std::thread::spawn(|| (create_device().map_or(0, |d| d.into_raw() as usize), icons::decode())))
    }

    /// Waits for the worker thread and takes its results.
    fn join(self) -> (Option<ID3D11Device>, Option<icons::Atlas>) {
        let Ok((raw, atlas)) = self.0.join() else { return (None, None) };
        // SAFETY: `raw` came from `into_raw` on a live device and is taken back once.
        ((raw != 0).then(|| unsafe { ID3D11Device::from_raw(raw as *mut _) }), atlas)
    }
}

/// Creates the Direct3D 11 device (WARP unless `BO_GPU` is set).
fn create_device() -> Result<ID3D11Device> {
    let driver = if std::env::var_os("BO_GPU").is_some() { D3D_DRIVER_TYPE_HARDWARE } else { D3D_DRIVER_TYPE_WARP };
    let mut device: Option<ID3D11Device> = None;
    unsafe {
        D3D11CreateDevice(
            None,
            driver,
            Default::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?
    };
    device.ok_or_else(windows::core::Error::empty)
}

/// Cache of text layouts already built by DirectWrite.
///
/// Laying out a text (glyph shaping, trimming with an ellipsis) costs tens of
/// microseconds, and a screen holds about a hundred. A text's box does not
/// change while scrolling, so the same layout serves frame after frame.
#[derive(Default)]
pub struct TextCache {
    map: std::collections::HashMap<u64, (Box<str>, IDWriteTextLayout)>,
}

impl TextCache {
    /// Entry count at which the cache is cleared.
    const MAX: usize = 4096;

    /// Returns the layout for `s` in a `w` x `h` box, building it if needed.
    fn get(&mut self, dw: &IDWriteFactory, s: &str, format: &IDWriteTextFormat, w: f32, h: f32) -> Option<IDWriteTextLayout> {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (s, format.as_raw() as usize, w.to_bits(), h.to_bits()).hash(&mut hasher);
        let key = hasher.finish();
        if let Some((text, layout)) = self.map.get(&key)
            && &**text == s
        {
            return Some(layout.clone());
        }
        let wide: Vec<u16> = s.encode_utf16().collect();
        let layout = unsafe { dw.CreateTextLayout(&wide, format, w.max(0.0), h.max(0.0)).ok()? };
        if self.map.len() >= Self::MAX {
            self.map.clear();
        }
        self.map.insert(key, (s.into(), layout.clone()));
        Some(layout)
    }
}

/// Graphics state shared by the whole window.
pub struct Gfx {
    pending: Option<PendingDevice>,
    dw: IDWriteFactory,
    texts: std::cell::RefCell<TextCache>,
    factory: ID2D1Factory1,
    pub fonts: Fonts,
    /// Stroke style of dashed lines.
    dash: ID2D1StrokeStyle,
    pub surface: Option<Surface>,
    dpi: f32,
}

/// Creates a single-line text format, vertically centred and trimmed with an ellipsis.
fn text_format(
    dw: &IDWriteFactory,
    family: PCWSTR,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    align: DWRITE_TEXT_ALIGNMENT,
) -> Result<IDWriteTextFormat> {
    // The locale of the interface language guides font fallback and shaping.
    let locale = HSTRING::from(crate::i18n::active().locale());
    unsafe {
        let f = dw.CreateTextFormat(family, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, &locale)?;
        f.SetTextAlignment(align)?;
        f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        // Text that does not fit is cut with an ellipsis instead of overflowing the card.
        let sign = dw.CreateEllipsisTrimmingSign(&f)?;
        let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
        f.SetTrimming(&trimming, &sign)?;
        Ok(f)
    }
}

/// Creates every text format of the interface.
fn make_fonts(dw: &IDWriteFactory) -> Result<Fonts> {
    let ui = w!("Segoe UI Variable Text");
    let mono = w!("Cascadia Mono");
    let (lead, trail, center) = (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_ALIGNMENT_CENTER);
    let (normal, semi) = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD);
    Ok(Fonts {
        title: text_format(dw, w!("Segoe UI Variable Display"), 20.0, semi, lead)?,
        body: text_format(dw, ui, 13.0, normal, lead)?,
        bold: text_format(dw, ui, 13.0, semi, lead)?,
        bold_right: text_format(dw, ui, 13.0, semi, trail)?,
        small: text_format(dw, ui, 11.5, normal, lead)?,
        small_right: text_format(dw, ui, 11.5, normal, trail)?,
        small_center: text_format(dw, ui, 11.5, normal, center)?,
        mono: text_format(dw, mono, 11.0, normal, lead)?,
        mono_center: text_format(dw, mono, 11.0, normal, center)?,
        badge: text_format(dw, ui, 10.0, DWRITE_FONT_WEIGHT_BOLD, center)?,
        section: text_format(dw, ui, 11.0, semi, lead)?,
        icons: text_format(dw, icon_family(dw), 12.0, normal, center)?,
        icons_big: text_format(dw, icon_family(dw), 18.0, normal, center)?,
    })
}

/// Icon font: Segoe Fluent Icons where it exists (Windows 11), otherwise
/// Segoe MDL2 Assets (Windows 10).
fn icon_family(dw: &IDWriteFactory) -> PCWSTR {
    let fluent = w!("Segoe Fluent Icons");
    let found = unsafe {
        let mut collection = None;
        dw.GetSystemFontCollection(&mut collection, false).is_ok()
            && collection.is_some_and(|c| {
                let (mut index, mut exists) = (0u32, windows::core::BOOL(0));
                c.FindFamilyName(fluent, &mut index, &mut exists).is_ok() && exists.as_bool()
            })
    };
    if found { fluent } else { w!("Segoe MDL2 Assets") }
}

impl Gfx {
    /// Creates the factories and fonts. The surface is created on the first paint.
    pub fn new(dpi: f32, pending: PendingDevice) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let fonts = make_fonts(&dw)?;
            // Dashes and gaps are in multiples of the line width.
            let props = D2D1_STROKE_STYLE_PROPERTIES1 { dashStyle: D2D1_DASH_STYLE_CUSTOM, ..Default::default() };
            let dash = factory.CreateStrokeStyle(&props, Some(&[3.0, 3.0]))?.into();
            Ok(Self { pending: Some(pending), dw, texts: Default::default(), factory, fonts, dash, surface: None, dpi })
        }
    }

    /// Recreates the text formats, for a new interface language (its locale
    /// guides font fallback and shaping).
    pub fn reload_fonts(&mut self) {
        if let Ok(fonts) = make_fonts(&self.dw) {
            self.fonts = fonts;
            *self.texts.borrow_mut() = TextCache::default();
        }
    }

    /// Width of a text in logical pixels.
    pub fn measure(&self, s: &str, format: &IDWriteTextFormat) -> f32 {
        let layout = self.texts.borrow_mut().get(&self.dw, s, format, 4096.0, 100.0);
        layout
            .and_then(|l| unsafe {
                let mut m = DWRITE_TEXT_METRICS::default();
                l.GetMetrics(&mut m).map(|_| m.widthIncludingTrailingWhitespace).ok()
            })
            .unwrap_or(s.len() as f32 * 7.0)
    }

    /// Lays out a text into the cache without drawing it.
    pub fn prewarm(&self, s: &str, format: &IDWriteTextFormat, w: f32, h: f32) {
        let _ = self.texts.borrow_mut().get(&self.dw, s, format, w, h);
    }

    /// Drawing helpers for the current frame (`None` without a surface).
    pub fn painter(&self) -> Option<Painter<'_>> {
        Some(Painter { s: self.surface.as_ref()?, dw: &self.dw, texts: &self.texts, dash: &self.dash })
    }

    /// Applies a new monitor DPI and rescales the icons.
    pub fn set_dpi(&mut self, dpi: f32) {
        self.dpi = dpi;
        if let Some(s) = &mut self.surface {
            unsafe { s.target.SetDpi(dpi, dpi) };
            s.scale = dpi / 96.0;
            s.icons_scaled = scale_icons(s);
        }
    }

    /// Resizes the swap chain buffers to the new window size.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let ok = self.surface.as_ref().is_some_and(|s| unsafe {
            s.target.SetTarget(None);
            s.swap_chain.ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)).is_ok()
                && bind_back_buffer(s).is_ok()
        });
        if !ok {
            self.surface = None;
        }
    }

    /// Creates the window's drawing surface, the first time or after a device loss.
    pub fn ensure_surface(&mut self, hwnd: HWND) -> Result<()> {
        if self.surface.is_some() {
            return Ok(());
        }
        unsafe {
            // Use the start-up device if it is there; otherwise (or after a
            // device loss) create a new one. The decompressed atlas only lives
            // until its bitmap exists: no copy is kept in memory, and it is
            // decompressed again if the device is lost.
            let (device, atlas) = self.pending.take().map_or((None, None), PendingDevice::join);
            let device = match device {
                Some(d) => d,
                None => create_device()?,
            };
            let atlas = atlas.or_else(icons::decode);

            let dxgi: IDXGIDevice = device.cast()?;
            let target = self.factory.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let mut rc = RECT::default();
            GetClientRect(hwnd, &mut rc)?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: (rc.right - rc.left).max(1) as u32,
                Height: (rc.bottom - rc.top).max(1) as u32,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let dxgi_factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let swap_chain = dxgi_factory.CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)?;

            target.SetDpi(self.dpi, self.dpi);
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = target.CreateSolidColorBrush(&rgba(0, 1.0), None)?;
            let icons = atlas.as_ref().and_then(|a| {
                let props = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                };
                target
                    .CreateBitmap(D2D_SIZE_U { width: a.width, height: a.height }, Some(a.bgra.as_ptr() as *const _), a.width * 4, &props)
                    .ok()
            });
            let mut surface = Surface {
                target,
                swap_chain,
                brush,
                icons,
                icons_scaled: None,
                scale: self.dpi / 96.0,
                tinted: Default::default(),
                sprites: Default::default(),
            };
            surface.icons_scaled = scale_icons(&surface);
            bind_back_buffer(&surface)?;
            self.surface = Some(surface);
        }
        Ok(())
    }

    /// Drops the surface, after a device loss or before the window is destroyed.
    pub fn discard_surface(&mut self) {
        self.surface = None;
    }
}

/// Drawing size of the card icons, in logical pixels.
pub const ICON_DRAW: f32 = 32.0;

/// Scales the atlas to the exact drawing size once, with high-quality cubic
/// filtering.
///
/// Each frame then copies pixels 1:1, which on WARP is much cheaper than
/// filtering (about 2 ms per frame with 30 icons).
fn scale_icons(s: &Surface) -> Option<(ID2D1Bitmap1, u32)> {
    let atlas = s.icons.as_ref()?;
    let px = (ICON_DRAW * s.scale).round().max(1.0) as u32;
    let size = unsafe { atlas.GetPixelSize() };
    let n = crate::ui::icon_map::ICON_SIZE;
    let (w, h) = (size.width / n * px, size.height / n * px);
    unsafe {
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        let scaled = s.target.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &props).ok()?;
        let previous = s.target.GetTarget().ok();
        let (mut dx, mut dy) = (0.0, 0.0);
        s.target.GetDpi(&mut dx, &mut dy);
        s.target.SetTarget(&scaled);
        s.target.SetDpi(96.0, 96.0);
        s.target.BeginDraw();
        s.target.Clear(Some(&rgba(0, 0.0)));
        s.target.DrawBitmap(atlas, Some(&rect(0.0, 0.0, w as f32, h as f32)), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
        let ok = s.target.EndDraw(None, None).is_ok();
        s.target.SetTarget(previous.as_ref());
        s.target.SetDpi(dx, dy);
        ok.then_some((scaled, px))
    }
}

/// Makes the swap chain's back buffer the drawing target.
fn bind_back_buffer(s: &Surface) -> Result<()> {
    unsafe {
        let buffer: IDXGISurface = s.swap_chain.GetBuffer(0)?;
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
            // The context DPI applies; the target itself is in physical pixels.
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let bitmap = s.target.CreateBitmapFromDxgiSurface(&buffer, Some(&props))?;
        s.target.SetTarget(&bitmap);
    }
    Ok(())
}

impl Surface {
    /// Shows the drawn frame.
    ///
    /// `sync` = 1 waits for vertical blank; 0 presents at once (benchmarks).
    pub fn present(&self, sync: u32) -> Result<()> {
        unsafe { self.swap_chain.Present(sync, DXGI_PRESENT(0)).ok() }
    }
}

/// Drawing helpers over a surface already inside `BeginDraw`.
pub struct Painter<'a> {
    pub s: &'a Surface,
    dw: &'a IDWriteFactory,
    texts: &'a std::cell::RefCell<TextCache>,
    dash: &'a ID2D1StrokeStyle,
}

impl Painter<'_> {
    /// Fills a rectangle.
    pub fn fill(&self, r: D2D_RECT_F, color: D2D1_COLOR_F) {
        unsafe {
            self.s.brush.SetColor(&color);
            self.s.target.FillRectangle(&r, &self.s.brush);
        }
    }

    /// Fills a rounded rectangle.
    pub fn fill_round(&self, r: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F) {
        unsafe {
            self.s.brush.SetColor(&color);
            self.s.target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &self.s.brush);
        }
    }

    /// Draws a line.
    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: D2D1_COLOR_F, width: f32) {
        unsafe {
            self.s.brush.SetColor(&color);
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
    pub fn dashed(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: D2D1_COLOR_F, width: f32) {
        unsafe {
            self.s.brush.SetColor(&color);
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
    pub fn ring(&self, x: f32, y: f32, radius: f32, color: D2D1_COLOR_F, width: f32) {
        unsafe {
            self.s.brush.SetColor(&color);
            self.s.target.DrawEllipse(
                &D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius },
                &self.s.brush,
                width,
                None,
            );
        }
    }

    /// The scouting step's icon: the worker in a dashed ring.
    pub fn scout_icon(&self, worker: u16, r: D2D_RECT_F, color: D2D1_COLOR_F, opacity: f32) {
        let (cx, cy) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
        let radius = (r.right - r.left).min(r.bottom - r.top) / 2.0 - 1.0;
        let mut ring = color;
        ring.a *= opacity;
        self.dashed_ring(cx, cy, radius, ring, 1.5);
        let k = radius * 0.72;
        self.icon(replay::build_order::Item::Unit(worker), rect(cx - k, cy - k, cx + k, cy + k), opacity);
    }

    /// Outlines a circle with dashes.
    pub fn dashed_ring(&self, x: f32, y: f32, radius: f32, color: D2D1_COLOR_F, width: f32) {
        unsafe {
            self.s.brush.SetColor(&color);
            self.s.target.DrawEllipse(
                &D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius },
                &self.s.brush,
                width,
                self.dash,
            );
        }
    }

    /// Fills a circle.
    pub fn circle(&self, x: f32, y: f32, radius: f32, color: D2D1_COLOR_F) {
        unsafe {
            self.s.brush.SetColor(&color);
            self.s.target.FillEllipse(
                &D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius },
                &self.s.brush,
            );
        }
    }

    /// Fills a diamond (a square standing on a corner) centred at a point.
    pub fn diamond(&self, x: f32, y: f32, radius: f32, color: D2D1_COLOR_F) {
        unsafe {
            let mut previous = windows_numerics::Matrix3x2::default();
            self.s.target.GetTransform(&mut previous);
            // A 45° rotation about (x, y), then the current transform.
            let (c, s) = (std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2);
            let local = windows_numerics::Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: x - c * x + s * y, M32: y - s * x - c * y };
            self.s.target.SetTransform(&(local * previous));
            let h = radius * std::f32::consts::FRAC_1_SQRT_2;
            self.s.brush.SetColor(&color);
            self.s.target.FillRectangle(&rect(x - h, y - h, x + h, y + h), &self.s.brush);
            self.s.target.SetTransform(&previous);
        }
    }

    /// Where the origin is now, in window coordinates.
    pub fn origin(&self) -> (f32, f32) {
        let mut m = windows_numerics::Matrix3x2::default();
        unsafe { self.s.target.GetTransform(&mut m) };
        (m.M31, m.M32)
    }

    /// Moves the origin of everything drawn next to (`dx`, `dy`).
    pub fn translate(&self, dx: f32, dy: f32) {
        unsafe { self.s.target.SetTransform(&windows_numerics::Matrix3x2::translation(dx, dy)) };
    }

    /// Puts the origin back at the window's top-left corner.
    pub fn reset_transform(&self) {
        unsafe { self.s.target.SetTransform(&windows_numerics::Matrix3x2::identity()) };
    }

    /// Clips drawing to a rectangle until [`Painter::unclip`].
    pub fn clip(&self, r: D2D_RECT_F) {
        unsafe { self.s.target.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED) };
    }

    /// Removes the last clip.
    pub fn unclip(&self) {
        unsafe { self.s.target.PopAxisAlignedClip() };
    }

    /// Outlines a rounded rectangle.
    pub fn stroke_round(&self, r: D2D_RECT_F, radius: f32, color: D2D1_COLOR_F, width: f32) {
        unsafe {
            self.s.brush.SetColor(&color);
            self.s.target.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius },
                &self.s.brush,
                width,
                None,
            );
        }
    }

    /// Draws a text in a box, using the layout cache.
    pub fn text(&self, s: &str, format: &IDWriteTextFormat, r: D2D_RECT_F, color: D2D1_COLOR_F) {
        if s.is_empty() || r.right <= r.left {
            return;
        }
        let Some(layout) = self.texts.borrow_mut().get(self.dw, s, format, r.right - r.left, r.bottom - r.top) else { return };
        unsafe {
            self.s.brush.SetColor(&color);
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
    pub fn icon_tinted(&self, item: replay::build_order::Item, r: D2D_RECT_F, color: u32, opacity: f32) -> bool {
        let Some((l, t, rr, b)) = crate::ui::icons::source_rect(item) else { return false };
        let mut cache = self.s.tinted.borrow_mut();
        if !cache.iter().any(|(c, _)| *c == color) {
            let Some(bitmap) = self.tinted_atlas(color) else { return self.icon(item, r, opacity) };
            cache.push((color, bitmap));
        }
        let Some((_, bitmap)) = cache.iter().find(|(c, _)| *c == color) else { return false };
        unsafe {
            self.s.target.DrawBitmap(bitmap, Some(&r), opacity, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, Some(&rect(l, t, rr, b)), None);
        }
        true
    }

    /// The atlas with every grey multiplied by a colour, lightened so the
    /// icon's shading stays visible.
    fn tinted_atlas(&self, color: u32) -> Option<ID2D1Bitmap1> {
        let mut atlas = crate::ui::icons::decode()?;
        let light = |shift: u32| {
            let c = ((color >> shift) & 0xff) as f32;
            (c * 0.75 + 255.0 * 0.25) / 255.0
        };
        let (rf, gf, bf) = (light(16), light(8), light(0));
        for px in atlas.bgra.as_chunks_mut::<4>().0 {
            px[0] = (px[0] as f32 * bf) as u8;
            px[1] = (px[1] as f32 * gf) as u8;
            px[2] = (px[2] as f32 * rf) as u8;
        }
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        unsafe {
            self.s
                .target
                .CreateBitmap(
                    D2D_SIZE_U { width: atlas.width, height: atlas.height },
                    Some(atlas.bgra.as_ptr() as *const _),
                    atlas.width * 4,
                    &props,
                )
                .ok()
        }
    }

    /// Draws a unit's or building's sprite in a player's colour, fitted and
    /// centred in `r`; returns `false` if it has none.
    pub fn sprite(&self, item: replay::build_order::Item, r: D2D_RECT_F, color: u32, opacity: f32) -> bool {
        let (replay::build_order::Item::Unit(id) | replay::build_order::Item::Building(id)) = item else { return false };
        let Some(sp) = crate::ui::sprites::get(id) else { return false };
        let mut cache = self.s.sprites.borrow_mut();
        let bitmap = cache.entry((id, color)).or_insert_with(|| {
            let px = sp.bgra(color);
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            unsafe {
                self.s
                    .target
                    .CreateBitmap(D2D_SIZE_U { width: sp.width, height: sp.height }, Some(px.as_ptr() as *const _), sp.width * 4, &props)
                    .ok()
            }
        });
        let Some(bitmap) = bitmap else { return false };
        let (bw, bh) = (r.right - r.left, r.bottom - r.top);
        let k = (bw / sp.width as f32).min(bh / sp.height as f32);
        let (w, h) = (sp.width as f32 * k, sp.height as f32 * k);
        let (x, y) = (r.left + (bw - w) / 2.0, r.top + (bh - h) / 2.0);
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
    pub fn mask(&self, alpha: &[u8], size: u32, r: D2D_RECT_F, color: u32) {
        let mut cache = self.s.sprites.borrow_mut();
        let bitmap = cache.entry((u16::MAX - 1, color)).or_insert_with(|| {
            let (cr, cg, cb) = ((color >> 16) & 255, (color >> 8) & 255, color & 255);
            let px: Vec<u8> = alpha
                .iter()
                .flat_map(|&a| {
                    let a = a as u32;
                    [(cb * a / 255) as u8, (cg * a / 255) as u8, (cr * a / 255) as u8, a as u8]
                })
                .collect();
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            unsafe {
                self.s.target.CreateBitmap(D2D_SIZE_U { width: size, height: size }, Some(px.as_ptr() as *const _), size * 4, &props).ok()
            }
        });
        if let Some(b) = bitmap {
            unsafe { self.s.target.DrawBitmap(&*b, Some(&r), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) };
        }
    }

    /// Draws the app's own icon (from the executable's resources) in `r`.
    pub fn app_icon(&self, r: D2D_RECT_F) {
        const SIZE: u32 = 64;
        let mut cache = self.s.sprites.borrow_mut();
        let bitmap = cache.entry((u16::MAX, SIZE)).or_insert_with(|| {
            let px = app_icon_bgra(SIZE)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            unsafe {
                self.s.target.CreateBitmap(D2D_SIZE_U { width: SIZE, height: SIZE }, Some(px.as_ptr() as *const _), SIZE * 4, &props).ok()
            }
        });
        if let Some(b) = bitmap {
            unsafe { self.s.target.DrawBitmap(&*b, Some(&r), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) };
        }
    }

    pub fn icon(&self, item: replay::build_order::Item, r: D2D_RECT_F, opacity: f32) -> bool {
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
        let (Some(bitmap), Some((l, t, rr, b))) = (&self.s.icons, crate::ui::icons::source_rect(item)) else { return false };
        unsafe {
            // High-quality cubic: 64 px icons scale down without jagged edges.
            self.s.target.DrawBitmap(bitmap, Some(&r), opacity, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, Some(&rect(l, t, rr, b)), None);
        }
        true
    }
}

/// The app's icon (resource 1) at `size` pixels, premultiplied BGRA.
fn app_icon_bgra(size: u32) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Gdi::{BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, ReleaseDC};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW};
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let h =
            LoadImageW(Some(instance.into()), windows::core::PCWSTR(1 as _), IMAGE_ICON, size as i32, size as i32, LR_DEFAULTCOLOR).ok()?;
        let icon = HICON(h.0);
        let mut info = ICONINFO::default();
        GetIconInfo(icon, &mut info).ok()?;
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut px = vec![0u8; (size * size * 4) as usize];
        let dc = GetDC(None);
        let lines = GetDIBits(dc, info.hbmColor, 0, size, Some(px.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
        let _ = DestroyIcon(icon);
        if lines == 0 {
            return None;
        }
        // Straight alpha to premultiplied.
        for c in px.as_chunks_mut::<4>().0 {
            let a = c[3] as u32;
            for v in &mut c[..3] {
                *v = (*v as u32 * a / 255) as u8;
            }
        }
        Some(px)
    }
}
