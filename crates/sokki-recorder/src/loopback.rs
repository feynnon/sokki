//! What the computer plays, recorded (Windows): the call side of a meeting.
//!
//! WASAPI loopback of the default output (cpal opens an input stream on a
//! render device with `AUDCLNT_STREAMFLAGS_LOOPBACK`). Everything the
//! computer plays goes in, as on Linux (ARCHITECTURE.md, "Everything the
//! computer plays"): the call app's own stream changes when a browser
//! replaces it mid-call, the default output's mix never goes away.
//!
//! Loopback delivers nothing while nothing plays, so a recording would lose
//! time during every pause. A second stream plays silence into the same
//! output for as long as the capture runs, which keeps packets (zeros)
//! coming; OBS does the same for its output capture. The person hears
//! nothing of it.
//!
//! Audio reaches the callback as mono `f32` at one fixed rate: the first
//! stream's, so a rebuilt capture on another device (a headset at 44.1 kHz
//! after speakers at 48 kHz) is resampled to it and the file keeps one rate.

use std::sync::Arc;

use crate::linear::Linear;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::core::{Interface, PWSTR};

/// Gets the recorded audio on the audio thread: mono samples and their
/// rate (the same for the whole capture, [`Loopback::rate`]). Must not block.
pub type OnSamples = Arc<dyn Fn(&[f32], u32) + Send + Sync>;

/// A running capture of what the default output plays.
///
/// The streams live on a thread of their own, from opening to closing.
/// The caller can be the window's thread answering another program
/// (`sokki --start-meeting` reaches the running app as a window message),
/// where COM can't call out to Windows' audio service: every start there
/// failed with "Catastrophic failure" (E_UNEXPECTED) on the GitHub runner,
/// three tries out of three, on 2026-12-10, while the same start from the
/// call detection's thread worked. A thread of its own is never inside
/// such a call.
pub struct Loopback {
    stop: Option<std::sync::mpsc::Sender<()>>,
    owner: Option<std::thread::JoinHandle<()>>,
    rate: u32,
    device: String,
}

/// The open streams; dropped on the owner thread.
struct Streams {
    capture: cpal::Stream,
    /// Keeps loopback packets coming while nothing else plays.
    _silence: Option<cpal::Stream>,
}

impl Drop for Streams {
    fn drop(&mut self) {
        let _ = self.capture.pause();
    }
}

impl Loopback {
    /// Starts capturing the current default output. `rate` fixes the rate
    /// the callback gets (resampled when the device runs at another);
    /// `None` takes the device's own.
    ///
    /// A failed start is tried twice more, after 0.25 s and 0.75 s, in case
    /// the audio service refuses a device for a moment while another
    /// program lets go of it.
    pub fn start(rate: Option<u32>, on_samples: OnSamples) -> Result<Self, String> {
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        let owner = std::thread::Builder::new()
            .name("sokki-loopback".into())
            .spawn(move || {
                let streams = match Self::start_tries(rate, on_samples) {
                    Ok((streams, rate, device)) => {
                        let _ = started_tx.send(Ok((rate, device)));
                        streams
                    }
                    Err(e) => {
                        let _ = started_tx.send(Err(e));
                        return;
                    }
                };
                // Runs until `stop` is sent or the Loopback is dropped.
                let _ = stop_rx.recv();
                drop(streams);
            })
            .map_err(|e| format!("loopback thread did not start: {e}"))?;
        match started_rx.recv() {
            Ok(Ok((rate, device))) => Ok(Self {
                stop: Some(stop_tx),
                owner: Some(owner),
                rate,
                device,
            }),
            Ok(Err(e)) => {
                let _ = owner.join();
                Err(e)
            }
            Err(_) => {
                let _ = owner.join();
                Err("loopback thread ended without starting".into())
            }
        }
    }

    fn start_tries(
        rate: Option<u32>,
        on_samples: OnSamples,
    ) -> Result<(Streams, u32, String), String> {
        let mut last = String::new();
        for (attempt, wait_ms) in [0u64, 250, 750].into_iter().enumerate() {
            if wait_ms > 0 {
                std::thread::sleep(std::time::Duration::from_millis(wait_ms));
            }
            match Self::start_once(rate, Arc::clone(&on_samples)) {
                Ok(started) => {
                    if attempt > 0 {
                        log::info!("Loopback started on try {}", attempt + 1);
                    }
                    return Ok(started);
                }
                Err(e) => {
                    log::warn!("Loopback: try {} failed: {e}", attempt + 1);
                    last = e;
                }
            }
        }
        Err(last)
    }

