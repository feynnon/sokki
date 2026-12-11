//! Windows side of "Meeting with screen": the same calls as `bridge.rs`
//! (the Mac's ScreenCaptureKit and AVFoundation), so `video/mod.rs` runs
//! unchanged.
//!
//! - Capture: the main screen through GDI (`StretchBlt` from the screen,
//!   scaled to [`super::ENCODING`]'s height, with the mouse pointer), a few
//!   times a second. An unchanged screen adds no frame: the last frame
//!   lasts until the screen changes, as on the Mac.
//! - Encoding: Media Foundation's H.264 encoder, once, during the recording,
//!   into an MPEG-4 file (`screen.mov`, the Mac's name; the container is set
//!   explicitly).
//! - Render: the H.264 samples copied as they are (no second encode), the
//!   meeting's tracks mixed into one AAC track, lined up by first-frame and
//!   first-sample times as on the Mac.
//! - Windows needs no permission to record the screen. Windows N editions
//!   and Windows Server come without Media Foundation; there the capture
//!   doesn't start, says why, and the meeting records without the screen.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::core::HSTRING;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC,
    SelectObject, SetBrushOrgEx, SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HALFTONE, HBITMAP, HDC, HGDIOBJ, SRCCOPY,
};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DrawIconEx, GetCursorInfo, GetIconInfo, GetSystemMetrics, CURSORINFO, CURSOR_SHOWING,
    DI_NORMAL, HICON, ICONINFO, SM_CXCURSOR, SM_CXSCREEN, SM_CYSCREEN,
};

/// 100-nanosecond units, Media Foundation's clock.
const HNS: i64 = 10_000_000;
/// The meeting's tracks are 16 kHz mono; Windows' AAC encoder takes
/// 44.1 or 48 kHz, so the mix is written at three times the rate.
const TRACK_RATE: u32 = 16_000;
const AAC_RATE: u32 = 48_000;
/// AAC at 96 kbit/s, the encoder's lowest rate.
const AAC_BYTES_PER_S: u32 = 12_000;

/// A running capture. Stopping consumes it.
pub struct Handle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Report>>,
}

#[derive(Default)]
struct Report {
    path: String,
    first_us: u64,
    frames: u64,
    error: Option<String>,
}

fn now_us() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0)
}

/// COM and Media Foundation on the calling thread, for as long as it lives.
struct Mf;

impl Mf {
    fn start() -> Result<Self, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                CoUninitialize();
                return Err(format!(
                    "Windows has no Media Foundation here (Windows N or Server): {e}"
                ));
            }
        }
        Ok(Mf)
    }
}

impl Drop for Mf {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

/// The main screen's size in pixels.
fn screen_size() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}

/// Displays and whether the screen may be recorded. Windows asks nobody.
pub fn sources() -> serde_json::Value {
    let (w, h) = screen_size();
    serde_json::json!({
        "screen": "allowed",
        "displays": [{ "id": 0, "width": w, "height": h, "main": true }],
    })
}

/// Windows has no permission for the screen: always allowed.
pub fn request_screen() -> bool {
    true
}

/// The person's Videos folder (moved to OneDrive or another drive too).
pub fn videos_folder() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, FOLDERID_Videos, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string().ok().map(PathBuf::from);
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const core::ffi::c_void));
        path
    }
}

/// What `video/mod.rs` sets in `screen_config`.
#[derive(Clone)]
struct Encoding {
    path: PathBuf,
    max_height: u32,
    fps: f64,
    quality: f64,
    key_frame_s: f64,
}

impl Encoding {
    fn from(config: &serde_json::Value) -> Result<Self, String> {
        let s = &config["screen"];
        let path = s["path"].as_str().ok_or("Nothing to record.")?;
        Ok(Encoding {
            path: PathBuf::from(path),
            max_height: s["max_height"].as_u64().unwrap_or(1080) as u32,
            fps: s["fps"].as_f64().unwrap_or(2.0).clamp(0.5, 30.0),
            quality: s["quality"].as_f64().unwrap_or(0.5).clamp(0.0, 1.0),
            key_frame_s: s["key_frame_s"].as_f64().unwrap_or(10.0).max(1.0),
        })
    }
}

