//! Readiness: what keeps Sokki from working, as the app itself sees it.
//! `sokki doctor` asks for it over the local socket
//! (`sokki_api::Request::Readiness`), so the permissions it reports are
//! Sokki.app's own, never those of the terminal that runs the command.
//! Every few seconds the states are checked again; at start and whenever
//! the list of problems changes, it is written to `<app data>/readiness.json`
//! (format: `sokki_api::Readiness`).
//!
//! The file lists problems only, as codes (`sokki_api::problem`): no text,
//! transcripts, names or keys. The feedback button may attach it, and an
//! agent that sets Sokki up for someone reads it. Idea taken from Freefall's
//! `readiness.json` and `freefall doctor` (github.com/walidboulanouar/freefall,
//! MIT, README "Install with an AI agent"); no code from it.
//!
//! Each problem's fix is the one-click fix the app already has
//! (`crate::fix`), run by `sokki doctor --fix CODE` ([`fix`]).
//!
//! Test mode (`crate::test_mic`): a file `test-readiness` in the app data
//! folder adds made-up problems (codes, one per line or comma-separated),
//! read on every check, so a test can change the state and watch the file
//! follow (`scripts/test-doctor.sh`). Fixes only log what they would do.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sokki_api::{problem, Problem, Readiness};
use tauri::{AppHandle, Manager};

use crate::managers::model::ModelManager;
use crate::settings::{self, AppSettings, KeyboardImplementation};

/// How often the cheap states are checked (permissions, models, disk).
const TICK: Duration = Duration::from_secs(2);
/// How long after start the first check waits.
const SETTLE: Duration = Duration::from_secs(3);
/// How often the language model is checked again (it may ask a CLI).
const LLM_EVERY: Duration = Duration::from_secs(300);
/// Less free space than this, and a long meeting or a model download may
/// not fit (a model is 0.5–5 GB; an hour of meeting audio about 0.2 GB).
/// Robin asked for this check (25 Dec 2026, the doctor's brief: "enough
/// free disk space"); only a warning, and `statvfs` leaves APFS's
/// purgeable space out, so it may warn a little early.
const DISK_LOW_BYTES: u64 = 5_000_000_000;

#[derive(Default)]
struct Cache {
    /// The language model's state and the settings it was checked with.
    llm: Option<(String, Instant, Option<String>)>,
    last: Option<Readiness>,
    /// The [`SEQ`] of the check `last` came from.
    seq: u64,
}

static CACHE: Mutex<Cache> = Mutex::new(Cache {
    llm: None,
    last: None,
    seq: 0,
});
static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn cache() -> std::sync::MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn file(app: &AppHandle) -> Option<PathBuf> {
    data_dir(app).map(|d| d.join("readiness.json"))
}

fn data_dir(app: &AppHandle) -> Option<PathBuf> {
    crate::portable::data_dir()
        .cloned()
        .or_else(|| app.path().app_data_dir().ok())
}

/// Checks soon after start, writes the file, then keeps checking in the
/// background.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("readiness".into())
        .spawn(move || {
            // The shortcuts and models come up in the first seconds; a check
            // before that would write problems that aren't there.
            std::thread::sleep(SETTLE);
            loop {
                refresh(&app);
                std::thread::sleep(TICK);
            }
        });
    if let Err(e) = spawned {
        log::error!("Readiness: could not start its check: {e}");
    }
}

/// The current problems, all checked now (the doctor asks: someone may
/// have just signed in or pasted a key).
pub fn current(app: &AppHandle) -> Readiness {
    cache().llm = None;
    refresh(app)
}

