//! Direct2D and DirectWrite: factories, the window surface, brushes, text
//! formats and icons.
//!
//! All drawing is expressed in logical pixels (96 DPI); Direct2D scales to the
//! monitor's DPI.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | `painter` | Everything a frame draws |

mod painter;
pub(crate) use painter::Painter;

use replay::ids::UnitType;
use std::cell::RefCell;

use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DASH_STYLE_CUSTOM,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    D2D1_STROKE_STYLE_PROPERTIES1, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Factory1,
    ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
    IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice,
    IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

use crate::ui::icons;

/// Builds a colour from `0xRRGGBB` and an opacity.
pub(crate) fn rgba(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: ((rgb >> 16) & 0xff) as f32 / 255.0, g: ((rgb >> 8) & 0xff) as f32 / 255.0, b: (rgb & 0xff) as f32 / 255.0, a }
}

/// Builds a rectangle from its edges.
pub(crate) fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F { left, top, right, bottom }
}

/// Text formats used by the interface.
pub(crate) struct Fonts {
    pub title: IDWriteTextFormat,
    /// The name at the top of a card.
    pub heading: IDWriteTextFormat,
    /// A figure over its label, and the title of a part of a card.
    pub figure: IDWriteTextFormat,
    pub body: IDWriteTextFormat,
    pub body_right: IDWriteTextFormat,
    pub body_center: IDWriteTextFormat,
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
    pub section_right: IDWriteTextFormat,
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
pub(crate) struct Surface {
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
    /// Pictures made when first drawn.
    sprites: std::cell::RefCell<std::collections::HashMap<BitmapKey, Option<ID2D1Bitmap1>>>,
    /// Pictures of the big map (see [`Painter::picture`]).
    pictures: std::cell::RefCell<std::collections::HashMap<PictureKey, KeptPicture>>,
    /// Number of the frame being drawn.
    frame: std::cell::Cell<u64>,
}

/// Most bytes of [`Painter::picture`] kept once a frame does not use them.
const PICTURES_KEPT: usize = 96 << 20;

/// Names a picture of the big map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PictureKey {
    /// A square of the ground: the map, the square's column and row, and how many times it is halved.
    Ground { map: maps::MapId, column: usize, row: usize, level: usize },
    /// A whole map seen from afar, halved `level` times.
    Map { map: maps::MapId, level: usize },
    /// A sprite of the game in a colour, halved `level` times.
    Sprite { kind: UnitType, color: u32, level: usize },
}

/// Premultiplied BGRA pixels, row by row.
pub(crate) struct Picture {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// A picture already in Direct2D.
struct KeptPicture {
    bitmap: Option<ID2D1Bitmap1>,
    bytes: usize,
    /// Number of the last frame that drew it.
    used: u64,
}

/// A picture kept after its first use, in the colour it was drawn with.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum BitmapKey {
    /// The sprite of a unit or building, in a player's colour.
    Sprite(UnitType, u32),
    /// The alpha mask given to [`Painter::mask`], tinted.
    Mask(u32),
    /// The app's own icon.
    AppIcon,
    /// A map from above.
    Terrain(maps::MapId),
    /// The flag of a country.
    Flag(players::country::Country),
}

impl Surface {
    /// Ends a frame: when the pictures of the big map take too much, those it did not draw go away.
    pub(crate) fn trim_pictures(&self) {
        let now = self.frame.get();
        let mut pictures = self.pictures.borrow_mut();
        if pictures.values().map(|p| p.bytes).sum::<usize>() > PICTURES_KEPT {
            pictures.retain(|_, p| p.used == now);
        }
        self.frame.set(now + 1);
    }

    /// Frees the pictures of the big map.
    pub(crate) fn drop_pictures(&self) {
        self.pictures.borrow_mut().clear();
    }
}

/// Direct3D device created on a worker thread at the very start of the
/// process, in parallel with the window and DirectWrite.
///
/// The device travels as a raw pointer because the crate does not declare the
/// Direct3D COM interfaces `Send`. The same thread also decompresses the icon
/// atlas.
pub(crate) struct PendingDevice(std::thread::JoinHandle<(usize, Option<icons::Atlas>)>);

impl PendingDevice {
    /// Starts creating the device and decoding the atlas.
    pub(crate) fn spawn() -> Self {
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
    // SAFETY: the out pointer is a local; no adapter or module is passed.
    unsafe {
        D3D11CreateDevice(
            None,
            driver,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&raw mut device),
            None,
            None,
        )?;
    };
    device.ok_or_else(windows::core::Error::empty)
}

/// Cache of text layouts already built by DirectWrite.
///
/// Laying out a text (glyph shaping, trimming with an ellipsis) costs tens of
/// microseconds, and a screen holds about a hundred. A text's box does not
/// change while scrolling, so the same layout serves frame after frame.
#[derive(Default)]
pub(crate) struct TextCache {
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
        // SAFETY: `wide` and `format` are alive for the call.
        let layout = unsafe { dw.CreateTextLayout(&wide, format, w.max(0.0), h.max(0.0)).ok()? };
        if self.map.len() >= Self::MAX {
            self.map.clear();
        }
        self.map.insert(key, (s.into(), layout.clone()));
        Some(layout)
    }
}