/// Windows has no system picker for what to record (macOS 14+ has one):
/// Sokki records the main screen.
pub fn picker_available() -> bool {
    false
}

/// What was chosen in the system's picker: nothing, as Windows has none.
pub fn picked(_handle: &Handle) -> serde_json::Value {
    serde_json::json!({})
}

pub fn start(config: &serde_json::Value) -> Result<Handle, String> {
    let enc = Encoding::from(config)?;
    let stop = Arc::new(AtomicBool::new(false));
    let (ready, started) = mpsc::channel();
    let flag = stop.clone();
    let thread = std::thread::Builder::new()
        .name("sokki-screen".into())
        .spawn(move || capture(enc, flag, ready))
        .map_err(|e| e.to_string())?;
    match started.recv() {
        Ok(Ok(())) => Ok(Handle {
            stop,
            thread: Some(thread),
        }),
        Ok(Err(e)) => {
            let _ = thread.join();
            Err(e)
        }
        Err(_) => {
            let _ = thread.join();
            Err("The screen capture ended before it started.".into())
        }
    }
}

/// Stops and finishes the file. Blocks until it is written.
pub fn stop(mut handle: Handle) -> serde_json::Value {
    handle.stop.store(true, Ordering::Relaxed);
    let report = handle
        .thread
        .take()
        .and_then(|t| t.join().ok())
        .unwrap_or_default();
    let mut errors = Vec::new();
    if let Some(e) = &report.error {
        errors.push(format!("Screen: {e}"));
    }
    let screen = if report.frames > 0 && report.error.is_none() {
        serde_json::json!({
            "path": report.path,
            "first_us": report.first_us,
            "frames": report.frames,
        })
    } else {
        serde_json::Value::Null
    };
    serde_json::json!({ "screen": screen, "errors": errors })
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The capture thread: grabs, encodes, and finishes the file at the stop.
fn capture(enc: Encoding, stop: Arc<AtomicBool>, ready: mpsc::Sender<Result<(), String>>) -> Report {
    let mut report = Report {
        path: enc.path.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let _mf = match Mf::start() {
        Ok(mf) => mf,
        Err(e) => {
            let _ = ready.send(Err(e));
            return report;
        }
    };
    let mut grabber = match Grabber::new(enc.max_height) {
        Ok(g) => g,
        Err(e) => {
            let _ = ready.send(Err(e));
            return report;
        }
    };
    let mut writer = match VideoWriter::create(&enc, grabber.w, grabber.h) {
        Ok(w) => w,
        Err(e) => {
            let _ = std::fs::remove_file(&enc.path);
            let _ = ready.send(Err(e));
            return report;
        }
    };
    let _ = ready.send(Ok(()));
    // The meeting's sound and its live transcript come first.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }

    let interval = Duration::from_secs_f64(1.0 / enc.fps);
    let begun = Instant::now();
    // The frame waiting for its duration: written once the screen changes
    // (or the capture stops), so its length is known.
    let mut pending: Option<(Vec<u8>, i64)> = None;
    let mut next = Instant::now();
    let mut failed: Option<String> = None;
    while !stop.load(Ordering::Relaxed) {
        let at = begun.elapsed();
        match grabber.grab() {
            Ok(frame) => {
                if report.first_us == 0 {
                    report.first_us = now_us();
                }
                let t = at.as_nanos() as i64 / 100;
                let changed = pending
                    .as_ref()
                    .is_none_or(|(last, _)| last.as_slice() != frame);
                if changed {
                    if let Some((last, t0)) = pending.take() {
                        if let Err(e) = writer.write(&last, t0, t - t0) {
                            failed = Some(e);
                            break;
                        }
                        report.frames += 1;
                    }
                    pending = Some((frame.to_vec(), t));
                }
            }
            // A locked screen or a secure desktop (UAC) can't be read: the
            // last frame stays.
            Err(e) => log::debug!("Screen video: no frame: {e}"),
        }
        next += interval;
        let now = Instant::now();
        if next < now {
            next = now;
        }
        while !stop.load(Ordering::Relaxed) && Instant::now() < next {
            std::thread::sleep((next - Instant::now()).min(Duration::from_millis(50)));
        }
    }
    if failed.is_none() {
        if let Some((last, t0)) = pending.take() {
            let end = (begun.elapsed().as_nanos() as i64 / 100).max(t0 + HNS / 100);
            match writer.write(&last, t0, end - t0) {
                Ok(()) => report.frames += 1,
                Err(e) => failed = Some(e),
            }
        }
    }
    if let Err(e) = writer.finish() {
        failed.get_or_insert(e);
    }
    report.error = failed;
    report
}

/// The main screen, scaled into a top-down 32-bit bitmap.
struct Grabber {
    screen: HDC,
    mem: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: u32,
    h: u32,
}

/// The output size: the screen scaled to at most `max_height` lines, even
/// sizes (H.264 needs them).
fn scaled(sw: i32, sh: i32, max_height: u32) -> (u32, u32) {
    let (sw, sh) = (sw.max(2) as u64, sh.max(2) as u64);
    let h = sh.min(max_height.max(2) as u64);
    let w = (sw * h + sh / 2) / sh;
    ((w as u32) & !1, (h as u32) & !1)
}

impl Grabber {
    fn new(max_height: u32) -> Result<Self, String> {
        let (sw, sh) = screen_size();
        if sw <= 0 || sh <= 0 {
            return Err("Windows reports no screen.".into());
        }
        let (w, h) = scaled(sw, sh, max_height);
        unsafe {
            let screen = GetDC(None);
            if screen.is_invalid() {
                return Err("The screen can't be read.".into());
            }
            let mem = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    // Negative: top-down rows, as Media Foundation reads RGB32
                    // with a positive stride.
                    biHeight: -(h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bitmap =
                match CreateDIBSection(Some(mem), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                    Ok(b) if !bits.is_null() => b,
                    other => {
                        if let Ok(b) = other {
                            let _ = DeleteObject(b.into());
                        }
                        let _ = DeleteDC(mem);
                        ReleaseDC(None, screen);
                        return Err("No memory for the screen's picture.".into());
                    }
                };
            let old = SelectObject(mem, bitmap.into());
            SetStretchBltMode(mem, HALFTONE);
            let _ = SetBrushOrgEx(mem, 0, 0, None);
            Ok(Grabber {
                screen,
                mem,
                bitmap,
                old,
                bits: bits as *mut u8,
                w,
                h,
            })
        }
    }

    /// The screen as it is now, with the pointer.
    fn grab(&mut self) -> Result<&[u8], String> {
        let (sw, sh) = screen_size();
        let (w, h) = (self.w as i32, self.h as i32);
        unsafe {
            if !StretchBlt(
                self.mem,
                0,
                0,
                w,
                h,
                Some(self.screen),
                0,
                0,
                sw,
                sh,
                SRCCOPY,
            )
            .as_bool()
            {
                return Err(windows::core::Error::from_win32().to_string());
            }
            self.draw_pointer(sw, sh);
            let _ = GdiFlush();
            Ok(std::slice::from_raw_parts(
                self.bits,
                (self.w * self.h * 4) as usize,
            ))
        }
    }

    unsafe fn draw_pointer(&self, sw: i32, sh: i32) {
        let mut info = CURSORINFO {
            cbSize: std::mem::size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        if GetCursorInfo(&mut info).is_err()
            || info.flags.0 & CURSOR_SHOWING.0 == 0
            || info.hCursor.is_invalid()
        {
            return;
        }
        let icon = HICON(info.hCursor.0);
        let mut ii = ICONINFO::default();
        let (mut hx, mut hy) = (0, 0);
        if GetIconInfo(icon, &mut ii).is_ok() {
            hx = ii.xHotspot as i32;
            hy = ii.yHotspot as i32;
            if !ii.hbmMask.is_invalid() {
                let _ = DeleteObject(ii.hbmMask.into());
            }
            if !ii.hbmColor.is_invalid() {
                let _ = DeleteObject(ii.hbmColor.into());
            }
        }
        let (w, h) = (self.w as i32, self.h as i32);
        let size = (GetSystemMetrics(SM_CXCURSOR) * h / sh.max(1)).max(16);
        let x = (info.ptScreenPos.x - hx) * w / sw.max(1);
        let y = (info.ptScreenPos.y - hy) * h / sh.max(1);
        let _ = DrawIconEx(self.mem, x, y, icon, size, size, 0, None, DI_NORMAL);
    }
}

impl Drop for Grabber {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mem, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.mem);
            ReleaseDC(None, self.screen);
        }
    }
}

fn attributes(n: u32) -> Result<IMFAttributes, String> {
    let mut attrs: Option<IMFAttributes> = None;
    unsafe { MFCreateAttributes(&mut attrs, n) }.map_err(|e| e.to_string())?;
    attrs.ok_or_else(|| "no attributes".to_string())
}

fn pack(hi: u32, lo: u32) -> u64 {
    ((hi as u64) << 32) | lo as u64
}

/// A sink writer for an MPEG-4 file, whatever its name ends in.
fn mp4_writer(path: &Path) -> Result<IMFSinkWriter, String> {
    let attrs = attributes(2)?;
    unsafe {
        attrs
            .SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)
            .map_err(|e| e.to_string())?;
        attrs
            .SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)
            .map_err(|e| e.to_string())?;
        MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &attrs)
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The screen video as it is recorded: RGB32 frames in, H.264 out.
struct VideoWriter {
    sink: IMFSinkWriter,
    stream: u32,
    len: u32,
}

