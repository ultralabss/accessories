//! Direct3D 11 renderer: desktop refraction, island shape and Direct2D content.
use std::{cell::RefCell, collections::HashMap};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::{Fxc::*, *},
            Direct3D11::*,
            DirectComposition::*,
            DirectWrite::*,
            Dxgi::{Common::*, *},
            Imaging::*,
        },
        System::Com::*,
        UI::Shell::SHCreateMemStream,
    },
};
use windows_numerics::{Matrix3x2, Vector2};

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
pub struct Consts {
    pub res: [f32; 2],
    pub c: [f32; 2],
    pub h: [f32; 2],
    pub r: f32,
    pub s: f32,
    pub glass: f32,
    pub light: f32,
    pub hasbg: f32,
    pub tint: f32,
    pub dir: [f32; 2],
    pub fillet: f32,
    pub blend: f32,
    pub c2: [f32; 2],
    pub h2: [f32; 2],
    pub r2: f32,
    pub mirror: f32,
    /// 1 lets the content reach outside the glass, 0 cuts it at the edge.
    pub over: f32,
    /// 0 visible .. 1 gone
    pub fade: f32,
    /// A colour poured into the first shape, and how much of it.
    pub pour: [f32; 4],
    /// Another small shape, on the other side of the first.
    pub c3: [f32; 2],
    pub h3: [f32; 2],
    pub r3: f32,
    pub blend3: f32,
    /// 1 when only a strip of it is in sight, which needs hardly any shadow.
    pub low: f32,
    /// Corner radius of up to five more shapes, 0 when there are none; centre and half size of each.
    pub round: f32,
    pub more: [[f32; 4]; 5],
}

/// Controls of glass, noted by `Gfx::piece` while the contents are drawn; the third buffer.
#[repr(C)]
#[derive(Clone, Copy)]
struct Pieces {
    at: [[f32; 4]; 32],
    look: [[f32; 4]; 32],
    tone: [[f32; 4]; 32],
    count: f32,
    rest: [f32; 3],
}
/// Pieces of glass drawn by `frame_tiles`; the layout of the shader's second buffer.
#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
pub struct Tiles {
    /// Centre and half size in px.
    pub at: [[f32; 4]; 32],
    /// Corner radius in px, share of the accent colour, visibility, brightness.
    pub look: [[f32; 4]; 32],
    pub accent: [f32; 3],
    pub count: f32,
    /// 0 loose pieces over a blur .. 1 one box of glass.
    pub boxed: f32,
    pub rest: [f32; 3],
}

struct Tex {
    tex: ID3D11Texture2D,
    srv: ID3D11ShaderResourceView,
    rtv: ID3D11RenderTargetView,
    w: u32,
    h: u32,
}

pub enum Target {
    Window(HWND),
    /// A picture in memory: the widgets, and pictures for review.
    #[allow(dead_code)]
    Offscreen,
}

pub struct Gfx {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    swap: Option<IDXGISwapChain1>,
    dcomp: Option<(IDCompositionDevice, IDCompositionTarget, IDCompositionVisual)>,
    offscreen: Option<Tex>,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    ps_blur: ID3D11PixelShader,
    /// Only made where it is used.
    tiles: std::cell::OnceCell<(ID3D11PixelShader, ID3D11Buffer)>,
    /// Shader of a window with controls of glass, and their buffer.
    rich: std::cell::OnceCell<(ID3D11PixelShader, ID3D11Buffer)>,
    pieces: RefCell<Vec<[[f32; 4]; 3]>>,
    cb: ID3D11Buffer,
    smp: ID3D11SamplerState,
    bg: Tex,
    half_a: Tex,
    half_b: Tex,
    content: Tex,
    pub d2d: ID2D1DeviceContext,
    d2d_factory: ID2D1Factory1,
    target: ID2D1Bitmap1,
    brush: ID2D1SolidColorBrush,
    dwrite: IDWriteFactory,
    family: HSTRING,
    /// Fonts of our own; otherwise those of Windows.
    fonts: Option<IDWriteFontCollection>,
    formats: RefCell<HashMap<(u32, i32, i32), IDWriteTextFormat>>,
    /// How light the glass of this frame is.
    light: std::cell::Cell<f32>,
    pub w: u32,
    pub h: u32,
    pub has_bg: bool,
}