/// Checks every state; writes the file when the problems changed (its
/// `checked_at` is then when that was; the socket's answer has now).
fn refresh(app: &AppHandle) -> Readiness {
    // A check that started before a newer one finished never writes over it.
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    let problems = check(app);
    let mut c = cache();
    if seq < c.seq {
        if let Some(last) = c.last.as_ref() {
            return last.clone();
        }
    }
    c.seq = seq;
    let changed = c.last.as_ref().map(|r| &r.problems) != Some(&problems);
    if !changed {
        if let Some(last) = c.last.as_mut() {
            last.checked_at = now();
            return last.clone();
        }
    }
    let r = Readiness {
        v: 1,
        version: app.package_info().version.to_string(),
        checked_at: now(),
        problems,
    };
    let codes: Vec<&str> = r.problems.iter().map(|p| p.code.as_str()).collect();
    if codes.is_empty() {
        log::info!("Readiness: ready");
    } else {
        log::info!("Readiness: {}", codes.join(", "));
    }
    if let Some(path) = file(app) {
        if let Err(e) = write(&path, &r) {
            log::warn!("Readiness: can't write {}: {e}", path.display());
        }
    }
    c.last = Some(r.clone());
    r
}

fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// Written whole to a temporary file and moved, so a reader never sees half.
fn write(path: &std::path::Path, r: &Readiness) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(r).map_err(std::io::Error::other)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text + "\n")?;
    std::fs::rename(&tmp, path)
}

fn problem(code: &str, level: &str) -> Problem {
    Problem {
        code: code.to_string(),
        level: level.to_string(),
        fix: Some(sokki_api::fix_command(code)),
        free_bytes: None,
        newest: None,
        state: None,
    }
}

fn check(app: &AppHandle) -> Vec<Problem> {
    let s = settings::get_settings(app);
    let mut out = Vec::new();
    microphone(&mut out);
    #[cfg(target_os = "macos")]
    {
        if !crate::accessibility::trusted() {
            out.push(problem(problem::ACCESSIBILITY, "error"));
        }
        #[cfg(meetings)]
        if !crate::video::screen_allowed() {
            // Only "Meeting with screen" needs it; everything else works.
            out.push(problem(problem::SCREEN_RECORDING, "warning"));
        }
    }
    speech_model(app, &s, &mut out);
    summary_model(&s, &mut out);
    // Without Accessibility the Mac's shortcut can't work: one problem, one fix.
    let accessibility = out.iter().any(|p| p.code == problem::ACCESSIBILITY);
    if !accessibility && shortcut_missing(app, &s) {
        out.push(problem(problem::SHORTCUT, "error"));
    }
    if let Some(free) = data_dir(app).and_then(|d| free_bytes(&d)) {
        if free < DISK_LOW_BYTES {
            let mut p = problem(problem::DISK_LOW, "warning");
            // Whole GB, so the file changes with the state, not with
            // every byte written.
            p.free_bytes = Some(free / 1_000_000_000 * 1_000_000_000);
            out.push(p);
        }
    }
    if let Some(v) = crate::auto_update::ready_version() {
        let mut p = problem(problem::UPDATE_AVAILABLE, "warning");
        p.newest = Some(v);
        out.push(p);
    }
    if crate::test_mic::active() {
        for code in made_up(app) {
            if !out.iter().any(|p| p.code == code) {
                out.push(problem(&code, "error"));
            }
        }
    }
    out
}

/// Test mode: the codes in `<app data>/test-readiness`.
fn made_up(app: &AppHandle) -> Vec<String> {
    let Some(path) = data_dir(app).map(|d| d.join("test-readiness")) else {
        return Vec::new();
    };
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .split([',', '\n'])
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(String::from)
        .collect()
}

fn microphone(out: &mut Vec<Problem>) {
    use sokki_recorder::Permission;
    match sokki_recorder::permission_status() {
        Permission::Denied => out.push(problem(problem::MICROPHONE, "error")),
        // Windows never asks a desktop app; "not asked" is a macOS state.
        Permission::NotDetermined if cfg!(target_os = "macos") => {
            out.push(problem(problem::MICROPHONE_NOT_ASKED, "error"))
        }
        _ => {}
    }
}