impl VideoWriter {
    fn create(enc: &Encoding, w: u32, h: u32) -> Result<Self, String> {
        let sink = mp4_writer(&enc.path)?;
        let fps_milli = (enc.fps * 1000.0).round() as u32;
        let set = |t: &IMFMediaType, input: bool| -> windows::core::Result<()> {
            unsafe {
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(
                    &MF_MT_SUBTYPE,
                    if input {
                        &MFVideoFormat_RGB32
                    } else {
                        &MFVideoFormat_H264
                    },
                )?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, pack(w, h))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, pack(fps_milli, 1000))?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
                if input {
                    t.SetUINT32(&MF_MT_DEFAULT_STRIDE, w * 4)?;
                } else {
                    // Used only where quality mode isn't offered: about
                    // what quality mode gave for a screen of text.
                    t.SetUINT32(&MF_MT_AVG_BITRATE, 1_000_000)?;
                    t.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
                }
                Ok(())
            }
        };
        unsafe {
            let out = MFCreateMediaType().map_err(|e| e.to_string())?;
            set(&out, false).map_err(|e| e.to_string())?;
            let stream = sink
                .AddStream(&out)
                .map_err(|e| format!("Windows has no H.264 encoder here: {e}"))?;
            let input = MFCreateMediaType().map_err(|e| e.to_string())?;
            set(&input, true).map_err(|e| e.to_string())?;
            // Constant quality, as the Mac's HEVC (0..1 there, 0..100 here),
            // and a key frame every `key_frame_s` seconds' worth of frames.
            let params = attributes(3)?;
            let _ = params.SetUINT32(
                &CODECAPI_AVEncCommonRateControlMode,
                eAVEncCommonRateControlMode_Quality.0 as u32,
            );
            let _ = params.SetUINT32(
                &CODECAPI_AVEncCommonQuality,
                (enc.quality * 100.0).round() as u32,
            );
            let _ = params.SetUINT32(
                &CODECAPI_AVEncMPVGOPSize,
                (enc.fps * enc.key_frame_s).round().max(1.0) as u32,
            );
            if let Err(e) = sink.SetInputMediaType(stream, &input, &params) {
                log::info!("Screen video: the encoder takes no quality setting ({e}); constant bit rate");
                sink.SetInputMediaType(stream, &input, None)
                    .map_err(|e| format!("The H.264 encoder refused the screen's format: {e}"))?;
            }
            sink.BeginWriting().map_err(|e| e.to_string())?;
            Ok(VideoWriter {
                sink,
                stream,
                len: w * h * 4,
            })
        }
    }

    fn write(&mut self, frame: &[u8], time: i64, duration: i64) -> Result<(), String> {
        unsafe {
            let sample = sample_of(frame, self.len)?;
            sample.SetSampleTime(time).map_err(|e| e.to_string())?;
            sample
                .SetSampleDuration(duration.max(1))
                .map_err(|e| e.to_string())?;
            self.sink
                .WriteSample(self.stream, &sample)
                .map_err(|e| e.to_string())
        }
    }

    fn finish(self) -> Result<(), String> {
        unsafe { self.sink.Finalize() }.map_err(|e| e.to_string())
    }
}