fn compile(entry: PCSTR, target: PCSTR) -> Result<ID3DBlob> {
    let src = include_str!("glass.hlsl");
    let (mut code, mut err) = (None, None);
    let res = unsafe {
        D3DCompile(src.as_ptr() as _, src.len(), s!("glass"), None, None, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut err))
    };
    if let (Err(e), Some(b)) = (&res, err) {
        let m = unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) };
        return Err(Error::new(e.code(), String::from_utf8_lossy(m)));
    }
    res?;
    code.ok_or_else(|| E_FAIL.into())
}
fn bytes(b: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as _, b.GetBufferSize()) }
}

pub fn create_device(adapter: Option<&IDXGIAdapter>) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let mut last = Error::from(E_FAIL);
    // Graphics drivers start a crowd of helper threads for every device, meant for games. A few
    // triangles do not need them. Drawing by the processor (WARP) does, or it would hold us up.
    let few = D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
    let any = D3D11_CREATE_DEVICE_FLAG(0);
    let kinds: &[_] = if adapter.is_some() {
        &[(D3D_DRIVER_TYPE_UNKNOWN, few), (D3D_DRIVER_TYPE_UNKNOWN, any)]
    } else {
        &[(D3D_DRIVER_TYPE_HARDWARE, few), (D3D_DRIVER_TYPE_HARDWARE, any), (D3D_DRIVER_TYPE_WARP, any)]
    };
    for (kind, threads) in kinds {
        let (mut d, mut c) = (None, None);
        match unsafe {
            D3D11CreateDevice(adapter, *kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | *threads, Some(&[D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0]), D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))
        } {
            Ok(()) => {
                if *kind == D3D_DRIVER_TYPE_WARP {
                    crate::log(&format!("no graphics card to draw with ({last}), the processor does it"));
                }
                return Ok((d.unwrap(), c.unwrap()));
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn texture(dev: &ID3D11Device, w: u32, h: u32) -> Result<Tex> {
    unsafe {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            ..Default::default()
        };
        let (mut t, mut s, mut r) = (None, None, None);
        dev.CreateTexture2D(&desc, None, Some(&mut t))?;
        let tex: ID3D11Texture2D = t.unwrap();
        dev.CreateShaderResourceView(&tex, None, Some(&mut s))?;
        dev.CreateRenderTargetView(&tex, None, Some(&mut r))?;
        Ok(Tex { tex, srv: s.unwrap(), rtv: r.unwrap(), w, h })
    }
}

/// Lets Direct2D draw into a texture.
fn draws_to(d2d: &ID2D1DeviceContext, t: &Tex) -> Result<ID2D1Bitmap1> {
    let surf: IDXGISurface = t.tex.cast()?;
    let look = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        ..Default::default()
    };
    unsafe { d2d.CreateBitmapFromDxgiSurface(&surf, Some(&look)) }
}

impl Gfx {
    pub fn new(target: Target, w: u32, h: u32) -> Result<Gfx> {
        unsafe {
            let (dev, ctx) = create_device(None)?;
            let dxgi: IDXGIDevice1 = dev.cast()?;
            let _ = dxgi.SetMaximumFrameLatency(1);
            // A few small triangles, which a game that fills the graphics card should not hold up.
            let _ = dxgi.SetGPUThreadPriority(7);
            let (swap, mut dcomp, mut offscreen);
            (dcomp, offscreen) = (None, None);
            match target {
                Target::Window(hwnd) => {
                    let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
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
                    let comp = || -> Result<_> {
                        let sc = factory.CreateSwapChainForComposition(&dev, &desc, None)?;
                        let dc: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
                        let t = dc.CreateTargetForHwnd(hwnd, true)?;
                        let v = dc.CreateVisual()?;
                        v.SetContent(&sc)?;
                        t.SetRoot(&v)?;
                        dc.Commit()?;
                        Ok((sc, (dc, t, v)))
                    };
                    match comp() {
                        Ok((sc, d)) => {
                            swap = Some(sc);
                            dcomp = Some(d);
                        }
                        Err(e) => {
                            crate::log(&format!("composition unavailable ({e}), using an opaque window"));
                            let d2 = DXGI_SWAP_CHAIN_DESC1 { AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..desc };
                            swap = Some(factory.CreateSwapChainForHwnd(&dev, hwnd, &d2, None, None)?);
                        }
                    }
                }
                Target::Offscreen => {
                    swap = None;
                    offscreen = Some(texture(&dev, w, h)?);
                }
            }
            let _ = &mut offscreen;

            let (v, p, b) = (compile(s!("vs"), s!("vs_4_0"))?, compile(s!("ps"), s!("ps_4_0"))?, compile(s!("blur"), s!("ps_4_0"))?);
            let (mut vs, mut ps, mut ps_blur, mut cb, mut smp) = (None, None, None, None, None);
            dev.CreateVertexShader(bytes(&v), None, Some(&mut vs))?;
            dev.CreatePixelShader(bytes(&p), None, Some(&mut ps))?;
            dev.CreatePixelShader(bytes(&b), None, Some(&mut ps_blur))?;
            dev.CreateBuffer(
                &D3D11_BUFFER_DESC { ByteWidth: size_of::<Consts>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() },
                None,
                Some(&mut cb),
            )?;
            dev.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_MIRROR,
                    AddressV: D3D11_TEXTURE_ADDRESS_MIRROR,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut smp),
            )?;

