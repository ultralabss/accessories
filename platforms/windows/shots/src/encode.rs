//! Pictures of the graphics card and sound into an .mp4 (H.264 and AAC) by Media Foundation of
//! Windows. Its libraries are looked up when a video begins: editions of Windows without media have
//! none, and the program would not even start there if it named them.
use crate::{gfx, track};
use std::{ffi::c_void, mem::ManuallyDrop, path::Path};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D11::*,
            Dxgi::Common::*,
        },
        Media::MediaFoundation::*,
        System::LibraryLoader::*,
    },
};

type Out = *mut *mut c_void;
/// The functions that are looked up.
struct Mf {
    startup: extern "system" fn(u32, u32) -> HRESULT,
    attributes: extern "system" fn(Out, u32) -> HRESULT,
    media_type: extern "system" fn(Out) -> HRESULT,
    sample: extern "system" fn(Out) -> HRESULT,
    memory: extern "system" fn(u32, Out) -> HRESULT,
    manager: extern "system" fn(*mut u32, Out) -> HRESULT,
    allocator: extern "system" fn(*const GUID, Out) -> HRESULT,
    writer: extern "system" fn(PCWSTR, *mut c_void, *mut c_void, Out) -> HRESULT,
}
/// What one of them makes.
fn made<T: Interface>(f: impl FnOnce(Out) -> HRESULT) -> Result<T> {
    let mut p = std::ptr::null_mut();
    f(&mut p).ok()?;
    unsafe { Ok(T::from_raw(p)) }
}
impl Mf {
    fn load() -> Result<Mf> {
        unsafe {
            let lib = |n| LoadLibraryExW(n, None, LOAD_LIBRARY_SEARCH_SYSTEM32);
            let (plat, rw) = (lib(w!("mfplat.dll"))?, lib(w!("mfreadwrite.dll"))?);
            macro_rules! get {
                ($m:expr, $n:literal) => {
                    std::mem::transmute(GetProcAddress($m, s!($n)).ok_or_else(Error::from_thread)?)
                };
            }
            let m = Mf {
                startup: get!(plat, "MFStartup"),
                attributes: get!(plat, "MFCreateAttributes"),
                media_type: get!(plat, "MFCreateMediaType"),
                sample: get!(plat, "MFCreateSample"),
                memory: get!(plat, "MFCreateMemoryBuffer"),
                manager: get!(plat, "MFCreateDXGIDeviceManager"),
                allocator: get!(plat, "MFCreateVideoSampleAllocatorEx"),
                writer: get!(rw, "MFCreateSinkWriterFromURL"),
            };
            (m.startup)(MF_VERSION, MFSTARTUP_LITE).ok()?;
            Ok(m)
        }
    }
    fn attributes(&self) -> Result<IMFAttributes> {
        made(|p| (self.attributes)(p, 8))
    }
    fn video(&self, kind: &GUID, (w, h): (u32, u32), fps: u32) -> Result<IMFMediaType> {
        unsafe {
            let t: IMFMediaType = made(|p| (self.media_type)(p))?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, kind)?;
            t.SetUINT64(&MF_MT_FRAME_SIZE, (w as u64) << 32 | h as u64)?;
            t.SetUINT64(&MF_MT_FRAME_RATE, (fps as u64) << 32 | 1)?;
            t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
            t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            // BT.709 in the range of video, which every player expects at these sizes.
            t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
            t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
            t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
            t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
            Ok(t)
        }
    }
    fn audio(&self, kind: &GUID, bytes: u32, block: u32) -> Result<IMFMediaType> {
        unsafe {
            let t: IMFMediaType = made(|p| (self.media_type)(p))?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, kind)?;
            for (k, v) in [
                (&MF_MT_AUDIO_BITS_PER_SAMPLE, 16),
                (&MF_MT_AUDIO_SAMPLES_PER_SECOND, track::RATE),
                (&MF_MT_AUDIO_NUM_CHANNELS, 2),
                (&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes),
                (&MF_MT_AUDIO_BLOCK_ALIGNMENT, block),
            ] {
                t.SetUINT32(k, v)?;
            }
            Ok(t)
        }
    }
}

