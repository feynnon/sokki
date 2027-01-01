//! What the Swift side (`mobile/ios/App`) and the page say to each other on
//! an iPhone. On Android the page talks to `MainActivity.kt` through
//! `window.Sokki…` objects; on iOS `src/ios.ts` makes the same objects from
//! these two calls:
//!
//! - page → Swift: the command `ios_call` (a name, JSON in and out),
//! - Swift → page: the event "ios" (`sokki_ios_emit`), a state change.
//!
//! Swift registers its functions before Tauri starts (`main.swift`).

use std::ffi::{CStr, c_char};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use crate::speech::{self, Engine};

/// Answers a call from the page: JSON, or null for "nothing".
type Call = extern "C" fn(name: *const c_char, args: *const c_char) -> *mut c_char;

static CALL: OnceLock<Call> = OnceLock::new();
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();
static APP: Mutex<Option<AppHandle>> = Mutex::new(None);

/// The folder the app and its keyboard share (App Group): the pairing, this
/// phone's key and the speech model, so the keyboard finds them.
pub fn data_dir() -> Result<PathBuf, String> {
    DATA_DIR
        .get()
        .cloned()
        .ok_or_else(|| "Sokki's shared folder is missing.".into())
}

pub fn setup(app: &AppHandle) {
    *APP.lock().unwrap() = Some(app.clone());
}

fn call(name: &str, args: &Value) -> Value {
    let Some(f) = CALL.get() else {
        return Value::Null;
    };
    let (name, args) = (speech::c_string(name), speech::c_string(&args.to_string()));
    speech::take(f(name.as_ptr(), args.as_ptr()))
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null)
}

/// Not on the main thread: Swift may wait for it (a share sheet, a
/// permission question).
#[tauri::command]
pub async fn ios_call(name: String, args: Option<Value>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || call(&name, &args.unwrap_or(Value::Null)))
        .await
        .map_err(|e| e.to_string())
}

/// The page asks for these at once, before it can wait for an answer.
pub fn init_script() -> String {
    let state = call("state", &Value::Null).to_string();
    // JSON is JavaScript, except for these two characters in old engines.
    let state = state
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    format!("window.__sokkiIos = {state};")
}

/// A link that opened the app: a pairing link opens the scan page (`App.tsx`).
pub fn opened(urls: &[tauri::Url]) {
    for url in urls {
        call("opened", &serde_json::json!({ "url": url.as_str() }));
    }
}

/// `main.swift` ends here: Tauri's `mobile_entry_point`, except that it leaves
/// stderr alone when Xcode or a UI test started the app. Those make iOS copy
/// the log to stderr, and Tauri copies stderr to the log: the two feed each
/// other until the pipe is full and the main thread hangs in a write.
#[unsafe(no_mangle)]
pub extern "C" fn start_app() {
    if std::env::var_os("OS_ACTIVITY_DT_MODE").is_none() {
        tauri::log_stdout();
    }
    // A panic must not unwind into Swift.
    if std::panic::catch_unwind(crate::run).is_err() {
        std::process::abort();
    }
}

/// # Safety
/// `data_dir` is a C string; the functions stay valid for good.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_ios_register(data_dir: *const c_char, engine: Engine, call: Call) {
    speech::register(engine);
    let _ = CALL.set(call);
    if !data_dir.is_null() {
        let dir = unsafe { CStr::from_ptr(data_dir) }
            .to_string_lossy()
            .into_owned();
        let _ = DATA_DIR.set(PathBuf::from(dir));
    }
}

/// Sends the page the event "ios" with this JSON.
///
/// # Safety
/// `json` is a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_ios_emit(json: *const c_char) {
    let json = unsafe { CStr::from_ptr(json) }.to_string_lossy();
    let app = APP.lock().unwrap().clone();
    if let (Some(app), Ok(v)) = (app, serde_json::from_str::<Value>(&json)) {
        let _ = app.emit("ios", v);
    }
}

/// Microphone audio for the Dictate tab (16 kHz mono).
///
/// # Safety
/// `pcm` points to `count` samples.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_ios_dictation_push(pcm: *const i16, count: usize) {
    let app = APP.lock().unwrap().clone();
    let Some(app) = app else { return };
    let pcm = unsafe { std::slice::from_raw_parts(pcm, count) };
    let samples = pcm.iter().map(|&v| v as f32 / 32768.0).collect();
    let _ = crate::dictation::push(&app.state::<crate::dictation::Dictation>(), samples);
}

/// "Note ready" in the background: asks the Mac about each of these meetings
/// (a JSON list of ids) and answers a JSON list, as `NoteCheck.kt` does. Takes
/// at most 25 s (iOS gives a background refresh 30). The caller frees it.
///
/// # Safety
/// `ids` is a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sokki_ios_note_status(ids: *const c_char) -> *mut c_char {
    let ids = unsafe { CStr::from_ptr(ids) }
        .to_string_lossy()
        .into_owned();
    let answer = data_dir()
        .ok()
        .and_then(|dir| crate::note_check::check(&dir, &ids, std::time::Duration::from_secs(25)));
    unsafe extern "C" {
        fn strdup(s: *const c_char) -> *mut c_char;
    }
    match answer {
        // SAFETY: a C string; `strdup` copies it for the caller.
        Some(a) => unsafe { strdup(speech::c_string(&a).as_ptr()) },
        None => std::ptr::null_mut(),
    }
}