/// Graphics state shared by the whole window.
pub(crate) struct Gfx {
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
    // SAFETY: the family name and the factory are alive for the call.
    unsafe {
        let f = dw.CreateTextFormat(family, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, &locale)?;
        f.SetTextAlignment(align)?;
        f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        // Text that does not fit is cut with an ellipsis instead of overflowing the card.
        let sign = dw.CreateEllipsisTrimmingSign(&f)?;
        let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
        f.SetTrimming(&raw const trimming, &sign)?;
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
        heading: text_format(dw, w!("Segoe UI Variable Display"), 25.0, semi, lead)?,
        figure: text_format(dw, ui, 17.0, semi, lead)?,
        body: text_format(dw, ui, 13.0, normal, lead)?,
        body_right: text_format(dw, ui, 13.0, normal, trail)?,
        body_center: text_format(dw, ui, 13.0, normal, center)?,
        bold: text_format(dw, ui, 13.0, semi, lead)?,
        bold_right: text_format(dw, ui, 13.0, semi, trail)?,
        small: text_format(dw, ui, 11.5, normal, lead)?,
        small_right: text_format(dw, ui, 11.5, normal, trail)?,
        small_center: text_format(dw, ui, 11.5, normal, center)?,
        mono: text_format(dw, mono, 11.0, normal, lead)?,
        mono_center: text_format(dw, mono, 11.0, normal, center)?,
        badge: text_format(dw, ui, 10.0, DWRITE_FONT_WEIGHT_BOLD, center)?,
        section: text_format(dw, ui, 11.0, semi, lead)?,
        section_right: text_format(dw, ui, 11.0, semi, trail)?,
        icons: text_format(dw, icon_family(dw), 12.0, normal, center)?,
        icons_big: text_format(dw, icon_family(dw), 18.0, normal, center)?,
    })
}

/// Icon font: Segoe Fluent Icons where it exists (Windows 11), otherwise
/// Segoe MDL2 Assets (Windows 10).
fn icon_family(dw: &IDWriteFactory) -> PCWSTR {
    let fluent = w!("Segoe Fluent Icons");
    // SAFETY: the factory is alive and the out values are locals.
    let found = unsafe {
        let mut collection = None;
        dw.GetSystemFontCollection(&raw mut collection, false).is_ok()
            && collection.is_some_and(|c| {
                let (mut index, mut exists) = (0u32, windows::core::BOOL(0));
                c.FindFamilyName(fluent, &raw mut index, &raw mut exists).is_ok() && exists.as_bool()
            })
    };
    if found { fluent } else { w!("Segoe MDL2 Assets") }
}

