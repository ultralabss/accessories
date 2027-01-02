//! Draws with Direct2D straight into the picture of a window that fills a screen. Everything is given in units of which
//! the screen is at least 1080 high and 1000 wide.
use crate::{gfx::*, words::Ink};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D11::*,
            DirectComposition::*,
            DirectWrite::*,
            Dxgi::{Common::*, *},
        },
    },
};
use windows_numerics::{Matrix3x2, Vector2};

/// Size in which the letters are kept.
const EM: f32 = 100.0;
pub type Rgb = [f32; 3];

/// The outline of a word.
pub struct Shape {
    pub geo: ID2D1Geometry,
    pub ink: Ink,
}

pub enum Out {
    Window(HWND),
    #[allow(dead_code)]
    Memory,
}
pub struct Canvas {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    swap: Option<IDXGISwapChain1>,
    comp: Option<(IDCompositionDevice, IDCompositionTarget, IDCompositionEffectGroup)>,
    tex: ID3D11Texture2D,
    d2d: ID2D1DeviceContext,
    factory: ID2D1Factory1,
    target: ID2D1Bitmap1,
    back: ID2D1Bitmap1,
    grain: ID2D1BitmapBrush1,
    brush: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle1,
    dwrite: IDWriteFactory,
    fonts: IDWriteFontCollection,
    family: HSTRING,
    shapes: RefCell<HashMap<String, Option<Rc<Shape>>>>,
    /// Of the screen, in units.
    pub vw: f32,
    pub vh: f32,
    /// Pixels in a unit.
    pub s: f32,
    px: (u32, u32),
    /// Where the middle of everything is moved, in units.
    pub shift: Cell<(f32, f32)>,
}

fn rect(r: [f32; 4]) -> D2D_RECT_F {
    D2D_RECT_F { left: r[0], top: r[1], right: r[0] + r[2], bottom: r[1] + r[3] }
}
fn colour(c: Rgb, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: a.clamp(0.0, 1.0) }
}
pub fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn matrix(k: f32, x: f32, y: f32) -> Matrix3x2 {
    Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x, M32: y }
}

/// Font from memory, see `Gfx::use_font`.
fn font(dwrite: &IDWriteFactory, data: &[u8]) -> Result<(IDWriteFontCollection, HSTRING)> {
    unsafe {
        let f: IDWriteFactory5 = dwrite.cast()?;
        let loader = f.CreateInMemoryFontFileLoader()?;
        f.RegisterFontFileLoader(&loader)?;
        // Without an owner Windows makes a copy of the data.
        let file = loader.CreateInMemoryFontFileReference(&f, data.as_ptr() as _, data.len() as u32, None)?;
        let b = f.CreateFontSetBuilder()?;
        b.AddFontFile(&file)?;
        let all: IDWriteFontCollection = f.CreateFontCollectionFromFontSet(&b.CreateFontSet()?)?.cast()?;
        let names = all.GetFontFamily(0)?.GetFamilyNames()?;
        let mut n = vec![0u16; names.GetStringLength(0)? as usize + 1];
        names.GetString(0, &mut n)?;
        n.pop();
        Ok((all, HSTRING::from_wide(&n)))
    }
}