/// A sample holding a copy of `data`.
unsafe fn sample_of(data: &[u8], len: u32) -> Result<IMFSample, String> {
    let len = len.min(data.len() as u32);
    let buffer = MFCreateMemoryBuffer(len).map_err(|e| e.to_string())?;
    let mut ptr: *mut u8 = std::ptr::null_mut();
    buffer
        .Lock(&mut ptr, None, None)
        .map_err(|e| e.to_string())?;
    std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, len as usize);
    buffer.Unlock().map_err(|e| e.to_string())?;
    buffer.SetCurrentLength(len).map_err(|e| e.to_string())?;
    let sample = MFCreateSample().map_err(|e| e.to_string())?;
    sample.AddBuffer(&buffer).map_err(|e| e.to_string())?;
    Ok(sample)
}

struct Source {
    path: PathBuf,
    first_us: u64,
}

fn source(v: &serde_json::Value) -> Option<Source> {
    Some(Source {
        path: PathBuf::from(v["path"].as_str()?),
        first_us: v["first_us"].as_u64().unwrap_or(0),
    })
}

/// Renders the screen video with the sound into one `.mp4`. Blocks.
pub fn render(config: &serde_json::Value) -> Result<(), String> {
    let out = PathBuf::from(config["out"].as_str().ok_or("No output path.")?);
    let screen = source(&config["screen"]).ok_or("Nothing to render.")?;
    let audio: Vec<Source> = config["audio"]
        .as_array()
        .map(|a| a.iter().filter_map(source).collect())
        .unwrap_or_default();
    // The video starts with the screen's first frame; sound from before it
    // is cut (see the Mac's `render` in swift/video_capture.swift).
    let origin = if screen.first_us > 0 {
        screen.first_us
    } else {
        audio
            .iter()
            .map(|s| s.first_us)
            .filter(|&f| f > 0)
            .min()
            .unwrap_or(0)
    };
    let _mf = Mf::start()?;
    let _ = std::fs::remove_file(&out);
    let result = write_render(&screen, &audio, origin, &out);
    if result.is_err() {
        let _ = std::fs::remove_file(&out);
    }
    result
}