            let content = texture(&dev, w, h)?;
            let d2d_factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = d2d_factory.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let target = draws_to(&d2d, &content)?;
            d2d.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = d2d.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut fonts = None;
            dwrite.GetSystemFontCollection(&mut fonts, false)?;
            let mut family = HSTRING::from("Segoe UI");
            if let Some(f) = fonts {
                for name in ["Segoe UI Variable Display", "Segoe UI", "Inter"] {
                    let (mut idx, mut ok) = (0, BOOL(0));
                    let n = HSTRING::from(name);
                    if f.FindFamilyName(&n, &mut idx, &mut ok).is_ok() && ok.as_bool() {
                        family = n;
                        break;
                    }
                }
            }
            Ok(Gfx {
                bg: texture(&dev, w, h)?,
                half_a: texture(&dev, w.div_ceil(2), h.div_ceil(2))?,
                half_b: texture(&dev, w.div_ceil(2), h.div_ceil(2))?,
                content,
                vs: vs.unwrap(),
                ps: ps.unwrap(),
                ps_blur: ps_blur.unwrap(),
                tiles: Default::default(),
                rich: Default::default(),
                pieces: Default::default(),
                cb: cb.unwrap(),
                smp: smp.unwrap(),
                dev,
                ctx,
                swap,
                dcomp,
                offscreen,
                d2d,
                d2d_factory,
                target,
                brush,
                dwrite,
                family,

                fonts: None,
                formats: Default::default(),
                light: Default::default(),
                w,
                h,
                has_bg: false,
            })
        }
    }

    /// Writes with a font that comes with the app instead of one of Windows: a TTF, or a WOFF2 that Windows unpacks.
    /// On trouble the font stays as it was.
    #[allow(dead_code)]
    pub fn use_font(&mut self, data: &[u8]) -> Result<()> {
        unsafe {
            let f: IDWriteFactory5 = self.dwrite.cast()?;
            let mut raw = vec![];
            if data.starts_with(b"wOF2") {
                let s = f.UnpackFontFile(DWRITE_CONTAINER_TYPE_WOFF2, data.as_ptr() as _, data.len() as u32)?;
                let size = s.GetFileSize()?;
                let (mut p, mut held) = (std::ptr::null_mut(), std::ptr::null_mut());
                s.ReadFileFragment(&mut p, 0, size, &mut held)?;
                raw = std::slice::from_raw_parts(p as *const u8, size as usize).to_vec();
                s.ReleaseFileFragment(held);
            }
            let data = if raw.is_empty() { data } else { &raw };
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
            (self.family, self.fonts) = (HSTRING::from_wide(&n), Some(all));
            self.formats.borrow_mut().clear();
        }
        Ok(())
    }

    /// A new size for a window that is being dragged larger, without making everything again.
    #[allow(dead_code)] // only windows with a frame of their own
    pub fn resize(&mut self, w: u32, h: u32) -> Result<()> {
        if (w, h) == (self.w, self.h) {
            return Ok(());
        }
        unsafe {
            self.d2d.SetTarget(None);
            self.ctx.ClearState();
            self.ctx.Flush();
            if let Some(s) = &self.swap {
                s.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            }
        }
        #[cfg(feature = "shots")]
        if self.offscreen.is_some() {
            self.offscreen = Some(texture(&self.dev, w, h)?);
        }
        self.bg = texture(&self.dev, w, h)?;
        self.half_a = texture(&self.dev, w.div_ceil(2), h.div_ceil(2))?;
        self.half_b = texture(&self.dev, w.div_ceil(2), h.div_ceil(2))?;
        self.content = texture(&self.dev, w, h)?;
        self.target = draws_to(&self.d2d, &self.content)?;
        (self.w, self.h, self.has_bg) = (w, h, false);
        Ok(())
    }

    /// Whether Windows can move the finished picture itself, see `slide.rs`.
    #[allow(dead_code)]
    pub fn slides(&self) -> bool {
        // Wine cannot, but a test may want to see everything around it.
        self.dcomp.is_some() || cfg!(feature = "shots") && std::env::var_os("ULTRA_TEST_SLIDE").is_some()
    }
    /// Puts the picture `d` pixels beside its place in the window.
    #[allow(dead_code)]
    pub fn offset(&self, vertical: bool, d: f32) {
        if let Some((dev, _, v)) = &self.dcomp {
            unsafe {
                let _ = if vertical { v.SetOffsetY2(d) } else { v.SetOffsetX2(d) };
                let _ = dev.Commit();
            }
        }
    }
    /// Lets Windows move the picture, without any more work here.
    #[allow(dead_code)]
    pub fn glide(&self, vertical: bool, pieces: &[crate::slide::Piece]) {
        let Some((dev, _, v)) = &self.dcomp else { return };
        let go = || -> Result<()> {
            unsafe {
                let a = dev.CreateAnimation()?;
                for p in pieces {
                    a.AddCubic(p.from as f64, p.k[0], p.k[1], p.k[2], p.k[3])?;
                }
                let e = pieces.last().ok_or(Error::from(E_FAIL))?;
                let t = e.secs;
                a.End((e.from + t) as f64, e.k[0] + t * (e.k[1] + t * (e.k[2] + t * e.k[3])))?;
                if vertical { v.SetOffsetY(&a)? } else { v.SetOffsetX(&a)? }
                dev.Commit()
            }
        };
        if let Err(e) = go() {
            crate::log(&format!("slide: {e}"));
            self.offset(vertical, 0.0);
        }
    }
    /// Number of our last picture that reached the screen, and the refresh it did so in.
    #[allow(dead_code)]
    pub fn shown(&self) -> Option<(u32, u32)> {
        if cfg!(feature = "shots") && std::env::var_os("ULTRA_TEST_UNSEEN").is_some() {
            return Some((1, 1));
        }
        let mut s = DXGI_FRAME_STATISTICS::default();
        unsafe { self.swap.as_ref()?.GetFrameStatistics(&mut s) }.ok()?;
        Some((s.PresentCount, s.PresentRefreshCount))
    }

    /// Frees the window's composition target and swap chain ahead of a rebuild.
    pub fn release(&mut self) {
        self.dcomp = None;
        self.swap = None;
        unsafe {
            self.ctx.ClearState();
            self.ctx.Flush();
        }
    }

    fn pass(&self, rtv: &ID3D11RenderTargetView, w: u32, h: u32, ps: &ID3D11PixelShader, srvs: &[Option<ID3D11ShaderResourceView>], c: &Consts) {
        unsafe {
            let x = &self.ctx;
            x.PSSetShaderResources(0, Some(&[None, None, None]));
            x.UpdateSubresource(&self.cb, 0, None, c as *const _ as _, 0, 0);
            x.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            x.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
            x.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            x.VSSetShader(&self.vs, None);
            x.PSSetShader(ps, None);
            x.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            x.PSSetSamplers(0, Some(&[Some(self.smp.clone())]));
            x.PSSetShaderResources(0, Some(srvs));
            x.Draw(3, 0);
        }
    }

    /// Uploads the desktop pixels behind the window (tightly packed BGRA) and blurs them once.
    pub fn set_background(&mut self, px: &[u8]) {
        if px.len() != (self.w * self.h * 4) as usize {
            return;
        }
        unsafe { self.ctx.UpdateSubresource(&self.bg.tex, 0, None, px.as_ptr() as _, self.w * 4, 0) };
        let step = 1.0 + self.w as f32 / 960.0;
        let (a, b) = (&self.half_a, &self.half_b);
        let mut c = Consts { dir: [step / a.w as f32, 0.0], ..Default::default() };
        self.pass(&a.rtv, a.w, a.h, &self.ps_blur, &[Some(self.bg.srv.clone())], &c);
        c.dir = [0.0, step / a.h as f32];
        self.pass(&b.rtv, b.w, b.h, &self.ps_blur, &[Some(a.srv.clone())], &c);
        self.has_bg = true;
    }

    /// Draws the content layer, composes the island and presents it.
    /// `sync` waits for the display; only one window per loop turn should.
    pub fn frame(&self, c: Consts, sync: bool, draw: impl FnOnce(&Gfx)) -> Result<()> {
        self.compose(&self.ps, c, sync, draw)
    }

    /// The same with many small pieces of glass.
    #[allow(dead_code)] // the island has none
    pub fn frame_tiles(&self, c: Consts, t: &Tiles, sync: bool, draw: impl FnOnce(&Gfx)) -> Result<()> {
        self.prepare_tiles()?;
        let (ps, cb) = self.tiles.get().unwrap();
        unsafe {
            self.ctx.UpdateSubresource(cb, 0, None, t as *const _ as _, 0, 0);
            self.ctx.PSSetConstantBuffers(1, Some(&[Some(cb.clone())]));
        }
        self.compose(ps, c, sync, draw)
    }
    /// Takes a moment, so it is better done before the first picture is needed.
    #[allow(dead_code)]
    pub fn prepare_tiles(&self) -> Result<()> {
        if self.tiles.get().is_some() {
            return Ok(());
        }
        static CODE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        let _ = self.tiles.set(self.extra(&CODE, s!("tiles"), size_of::<Tiles>())?);
        self.rich()?;
        Ok(())
    }
    fn rich(&self) -> Result<&(ID3D11PixelShader, ID3D11Buffer)> {
        if self.rich.get().is_none() {
            static CODE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
            let _ = self.rich.set(self.extra(&CODE, s!("rich"), size_of::<Pieces>())?);
        }
        Ok(self.rich.get().unwrap())
    }
    /// A shader, compiled once for all windows, and a buffer for it.
    fn extra(&self, code: &std::sync::OnceLock<Vec<u8>>, entry: PCSTR, size: usize) -> Result<(ID3D11PixelShader, ID3D11Buffer)> {
        if code.get().is_none() {
            let _ = code.set(bytes(&compile(entry, s!("ps_4_0"))?).to_vec());
        }
        let (mut ps, mut cb) = (None, None);
        unsafe {
            self.dev.CreatePixelShader(code.get().unwrap(), None, Some(&mut ps))?;
            self.dev.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: size as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut cb))?;
        }
        Ok((ps.unwrap(), cb.unwrap()))
    }

    /// A control of glass, noted while the contents of a frame are drawn, in the same dips as
    /// they are. It lies under everything written, whatever the order. `fill` is how much of
    /// `rgb` is poured into the glass, `glow` how much it is lit up. 32 at most.
    #[allow(dead_code)]
    pub fn piece(&self, r: [f32; 4], rad: f32, rgb: [f32; 3], fill: f32, glow: f32, a: f32) {
        self.note(r, rad, rgb, fill, glow.max(0.0), a);
    }
    /// A bubble of clear glass over the contents, which it magnifies.
    #[allow(dead_code)]
    pub fn bubble(&self, r: [f32; 4], rad: f32, a: f32) {
        self.note(r, rad, [0.0; 3], 0.0, -1.0, a);
    }
    fn note(&self, [x, y, w, h]: [f32; 4], rad: f32, [r, g, b]: [f32; 3], fill: f32, glow: f32, a: f32) {
        let mut list = self.pieces.borrow_mut();
        if a <= 0.004 || list.len() >= 32 {
            return;
        }
        let mut m = Matrix3x2::default();
        unsafe { self.d2d.GetTransform(&mut m) };
        let (k, w, h) = (m.M11, w / 2.0, h / 2.0);
        list.push([[(x + w) * k + m.M31, (y + h) * k + m.M32, w * k, h * k], [rad.min(w).min(h) * k, fill.clamp(0.0, 1.0), a.min(1.0), glow], [r, g, b, 0.0]]);
    }

    fn compose(&self, ps: &ID3D11PixelShader, mut c: Consts, sync: bool, draw: impl FnOnce(&Gfx)) -> Result<()> {
        self.light.set(c.light * c.glass);
        unsafe {
            self.ctx.PSSetShaderResources(0, Some(&[None, None, None]));
            self.d2d.SetTarget(&self.target);
            self.d2d.BeginDraw();
            self.d2d.Clear(Some(&D2D1_COLOR_F::default()));
            self.d2d.SetTransform(&Matrix3x2 { M11: c.s, M12: 0.0, M21: 0.0, M22: c.s, M31: 0.0, M32: 0.0 });
            self.pieces.borrow_mut().clear();
            draw(self);
            let r = self.d2d.EndDraw(None, None);
            self.d2d.SetTarget(None);
            r?;
            let list = self.pieces.borrow();
            let tiled = self.tiles.get().is_some_and(|t| t.0 == *ps);
            let ps = if list.is_empty() && !tiled {
                ps
            } else {
                let (rich, cb) = self.rich()?;
                let mut p = Pieces { at: [[0.0; 4]; 32], look: [[0.0; 4]; 32], tone: [[0.0; 4]; 32], count: list.len() as f32, rest: [0.0; 3] };
                for (n, x) in list.iter().enumerate() {
                    (p.at[n], p.look[n], p.tone[n]) = (x[0], x[1], x[2]);
                }
                self.ctx.UpdateSubresource(cb, 0, None, &p as *const _ as _, 0, 0);
                self.ctx.PSSetConstantBuffers(2, Some(&[Some(cb.clone())]));
                if tiled { ps } else { rich }
            };
            c.res = [self.w as f32, self.h as f32];
            c.hasbg = self.has_bg as u32 as f32;
            let srvs = [Some(self.bg.srv.clone()), Some(self.half_b.srv.clone()), Some(self.content.srv.clone())];
            if let Some(o) = &self.offscreen {
                self.pass(&o.rtv, self.w, self.h, ps, &srvs, &c);
            } else if let Some(sc) = &self.swap {
                let back: ID3D11Texture2D = sc.GetBuffer(0)?;
                let mut rtv = None;
                self.dev.CreateRenderTargetView(&back, None, Some(&mut rtv))?;
                self.pass(&rtv.unwrap(), self.w, self.h, ps, &srvs, &c);
                sc.Present(sync as u32, DXGI_PRESENT(0)).ok()?;
            }
            Ok(())
        }
    }

    #[allow(dead_code)]
    pub fn read_back(&self) -> Result<Vec<u8>> {
        read_texture(&self.dev, &self.ctx, &self.offscreen.as_ref().unwrap().tex, self.w, self.h)
    }
    /// Only what `draw` draws, without any glass, as premultiplied BGRA pixels of the whole window.
    #[allow(dead_code)]
    pub fn layer(&self, s: f32, draw: impl FnOnce(&Gfx)) -> Result<Vec<u8>> {
        unsafe {
            self.ctx.PSSetShaderResources(0, Some(&[None, None, None]));
            self.d2d.SetTarget(&self.target);
            self.d2d.BeginDraw();
            self.d2d.Clear(Some(&D2D1_COLOR_F::default()));
            self.d2d.SetTransform(&Matrix3x2 { M11: s, M12: 0.0, M21: 0.0, M22: s, M31: 0.0, M32: 0.0 });
            self.pieces.borrow_mut().clear();
            draw(self);
            let r = self.d2d.EndDraw(None, None);
            self.d2d.SetTarget(None);
            r?;
        }
        read_texture(&self.dev, &self.ctx, &self.content.tex, self.w, self.h)
    }

    // --- drawing helpers, all in dips

    /// Scales everything drawn next around a point given in dips.
    pub fn zoom(&self, s: f32, k: f32, at: (f32, f32)) {
        let m = s * k;
        unsafe { self.d2d.SetTransform(&Matrix3x2 { M11: m, M12: 0.0, M21: 0.0, M22: m, M31: at.0 * (s - m), M32: at.1 * (s - m) }) };
    }

    pub fn paint(&self, rgb: [f32; 3], a: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&D2D1_COLOR_F { r: rgb[0], g: rgb[1], b: rgb[2], a: a.clamp(0.0, 1.0) }) };
        &self.brush
    }

    /// On light glass what is dark counts for more, so that also the fainter lines are nearly
    /// black. Nothing changes for white, on dark glass and for what is not there at all.
    pub fn firm(&self, rgb: [f32; 3], a: f32) -> f32 {
        if !dark(rgb) {
            return a;
        }
        let a = a.clamp(0.0, 1.0);
        a + (1.0 - (1.0 - a).powi(3) - a) * self.light.get().clamp(0.0, 1.0)
    }

    /// align: -1 left, 0 centre, 1 right. Vertically centred, one line, trimmed with an ellipsis.
    pub fn text(&self, s: &str, r: [f32; 4], size: f32, weight: i32, align: i32, rgb: [f32; 3], a: f32) {
        if a <= 0.004 || s.is_empty() {
            return;
        }
        let a = self.firm(rgb, a);
        // Dark letters look thinner than white ones. Not where they would then be cut off.
        let bold = self.light.get() > 0.5 && dark(rgb) && weight < 700;
        let sure = s.chars().count() as f32 * size * 0.8 < r[2];
        let weight = if bold && (sure || self.text_width(s, size, weight + 100) <= r[2] || self.text_width(s, size, weight) > r[2]) { weight + 100 } else { weight };
        let key = ((size * 10.0) as u32, weight, align);
        let mut formats = self.formats.borrow_mut();
        if !formats.contains_key(&key) {
            let make = || unsafe {
                let f = self.dwrite.CreateTextFormat(&self.family, self.fonts.as_ref(), DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"))?;
                f.SetTextAlignment(match align {
                    -1 => DWRITE_TEXT_ALIGNMENT_LEADING,
                    0 => DWRITE_TEXT_ALIGNMENT_CENTER,
                    _ => DWRITE_TEXT_ALIGNMENT_TRAILING,
                })?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                if let Ok(sign) = self.dwrite.CreateEllipsisTrimmingSign(&f) {
                    let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &sign);
                }
                Result::Ok(f)
            };
            match make() {
                Ok(f) => formats.insert(key, f),
                Err(_) => return,
            };
        }
        let u: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            self.d2d.DrawText(&u, &formats[&key], &rect(r), self.paint(rgb, a), D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    /// Width of one line in dips.
    pub fn text_width(&self, s: &str, size: f32, weight: i32) -> f32 {
        let u: Vec<u16> = s.encode_utf16().collect();
        let measure = || unsafe {
            let f = self.dwrite.CreateTextFormat(&self.family, self.fonts.as_ref(), DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"))?;
            let l = self.dwrite.CreateTextLayout(&u, &f, 4000.0, 100.0)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            Result::Ok(m.widthIncludingTrailingWhitespace)
        };
        measure().unwrap_or(0.0)
    }

    pub fn rrect(&self, r: [f32; 4], rad: f32, rgb: [f32; 3], a: f32) {
        if r[2] > 0.0 && r[3] > 0.0 && a > 0.004 {
            unsafe { self.d2d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(r), radiusX: rad, radiusY: rad }, self.paint(rgb, a)) };
        }
    }
    pub fn rrect_line(&self, r: [f32; 4], rad: f32, w: f32, rgb: [f32; 3], a: f32) {
        unsafe { self.d2d.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(r), radiusX: rad, radiusY: rad }, self.paint(rgb, a), w, None) };
    }

    /// Filled polygon with softly rounded corners.
    pub fn poly(&self, pts: &[(f32, f32)], round: f32, rgb: [f32; 3], a: f32) {
        let make = || unsafe {
            let g = self.d2d_factory.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(v2(pts[0]), D2D1_FIGURE_BEGIN_FILLED);
            for p in &pts[1..] {
                s.AddLine(v2(*p));
            }
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            let style = self.d2d_factory.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { lineJoin: D2D1_LINE_JOIN_ROUND, ..Default::default() }, None)?;
            Result::Ok((g, style))
        };
        if let Ok((g, style)) = make() {
            unsafe {
                self.d2d.FillGeometry(&g, self.paint(rgb, a), None);
                if round > 0.0 && a > 0.99 {
                    self.d2d.DrawGeometry(&g, self.paint(rgb, a), round, &style);
                }
            }
        }
    }

    /// Stroked arc starting at `from` turns, clockwise, `sweep` turns long.
    pub fn arc(&self, c: (f32, f32), r: f32, from: f32, sweep: f32, w: f32, rgb: [f32; 3], a: f32) {
        let sweep = sweep.clamp(0.0, 0.9999);
        if sweep < 0.002 {
            return;
        }
        let at = |t: f32| {
            let q = t * std::f32::consts::TAU;
            Vector2 { X: c.0 + r * q.sin(), Y: c.1 - r * q.cos() }
        };
        let make = || unsafe {
            let g = self.d2d_factory.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(at(from), D2D1_FIGURE_BEGIN_HOLLOW);
            let n = (sweep * 72.0).ceil().max(2.0);
            for i in 1..=n as u32 {
                s.AddLine(at(from + sweep * i as f32 / n));
            }
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            s.Close()?;
            let style = self.d2d_factory.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, ..Default::default() }, None)?;
            Result::Ok((g, style))
        };
        if let Ok((g, style)) = make() {
            unsafe { self.d2d.DrawGeometry(&g, self.paint(rgb, a), w, &style) };
        }
    }

    /// Square image, centre-cropped, with rounded corners.
    pub fn image(&self, bmp: &ID2D1Bitmap1, r: [f32; 4], rad: f32, a: f32) {
        unsafe {
            let sz = bmp.GetSize();
            let k = r[2] / sz.width.min(sz.height).max(1.0);
            let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: r[0] - (sz.width * k - r[2]) / 2.0, M32: r[1] - (sz.height * k - r[3]) / 2.0 };
            let bp = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR };
            let p = D2D1_BRUSH_PROPERTIES { opacity: a, transform: m };
            if let Ok(b) = self.d2d.CreateBitmapBrush(bmp, Some(&bp), Some(&p)) {
                self.d2d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(r), radiusX: rad, radiusY: rad }, &b);
            }
        }
    }

    /// Decodes an encoded picture, scaled so that its shorter side is about `side` px.
    pub fn decode(&self, data: &[u8], side: u32) -> Result<ID2D1Bitmap1> {
        let (w, h, px) = decode_pixels(data, Some(side))?;
        self.bitmap(w, h, &px)
    }

    /// Premultiplied BGRA pixels as a drawable bitmap.
    pub fn bitmap(&self, w: u32, h: u32, px: &[u8]) -> Result<ID2D1Bitmap1> {
        unsafe {
            self.d2d.CreateBitmap(
                D2D_SIZE_U { width: w, height: h },
                Some(px.as_ptr() as _),
                w * 4,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                },
            )
        }
    }
}