/// Collects the outlines Windows would write, also those of other fonts where ours has no such letter.
#[implement(IDWriteTextRenderer)]
struct Tracer {
    factory: ID2D1Factory1,
    got: Rc<RefCell<Vec<Option<ID2D1Geometry>>>>,
}
impl IDWritePixelSnapping_Impl for Tracer_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const core::ffi::c_void) -> Result<BOOL> {
        Ok(true.into())
    }
    fn GetCurrentTransform(&self, _: *const core::ffi::c_void, m: *mut DWRITE_MATRIX) -> Result<()> {
        unsafe { *m = DWRITE_MATRIX { m11: 1.0, m22: 1.0, ..Default::default() } };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const core::ffi::c_void) -> Result<f32> {
        Ok(1.0)
    }
}
impl IDWriteTextRenderer_Impl for Tracer_Impl {
    fn DrawGlyphRun(&self, _: *const core::ffi::c_void, x: f32, y: f32, _: DWRITE_MEASURING_MODE, run: *const DWRITE_GLYPH_RUN, _: *const DWRITE_GLYPH_RUN_DESCRIPTION, _: Ref<IUnknown>) -> Result<()> {
        unsafe {
            let r = &*run;
            let Some(face) = r.fontFace.as_ref() else { return Ok(()) };
            let g = self.factory.CreatePathGeometry()?;
            let sink = g.Open()?;
            let some = |p: *const f32| (!p.is_null()).then_some(p);
            face.GetGlyphRunOutline(r.fontEmSize, r.glyphIndices, some(r.glyphAdvances), (!r.glyphOffsets.is_null()).then_some(r.glyphOffsets), r.glyphCount, r.isSideways.as_bool(), r.bidiLevel % 2 == 1, &sink)?;
            sink.Close()?;
            self.got.borrow_mut().push(Some(self.factory.CreateTransformedGeometry(&g, &matrix(1.0, x, y))?.cast()?));
        }
        Ok(())
    }
    fn DrawUnderline(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawStrikethrough(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawInlineObject(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: Ref<IDWriteInlineObject>, _: BOOL, _: BOOL, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
}

const PLAIN: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
fn target(d2d: &ID2D1DeviceContext, w: u32, h: u32, format: DXGI_FORMAT) -> Result<ID2D1Bitmap1> {
    let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format, ..PLAIN }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, ..Default::default() };
    unsafe { d2d.CreateBitmap(D2D_SIZE_U { width: w.max(1), height: h.max(1) }, None, 0, &p) }
}

impl Canvas {
    pub fn new(out: Out, w: u32, h: u32) -> Result<Canvas> {
        unsafe {
            let (dev, ctx) = create_device(None)?;
            let dxgi: IDXGIDevice1 = dev.cast()?;
            let _ = dxgi.SetMaximumFrameLatency(1);
            let (mut swap, mut comp) = (None, None);
            let tex: ID3D11Texture2D = match out {
                Out::Window(hwnd) => {
                    let f: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
                    let desc = DXGI_SWAP_CHAIN_DESC1 {
                        Width: w,
                        Height: h,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                        BufferCount: 2,
                        Scaling: DXGI_SCALING_STRETCH,
                        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                        ..Default::default()
                    };
                    let through = || -> Result<_> {
                        let sc = f.CreateSwapChainForComposition(&dev, &desc, None)?;
                        let dc: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
                        let t = dc.CreateTargetForHwnd(hwnd, true)?;
                        let v = dc.CreateVisual()?;
                        let e = dc.CreateEffectGroup()?;
                        e.SetOpacity2(0.0)?;
                        v.SetContent(&sc)?;
                        v.SetEffect(&e)?;
                        t.SetRoot(&v)?;
                        dc.Commit()?;
                        Ok((sc, (dc, t, e)))
                    };
                    let sc = match through() {
                        Ok((sc, c)) => {
                            comp = Some(c);
                            sc
                        }
                        Err(e) => {
                            crate::log(&format!("no composition, it does not fade in: {e}"));
                            f.CreateSwapChainForHwnd(&dev, hwnd, &DXGI_SWAP_CHAIN_DESC1 { AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..desc }, None, None)?
                        }
                    };
                    swap.insert(sc).GetBuffer(0)?
                }
                Out::Memory => {
                    let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
                    let mut t = None;
                    dev.CreateTexture2D(&desc, None, Some(&mut t))?;
                    t.unwrap()
                }
            };
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = factory.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            d2d.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PLAIN, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
            let main = d2d.CreateBitmapFromDxgiSurface(&tex.cast::<IDXGISurface>()?, Some(&p))?;
            // Soft colours do not need every pixel, but finer steps than a screen has.
            let back = target(&d2d, w.div_ceil(4), h.div_ceil(4), DXGI_FORMAT_R16G16B16A16_FLOAT).or_else(|_| target(&d2d, w.div_ceil(4), h.div_ceil(4), DXGI_FORMAT_B8G8R8A8_UNORM))?;
            // Fine grain, or steps would be seen in the dark colours.
            let noise: Vec<u8> = (0..128 * 128u64).flat_map(|i| [(crate::words::mix(i + 1) % 6) as u8; 4]).collect();
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PLAIN, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
            let noise = d2d.CreateBitmap(D2D_SIZE_U { width: 128, height: 128 }, Some(noise.as_ptr() as _), 512, &p)?;
            let wrap = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_WRAP, extendModeY: D2D1_EXTEND_MODE_WRAP, interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR };
            let grain = d2d.CreateBitmapBrush(&noise, Some(&wrap), None)?;
            let brush = d2d.CreateSolidColorBrush(&colour([1.0; 3], 1.0), None)?;
            // Sharp corners would grow thorns where a letter has a very short edge.
            let round = factory.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { lineJoin: D2D1_LINE_JOIN_ROUND, ..Default::default() }, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let (fonts, family) = font(&dwrite, include_bytes!("../assets/outfit.ttf"))?;
            let s = (h as f32 / 1080.0).min(w as f32 / 1000.0);
            Ok(Canvas { dev, ctx, swap, comp, tex, d2d, factory, target: main, back, grain, brush, round, dwrite, fonts, family, shapes: Default::default(), vw: w as f32 / s, vh: h as f32 / s, s, px: (w, h), shift: Default::default() })
        }
    }