fn write_render(screen: &Source, audio: &[Source], origin: u64, out: &Path) -> Result<(), String> {
    let video = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    unsafe {
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(screen.path.as_os_str()), None)
            .map_err(|e| format!("The recorded video could not be read: {e}"))?;
        let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
        reader
            .SetStreamSelection(video, true)
            .map_err(|e| format!("The recorded video has no picture: {e}"))?;
        let native = reader
            .GetNativeMediaType(video, 0)
            .map_err(|e| format!("The recorded video could not be read: {e}"))?;
        let duration = duration_of(&reader).unwrap_or(0);
        // Where the screen's video sits on the render's clock (0 when the
        // origin is its first frame).
        let video_offset = screen.first_us.saturating_sub(origin) as i64 * 10;
        let end = video_offset + duration;

        let sink = mp4_writer(out)?;
        let vstream = sink.AddStream(&native).map_err(|e| e.to_string())?;
        sink.SetInputMediaType(vstream, &native, None)
            .map_err(|e| format!("The video could not be exported: {e}"))?;
        let mix = mix_tracks(audio, origin, end);
        let astream = match &mix {
            Some(_) => Some(add_audio(&sink)?),
            None => None,
        };
        sink.BeginWriting().map_err(|e| e.to_string())?;

        let mut audio_at = 0usize; // next track sample (16 kHz) to write
        let mut write_audio_until = |hns: i64| -> Result<(), String> {
            let (Some(mix), Some(stream)) = (&mix, astream) else {
                return Ok(());
            };
            let until = ((hns.max(0) as u128 * TRACK_RATE as u128) / HNS as u128) as usize;
            let until = until.min(mix.len());
            while audio_at < until {
                let n = (until - audio_at).min(TRACK_RATE as usize);
                let pcm = upsample(&mix[audio_at..audio_at + n], audio_at.checked_sub(1).map(|i| mix[i]));
                let sample = sample_of(&pcm, pcm.len() as u32)?;
                sample
                    .SetSampleTime(audio_at as i64 * HNS / TRACK_RATE as i64)
                    .map_err(|e| e.to_string())?;
                sample
                    .SetSampleDuration(n as i64 * HNS / TRACK_RATE as i64)
                    .map_err(|e| e.to_string())?;
                sink.WriteSample(stream, &sample).map_err(|e| e.to_string())?;
                audio_at += n;
            }
            Ok(())
        };

        let mut frames = 0u64;
        loop {
            let mut flags = 0u32;
            let mut time = 0i64;
            let mut sample: Option<IMFSample> = None;
            reader
                .ReadSample(
                    video,
                    0,
                    None,
                    Some(&mut flags as *mut u32),
                    Some(&mut time as *mut i64),
                    Some(&mut sample as *mut Option<IMFSample>),
                )
                .map_err(|e| format!("The recorded video could not be read: {e}"))?;
            if let Some(s) = sample {
                let at = time + video_offset;
                // Sound up to a second ahead of the picture, interleaved.
                write_audio_until(at + HNS)?;
                if video_offset != 0 {
                    s.SetSampleTime(at).map_err(|e| e.to_string())?;
                }
                sink.WriteSample(vstream, &s).map_err(|e| e.to_string())?;
                frames += 1;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        if frames == 0 {
            return Err("The recorded video holds no picture.".into());
        }
        write_audio_until(end)?;
        sink.Finalize()
            .map_err(|e| format!("The video could not be exported: {e}"))
    }
}

/// The recorded video's length, in 100 ns.
unsafe fn duration_of(reader: &IMFSourceReader) -> Option<i64> {
    let v = reader
        .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
        .ok()?;
    let inner = &v.Anonymous.Anonymous;
    (inner.vt == windows::Win32::System::Variant::VT_UI8).then(|| inner.Anonymous.uhVal as i64)
}

/// A mono AAC track, fed 16-bit PCM at 48 kHz.
unsafe fn add_audio(sink: &IMFSinkWriter) -> Result<u32, String> {
    let out = MFCreateMediaType().map_err(|e| e.to_string())?;
    let input = MFCreateMediaType().map_err(|e| e.to_string())?;
    let set = || -> windows::core::Result<()> {
        out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        out.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?;
        out.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, AAC_RATE)?;
        out.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 1)?;
        out.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, AAC_BYTES_PER_S)?;
        input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        input.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        input.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, AAC_RATE)?;
        input.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 1)?;
        input.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        input.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 2)?;
        input.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, AAC_RATE * 2)?;
        Ok(())
    };
    set().map_err(|e| e.to_string())?;
    let stream = sink
        .AddStream(&out)
        .map_err(|e| format!("Windows has no AAC encoder here: {e}"))?;
    sink.SetInputMediaType(stream, &input, None)
        .map_err(|e| format!("The AAC encoder refused the sound: {e}"))?;
    Ok(stream)
}