pub fn decode_pixels(data: &[u8], side: Option<u32>) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = SHCreateMemStream(Some(data)).ok_or(Error::from(E_OUTOFMEMORY))?;
        let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        conv.GetSize(&mut w, &mut h)?;
        let mut src: IWICBitmapSource = conv.cast()?;
        if let Some(side) = side.filter(|s| w.min(h) > *s) {
            let k = side as f32 / w.min(h) as f32;
            (w, h) = ((w as f32 * k).round() as u32, (h as f32 * k).round() as u32);
            let sc = wic.CreateBitmapScaler()?;
            sc.Initialize(&src, w, h, WICBitmapInterpolationModeFant)?;
            src = sc.cast()?;
        }
        let mut px = vec![0u8; (w * h * 4) as usize];
        src.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        Ok((w, h, px))
    }
}

pub fn staging(dev: &ID3D11Device, w: u32, h: u32) -> Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_STAGING,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        ..Default::default()
    };
    let mut t = None;
    unsafe { dev.CreateTexture2D(&desc, None, Some(&mut t))? };
    Ok(t.unwrap())
}

pub fn read_staging(ctx: &ID3D11DeviceContext, st: &ID3D11Texture2D, w: u32, h: u32, out: &mut Vec<u8>) -> Result<()> {
    unsafe {
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        ctx.Map(st, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        out.clear();
        for y in 0..h as usize {
            out.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w as usize * 4));
        }
        ctx.Unmap(st, 0);
        Ok(())
    }
}

#[allow(dead_code)]
fn read_texture(dev: &ID3D11Device, ctx: &ID3D11DeviceContext, t: &ID3D11Texture2D, w: u32, h: u32) -> Result<Vec<u8>> {
    let st = staging(dev, w, h)?;
    unsafe { ctx.CopyResource(&st, t) };
    let mut v = vec![];
    read_staging(ctx, &st, w, h, &mut v)?;
    Ok(v)
}

fn dark(rgb: [f32; 3]) -> bool {
    rgb.iter().all(|c| *c < 0.35)
}
fn rect(r: [f32; 4]) -> D2D_RECT_F {
    D2D_RECT_F { left: r[0], top: r[1], right: r[0] + r[2], bottom: r[1] + r[3] }
}
fn v2(p: (f32, f32)) -> Vector2 {
    Vector2 { X: p.0, Y: p.1 }
}
