//! One dictation through the C functions the keyboard calls, with a made-up
//! speech engine in place of Core ML (no Mac paired: the phone reads it).

use std::ffi::{CStr, CString, c_char, c_void};
use std::time::{Duration, Instant};

use super::*;

unsafe extern "C" {
    fn strdup(s: *const c_char) -> *mut c_char;
}
extern "C" fn load(_: *const c_char) -> *mut c_char {
    std::ptr::null_mut()
}
/// "s" per half second of sound.
extern "C" fn run(samples: *const f32, count: usize) -> *mut c_char {
    let loud = unsafe { std::slice::from_raw_parts(samples, count) }
        .iter()
        .filter(|s| s.abs() > 0.01)
        .count();
    let text = CString::new("s".repeat(loud / 8_000)).unwrap();
    unsafe { strdup(text.as_ptr()) }
}
extern "C" fn download(_: *const c_char, _: Progress, _: *mut c_void) -> *mut c_char {
    std::ptr::null_mut()
}
extern "C" fn log(_: *const c_char) {}

fn poll() -> Option<String> {
    let p = sokki_voice_poll();
    if p.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_string();
    unsafe { sokki_free(p) };
    Some(s)
}

#[test]
fn dictates_on_the_phone_without_a_mac() {
    sokki_keyboard_register(Engine {
        load,
        run,
        download,
        log,
    });
    let folder = std::env::temp_dir().join(format!("sokki-voice-{}/models/m", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let model = CString::new(folder.to_str().unwrap()).unwrap();
    unsafe { sokki_voice_start(model.as_ptr()) };
    // A quiet room, then a voice: constant sound from the start counts as noise.
    let quiet = vec![20i16; 3_200];
    let voice: Vec<i16> = (0..3_200)
        .map(|i| if i % 2 == 0 { 9_000 } else { -9_000 })
        .collect();
    for block in std::iter::repeat_n(&quiet, 5).chain(std::iter::repeat_n(&voice, 15)) {
        unsafe { sokki_voice_push(block.as_ptr(), block.len()) };
        std::thread::sleep(Duration::from_millis(10));
    }
    sokki_voice_stop();
    let (mut last, mut live, since) = (String::new(), false, Instant::now());
    loop {
        assert!(since.elapsed() < Duration::from_secs(10), "no answer");
        match poll() {
            Some(m) if m == "done" => break,
            Some(m) => {
                live |= m.starts_with("parts:");
                last = m;
            }
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    assert!(live, "no text while speaking");
    assert_eq!(last, "final:ssssss");
}