fn speech_model(app: &AppHandle, s: &AppSettings, out: &mut Vec<Problem>) {
    let Some(models) = app.try_state::<Arc<ModelManager>>() else {
        return;
    };
    let info = (!s.selected_model.is_empty())
        .then(|| models.get_model_info(&s.selected_model))
        .flatten()
        .map(|m| (m.is_downloaded, m.is_downloading));
    if let Some((code, level)) = speech_problem(info) {
        out.push(problem(code, level));
    }
}

/// The chosen model's (downloaded, downloading), or None when none is
/// chosen or it isn't in the catalog.
fn speech_problem(model: Option<(bool, bool)>) -> Option<(&'static str, &'static str)> {
    match model {
        Some((true, _)) => None,
        // Nothing can be transcribed until it is there.
        Some((false, true)) => Some((problem::SPEECH_MODEL_DOWNLOADING, "error")),
        _ => Some((problem::SPEECH_MODEL, "error")),
    }
}

/// Meeting summaries are on and their language model can't be used. The
/// check may ask a CLI whether it is signed in, so it runs again only
/// every [`LLM_EVERY`] or when the model settings change.
#[cfg(meetings)]
fn summary_model(s: &AppSettings, out: &mut Vec<Problem>) {
    let m = &s.meetings;
    let key = format!(
        "{}|{}|{}|{}|{}",
        m.summary_enabled,
        m.llm_provider,
        m.llm_model,
        m.cli_path,
        // Whether a key is set, not the key: typing one in changes this.
        s.post_process_api_keys
            .values()
            .filter(|v| !v.trim().is_empty())
            .count()
    );
    let cached = {
        let c = cache();
        c.llm
            .as_ref()
            .filter(|(k, at, _)| *k == key && at.elapsed() < LLM_EVERY)
            .map(|(_, _, state)| state.clone())
    };
    let state = match cached {
        Some(state) => state,
        None => {
            let keys = (*s.post_process_api_keys).clone();
            let st = crate::meeting::process::llm_status(m, &keys, false).state;
            let state = (st != "ready" && st != "off").then_some(st);
            cache().llm = Some((key, Instant::now(), state.clone()));
            state
        }
    };
    if let Some(state) = state {
        // A usage limit ends by itself; summaries go on then.
        let level = if state == "limited" {
            "warning"
        } else {
            "error"
        };
        let mut p = problem(problem::SUMMARY_MODEL, level);
        p.state = Some(state);
        out.push(p);
    }
}

#[cfg(not(meetings))]
fn summary_model(_: &AppSettings, _: &mut Vec<Problem>) {}

/// Whether the dictation shortcut should work and doesn't. Not checked
/// where Sokki has none on purpose (shortcuts off, test mode).
fn shortcut_missing(app: &AppHandle, s: &AppSettings) -> bool {
    if crate::test_mic::active() {
        return false;
    }
    match s.keyboard_implementation {
        KeyboardImplementation::None => false,
        KeyboardImplementation::NativeKeys => !crate::shortcut::native_keys::hook_running(app),
        KeyboardImplementation::Tauri => {
            // As init_shortcuts registers it: the stored binding, else the default.
            let binding = s.bindings.get("transcribe").cloned().or_else(|| {
                settings::get_default_settings()
                    .bindings
                    .get("transcribe")
                    .cloned()
            });
            // Cleared on purpose: no shortcut to miss.
            if binding
                .as_ref()
                .is_some_and(|b| b.current_binding.trim().is_empty())
            {
                return false;
            }
            !crate::shortcut::tauri_impl::is_registered(app, binding.as_ref())
        }
    }
}

/// Free bytes on the disk that holds `dir`.
#[cfg(unix)]
fn free_bytes(dir: &std::path::Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a NUL-terminated path and a zeroed statvfs to fill.
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    Some(st.f_bavail as u64 * st.f_frsize as u64)
}