/// Pictures on their way through the encoder; more than that and the computer does not keep up.
const WAY: u32 = 24;
const SECOND: i64 = 10_000_000;

/// How a video is made.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub size: (u32, u32),
    pub fps: u32,
    pub sound: bool,
    /// The encoder of the graphics card, or the one of Windows that uses the processor.
    pub hard: bool,
}

pub struct Writer {
    mf: Mf,
    w: IMFSinkWriter,
    video: u32,
    audio: u32,
    shape: Shape,
    /// Pictures that stay on the graphics card.
    pool: Option<IMFVideoSampleAllocatorEx>,
}
impl Writer {
    /// With `card` the pictures come as its textures, otherwise as bytes.
    pub fn new(path: &Path, shape: Shape, card: Option<&ID3D11Device>) -> Result<Writer> {
        unsafe {
            let mf = Mf::load()?;
            let a = mf.attributes()?;
            a.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, shape.hard as u32)?;
            // It would stop us until the sound catches up; `behind` watches over it instead.
            a.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            a.SetUINT32(&MF_LOW_LATENCY, 1)?;
            let mut pool = None;
            let plain = mf.video(&MFVideoFormat_NV12, shape.size, shape.fps)?;
            if let Some(d) = card {
                let mut token = 0;
                let m: IMFDXGIDeviceManager = made(|p| (mf.manager)(&mut token, p))?;
                m.ResetDevice(d, token)?;
                a.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &m)?;
                let p: IMFVideoSampleAllocatorEx = made(|p| (mf.allocator)(&IMFVideoSampleAllocatorEx::IID, p))?;
                p.SetDirectXManager(&m)?;
                let how = mf.attributes()?;
                how.SetUINT32(&MF_SA_D3D11_BINDFLAGS, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32)?;
                p.InitializeSampleAllocatorEx(4, WAY, &how, &plain)?;
                pool = Some(p);
            }
            let url = HSTRING::from(path);
            let w: IMFSinkWriter = made(|p| (mf.writer)(PCWSTR(url.as_ptr()), std::ptr::null_mut(), a.as_raw(), p))?;
            let t = mf.video(&MFVideoFormat_H264, shape.size, shape.fps)?;
            t.SetUINT32(&MF_MT_AVG_BITRATE, track::bits(shape.size, shape.fps))?;
            t.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            // So that a player can jump to any second or two.
            t.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, shape.fps * 2)?;
            let video = w.AddStream(&t)?;
            w.SetInputMediaType(video, &plain, None)?;
            let mut audio = 0;
            if shape.sound {
                audio = w.AddStream(&mf.audio(&MFAudioFormat_AAC, 20_000, 1)?)?;
                w.SetInputMediaType(audio, &mf.audio(&MFAudioFormat_PCM, track::RATE * 4, 4)?, None)?;
            }
            w.BeginWriting()?;
            Ok(Writer { mf, w, video, audio, shape, pool })
        }
    }
    /// Too many pictures wait for the encoder.
    pub fn behind(&self) -> bool {
        let mut s = MF_SINK_WRITER_STATISTICS { cb: size_of::<MF_SINK_WRITER_STATISTICS>() as u32, ..Default::default() };
        unsafe { self.w.GetStatistics(self.video, &mut s) }.is_ok() && s.qwNumSamplesReceived.saturating_sub(s.qwNumSamplesEncoded) >= WAY as u64
    }
    fn send(&self, stream: u32, s: &IMFSample, at: i64, long: i64) -> Result<()> {
        unsafe {
            s.SetSampleTime(at)?;
            s.SetSampleDuration(long)?;
            self.w.WriteSample(stream, s)
        }
    }
    fn bytes(&self, b: &[u8]) -> Result<IMFSample> {
        unsafe {
            let m: IMFMediaBuffer = made(|p| (self.mf.memory)(b.len() as u32, p))?;
            let mut to = std::ptr::null_mut();
            m.Lock(&mut to, None, None)?;
            std::ptr::copy_nonoverlapping(b.as_ptr(), to, b.len());
            m.Unlock()?;
            m.SetCurrentLength(b.len() as u32)?;
            let s: IMFSample = made(|p| (self.mf.sample)(p))?;
            s.AddBuffer(&m)?;
            Ok(s)
        }
    }
    /// Picture number `n`. One is left out when the encoder does not keep up; the time goes on.
    pub fn picture(&self, p: &Frame, n: i64) -> Result<()> {
        if self.behind() {
            return Ok(());
        }
        let s = match (p, &self.pool) {
            (Frame::Card(c), Some(pool)) => unsafe {
                let s = match pool.AllocateSample() {
                    Err(e) if e.code() == MF_E_SAMPLEALLOCATOR_EMPTY => return Ok(()),
                    s => s?,
                };
                let b = s.GetBufferByIndex(0)?;
                let d: IMFDXGIBuffer = b.cast()?;
                let mut t = std::ptr::null_mut();
                d.GetResource(&ID3D11Texture2D::IID, &mut t)?;
                let t = ID3D11Texture2D::from_raw(t);
                c.ctx.CopySubresourceRegion(&t, d.GetSubresourceIndex()?, 0, 0, 0, &c.out, 0, None);
                b.SetCurrentLength(b.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
                s
            },
            (Frame::Bytes(b), _) => self.bytes(b)?,
            _ => return Err(E_UNEXPECTED.into()),
        };
        let at = |n: i64| n * SECOND / self.shape.fps as i64;
        self.send(self.video, &s, at(n), at(n + 1) - at(n))
    }
    /// Samples of both channels from frame `at` on.
    pub fn sound(&self, at: i64, v: &[i16]) -> Result<()> {
        if v.is_empty() {
            return Ok(());
        }
        let b = unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2) };
        let t = |n: i64| n * SECOND / track::RATE as i64;
        self.send(self.audio, &self.bytes(b)?, t(at), t(at + v.len() as i64 / 2) - t(at))
    }
    /// Closes the file; before that no player reads it.
    pub fn finish(self) -> Result<()> {
        unsafe { self.w.Finalize() }
    }
}