/// The tracks mixed into one, 16 kHz mono, from `origin` to `end` (100 ns
/// on the render's clock). None when no track has sound. A track that
/// can't be read is left out, as on the Mac.
fn mix_tracks(audio: &[Source], origin: u64, end: i64) -> Option<Vec<i16>> {
    let len = ((end.max(0) as u128 * TRACK_RATE as u128) / HNS as u128) as usize;
    let mut mix: Option<Vec<i16>> = None;
    for s in audio {
        let samples = match crate::audio_toolkit::decode_audio_file(&s.path) {
            Ok(x) if !x.is_empty() => x,
            Ok(_) => continue,
            Err(e) => {
                log::warn!("Screen video: {} left out: {e}", s.path.display());
                continue;
            }
        };
        let m = mix.get_or_insert_with(|| vec![0i16; len]);
        add_track(m, &samples, s.first_us, origin);
    }
    mix
}

/// Adds a track starting at `first_us` into `mix`, which starts at
/// `origin`: placed later when it started later, its start cut when it
/// started earlier.
fn add_track(mix: &mut [i16], samples: &[f32], first_us: u64, origin: u64) {
    let at = |us: u64| (us as u128 * TRACK_RATE as u128 / 1_000_000) as usize;
    let (skip, place) = if first_us == 0 || first_us >= origin {
        (0, at(first_us.saturating_sub(origin)))
    } else {
        (at(origin - first_us), 0)
    };
    for (m, &x) in mix
        .iter_mut()
        .skip(place)
        .zip(samples.iter().skip(skip))
    {
        let v = (x.clamp(-1.0, 1.0) * 32767.0) as i16;
        *m = m.saturating_add(v);
    }
}