impl Gfx {
    /// Creates the factories and fonts. The surface is created on the first paint.
    pub(crate) fn new(dpi: f32, pending: PendingDevice) -> Result<Self> {
        // SAFETY: creates the factories; the out values are locals.
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let fonts = make_fonts(&dw)?;
            // Dashes and gaps are in multiples of the line width.
            let props = D2D1_STROKE_STYLE_PROPERTIES1 { dashStyle: D2D1_DASH_STYLE_CUSTOM, ..Default::default() };
            let dash = factory.CreateStrokeStyle(&raw const props, Some(&[3.0, 3.0]))?.into();
            Ok(Self { pending: Some(pending), dw, texts: RefCell::default(), factory, fonts, dash, surface: None, dpi })
        }
    }

    /// Recreates the text formats, for a new interface language (its locale
    /// guides font fallback and shaping).
    pub(crate) fn reload_fonts(&mut self) {
        if let Ok(fonts) = make_fonts(&self.dw) {
            self.fonts = fonts;
            *self.texts.borrow_mut() = TextCache::default();
        }
    }

    /// Width of a text in logical pixels.
    pub(crate) fn measure(&self, s: &str, format: &IDWriteTextFormat) -> f32 {
        let layout = self.texts.borrow_mut().get(&self.dw, s, format, 4096.0, 100.0);
        layout
            // SAFETY: `m` is a local.
            .and_then(|l| unsafe {
                let mut m = DWRITE_TEXT_METRICS::default();
                l.GetMetrics(&raw mut m).map(|()| m.widthIncludingTrailingWhitespace).ok()
            })
            .unwrap_or(s.len() as f32 * 7.0)
    }

    /// Lays out a text into the cache without drawing it.
    pub(crate) fn prewarm(&self, s: &str, format: &IDWriteTextFormat, w: f32, h: f32) {
        let _ = self.texts.borrow_mut().get(&self.dw, s, format, w, h);
    }

    /// Drawing helpers for the current frame (`None` without a surface).
    pub(crate) fn painter(&self) -> Option<Painter<'_>> {
        Some(Painter { s: self.surface.as_ref()?, dw: &self.dw, texts: &self.texts, dash: &self.dash })
    }

    /// Applies a new monitor DPI and rescales the icons.
    pub(crate) fn set_dpi(&mut self, dpi: f32) {
        self.dpi = dpi;
        if let Some(s) = &mut self.surface {
            // SAFETY: the target is ours.
            unsafe { s.target.SetDpi(dpi, dpi) };
            s.scale = dpi / 96.0;
            s.icons_scaled = scale_icons(s);
        }
    }

    /// Resizes the swap chain buffers to the new window size.
    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        // SAFETY: the target and the device are ours.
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
    pub(crate) fn ensure_surface(&mut self, hwnd: HWND) -> Result<()> {
        if self.surface.is_some() {
            return Ok(());
        }
        // SAFETY: creates the surface for our window; out values are locals.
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
            GetClientRect(hwnd, &raw mut rc)?;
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
            let swap_chain = dxgi_factory.CreateSwapChainForHwnd(&device, hwnd, &raw const desc, None, None)?;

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
                    .CreateBitmap(
                        D2D_SIZE_U { width: a.width, height: a.height },
                        Some(a.bgra.as_ptr().cast()),
                        a.width * 4,
                        &raw const props,
                    )
                    .ok()
            });
            let mut surface = Surface {
                target,
                swap_chain,
                brush,
                icons,
                icons_scaled: None,
                scale: self.dpi / 96.0,
                tinted: RefCell::default(),
                sprites: RefCell::default(),
                pictures: RefCell::default(),
                frame: std::cell::Cell::default(),
            };
            surface.icons_scaled = scale_icons(&surface);
            bind_back_buffer(&surface)?;
            self.surface = Some(surface);
        }
        Ok(())
    }

    /// Drops the surface, after a device loss or before the window is destroyed.
    pub(crate) fn discard_surface(&mut self) {
        self.surface = None;
    }
}

/// Drawing size of the card icons, in logical pixels.
pub(crate) const ICON_DRAW: f32 = 32.0;

/// Scales the atlas to the exact drawing size once, with high-quality cubic
/// filtering.
///
/// Each frame then copies pixels 1:1, which on WARP is much cheaper than
/// filtering (about 2 ms per frame with 30 icons).
fn scale_icons(s: &Surface) -> Option<(ID2D1Bitmap1, u32)> {
    let atlas = s.icons.as_ref()?;
    let px = (ICON_DRAW * s.scale).round().max(1.0) as u32;
    // SAFETY: the atlas is ours.
    let size = unsafe { atlas.GetPixelSize() };
    let n = crate::ui::icon_map::ICON_SIZE;
    let (w, h) = (size.width / n * px, size.height / n * px);
    // SAFETY: the pixel buffer outlives the call that copies it.
    unsafe {
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        let scaled = s.target.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &raw const props).ok()?;
        let previous = s.target.GetTarget().ok();
        let (mut dx, mut dy) = (0.0, 0.0);
        s.target.GetDpi(&raw mut dx, &raw mut dy);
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
    // SAFETY: the swap chain is ours; its buffer lives until the bitmap made from it.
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
        let bitmap = s.target.CreateBitmapFromDxgiSurface(&buffer, Some(&raw const props))?;
        s.target.SetTarget(&bitmap);
    }
    Ok(())
}

impl Surface {
    /// Shows the drawn frame.
    ///
    /// `sync` = 1 waits for vertical blank; 0 presents at once (benchmarks).
    pub(crate) fn present(&self, sync: u32) -> Result<()> {
        // SAFETY: the swap chain is ours.
        unsafe { self.swap_chain.Present(sync, DXGI_PRESENT(0)).ok() }
    }
}

/// The app's icon (resource 1) at `size` pixels, premultiplied BGRA.
fn app_icon_bgra(size: u32) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Gdi::{BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, ReleaseDC};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW};
    // SAFETY: reads our own executable's resources; the data stays mapped for the life of the process.
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let h =
            LoadImageW(Some(instance.into()), windows::core::PCWSTR(1 as _), IMAGE_ICON, size as i32, size as i32, LR_DEFAULTCOLOR).ok()?;
        let icon = HICON(h.0);
        let mut info = ICONINFO::default();
        GetIconInfo(icon, &raw mut info).ok()?;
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
        let lines = GetDIBits(dc, info.hbmColor, 0, size, Some(px.as_mut_ptr().cast()), &raw mut bmi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
        let _ = DestroyIcon(icon);
        if lines == 0 {
            return None;
        }
        // Straight alpha to premultiplied.
        for c in px.as_chunks_mut::<4>().0 {
            let a = u32::from(c[3]);
            for v in &mut c[..3] {
                *v = (u32::from(*v) * a / 255) as u8;
            }
        }
        Some(px)
    }
}