/// The picture to be written, in the colours of a video.
pub enum Frame {
    Card(Card),
    Bytes(Vec<u8>),
}

/// The graphics card cuts, scales and changes the colours.
pub struct Card {
    ctx: ID3D11DeviceContext,
    dev: ID3D11VideoDevice,
    vc: ID3D11VideoContext1,
    size: (u32, u32),
    /// For pictures of this size.
    made: Option<((u32, u32), ID3D11VideoProcessorEnumerator, ID3D11VideoProcessor, ID3D11VideoProcessorOutputView)>,
    out: ID3D11Texture2D,
}
impl Card {
    pub fn new(d: &ID3D11Device, size: (u32, u32)) -> Result<Card> {
        unsafe {
            let ctx = d.GetImmediateContext()?;
            let desc = D3D11_TEXTURE2D_DESC {
                Width: size.0,
                Height: size.1,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_NV12,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                ..Default::default()
            };
            let mut out = None;
            d.CreateTexture2D(&desc, None, Some(&mut out))?;
            Ok(Card { dev: d.cast()?, vc: ctx.cast()?, ctx, size, made: None, out: out.unwrap() })
        }
    }
    fn draw(&mut self, t: &ID3D11Texture2D, (w, h): (u32, u32), part: [i32; 4]) -> Result<()> {
        unsafe {
            if self.made.as_ref().is_none_or(|m| m.0 != (w, h)) {
                let rate = DXGI_RATIONAL { Numerator: 60, Denominator: 1 };
                let what = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                    InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                    InputFrameRate: rate,
                    InputWidth: w,
                    InputHeight: h,
                    OutputFrameRate: rate,
                    OutputWidth: self.size.0,
                    OutputHeight: self.size.1,
                    Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
                };
                let e = self.dev.CreateVideoProcessorEnumerator(&what)?;
                let p = self.dev.CreateVideoProcessor(&e, 0)?;
                let to = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() };
                let mut v = None;
                self.dev.CreateVideoProcessorOutputView(&self.out, &e, &to, Some(&mut v))?;
                self.vc.VideoProcessorSetStreamFrameFormat(&p, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
                // No sharpening and the like by the driver.
                self.vc.VideoProcessorSetStreamAutoProcessingMode(&p, 0, false);
                self.vc.VideoProcessorSetStreamColorSpace1(&p, 0, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
                self.vc.VideoProcessorSetOutputColorSpace1(&p, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);
                let black = D3D11_VIDEO_COLOR { Anonymous: D3D11_VIDEO_COLOR_0 { RGBA: D3D11_VIDEO_COLOR_RGBA { R: 0.0, G: 0.0, B: 0.0, A: 1.0 } } };
                self.vc.VideoProcessorSetOutputBackgroundColor(&p, false, &black);
                self.made = Some(((w, h), e, p, v.unwrap()));
            }
            let (_, e, p, out) = self.made.as_ref().unwrap();
            let r = |a: [i32; 4]| RECT { left: a[0], top: a[1], right: a[2], bottom: a[3] };
            let to = track::inside(part[2] - part[0], part[3] - part[1], self.size);
            // An odd pixel is left out, not squeezed in.
            let from = if to == [0, 0, self.size.0 as i32, self.size.1 as i32] && (part[2] - part[0] - to[2]).abs() < 2 && (part[3] - part[1] - to[3]).abs() < 2 {
                [part[0], part[1], part[0] + to[2], part[1] + to[3]]
            } else {
                part
            };
            self.vc.VideoProcessorSetStreamSourceRect(p, 0, true, Some(&r(from)));
            self.vc.VideoProcessorSetStreamDestRect(p, 0, true, Some(&r(to)));
            let mut view = None;
            let desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() };
            self.dev.CreateVideoProcessorInputView(t, e, &desc, Some(&mut view))?;
            let mut s = [D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(view), ..Default::default() }];
            let r = self.vc.VideoProcessorBlt(p, out, 0, &s);
            ManuallyDrop::drop(&mut s[0].pInputSurface);
            r
        }
    }
}