    /// How much the window hides what is behind it. Without composition it always does.
    pub fn opacity(&self, a: f32) {
        if let Some((dev, _, e)) = &self.comp {
            unsafe {
                let _ = e.SetOpacity2(a.clamp(0.0, 1.0));
                let _ = dev.Commit();
            }
        }
    }

    fn format(&self, size: f32) -> Result<IDWriteTextFormat> {
        unsafe {
            let f = self.dwrite.CreateTextFormat(&self.family, &self.fonts, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"))?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            Ok(f)
        }
    }
    /// The outline of a word; `None` when there is nothing to be seen of it.
    pub fn shape(&self, word: &str) -> Option<Rc<Shape>> {
        if let Some(s) = self.shapes.borrow().get(word) {
            return s.clone();
        }
        let make = || -> Result<Option<Rc<Shape>>> {
            unsafe {
                let text: Vec<u16> = word.encode_utf16().collect();
                let l = self.dwrite.CreateTextLayout(&text, &self.format(EM)?, 100000.0, 1000.0)?;
                let mut lines = [DWRITE_LINE_METRICS::default()];
                let mut n = 0;
                let _ = l.GetLineMetrics(Some(&mut lines), &mut n);
                let got = Rc::new(RefCell::new(vec![]));
                let t: IDWriteTextRenderer = Tracer { factory: self.factory.clone(), got: got.clone() }.into();
                l.Draw(None, &t, 0.0, -lines[0].baseline)?;
                let mut parts = got.take();
                let geo: ID2D1Geometry = match parts.len() {
                    0 => return Ok(None),
                    1 => parts.pop().flatten().unwrap(),
                    _ => self.factory.CreateGeometryGroup(D2D1_FILL_MODE_WINDING, &parts)?.cast()?,
                };
                let b = geo.GetBounds(None)?;
                if b.right <= b.left || b.bottom <= b.top {
                    return Ok(None);
                }
                Ok(Some(Rc::new(Shape { geo, ink: Ink { left: b.left / EM, right: b.right / EM, top: b.top / EM, bottom: b.bottom / EM } })))
            }
        };
        let s = make().unwrap_or_else(|e| {
            crate::log(&format!("letters: {e}"));
            None
        });
        self.shapes.borrow_mut().insert(word.into(), s.clone());
        s
    }
    /// Words of a song that is over are of no use.
    pub fn forget(&self) {
        self.shapes.borrow_mut().clear();
    }

    /// Draws the soft colours, then what `draw` adds, and shows it. `sync`: how many refreshes of the screen it lasts.
    pub fn frame(&self, sync: u32, back: impl FnOnce(&Canvas), draw: impl FnOnce(&Canvas)) -> Result<()> {
        unsafe {
            let d = &self.d2d;
            d.SetTarget(&self.back);
            d.BeginDraw();
            d.Clear(Some(&colour([0.0; 3], 1.0)));
            d.SetTransform(&matrix(self.s / 4.0, 0.0, 0.0));
            back(self);
            d.SetTarget(&self.target);
            d.SetTransform(&matrix(1.0, 0.0, 0.0));
            let all = rect([0.0, 0.0, self.px.0 as f32, self.px.1 as f32]);
            d.DrawBitmap(&self.back, Some(&all), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
            self.grain.SetTransform(&matrix(1.0, 0.0, 0.0));
            d.FillRectangle(&all, &self.grain);
            self.units();
            draw(self);
            let r = d.EndDraw(None, None);
            d.SetTarget(None);
            r?;
            if let Some(s) = &self.swap {
                s.Present(sync, DXGI_PRESENT(0)).ok()?;
            }
        }
        Ok(())
    }
    /// Back to drawing in units.
    fn units(&self) {
        let (x, y) = self.shift.get();
        unsafe { self.d2d.SetTransform(&matrix(self.s, x * self.s, y * self.s)) };
    }

    #[allow(dead_code)]
    pub fn read(&self) -> Result<Vec<u8>> {
        let t = staging(&self.dev, self.px.0, self.px.1)?;
        unsafe { self.ctx.CopyResource(&t, &self.tex) };
        let mut v = vec![];
        read_staging(&self.ctx, &t, self.px.0, self.px.1, &mut v)?;
        Ok(v)
    }

    // --- brushes

    /// Light around a point, in units.
    pub fn glow(&self, at: (f32, f32), r: f32, stops: &[(f32, Rgb, f32)]) -> Option<ID2D1RadialGradientBrush> {
        let p = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: Vector2 { X: at.0, Y: at.1 }, radiusX: r, radiusY: r, ..Default::default() };
        unsafe { self.d2d.CreateRadialGradientBrush(&p, None, &self.stops(stops)?).ok() }
    }
    fn stops(&self, stops: &[(f32, Rgb, f32)]) -> Option<ID2D1GradientStopCollection> {
        let v: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0, color: colour(s.1, s.2) }).collect();
        let make = |p| unsafe { self.d2d.CreateGradientStopCollection(&v, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, p, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED) };
        // Wine has only the older way, and takes the colours as they are to be added.
        let old = || unsafe {
            let v: Vec<_> = v.iter().map(|s| D2D1_GRADIENT_STOP { color: D2D1_COLOR_F { r: s.color.r * s.color.a, g: s.color.g * s.color.a, b: s.color.b * s.color.a, a: s.color.a }, ..*s }).collect();
            self.d2d.cast::<ID2D1RenderTarget>()?.CreateGradientStopCollection(&v, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
        };
        make(D2D1_BUFFER_PRECISION_16BPC_FLOAT).and_then(|s| s.cast()).or_else(|_| old()).ok()
    }
    pub fn plain(&self, c: Rgb, a: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&colour(c, a)) };
        &self.brush
    }

    // --- things, in units

    /// From one colour at the top to another at the bottom, all over.
    pub fn fall(&self, top: Rgb, bottom: Rgb) {
        let Some(s) = self.stops(&[(0.0, top, 1.0), (1.0, bottom, 1.0)]) else { return };
        let p = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: 0.0, Y: 0.0 }, endPoint: Vector2 { X: 0.0, Y: self.vh } };
        unsafe {
            if let Ok(b) = self.d2d.CreateLinearGradientBrush(&p, None, &s) {
                self.d2d.FillRectangle(&rect([0.0, 0.0, self.vw, self.vh]), &b);
            }
        }
    }
    pub fn flood(&self, b: &ID2D1RadialGradientBrush) {
        unsafe { self.d2d.FillRectangle(&rect([0.0, 0.0, self.vw, self.vh]), b) };
    }
    /// A word with the beginning of its baseline at a point. `fill` keeps its light where it is on the screen.
    pub fn word(&self, w: &Shape, (x, y): (f32, f32), size: f32, fill: Option<(&ID2D1RadialGradientBrush, f32)>, over: f32, line: (f32, Rgb, f32)) {
        unsafe {
            let (d, k, shift) = (&self.d2d, size / EM, self.shift.get());
            d.SetTransform(&matrix(k * self.s, (x + shift.0) * self.s, (y + shift.1) * self.s));
            if let Some((b, a)) = fill.filter(|f| f.1 > 0.004) {
                b.SetTransform(&matrix(1.0 / k, -x / k, -y / k));
                b.SetOpacity(a);
                d.FillGeometry(&w.geo, b, None);
            }
            if over > 0.004 {
                d.FillGeometry(&w.geo, self.plain([1.0; 3], over), None);
            }
            if line.2 > 0.004 {
                d.DrawGeometry(&w.geo, self.plain(line.1, line.2), line.0 / k, &self.round);
            }
            self.units();
        }
    }
    pub fn round(&self, r: [f32; 4], rad: f32, c: Rgb, a: f32) {
        if a > 0.004 {
            unsafe { self.d2d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(r), radiusX: rad, radiusY: rad }, self.plain(c, a)) };
        }
    }
    pub fn line(&self, a: (f32, f32), b: (f32, f32), w: f32, c: Rgb, o: f32) {
        unsafe { self.d2d.DrawLine(Vector2 { X: a.0, Y: a.1 }, Vector2 { X: b.0, Y: b.1 }, self.plain(c, o), w, None) };
    }
    /// A triangle that points to the right (1) or to the left (-1).
    pub fn arrow(&self, (x, y): (f32, f32), r: f32, way: f32, c: Rgb, a: f32) {
        let make = || unsafe {
            let g = self.factory.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(Vector2 { X: x - way * r * 0.7, Y: y - r }, D2D1_FIGURE_BEGIN_FILLED);
            s.AddLine(Vector2 { X: x + way * r, Y: y });
            s.AddLine(Vector2 { X: x - way * r * 0.7, Y: y + r });
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            Result::Ok(g)
        };
        if let Ok(g) = make() {
            unsafe { self.d2d.FillGeometry(&g, self.plain(c, a), None) };
        }
    }
    /// One line of small text, cut with dots. `align`: -1 left, 0 middle, 1 right.
    pub fn text(&self, s: &str, r: [f32; 4], size: f32, align: i32, c: Rgb, a: f32) {
        if a <= 0.004 || s.is_empty() {
            return;
        }
        let draw = || unsafe {
            let f = self.format(size)?;
            f.SetTextAlignment([DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_TRAILING][(align + 1) as usize])?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            if let Ok(dots) = self.dwrite.CreateEllipsisTrimmingSign(&f) {
                let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots);
            }
            let text: Vec<u16> = s.encode_utf16().collect();
            self.d2d.DrawText(&text, &f, &rect(r), self.plain(c, a), D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            Result::Ok(())
        };
        let _ = draw();
    }
    pub fn picture(&self, w: u32, h: u32, px: &[u8]) -> Option<ID2D1Bitmap1> {
        let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PLAIN, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        unsafe { self.d2d.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as _), w * 4, &p).ok() }
    }
    /// The middle of a picture in a square with round corners.
    pub fn cover(&self, b: &ID2D1Bitmap1, r: [f32; 4], rad: f32, a: f32) {
        unsafe {
            let z = b.GetSize();
            let k = r[2] / z.width.min(z.height).max(1.0);
            let m = matrix(k, r[0] - (z.width * k - r[2]) / 2.0, r[1] - (z.height * k - r[3]) / 2.0);
            let how = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR };
            if let Ok(b) = self.d2d.CreateBitmapBrush(b, Some(&how), Some(&D2D1_BRUSH_PROPERTIES { opacity: a, transform: m })) {
                self.d2d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(r), radiusX: rad, radiusY: rad }, &b);
            }
        }
    }
    /// What `draw` draws in a field `w` x `h`, out of focus. It has to make everything as small as it is told.
    /// Not while a frame is drawn.
    pub fn blurred(&self, w: f32, h: f32, draw: impl FnOnce(&Canvas, f32)) -> Result<ID2D1Bitmap1> {
        // Made small and large again, twice each.
        let k = self.s / 3.0;
        let at = |n: f32| target(&self.d2d, (w * k / n) as u32, (h * k / n) as u32, DXGI_FORMAT_B8G8R8A8_UNORM);
        let steps = [at(1.0)?, at(2.0)?, at(4.0)?, at(2.0)?, at(1.0)?];
        unsafe {
            let d = &self.d2d;
            d.SetTarget(&steps[0]);
            d.BeginDraw();
            d.Clear(None);
            let shift = self.shift.replace((0.0, 0.0));
            draw(self, k / self.s);
            self.shift.set(shift);
            for i in 1..steps.len() {
                d.SetTarget(&steps[i]);
                d.SetTransform(&matrix(1.0, 0.0, 0.0));
                d.Clear(None);
                let z = steps[i].GetSize();
                d.DrawBitmap(&steps[i - 1], Some(&rect([0.0, 0.0, z.width, z.height])), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
            }
            let r = d.EndDraw(None, None);
            d.SetTarget(None);
            r?;
        }
        Ok(steps.into_iter().last().unwrap())
    }
    pub fn stamp(&self, b: &ID2D1Bitmap1, r: [f32; 4], a: f32) {
        unsafe { self.d2d.DrawBitmap(b, Some(&rect(r)), a, D2D1_INTERPOLATION_MODE_LINEAR, None, None) };
    }
}
