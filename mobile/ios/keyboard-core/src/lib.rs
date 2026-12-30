//! The iOS keyboard's Rust part, as a C library for the keyboard extension
//! (`mobile/ios/Keyboard`, header `mobile/ios/Shared/SokkiCore.h`).
//!
//! The extension can't link the app's library: that brings Tauri and the web
//! view's window, which an extension may not use. So this crate compiles the
//! same files the Android keyboard uses (`keyboard_voice.rs`, `pieces.rs`)
//! with the iPhone's speech engine (`speech.rs`), and adds the typo fixer.

use std::ffi::{CStr, CString, c_char};

extern crate self as transcribe_cpp;
pub use speech::*;

mod dictation;
#[path = "../../../src-tauri/src/keyboard_voice.rs"]
mod keyboard_voice;
#[path = "../../../src-tauri/src/pieces.rs"]
mod pieces;
mod spacing;
#[path = "../../../src-tauri/src/speech.rs"]
mod speech;
#[cfg(test)]
mod tests;
mod typing;

/// SAFETY: null or a C string.
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// For Swift; freed with [`sokki_free`].
fn give(s: Option<String>) -> *mut c_char {
    s.and_then(|s| CString::new(s).ok())
        .map_or(std::ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// A string one of these functions returned, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_free(p: *mut c_char) {
    if !p.is_null() {
        drop(unsafe { CString::from_raw(p) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sokki_keyboard_register(engine: Engine) {
    speech::register(engine);
}

/// The keyboard opened: load the model. Blocks (seconds at the first time).
///
/// # Safety
/// `model` is a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_voice_warm_up(model: *const c_char) {
    keyboard_voice::warm_up(&unsafe { text(model) });
}

/// The keyboard opened: open the link to the Mac in the background.
///
/// # Safety
/// `model` is a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_voice_link_up(model: *const c_char) {
    keyboard_voice::link_up(&unsafe { text(model) });
}

/// Starts a dictation; audio follows with [`sokki_voice_push`].
///
/// # Safety
/// `model` is a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_voice_start(model: *const c_char) {
    keyboard_voice::start(unsafe { text(model) });
}

/// # Safety
/// `pcm` points to `count` samples (16 kHz mono).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_voice_push(pcm: *const i16, count: usize) {
    if count > 0 {
        keyboard_voice::push(unsafe { std::slice::from_raw_parts(pcm, count) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sokki_voice_stop() {
    keyboard_voice::stop();
}

/// The next message ("live:…", "parts:…", "draft:…", "final:…", "done",
/// "error:…"; see `keyboard_voice.rs`), or null. Without the NUL that starts
/// it there: a C string would end at it.
#[unsafe(no_mangle)]
pub extern "C" fn sokki_voice_poll() -> *mut c_char {
    give(keyboard_voice::poll().map(|m| m.trim_start_matches('\0').to_string()))
}

/// Loads the typo fixer from the keyboard's word tables; `rows`: the letter
/// keys, rows separated by a space. False when a file is missing.
///
/// # Safety
/// C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_typing_load(folder: *const c_char, rows: *const c_char) -> bool {
    let (folder, rows) = unsafe { (text(folder), text(rows)) };
    match typing::load(folder.as_ref(), &rows) {
        Ok(()) => true,
        Err(e) => {
            speech::log(&format!("typo fixer: {e}"));
            false
        }
    }
}

/// A word just ended: `before` is the text up to the cursor, as far as iOS
/// knows it, without the character that ended it; `run` is what was typed
/// here key by key. Returns `<typed>\u{1}<fixed>`: replace the one at the end
/// with the other; null to leave it.
///
/// # Safety
/// C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_typing_fix(
    before: *const c_char,
    run: *const c_char,
    kept: *const c_char,
) -> *mut c_char {
    let (before, run, kept) = unsafe { (text(before), text(run), text(kept)) };
    give(typing::fix_typed(&before, &run, &kept).map(|(t, f)| format!("{t}\u{1}{f}")))
}

/// Words to offer for the one being typed (arguments as above):
/// `<typed>\u{1}<word>\u{1}<word>…`, at most three; null for none.
///
/// # Safety
/// C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_typing_suggest(
    before: *const c_char,
    run: *const c_char,
    kept: *const c_char,
) -> *mut c_char {
    let (before, run, kept) = unsafe { (text(before), text(run), text(kept)) };
    give(typing::suggest(&before, &run, &kept).map(|w| w.join("\u{1}")))
}