/// The same by the processor.
pub struct Slow {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    size: (u32, u32),
    st: Option<((u32, u32), ID3D11Texture2D)>,
    px: Vec<u8>,
}
/// Turns what was captured into what is written.
pub enum Turn {
    Card,
    Slow(Slow),
}
impl Turn {
    /// The way there, and a place for the picture.
    pub fn new(d: &ID3D11Device, size: (u32, u32), card: bool) -> Result<(Turn, Frame)> {
        if card {
            return Ok((Turn::Card, Frame::Card(Card::new(d, size)?)));
        }
        let ctx = unsafe { d.GetImmediateContext()? };
        let n = (size.0 * size.1 * 3 / 2) as usize;
        Ok((Turn::Slow(Slow { dev: d.clone(), ctx, size, st: None, px: vec![] }), Frame::Bytes(vec![0; n])))
    }
    /// `part` of a texture that is `whole` large.
    pub fn draw(&mut self, t: &ID3D11Texture2D, whole: (u32, u32), part: [i32; 4], to: &mut Frame) -> Result<()> {
        match (self, to) {
            (Turn::Card, Frame::Card(c)) => c.draw(t, whole, part),
            (Turn::Slow(s), Frame::Bytes(b)) => {
                if s.st.as_ref().is_none_or(|x| x.0 != whole) {
                    s.st = Some((whole, gfx::staging(&s.dev, whole.0, whole.1)?));
                }
                let st = &s.st.as_ref().unwrap().1;
                unsafe { s.ctx.CopyResource(st, t) };
                gfx::read_staging(&s.ctx, st, whole.0, whole.1, &mut s.px)?;
                track::nv12(&s.px, whole.0 as i32, part, b, s.size);
                Ok(())
            }
            _ => Err(E_UNEXPECTED.into()),
        }
    }
}