    fn start_once(
        rate: Option<u32>,
        on_samples: OnSamples,
    ) -> Result<(Streams, u32, String), String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or("Windows has no default output")?;
        let name = device
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|_| "unknown output".into());
        let supported = device
            .default_output_config()
            .map_err(|e| format!("{name}: no output format: {e}"))?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.config();
        let device_rate = config.sample_rate;
        let rate = rate.unwrap_or(device_rate);
        let channels = usize::from(config.channels.max(1));

        let capture = match format {
            SampleFormat::F32 => capture_stream::<f32>(&device, &config, channels, device_rate, rate, on_samples),
            SampleFormat::I16 => capture_stream::<i16>(&device, &config, channels, device_rate, rate, on_samples),
            SampleFormat::I32 => capture_stream::<i32>(&device, &config, channels, device_rate, rate, on_samples),
            other => return Err(format!("{name}: sample format {other:?} not supported")),
        }
        .map_err(|e| format!("{name}: loopback failed: {e}"))?;
        capture
            .play()
            .map_err(|e| format!("{name}: loopback did not start: {e}"))?;

        // Silence on the same output. Without it the capture still works,
        // only pauses drop out; so a failure here is logged, not fatal.
        let silence = match silence_stream(&device, &config) {
            Ok(stream) => match stream.play() {
                Ok(()) => Some(stream),
                Err(e) => {
                    log::warn!("Loopback: silence stream did not start on {name}: {e}");
                    None
                }
            },
            Err(e) => {
                log::warn!("Loopback: no silence stream on {name}: {e}");
                None
            }
        };
        log::info!(
            "Loopback started on {name}: {device_rate} Hz, {channels} ch, {format:?}, delivering {rate} Hz mono"
        );
        let streams = Streams {
            capture,
            _silence: silence,
        };
        Ok((streams, rate, name))
    }

    /// The rate the callback's samples have.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// The output this capture records.
    pub fn device(&self) -> &str {
        &self.device
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        // Ends the owner thread, which closes the streams, and waits for it:
        // a rebuild opens the next capture only after this one is gone.
        drop(self.stop.take());
        if let Some(owner) = self.owner.take() {
            let _ = owner.join();
        }
    }
}

fn capture_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    device_rate: u32,
    rate: u32,
    on_samples: OnSamples,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    let mut mono: Vec<f32> = Vec::with_capacity(4096);
    let mut out: Vec<f32> = Vec::with_capacity(4096);
    let mut resampler = (device_rate != rate).then(|| Linear::new(device_rate, rate));
    device.build_input_stream::<T, _, _>(
        *config,
        move |data: &[T], _| {
            mono.clear();
            for frame in data.chunks_exact(channels) {
                let sum: f32 = frame.iter().map(|&s| s.to_sample::<f32>()).sum();
                mono.push(sum / channels as f32);
            }
            match resampler.as_mut() {
                Some(r) => {
                    out.clear();
                    r.run(&mono, &mut out);
                    on_samples(&out, rate);
                }
                None => on_samples(&mono, rate),
            }
        },
        |e| log::warn!("Loopback stream error: {e}"),
        None,
    )
}

fn silence_stream(device: &cpal::Device, config: &StreamConfig) -> Result<cpal::Stream, cpal::Error> {
    // cpal's WASAPI output converts formats itself (AUTOCONVERTPCM), so f32
    // at the mix format's rate and channels works on every device.
    device.build_output_stream::<f32, _, _>(
        *config,
        |data: &mut [f32], _| data.fill(0.0),
        |e| log::debug!("Loopback silence stream error: {e}"),
        None,
    )
}

/// COM for the calling thread, for as long as it lives.
struct Com(bool);

impl Com {
    fn init() -> Self {
        // SAFETY: plain COM initialization; S_FALSE (already initialized) also
        // needs its CoUninitialize, RPC_E_CHANGED_MODE does not.
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: balanced with the successful CoInitializeEx above.
            unsafe { CoUninitialize() };
        }
    }
}

/// The default output's id (a stable number for comparing) and name, `None`
/// when there is none.
pub fn default_output() -> Option<(u32, String)> {
    let device = cpal::default_host().default_output_device()?;
    let id = device.id().ok()?.to_string();
    let name = device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| id.clone());
    Some((fnv1a(&id).max(1), name))
}

/// The default output's volume (0 to 1) and whether it is muted, `None`
/// when Windows can't say. Logged when the capture hears only zeros while
/// an app plays: loopback records the mix after the output's own volume
/// when the device has none in hardware.
pub fn output_volume() -> Option<(f32, bool)> {
    let _com = Com::init();
    // SAFETY: COM calls on this thread, after initialization; every
    // interface is released when its wrapper drops.
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let level = volume.GetMasterVolumeLevelScalar().ok()?;
        let muted = volume.GetMute().ok()?.as_bool();
        Some((level, muted))
    }
}

fn fnv1a(text: &str) -> u32 {
    text.bytes()
        .fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// The other programs playing audio on the default output now (their exe
/// names without ".exe"), `None` when Windows can't say. Sokki itself and
/// the system sounds are left out.
pub fn others_playing() -> Option<Vec<String>> {
    let _com = Com::init();
    // SAFETY: COM calls on this thread, after initialization; every
    // interface is released when its wrapper drops.
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).ok()?;
        let sessions = manager.GetSessionEnumerator().ok()?;
        let count = sessions.GetCount().ok()?;
        let own = GetCurrentProcessId();
        let mut names = Vec::new();
        for i in 0..count {
            let Ok(control) = sessions.GetSession(i) else { continue };
            let Ok(control) = control.cast::<IAudioSessionControl2>() else { continue };
            if control.GetState().ok() != Some(AudioSessionStateActive) {
                continue;
            }
            if control.IsSystemSoundsSession() == S_OK {
                continue;
            }
            let Ok(pid) = control.GetProcessId() else { continue };
            if pid == 0 || pid == own {
                continue;
            }
            if let Some(name) = process_name(pid) {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        Some(names)
    }
}

/// A process's exe name without ".exe" ("Teams", "chrome").
pub fn process_name(pid: u32) -> Option<String> {
    // SAFETY: the handle is closed before returning; the buffer outlives the call.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buffer[..len as usize]);
        let file = path.rsplit(['\\', '/']).next()?.to_string();
        Some(
            file.strip_suffix(".exe")
                .or_else(|| file.strip_suffix(".EXE"))
                .unwrap_or(&file)
                .to_string(),
        )
    }
}