/// 16 kHz to 48 kHz, linear, as little-endian bytes. `before` is the sample
/// ahead of this chunk, so chunks join without a click.
fn upsample(chunk: &[i16], before: Option<i16>) -> Vec<u8> {
    let mut out = Vec::with_capacity(chunk.len() * 6);
    let mut prev = before.unwrap_or(chunk.first().copied().unwrap_or(0)) as i32;
    for &x in chunk {
        let x = x as i32;
        for k in 1..=3 {
            let v = prev + (x - prev) * k / 3;
            out.extend_from_slice(&(v as i16).to_le_bytes());
        }
        prev = x;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_scales_to_even_sizes_at_most_max_height() {
        assert_eq!(scaled(3840, 2160, 1080), (1920, 1080));
        assert_eq!(scaled(1366, 768, 1080), (1366, 768));
        assert_eq!(scaled(2560, 1600, 1080), (1728, 1080));
        assert_eq!(scaled(1365, 767, 1080), (1364, 766));
    }

    #[test]
    fn tracks_line_up_with_the_first_frame() {
        let origin = 10_000_000; // the screen's first frame
        let mut mix = vec![0i16; 16_000];
        // The microphone started half a second before the screen: its first
        // half second is cut.
        let mut mic = vec![0.0f32; 16_000];
        mic[8_000] = 0.5;
        add_track(&mut mix, &mic, origin - 500_000, origin);
        assert_eq!(mix[0], 16_383);
        // The system sound started a quarter second after it: placed later.
        let mut system = vec![0.0f32; 16_000];
        system[0] = 0.25;
        add_track(&mut mix, &system, origin + 250_000, origin);
        assert_eq!(mix[4_000], 8_191);
        assert_eq!(mix.iter().filter(|&&v| v != 0).count(), 2);
    }

    #[test]
    fn loud_tracks_clip_instead_of_wrapping() {
        let mut mix = vec![30_000i16; 4];
        add_track(&mut mix, &[1.0; 4], 0, 0);
        assert!(mix.iter().all(|&v| v == i16::MAX));
    }

    #[test]
    fn upsampling_triples_and_joins_chunks() {
        let a = upsample(&[0, 300], None);
        let v: Vec<i16> = a
            .chunks(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        assert_eq!(v, vec![0, 0, 0, 100, 200, 300]);
        let b = upsample(&[600], Some(300));
        let w: Vec<i16> = b
            .chunks(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        assert_eq!(w, vec![400, 500, 600]);
    }
}