#[cfg(windows)]
fn free_bytes(dir: &std::path::Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: a NUL-terminated path and an out-pointer to a u64.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

/// Does the fix of problem `code` (`sokki doctor --fix CODE`): the same
/// fix a notice's button does ([`crate::fix`]). Blocks; call it off the
/// main thread.
pub fn fix(app: &AppHandle, code: &str) -> Result<(), String> {
    use crate::fix::{AppSection, Fix, SystemPane};
    let pane = |pane| Fix::SystemSettings { pane };
    let section = |section| Fix::OpenSection { section };
    if crate::test_mic::active() {
        // Never Robin's System Settings, window or update from a test.
        log::info!("Test mode: would fix {code}");
        return known(code)
            .then_some(())
            .ok_or_else(|| format!("no fix for {code:?}"));
    }
    let fix = match code {
        problem::MICROPHONE => pane(SystemPane::Microphone),
        problem::MICROPHONE_NOT_ASKED => return ask_microphone(),
        problem::ACCESSIBILITY => return ask_accessibility(),
        problem::SCREEN_RECORDING => pane(SystemPane::ScreenRecording),
        problem::SPEECH_MODEL | problem::SPEECH_MODEL_DOWNLOADING | problem::SUMMARY_MODEL => {
            section(AppSection::Models)
        }
        problem::SHORTCUT => section(AppSection::Settings),
        problem::DISK_LOW => return open_storage(),
        problem::UPDATE_AVAILABLE => return crate::auto_update::update_soon(app.clone()),
        other => return Err(format!("no fix for {other:?}")),
    };
    crate::fix::run(app, &fix)
}

/// Whether `code` is one the app reports (and so has a fix).
fn known(code: &str) -> bool {
    [
        problem::MICROPHONE,
        problem::MICROPHONE_NOT_ASKED,
        problem::ACCESSIBILITY,
        problem::SCREEN_RECORDING,
        problem::SPEECH_MODEL,
        problem::SPEECH_MODEL_DOWNLOADING,
        problem::SUMMARY_MODEL,
        problem::SHORTCUT,
        problem::DISK_LOW,
        problem::UPDATE_AVAILABLE,
    ]
    .contains(&code)
}

/// macOS's own question for the microphone (it asks only once; after that
/// the pane is the way).
fn ask_microphone() -> Result<(), String> {
    tauri::async_runtime::block_on(tauri_plugin_macos_permissions::request_microphone_permission())
}

/// macOS's own question for Accessibility: it puts Sokki into the list and
/// offers "Open System Settings" at the right pane.
fn ask_accessibility() -> Result<(), String> {
    tauri::async_runtime::block_on(
        tauri_plugin_macos_permissions::request_accessibility_permission(),
    );
    Ok(())
}

/// The computer's storage settings.
fn open_storage() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let url = "x-apple.systempreferences:com.apple.settings.Storage";
    #[cfg(windows)]
    let url = "ms-settings:storagesense";
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_carries_its_fix_command_and_no_text() {
        let p = problem(problem::ACCESSIBILITY, "error");
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!(json["code"], "accessibility");
        assert_eq!(json["fix"], "sokki doctor --fix accessibility");
        let mut keys: Vec<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(|k| k.as_str())
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["code", "fix", "level"]);
    }

    #[test]
    fn the_file_is_written_whole() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("readiness.json");
        let r = Readiness {
            v: 1,
            version: "0.0.1".into(),
            checked_at: "2026-12-25T22:00:00+01:00".into(),
            problems: vec![],
        };
        write(&path, &r).unwrap();
        let back: Readiness =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back, r);
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn speech_model_states() {
        assert_eq!(speech_problem(Some((true, false))), None);
        assert_eq!(
            speech_problem(Some((false, true))),
            Some((problem::SPEECH_MODEL_DOWNLOADING, "error"))
        );
        assert_eq!(
            speech_problem(Some((false, false))),
            Some((problem::SPEECH_MODEL, "error"))
        );
        // None chosen, or not in the catalog.
        assert_eq!(speech_problem(None), Some((problem::SPEECH_MODEL, "error")));
    }

    #[test]
    fn free_bytes_of_this_disk() {
        assert!(free_bytes(&std::env::temp_dir()).is_some_and(|b| b > 0));
    }
}
