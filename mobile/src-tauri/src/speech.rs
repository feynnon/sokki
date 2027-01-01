//! Parakeet on an iPhone. Android runs the model with transcribe.cpp on the
//! CPU; on iOS the same model runs on the Neural Engine through Core ML
//! (FluidAudio, in Swift: `mobile/ios/SokkiSpeech`). Core ML's weights are
//! file-backed, so they fit next to a keyboard's memory limit, and iOS allows
//! the Neural Engine where it forbids the GPU.
//!
//! This module has the part of the `transcribe_cpp` API that `dictation.rs`,
//! `pieces.rs` and `keyboard_voice.rs` use, so they stay the same on both
//! phones: each iOS crate names itself `transcribe_cpp` (`extern crate self`).
//! Swift hands its functions over once at the start (`register`), rather than
//! Rust importing them: an import would leave undefined symbols in the
//! `cdylib` Cargo also builds.

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::Path;
use std::sync::OnceLock;

/// Called with the bytes so far and in all (0: not known yet).
pub type Progress = extern "C" fn(context: *mut c_void, done: u64, total: u64);

/// Swift's functions. Strings they return are made with `strdup` and freed
/// here. All of them block until they are done.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Engine {
    /// Loads the model in a folder; null, or what went wrong.
    pub load: extern "C" fn(folder: *const c_char) -> *mut c_char,
    /// Reads 16 kHz mono audio; null when it can't.
    pub run: extern "C" fn(samples: *const f32, count: usize) -> *mut c_char,
    /// Downloads the model into a folder; null, or what went wrong.
    pub download: extern "C" fn(
        folder: *const c_char,
        progress: Progress,
        context: *mut c_void,
    ) -> *mut c_char,
    pub log: extern "C" fn(message: *const c_char),
}

static ENGINE: OnceLock<Engine> = OnceLock::new();

pub fn register(engine: Engine) {
    let _ = ENGINE.set(engine);
}

unsafe extern "C" {
    fn free(p: *mut c_void);
}

/// Takes over a string from Swift.
pub(crate) fn take(p: *mut c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: not null, and Swift made it with `strdup` for us.
    unsafe {
        let s = CStr::from_ptr(p).to_string_lossy().into_owned();
        free(p.cast());
        Some(s)
    }
}

/// A C string; a NUL in the middle can't happen in paths and messages, and
/// would only cut them short.
pub fn c_string(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

fn engine() -> Result<&'static Engine, String> {
    ENGINE
        .get()
        .ok_or_else(|| "Sokki's speech engine is missing.".into())
}

/// Lengths and timings only: what people say stays out of the log.
pub fn log(message: &str) {
    if let Some(e) = ENGINE.get() {
        (e.log)(c_string(message).as_ptr());
    }
}

#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
pub fn download(folder: &Path, mut progress: impl FnMut(u64, u64)) -> Result<(), String> {
    extern "C" fn call<F: FnMut(u64, u64)>(context: *mut c_void, done: u64, total: u64) {
        // SAFETY: `context` is the closure below; Swift calls one at a time
        // and never after `download` returned.
        unsafe { (*context.cast::<F>())(done, total) }
    }
    fn of<F: FnMut(u64, u64)>(_: &F) -> Progress {
        call::<F>
    }
    let folder = c_string(&folder.to_string_lossy());
    let f = of(&progress);
    let failed = (engine()?.download)(folder.as_ptr(), f, (&raw mut progress).cast());
    take(failed).map_or(Ok(()), Err)
}

#[derive(Default)]
pub struct ModelOptions {
    _none: (),
}
#[derive(Default)]
pub struct RunOptions {
    _none: (),
}
#[derive(Default)]
pub struct SessionOptions {
    /// Core ML decides by itself.
    pub n_threads: i32,
}
/// The model is loaded once per process, in Swift.
pub struct Model;
pub struct Session;
pub struct Transcript {
    pub text: String,
}

pub fn init_backends_default() -> Result<(), String> {
    Ok(())
}

impl Model {
    pub fn load_with(path: &Path, _: &ModelOptions) -> Result<Model, String> {
        let folder = c_string(&path.to_string_lossy());
        take((engine()?.load)(folder.as_ptr())).map_or(Ok(Model), Err)
    }

    pub fn session_with(&self, _: &SessionOptions) -> Result<Session, String> {
        Ok(Session)
    }
}

impl Session {
    pub fn run(&mut self, audio: &[f32], _: &RunOptions) -> Result<Transcript, String> {
        take((engine()?.run)(audio.as_ptr(), audio.len()))
            .map(|text| Transcript { text })
            .ok_or_else(|| "The speech model couldn't read this.".into())
    }
}
