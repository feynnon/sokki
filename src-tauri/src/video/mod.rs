//! "Meeting with screen": a meeting recording (microphone and system sound,
//! so it gets its note like any meeting) plus a full video of the screen.
//! After Stop, Sokki puts the screen video and the meeting's sound together
//! into one `.mp4`.
//!
//! Files live in `~/Movies/Sokki/<date time>/`: `screen.mov` (until the
//! render), copies of the audio tracks, the finished `<date time>.mp4` and
//! `video.json` (this module's record of it). The copies of the audio go
//! once the `.mp4` is rendered. The `.mp4` keeps its picture for
//! `meetings.keep_video_days`; its sound goes when the meeting's own audio is
//! deleted ([`mute_for_meeting`]; Robin, 10.12.2026: the video's sound
//! follows "Ton der Meetings", a client call's sound doesn't outlive it in
//! the video).
//!
//! Size: the screen is captured scaled down, at a few frames per second, and
//! encoded once, during the recording ([`ENCODING`]). The render copies that
//! video into the `.mp4` without encoding it again and then deletes
//! `screen.mov`. Measurements: `docs/research/screen-recording-size-2026-11.md`.
//!
//! The screen can also join a meeting that already records, and leave it
//! again, from the recording pill ([`toggle`]; Robin's pick A, 7.12.2026).
//! Each stretch of screen becomes its own folder and `.mp4`, rendered when
//! the meeting stops (its sound is complete only then).
//!
//! What is recorded: on macOS 14+ every start with the screen shows macOS's
//! own picker (window, app or display), as Google Meet and Loom ask when
//! sharing; Robin's pick 2, 10.12.2026 ("It's a known and understood
//! pattern"). Content chosen there needs no Screen Recording permission.
//! Closing the picker leaves the meeting without its screen. Older macOS
//! records the main display, with the permission.
//! Research: `docs/research/screen-picker-2026-12.md`.
//!
//! Test mode (`SOKKI_TEST_SCREEN` = a video file): no capture and no
//! permission prompt; at Stop that file is copied in as if recorded.
//!
//! Windows (`windows.rs`): the same calls through GDI and Media Foundation,
//! into `~\Videos\Sokki`. Windows asks no permission, so the Mac's
//! Screen Recording dialog and launch check never come up there.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

#[cfg(target_os = "macos")]
mod bridge;
#[cfg(windows)]
#[path = "windows.rs"]
mod bridge;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

pub use crate::commands::video::ScreenChoice;
use crate::meeting::store::MeetingStore;
use crate::meeting::{TrackTiming, MIC_FILE, SYSTEM_FILE, TIMING_FILE};

const META_FILE: &str = "video.json";
const SCREEN_FILE: &str = "screen.mov";

/// How the screen is captured and encoded (hardware HEVC). Chosen as the
/// smallest setting where 11 pt text still reads, see
/// `docs/research/screen-recording-size-2026-11.md`.
pub struct Encoding {
    /// Frames are scaled to at most this many pixels high.
    pub max_height: u32,
    /// At most this many frames a second; an unchanged screen sends none.
    pub fps: f64,
    /// HEVC constant quality, 0 to 1.
    pub quality: f64,
    /// Seconds between key frames.
    pub key_frame_s: f64,
}

pub const ENCODING: Encoding = Encoding {
    max_height: 1080,
    fps: 2.0,
    quality: 0.5,
    key_frame_s: 10.0,
};

/// How long macOS's picker may stay open before Sokki gives up on the
/// screen (the meeting itself records all along).
const PICK_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// Whether a start with the screen asks with macOS's picker (macOS 14+).
/// `SOKKI_SCREEN_PICKER=0` records the main display as before.
pub fn uses_picker() -> bool {
    std::env::var("SOKKI_SCREEN_PICKER").as_deref() != Ok("0") && bridge::picker_available()
}

fn screen_config(folder: &Path, pick: bool) -> serde_json::Value {
    serde_json::json!({
        "pick": pick,
        "pick_timeout_s": PICK_TIMEOUT.as_secs(),
        "display": null,
        "path": folder.join(SCREEN_FILE),
        "max_height": ENCODING.max_height,
        "fps": ENCODING.fps,
        "quality": ENCODING.quality,
        "key_frame_s": ENCODING.key_frame_s,
    })
}

/// One recorded track in the video's folder.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct VideoTrack {
    /// File name inside the folder.
    pub file: String,
    /// Wall-clock microseconds of the first frame or sample.
    pub first_us: u64,
}

/// A meeting's screen video, as kept in its folder's `video.json`.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct VideoMeta {
    pub folder: String,
    pub meeting_id: String,
    pub started_at: String,
    pub duration_s: f64,
    pub screen: Option<VideoTrack>,
    #[serde(default)]
    pub audio: Vec<VideoTrack>,
    /// The finished file's name, once there is one.
    pub rendered: Option<String>,
    /// "recording", "rendering", "ready" or "failed".
    pub status: String,
    /// The sound was taken out of the `.mp4` because the meeting's audio
    /// was deleted.
    #[serde(default)]
    pub muted: bool,
    pub error: Option<String>,
}

/// Sent whenever a screen video changes (recording, rendering, ready, failed).
#[derive(Clone, Debug, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct VideoChanged {
    pub folder: String,
}

enum Capture {
    Real(bridge::Handle),
    Test { started_us: u64 },
}

struct Active {
    capture: Capture,
    meta: VideoMeta,
}

/// The screen recording in progress, if any.
#[derive(Default)]
pub struct VideoManager {
    active: Mutex<Option<Active>>,
    /// The meeting whose screen capture is starting right now.
    starting: Mutex<Option<String>>,
    /// The screen was taken out again while its capture was starting.
    cancel: std::sync::atomic::AtomicBool,
    /// Screens taken out of a meeting that still records: rendered when the
    /// meeting stops, once its sound is complete.
    removed: Mutex<Vec<VideoMeta>>,
    /// What the screen video shows now, for the pill (`ScreenChoice`).
    choice: Mutex<ScreenChoice>,
}

impl VideoManager {
    pub fn choice(&self) -> ScreenChoice {
        self.choice.lock().map(|c| c.clone()).unwrap_or_default()
    }

    fn set_choice(&self, choice: ScreenChoice) {
        *self.choice.lock().unwrap_or_else(|e| e.into_inner()) = choice;
    }

    pub fn is_recording(&self) -> bool {
        self.active.lock().map(|a| a.is_some()).unwrap_or(false)
            || self.starting.lock().map(|s| s.is_some()).unwrap_or(false)
    }
}

fn now_us() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0)
}

fn test_file() -> Option<PathBuf> {
    std::env::var_os("SOKKI_TEST_SCREEN")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
}

/// Whether this recording uses the `SOKKI_TEST_SCREEN` file instead of the
/// screen. In the test app (`crate::test_mic`) the real screen is recorded
/// when it may be, and the file stands in only when it may not.
pub fn test_capture() -> bool {
    test_file().is_some()
        && !(crate::test_mic::active() && bridge::sources()["screen"] == "allowed")
}

/// `~/Movies/Sokki` (Windows: the Videos folder's `Sokki`), or
/// `SOKKI_VIDEOS_DIR` (the test app's).
pub fn videos_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("SOKKI_VIDEOS_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    #[cfg(windows)]
    if let Some(dir) = bridge::videos_folder() {
        return dir.join("Sokki");
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("Movies")
        .join("Sokki")
}

fn emit(app: &AppHandle, folder: &str) {
    let _ = VideoChanged {
        folder: folder.to_string(),
    }
    .emit(app);
}

fn write_meta(meta: &VideoMeta) {
    let path = Path::new(&meta.folder).join(META_FILE);
    match serde_json::to_string_pretty(meta) {
        Ok(text) => {
            if let Err(e) = std::fs::write(&path, text) {
                log::warn!("Screen video: {} could not be written: {e}", path.display());
            }
        }
        Err(e) => log::warn!("Screen video: metadata could not be serialized: {e}"),
    }
}

fn read_meta(folder: &Path) -> Option<VideoMeta> {
    let text = std::fs::read_to_string(folder.join(META_FILE)).ok()?;
    let mut meta: VideoMeta = serde_json::from_str(&text).ok()?;
    // The folder may have been moved or renamed in Finder.
    meta.folder = folder.to_string_lossy().into_owned();
    Some(meta)
}

/// Whether the screen may be recorded. Never asks.
pub fn screen_allowed() -> bool {
    if test_denied() {
        return false;
    }
    test_file().is_some() || bridge::sources()["screen"] == "allowed"
}

/// Test mode only (`SOKKI_TEST_SCREEN_FAIL`): makes the screen fail the way
/// a real Mac can, to test what the person sees. "denied": Screen Recording
/// isn't allowed; "error": the capture refuses to start; "hang": the capture
/// never answers (as ScreenCaptureKit does while macOS waits on its own
/// prompt).
fn test_failure() -> Option<String> {
    if !crate::test_mic::active() {
        return None;
    }
    std::env::var("SOKKI_TEST_SCREEN_FAIL")
        .ok()
        .filter(|v| !v.is_empty())
}

/// Asks macOS for Screen Recording. True when already allowed. macOS shows
/// its prompt only the first time; after that `CGRequestScreenCaptureAccess`
/// does nothing, so Sokki opens the Screen Recording pane in System Settings
/// instead (`screen_asked` marks the first time).
pub fn request_screen() -> bool {
    if test_file().is_some() {
        return true;
    }
    let marker = videos_dir().join(".screen_asked");
    let asked_before = marker.exists();
    if bridge::request_screen() {
        return true;
    }
    if asked_before {
        log::info!("Screen video: Screen Recording asked before; opening System Settings");
        let _ = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
            .spawn();
    } else {
        log::info!("Screen video: asked macOS for Screen Recording");
        let _ = std::fs::create_dir_all(videos_dir());
        let _ = std::fs::write(&marker, b"");
    }
    false
}

/// For a Mac where Sokki doesn't show up in System Settings › Screen
/// Recording after it asked (8.12.2026 on Robin's Mac: macOS filed the
/// request under the app's old bundle id). Opens that pane and shows
/// Sokki.app in the Finder, so the person can add it with "+" or drag it
/// into the list.
pub fn reveal_for_settings() {
    let bundle = std::env::current_exe().ok().and_then(|exe| {
        exe.ancestors()
            .find(|p| p.extension().is_some_and(|e| e == "app"))
            .map(std::path::Path::to_path_buf)
    });
    log::info!(
        "Screen video: Sokki isn't in the list; opening System Settings and showing {}",
        bundle
            .as_deref()
            .map(|b| b.display().to_string())
            .unwrap_or_else(|| "no app bundle".into())
    );
    if crate::test_mic::active() {
        return;
    }
    let _ = std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
        .status();
    if let Some(bundle) = bundle {
        let _ = std::process::Command::new("open")
            .arg("-R")
            .arg(bundle)
            .spawn();
    }
}

/// Test mode: Screen Recording counts as not allowed
/// (`SOKKI_TEST_SCREEN_FAIL=denied`, until the test allows it).
fn test_denied() -> bool {
    test_failure().as_deref() == Some("denied")
        && !TEST_GRANTED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Test mode: Screen Recording was "allowed" (`SOKKI_TEST_SCREEN_GRANT_AT_S`
/// seconds after Sokki asked, with `SOKKI_TEST_SCREEN_FAIL=denied`).
static TEST_GRANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A "Meeting with screen" from the window that waits for Screen Recording.
/// Robin (7.12.2026): the click should "Permission geben & restart sokki,
/// und dann direkt mit Recording starten". The file holds when it was asked
/// and the call app, so the meeting starts by itself once it is allowed:
/// still in this run, or after macOS's "Quit & Reopen".
const PENDING_FILE: &str = ".start_with_screen.json";
/// A wait older than this is dropped: nobody expects a recording to start
/// by itself much later.
const PENDING_MAX_S: u64 = 300;
static WAITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Serialize, Deserialize)]
struct Pending {
    asked_at_s: u64,
    source_app: Option<String>,
}

fn now_s() -> u64 {
    now_us() / 1_000_000
}

/// The waiting start, if it is recent enough.
fn pending_from(text: &str, now: u64) -> Option<Pending> {
    let p: Pending = serde_json::from_str(text).ok()?;
    (now.saturating_sub(p.asked_at_s) <= PENDING_MAX_S).then_some(p)
}

fn pending_path() -> PathBuf {
    videos_dir().join(PENDING_FILE)
}

/// The window's "Meeting with screen": records at once when the screen may
/// be recorded. When it may not, asks macOS (its prompt, or System Settings
/// › Screen Recording once it has asked before) and starts the meeting with
/// the screen by itself as soon as it is allowed, without another click.
/// Allowing makes macOS quit and reopen Sokki; the reopened Sokki finds the
/// waiting start ([`resume_pending`]). Before anything records there is no
/// meeting to lose. Err("screen_permission_pending") while it waits.
pub fn start_or_ask(app: &AppHandle, source_app: Option<String>) -> Result<String, String> {
    let test = test_capture() && !test_denied();
    if test || screen_allowed() || (!crate::test_mic::active() && uses_picker()) {
        return start(app, source_app);
    }
    let pending = Pending {
        asked_at_s: now_s(),
        source_app: source_app.clone(),
    };
    let _ = std::fs::create_dir_all(videos_dir());
    if let Ok(text) = serde_json::to_string(&pending) {
        let _ = std::fs::write(pending_path(), text);
    }
    if crate::test_mic::active() {
        log::info!("Screen video: Screen Recording not allowed; would ask macOS now (test mode)");
        grant_in_test_after_asking();
    } else {
        log::info!("Screen video: Screen Recording not allowed; asking macOS, the meeting with screen starts once it is");
        request_screen();
    }
    if !WAITING.swap(true, std::sync::atomic::Ordering::Relaxed) {
        let app = app.clone();
        std::thread::spawn(move || {
            wait_for_permission(&app, source_app);
            WAITING.store(false, std::sync::atomic::Ordering::Relaxed);
        });
    }
    Err("screen_permission_pending".into())
}

/// Starts the waiting meeting as soon as the screen may be recorded, in
/// this run (if macOS tells this process without a restart), for at most
/// [`PENDING_MAX_S`].
fn wait_for_permission(app: &AppHandle, source_app: Option<String>) {
    let asked = std::time::Instant::now();
    while asked.elapsed().as_secs() < PENDING_MAX_S {
        std::thread::sleep(std::time::Duration::from_millis(250));
        if !pending_path().exists() {
            return; // started elsewhere, or dropped
        }
        if screen_allowed() {
            let _ = std::fs::remove_file(pending_path());
            log::info!(
                "Screen video: Screen Recording allowed {:.1} s after asking; the meeting with screen starts now",
                asked.elapsed().as_secs_f64()
            );
            if let Err(e) = start(app, source_app) {
                log::warn!("Screen video: the waiting meeting didn't start: {e}");
            }
            return;
        }
    }
    let _ = std::fs::remove_file(pending_path());
    log::info!(
        "Screen video: Screen Recording not allowed within {PENDING_MAX_S} s; nothing recorded"
    );
}

/// At launch: a "Meeting with screen" waited for Screen Recording, and
/// macOS reopened Sokki after it was allowed. Starts it now. A wait that is
/// still not allowed goes on waiting; an old one is dropped.
pub fn resume_pending(app: &AppHandle) {
    let path = pending_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let Some(pending) = pending_from(&text, now_s()) else {
        let _ = std::fs::remove_file(&path);
        log::info!("Screen video: an old waiting meeting with screen was dropped");
        return;
    };
    if !screen_allowed() {
        if !WAITING.swap(true, std::sync::atomic::Ordering::Relaxed) {
            let app = app.clone();
            std::thread::spawn(move || {
                wait_for_permission(&app, pending.source_app);
                WAITING.store(false, std::sync::atomic::Ordering::Relaxed);
            });
        }
        return;
    }
    let _ = std::fs::remove_file(&path);
    let waited = now_s().saturating_sub(pending.asked_at_s);
    match start(app, pending.source_app) {
        Ok(id) => log::info!(
            "Screen video: Screen Recording allowed and Sokki reopened; meeting {id} with screen started ({waited} s after the click)"
        ),
        Err(e) => log::warn!("Screen video: the waiting meeting didn't start after the reopen: {e}"),
    }
}

/// How long after launch Sokki checks Screen Recording: the window, the
/// tray and an update's comeback go first.
const LAUNCH_CHECK_AFTER: std::time::Duration = std::time::Duration::from_secs(8);
/// Marks that Screen Recording was offered once without the person asking
/// for it (at a launch, or in setup). After that only their own click on a
/// screen button asks again. Robin (2026-12-08): "falls der User die
/// Erlaubnis nicht gibt, dann müssen wir auch Ruhe geben und nicht den User
/// harassen!"
const OFFERED_FILE: &str = ".screen_offered";

/// Why the Screen Recording dialog comes up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskReason {
    /// Sokki started and may not record the screen (once ever).
    Launch,
    /// A meeting wanted its screen (the pill's button, a call or calendar
    /// row with the screen) and may not record it (once per meeting).
    Meeting(String),
}

/// The dialog on screen, if any: why it asked.
static ASKING: Mutex<Option<AskReason>> = Mutex::new(None);
/// The meetings that asked already; each asks once.
static ASKED_FOR: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn offered_path() -> PathBuf {
    videos_dir().join(OFFERED_FILE)
}

/// Marks Screen Recording as offered (setup's row, or the launch dialog):
/// no launch asks again.
pub fn mark_offered() {
    let _ = std::fs::create_dir_all(videos_dir());
    let _ = std::fs::write(offered_path(), b"");
}

/// Whether a launch should ask: only once setup is done, only once ever
/// (setup's row counts), and not when a waiting "Meeting with screen"
/// already asked (`resume_pending` handles that).
fn launch_should_ask(
    onboarding_completed: bool,
    allowed: bool,
    offered_before: bool,
    pending_start: bool,
) -> bool {
    onboarding_completed && !allowed && !offered_before && !pending_start
}

/// At launch: when Sokki may not record the screen and never offered it,
/// it comes to the front with a dialog that offers to allow it, once
/// (Robin 2026-12-08: "Ich will, dass Sokki beim Start von Sokki …
/// erkennt, dass ihm noch permissions fehlen für Screen recordings, und er
/// sich das einholt"; his pick B: "So setup Geschichten finde ich besser
/// wenn Sokki in den Vordergrund kommt mit der Meldung"). On 8.12.2026 his
/// installed Sokki had never been allowed, and the only sign was a line
/// under the pill in the middle of a meeting. Test mode asks only with
/// `SOKKI_TEST_SCREEN_FAIL=denied`.
pub fn check_at_launch(app: &AppHandle) {
    if crate::test_mic::active() && !test_denied() {
        return;
    }
    // macOS's picker records what the person chooses without the
    // permission: nothing to ask for at launch.
    if !crate::test_mic::active() && uses_picker() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let wait = std::env::var("SOKKI_TEST_SCREEN_CHECK_AFTER_S")
            .ok()
            .filter(|_| crate::test_mic::active())
            .and_then(|s| s.parse::<f64>().ok())
            .map(std::time::Duration::from_secs_f64)
            .unwrap_or(LAUNCH_CHECK_AFTER);
        std::thread::sleep(wait);
        let settings = crate::settings::get_settings(&app);
        let allowed = screen_allowed();
        let offered = offered_path().exists();
        let pending = pending_path().exists();
        log::info!(
            "Screen video: Screen Recording at launch: {}{}",
            if allowed { "allowed" } else { "not allowed" },
            if offered && !allowed {
                ", offered before: not asking again"
            } else {
                ""
            }
        );
        if launch_should_ask(settings.onboarding_completed, allowed, offered, pending) {
            ask_for_permission(&app, AskReason::Launch);
        }
    });
}

/// Brings Sokki's window to the front with the dialog "Bildschirmaufnahme
/// erlauben" (`ScreenPermissionDialog.tsx`), unless one is up already or
/// this meeting asked before. The answer comes back through
/// [`answer_permission`].
pub fn ask_for_permission(app: &AppHandle, reason: AskReason) {
    if let AskReason::Meeting(id) = &reason {
        let mut asked = ASKED_FOR.lock().unwrap_or_else(|e| e.into_inner());
        if asked.contains(id) {
            log::info!("Screen video: meeting {id} asked for Screen Recording before; not again");
            return;
        }
        asked.push(id.clone());
    }
    {
        let mut asking = ASKING.lock().unwrap_or_else(|e| e.into_inner());
        if asking.is_some() {
            log::info!("Screen video: the Screen Recording dialog is up already");
            return;
        }
        *asking = Some(reason.clone());
    }
    if reason == AskReason::Launch {
        mark_offered();
    }
    log::info!("Screen video: asking to allow Screen Recording ({reason:?})");
    {
        use tauri::Emitter;
        // The window's dialog listens; a window that loads later asks
        // `asking_now`. Payload: a meeting records.
        let _ = app.emit(
            "screen-permission-ask",
            matches!(reason, AskReason::Meeting(_)),
        );
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || crate::show_main_window(&handle));
    // Test mode: `SOKKI_TEST_SCREEN_ANSWER` answers the dialog ("allow" or
    // "later") a second after it shows.
    if let Some(value) = std::env::var("SOKKI_TEST_SCREEN_ANSWER")
        .ok()
        .filter(|v| !v.is_empty() && crate::test_mic::active())
    {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(1));
            log::info!("Test mode: the Screen Recording dialog is answered {value}");
            answer_permission(&app, &value);
        });
    }
}

/// The dialog that is up, for a window that loaded after it was asked:
/// Some(during a meeting).
pub fn asking_now() -> Option<bool> {
    ASKING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|r| matches!(r, AskReason::Meeting(_)))
}

/// The dialog's answer: "allow" asks macOS (its prompt the first time,
/// System Settings › Screen Recording after that, [`request_screen`]);
/// anything else is "later" and asks nothing more. Once allowed, a meeting
/// that wanted its screen gets it in this run if macOS lets the running
/// Sokki record; otherwise macOS offers "Quit & Reopen".
pub fn answer_permission(app: &AppHandle, answer: &str) {
    let Some(reason) = ASKING.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return;
    };
    log::info!("Screen video: Screen Recording dialog answered {answer:?} ({reason:?})");
    if answer != "allow" {
        return;
    }
    if crate::test_mic::active() && std::env::var_os("SOKKI_TEST_SCREEN_REAL_ASK").is_none() {
        log::info!("Screen video: would ask macOS for Screen Recording now (test mode)");
        grant_in_test_after_asking();
    } else {
        request_screen();
    }
    let AskReason::Meeting(meeting_id) = reason else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        let waiting = std::time::Instant::now();
        while waiting.elapsed().as_secs() < PENDING_MAX_S {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let active = app
                .state::<Arc<crate::meeting::MeetingManager>>()
                .active_id();
            if active.as_deref() != Some(meeting_id.as_str()) {
                return;
            }
            if screen_allowed() {
                if !recording_for(&app, &meeting_id) {
                    log::info!(
                        "Screen video: Screen Recording allowed {:.1} s after asking; the screen joins meeting {meeting_id}",
                        waiting.elapsed().as_secs_f64()
                    );
                    crate::notices::clear(&app, crate::notices::NoticeSource::Screen);
                    let _ = add_to_meeting(&app, &meeting_id);
                    tell_pill(&app);
                }
                return;
            }
        }
    });
}

/// Test mode: Screen Recording counts as allowed
/// `SOKKI_TEST_SCREEN_GRANT_AT_S` seconds after Sokki asked macOS.
fn grant_in_test_after_asking() {
    if let Some(at) = std::env::var("SOKKI_TEST_SCREEN_GRANT_AT_S")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
    {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs_f64(at));
            log::info!("Test mode: Screen Recording allowed {at:.0}s after asking");
            TEST_GRANTED.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }
}

/// How long the capture may take to start before Sokki gives up on the
/// screen (the meeting itself already records). ScreenCaptureKit waits
/// without end while macOS shows one of its own prompts.
const START_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// Starts a meeting with its screen. Returns the meeting id. The meeting
/// starts first and at once ("Recording outranks everything"); the screen
/// joins it in the background ([`add_to_meeting`]). If the screen can't be
/// recorded, the meeting goes on without it, and the person is told
/// (`NoticeCode::ScreenNotRecorded`). Without Screen Recording allowed the
/// meeting records at once without it, and Sokki's window offers to allow
/// it ([`ask_for_permission`]).
pub fn start(app: &AppHandle, source_app: Option<String>) -> Result<String, String> {
    let meeting_id = crate::meeting::start_meeting(app, source_app)?;
    crate::usage::count(app, crate::usage::Count::MeetingWithScreen);
    // Failures are logged and shown by `add_to_meeting` itself.
    let _ = add_to_meeting(app, &meeting_id);
    Ok(meeting_id)
}

/// Why the screen of a meeting isn't recorded. Logged as "Screen video: …"
/// (which the shared error report carries), shown as a notice, and, with
/// error reports on, reported right away rather than with the daily report.
fn screen_failed(app: &AppHandle, meeting_id: &str, kind: &str, detail: &str) {
    log::warn!("Screen video: not recorded for meeting {meeting_id} ({kind}): {detail}");
    crate::notices::raise(
        app,
        crate::notices::Notice::new(
            crate::notices::NoticeCode::ScreenNotRecorded,
            crate::notices::NoticeSource::Screen,
        )
        .with_detail(Some(if kind == "not_allowed" {
            "not_allowed".to_string()
        } else {
            detail.to_string()
        })),
    );
    crate::voice_data::report_problem_now(app);
}

/// Adds the screen to the meeting that is recording now: a "Meeting with
/// screen" from the start, or added later. Returns at once; the capture
/// starts on its own thread. The video lines up with the meeting's sound by
/// clock time, so a screen added later simply starts later.
pub fn add_to_meeting(app: &AppHandle, meeting_id: &str) -> Result<(), String> {
    let manager = app.state::<Arc<VideoManager>>().inner().clone();
    if manager.is_recording() {
        log::info!("Screen video: already recording for meeting {meeting_id}");
        return Ok(());
    }
    let test = test_capture() && !test_denied();
    let pick = !test && uses_picker();
    if !test && !pick && !screen_allowed() {
        screen_failed(
            app,
            meeting_id,
            "not_allowed",
            "Screen Recording isn't allowed for Sokki in System Settings",
        );
        // Robin 2026-12-08: a line under the pill was "nur ne komische
        // Meldung"; Sokki comes to the front and asks (once per meeting).
        ask_for_permission(app, AskReason::Meeting(meeting_id.to_string()));
        return Err("screen_not_allowed".into());
    }
    {
        let mut starting = manager.starting.lock().unwrap_or_else(|e| e.into_inner());
        if starting.is_some() {
            return Ok(());
        }
        *starting = Some(meeting_id.to_string());
    }
    manager
        .cancel
        .store(false, std::sync::atomic::Ordering::Relaxed);
    tell_pill(app);
    let app = app.clone();
    let meeting_id = meeting_id.to_string();
    std::thread::spawn(move || {
        let result = begin(&app, &manager, &meeting_id, test, pick);
        *manager.starting.lock().unwrap_or_else(|e| e.into_inner()) = None;
        match result {
            // The person closed macOS's picker: no screen, as they chose.
            Err(("cancelled", _)) => {
                log::info!(
                    "Screen video: picker closed; meeting {meeting_id} goes on without the screen"
                );
                manager.set_choice(ScreenChoice::default());
            }
            Err((kind, detail)) => {
                manager.set_choice(ScreenChoice::default());
                screen_failed(&app, &meeting_id, kind, &detail);
            }
            Ok(()) => {}
        }
        tell_pill(&app);
    });
    Ok(())
}

/// The recording pill's screen button (`commands::video::toggle_meeting_screen`):
/// adds the screen to the meeting that records, or takes it out again.
/// Returns whether the screen is in now. Errors: "no_meeting", or
/// "screen_not_allowed" (then the meeting goes on without it, and Sokki's
/// window comes forward with the dialog that offers to allow it, once per
/// meeting).
pub fn toggle(app: &AppHandle) -> Result<bool, String> {
    let meeting_id = app
        .state::<Arc<crate::meeting::MeetingManager>>()
        .active_id()
        .ok_or("no_meeting")?;
    if recording_for(app, &meeting_id) {
        remove_from_meeting(app, &meeting_id);
        return Ok(false);
    }
    log::info!("Screen video: added to meeting {meeting_id} while it records");
    add_to_meeting(app, &meeting_id)?;
    Ok(true)
}

/// Takes the screen out of `meeting_id`, which goes on recording. The
/// stretch recorded so far is kept and rendered when the meeting stops.
pub fn remove_from_meeting(app: &AppHandle, meeting_id: &str) {
    let manager = app.state::<Arc<VideoManager>>();
    let active = {
        let mut slot = manager.active.lock().unwrap_or_else(|e| e.into_inner());
        match slot.as_ref() {
            Some(a) if a.meta.meeting_id == meeting_id => slot.take(),
            _ => None,
        }
    };
    match active {
        Some(Active { capture, meta }) => {
            let meta = stop_capture(capture, meta);
            log::info!(
                "Screen video {}: taken out of meeting {meeting_id}, which goes on",
                meta.folder
            );
            write_meta(&meta);
            emit(app, &meta.folder);
            manager
                .removed
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(meta);
        }
        None => {
            // Still starting: `begin` drops it once it has started.
            manager
                .cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
            log::info!("Screen video: taken out of meeting {meeting_id} while starting");
        }
    }
    tell_pill(app);
}

/// Tells the recording pill whether the meeting that records has its
/// screen in (or starting).
fn tell_pill(app: &AppHandle) {
    use tauri::Emitter;
    let on = app
        .state::<Arc<crate::meeting::MeetingManager>>()
        .active_id()
        .is_some_and(|id| recording_for(app, &id));
    let _ = app.emit("meeting-screen", on);
    let choice = if on {
        app.state::<Arc<VideoManager>>().choice()
    } else {
        ScreenChoice::default()
    };
    let _ = app.emit("meeting-screen-choice", choice);
}

/// Starts the capture for `meeting_id` and, if the meeting still records
/// by then, keeps it as the active video.
fn begin(
    app: &AppHandle,
    manager: &Arc<VideoManager>,
    meeting_id: &str,
    test: bool,
    pick: bool,
) -> Result<(), (&'static str, String)> {
    let begun = std::time::Instant::now();
    manager.set_choice(ScreenChoice::default());
    let now = chrono::Local::now();
    let name = now.format("%Y-%m-%d %H.%M.%S").to_string();
    let folder = videos_dir().join(&name);
    std::fs::create_dir_all(&folder)
        .map_err(|e| ("folder", format!("{}: {e}", folder.display())))?;

    let capture = if test {
        // Test mode: `SOKKI_TEST_SCREEN_PICK` stands in for macOS's picker:
        // "cancel", or "<kind>[:<name>]" chosen a second after it opened.
        if let Some(answer) = test_pick() {
            manager.set_choice(ScreenChoice {
                picking: true,
                ..Default::default()
            });
            tell_pill(app);
            std::thread::sleep(std::time::Duration::from_secs(1));
            if answer == "cancel" {
                let _ = std::fs::remove_dir_all(&folder);
                return Err(("cancelled", "the picker was closed (test)".into()));
            }
            let (kind, name) = answer.split_once(':').unwrap_or((answer.as_str(), ""));
            log::info!("Screen video: chosen in macOS's picker (test): {kind} {name}");
            manager.set_choice(ScreenChoice {
                picking: false,
                kind: Some(kind.to_string()),
                name: (!name.is_empty()).then(|| name.to_string()),
            });
        }
        match test_failure().as_deref() {
            Some("error") => {
                let _ = std::fs::remove_dir_all(&folder);
                return Err(("start", "The capture could not start (test).".into()));
            }
            Some("hang") => {
                std::thread::sleep(START_TIMEOUT);
                let _ = std::fs::remove_dir_all(&folder);
                return Err((
                    "timeout",
                    format!(
                        "the capture didn't start within {} s",
                        START_TIMEOUT.as_secs()
                    ),
                ));
            }
            _ => Capture::Test {
                started_us: now_us(),
            },
        }
    } else {
        if pick {
            manager.set_choice(ScreenChoice {
                picking: true,
                ..Default::default()
            });
            tell_pill(app);
        }
        match start_capture(&folder, pick) {
            Ok(h) => {
                if pick {
                    let picked = bridge::picked(&h);
                    let text = |k: &str| {
                        picked[k]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .map(String::from)
                    };
                    log::info!("Screen video: chosen in macOS's picker: {}", picked);
                    manager.set_choice(ScreenChoice {
                        picking: false,
                        kind: text("kind"),
                        name: text("name"),
                    });
                }
                Capture::Real(h)
            }
            Err(e) if pick && e == "cancelled" => {
                let _ = std::fs::remove_dir_all(&folder);
                return Err(("cancelled", e));
            }
            // macOS's picker didn't come up (a macOS fault): record the main
            // display as before when that is allowed, else say so.
            Err(e) if pick && e.starts_with("picker_") => {
                log::warn!("Screen video: macOS's picker failed ({e}); recording the main display");
                manager.set_choice(ScreenChoice::default());
                tell_pill(app);
                if !screen_allowed() {
                    let _ = std::fs::remove_dir_all(&folder);
                    ask_for_permission(app, AskReason::Meeting(meeting_id.to_string()));
                    return Err(("not_allowed", e));
                }
                match start_capture(&folder, false) {
                    Ok(h) => Capture::Real(h),
                    Err(e) => {
                        let _ = std::fs::remove_dir_all(&folder);
                        return Err(("start", e));
                    }
                }
            }
            Err(e) if e == "timeout" => {
                return Err((
                    "timeout",
                    format!(
                        "the capture didn't start within {} s",
                        start_timeout(pick).as_secs()
                    ),
                ));
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&folder);
                return Err(("start", e));
            }
        }
    };

    let meta = VideoMeta {
        folder: folder.to_string_lossy().into_owned(),
        meeting_id: meeting_id.to_string(),
        started_at: now.to_rfc3339(),
        duration_s: 0.0,
        screen: None,
        audio: Vec::new(),
        rendered: None,
        status: "recording".into(),
        error: None,
        muted: false,
    };
    {
        // Under the lock: `on_meeting_stopped` takes it after the meeting
        // stopped, so either it finds this video or this sees the stop.
        let mut active = manager.active.lock().unwrap_or_else(|e| e.into_inner());
        let still = app
            .state::<Arc<crate::meeting::MeetingManager>>()
            .active_id()
            .is_some_and(|id| id == meeting_id);
        let cancelled = manager
            .cancel
            .swap(false, std::sync::atomic::Ordering::Relaxed);
        if !still || cancelled {
            drop(active);
            if let Capture::Real(h) = capture {
                bridge::stop(h);
            }
            let _ = std::fs::remove_dir_all(&folder);
            if cancelled {
                log::info!("Screen video: taken out of meeting {meeting_id} before it started");
            } else {
                log::info!("Screen video: meeting {meeting_id} stopped before the screen started");
            }
            return Ok(());
        }
        write_meta(&meta);
        *active = Some(Active {
            capture,
            meta: meta.clone(),
        });
    }
    log::info!(
        "Screen video {name}: recording with meeting {meeting_id} ({} ms to start)",
        begun.elapsed().as_millis()
    );
    crate::notices::clear(app, crate::notices::NoticeSource::Screen);
    emit(app, &meta.folder);
    Ok(())
}

/// How long a capture may take to start: with macOS's picker, the time the
/// person takes to choose.
fn start_timeout(pick: bool) -> std::time::Duration {
    if pick {
        PICK_TIMEOUT + START_TIMEOUT
    } else {
        START_TIMEOUT
    }
}

/// Starts ScreenCaptureKit, with macOS's picker first when `pick`.
/// ScreenCaptureKit can wait without end (a macOS prompt it waits on): after
/// [`start_timeout`] the meeting goes on without the screen ("timeout"), and
/// a capture that starts after all is stopped at once.
fn start_capture(folder: &Path, pick: bool) -> Result<bridge::Handle, String> {
    let config = serde_json::json!({ "screen": screen_config(folder, pick) });
    let (tx, rx) = std::sync::mpsc::channel();
    let late_folder = folder.to_path_buf();
    std::thread::spawn(move || {
        let started = bridge::start(&config);
        if let Err(std::sync::mpsc::SendError(late)) = tx.send(started) {
            if let Ok(h) = late {
                log::warn!("Screen video: the capture started too late; stopped");
                bridge::stop(h);
            }
            let _ = std::fs::remove_dir_all(&late_folder);
        }
    });
    rx.recv_timeout(start_timeout(pick))
        .unwrap_or_else(|_| Err("timeout".into()))
}

/// Test mode only: the stand-in answer of macOS's picker.
fn test_pick() -> Option<String> {
    if !crate::test_mic::active() {
        return None;
    }
    std::env::var("SOKKI_TEST_SCREEN_PICK")
        .ok()
        .filter(|v| !v.is_empty())
}

/// Whether the screen of `meeting_id` is being recorded (or starting).
pub fn recording_for(app: &AppHandle, meeting_id: &str) -> bool {
    let manager = app.state::<Arc<VideoManager>>();
    let active = manager
        .active
        .lock()
        .map(|a| a.as_ref().is_some_and(|a| a.meta.meeting_id == meeting_id))
        .unwrap_or(false);
    let starting = manager
        .starting
        .lock()
        .map(|s| s.as_deref() == Some(meeting_id))
        .unwrap_or(false);
    active || starting
}

/// Called by `meeting::stop_meeting` once the audio is closed: stops the
/// capture, copies the audio tracks next to each of the meeting's screen
/// videos and starts rendering them.
pub fn on_meeting_stopped(app: &AppHandle, meeting_id: &str, duration_s: f64) {
    let manager = app.state::<Arc<VideoManager>>();
    let active = {
        let mut slot = manager.active.lock().unwrap_or_else(|e| e.into_inner());
        match slot.as_ref() {
            Some(a) if a.meta.meeting_id == meeting_id => slot.take(),
            _ => None,
        }
    };
    let mut done: Vec<VideoMeta> = {
        let mut removed = manager.removed.lock().unwrap_or_else(|e| e.into_inner());
        let (mine, others) = removed
            .drain(..)
            .partition(|m: &VideoMeta| m.meeting_id == meeting_id);
        *removed = others;
        mine
    };
    if let Some(Active { capture, meta }) = active {
        done.push(stop_capture(capture, meta));
    }
    for meta in done {
        finish(app, meeting_id, duration_s, meta);
    }
}

/// Stops a capture and notes in `meta` what it recorded.
fn stop_capture(capture: Capture, mut meta: VideoMeta) -> VideoMeta {
    let folder = PathBuf::from(&meta.folder);
    match capture {
        Capture::Real(handle) => {
            let report = bridge::stop(handle);
            if report["stopped_in_menu"].as_bool() == Some(true) {
                log::info!(
                    "Screen video {}: ended in macOS's screen sharing menu; the video so far is kept",
                    meta.folder
                );
            }
            let first = report["screen"]["first_us"].as_u64().unwrap_or(0);
            if first > 0 {
                meta.screen = Some(VideoTrack {
                    file: SCREEN_FILE.into(),
                    first_us: first,
                });
            }
            if let Some(errors) = report["errors"].as_array() {
                for e in errors.iter().filter_map(|e| e.as_str()) {
                    log::warn!("Screen video {}: {e}", meta.folder);
                }
                if meta.screen.is_none() {
                    meta.error = errors.first().and_then(|e| e.as_str()).map(String::from);
                }
            }
        }
        Capture::Test { started_us } => {
            if let Some(src) = test_file() {
                if std::fs::copy(&src, folder.join(SCREEN_FILE)).is_ok() {
                    meta.screen = Some(VideoTrack {
                        file: SCREEN_FILE.into(),
                        first_us: started_us,
                    });
                }
            }
        }
    }
    meta
}

/// The meeting stopped: copies its audio next to the screen video and
/// starts the render.
fn finish(app: &AppHandle, meeting_id: &str, duration_s: f64, mut meta: VideoMeta) {
    let folder = PathBuf::from(&meta.folder);
    meta.duration_s = duration_s;

    // The meeting's audio may be deleted once its note is written; the
    // video keeps its own copy.
    let store = app.state::<Arc<MeetingStore>>();
    let audio_dir = store.audio_dir(meeting_id);
    let timing: TrackTiming = std::fs::read_to_string(audio_dir.join(TIMING_FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    for (file, first) in [
        (MIC_FILE, timing.mic_first_us),
        (SYSTEM_FILE, timing.system_first_us),
    ] {
        let src = audio_dir.join(file);
        if first > 0 && src.exists() && std::fs::copy(&src, folder.join(file)).is_ok() {
            meta.audio.push(VideoTrack {
                file: file.into(),
                first_us: first,
            });
        }
    }

    if meta.screen.is_none() {
        meta.status = "failed".into();
        if meta.error.is_none() {
            meta.error = Some("The screen was not recorded.".into());
        }
        write_meta(&meta);
        emit(app, &meta.folder);
        let error = meta.error.clone().unwrap_or_default();
        screen_failed(app, meeting_id, "no_frames", &error);
        return;
    }
    meta.status = "rendering".into();
    write_meta(&meta);
    emit(app, &meta.folder);
    spawn_render(app.clone(), meta);
}

fn rendered_name(meta: &VideoMeta) -> String {
    let base = Path::new(&meta.folder)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Meeting".into());
    format!("{base}.mp4")
}

/// One render or mute at a time.
static RENDERING: Mutex<()> = Mutex::new(());

/// Whether the meeting's own audio is already deleted.
fn meeting_audio_deleted(app: &AppHandle, meeting_id: &str) -> bool {
    app.try_state::<Arc<crate::meeting::store::MeetingStore>>()
        .and_then(|s| s.get(meeting_id))
        .is_some_and(|r| r.audio_deleted)
}

/// Renders on a background thread, one at a time.
fn spawn_render(app: AppHandle, meta: VideoMeta) {
    std::thread::spawn(move || {
        let _one = RENDERING.lock().unwrap_or_else(|e| e.into_inner());
        let mut meta = meta;
        let begun = std::time::Instant::now();
        match render(&meta) {
            Ok(name) => {
                log::info!(
                    "Screen video {}: rendered {name} in {:.1} s",
                    meta.folder,
                    begun.elapsed().as_secs_f64()
                );
                meta.rendered = Some(name);
                meta.status = "ready".into();
                crate::notices::clear(&app, crate::notices::NoticeSource::Screen);
                meta.error = None;
                // The .mp4 holds the same video, copied as it was recorded,
                // and the sound: the loose copies of the tracks go too
                // (until 10 Dec 2026 they stayed as long as the video).
                let folder = Path::new(&meta.folder);
                for f in [SCREEN_FILE.to_string(), format!("{SCREEN_FILE}.first_us")] {
                    let _ = std::fs::remove_file(folder.join(f));
                }
                for t in std::mem::take(&mut meta.audio) {
                    let _ = std::fs::remove_file(folder.join(&t.file));
                }
                // The note was quicker and its sound is gone already.
                if meeting_audio_deleted(&app, &meta.meeting_id) {
                    mute(&mut meta);
                }
            }
            Err(e) => {
                log::warn!("Screen video {}: render failed: {e}", meta.folder);
                meta.status = "failed".into();
                meta.error = Some(e.clone());
                screen_failed(&app, &meta.meeting_id, "render", &e);
            }
        }
        write_meta(&meta);
        emit(&app, &meta.folder);
    });
}

/// Puts the screen video and the sound into `<folder name>.mp4`. Returns the
/// file name.
pub fn render(meta: &VideoMeta) -> Result<String, String> {
    let folder = Path::new(&meta.folder);
    let screen = meta.screen.as_ref().ok_or("The screen was not recorded.")?;
    let audio: Vec<_> = meta
        .audio
        .iter()
        .map(|t| serde_json::json!({ "path": folder.join(&t.file), "first_us": t.first_us }))
        .collect();
    let name = rendered_name(meta);
    bridge::render(&serde_json::json!({
        "screen": { "path": folder.join(&screen.file), "first_us": screen.first_us },
        "audio": audio,
        "out": folder.join(&name),
    }))?;
    Ok(name)
}

/// Takes the sound out of a rendered `.mp4`, keeping its picture as it is
/// (copied, not encoded again). False when it failed; the video then keeps
/// its sound until the next try (at launch).
fn mute(meta: &mut VideoMeta) -> bool {
    let Some(name) = meta.rendered.clone() else {
        return false;
    };
    let folder = Path::new(&meta.folder);
    let file = folder.join(&name);
    let tmp = folder.join(format!(".muting-{name}"));
    let result = bridge::render(&serde_json::json!({
        "screen": { "path": file, "first_us": 0 },
        "audio": [],
        "out": tmp,
    }))
    .and_then(|()| std::fs::rename(&tmp, &file).map_err(|e| e.to_string()));
    match result {
        Ok(()) => {
            log::info!(
                "Screen video {}: sound taken out with the meeting's audio",
                meta.folder
            );
            meta.muted = true;
            true
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            log::warn!("Screen video {}: sound not taken out: {e}", meta.folder);
            false
        }
    }
}

/// The meeting's audio was deleted: its screen videos lose their sound too.
/// Videos still rendering are muted when their render ends.
pub fn mute_for_meeting(app: &AppHandle, meeting_id: &str) {
    let videos: Vec<_> = list()
        .into_iter()
        .filter(|m| m.meeting_id == meeting_id && m.status == "ready" && !m.muted)
        .collect();
    if videos.is_empty() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let _one = RENDERING.lock().unwrap_or_else(|e| e.into_inner());
        for mut meta in videos {
            if mute(&mut meta) {
                write_meta(&meta);
                emit(&app, &meta.folder);
            }
        }
    });
}

/// All screen videos, newest first.
pub fn list() -> Vec<VideoMeta> {
    let Ok(entries) = std::fs::read_dir(videos_dir()) else {
        return Vec::new();
    };
    let mut all: Vec<VideoMeta> = entries
        .filter_map(Result::ok)
        .filter_map(|e| read_meta(&e.path()))
        .collect();
    all.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    all
}

/// Moves a meeting's screen video folders to the Trash, when it has any
/// (called when the meeting is deleted).
pub fn delete_for_meeting(meeting_id: &str) {
    // Windows: the Recycle Bin, where Explorer can put it back.
    #[cfg(windows)]
    for meta in list().into_iter().filter(|m| m.meeting_id == meeting_id) {
        if let Err(e) = crate::meeting::store::move_to_trash(Path::new(&meta.folder)) {
            log::warn!("Screen video {}: not moved to the Recycle Bin: {e}", meta.folder);
        }
    }
    #[cfg(not(windows))]
    {
        let Some(trash) = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".Trash"))
        else {
            return;
        };
        for meta in list().into_iter().filter(|m| m.meeting_id == meeting_id) {
            trash_folder(&trash, &meta);
        }
    }
}

fn trash_folder(trash: &Path, meta: &VideoMeta) {
    let name = Path::new(&meta.folder)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Meeting".into());
    let mut target = trash.join(&name);
    let mut n = 2;
    while target.exists() {
        target = trash.join(format!("{name} {n}"));
        n += 1;
    }
    if let Err(e) = std::fs::rename(&meta.folder, &target) {
        log::warn!("Screen video {}: not moved to the Trash: {e}", meta.folder);
    }
}

/// Deletes screen video recordings older than `keep_days` in `dir`.
/// `keep_days == 0` keeps all videos forever. Recordings currently being
/// captured or rendered are never deleted. Returns the deleted folder paths.
pub fn apply_retention_in(
    dir: &Path,
    keep_days: u32,
    now: chrono::DateTime<chrono::Local>,
) -> Vec<String> {
    if keep_days == 0 {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let cutoff = now - chrono::Duration::days(keep_days as i64);
    let mut deleted = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let Some(meta) = read_meta(&entry.path()) else {
            continue;
        };
        if matches!(meta.status.as_str(), "recording" | "rendering") {
            continue;
        }
        let old = chrono::DateTime::parse_from_rfc3339(&meta.started_at)
            .map(|t| t < cutoff)
            .unwrap_or(false);
        if !old {
            continue;
        }
        match std::fs::remove_dir_all(&meta.folder) {
            Ok(()) => {
                log::info!(
                    "Screen video {}: deleted after {keep_days} days",
                    meta.folder
                );
                deleted.push(meta.folder);
            }
            Err(e) => {
                log::warn!(
                    "Screen video {}: could not be deleted after {keep_days} days: {e}",
                    meta.folder
                );
            }
        }
    }
    deleted
}

/// Deletes expired screen video recordings according to `meetings.keep_video_days`
/// and notifies the frontend so any open meeting detail view updates immediately.
pub fn apply_retention(app: &AppHandle) {
    let keep_days = crate::settings::get_settings(app).meetings.keep_video_days;
    for folder in apply_retention_in(&videos_dir(), keep_days, chrono::Local::now()) {
        emit(app, &folder);
    }
}

/// At quit: stops a running capture so its file is finished. The render
/// happens at the next launch (`resume`).
pub fn finalize_on_exit(app: &AppHandle) {
    let manager = app.state::<Arc<VideoManager>>();
    let active = manager
        .active
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(Active {
        capture: Capture::Real(handle),
        meta,
    }) = active
    {
        bridge::stop(handle);
        log::info!("Screen video {} finished at quit", meta.folder);
    }
}

/// At launch: renders videos that were cut off by a quit, marks
/// recordings that never got their Stop, and takes the sound out of videos
/// whose meeting audio is gone (made before 10 Dec 2026, or a failed try).
pub fn resume(app: &AppHandle) {
    for mut meta in list() {
        match meta.status.as_str() {
            "rendering" => spawn_render(app.clone(), meta),
            "recording" => {
                let folder = Path::new(&meta.folder);
                if meta.screen.is_none() && folder.join(SCREEN_FILE).exists() {
                    // The writer notes its first frame's time next to the file.
                    let first_us =
                        std::fs::read_to_string(folder.join(format!("{SCREEN_FILE}.first_us")))
                            .ok()
                            .and_then(|t| t.trim().parse().ok())
                            .unwrap_or(0);
                    meta.screen = Some(VideoTrack {
                        file: SCREEN_FILE.into(),
                        first_us,
                    });
                }
                if meta.screen.is_some() {
                    meta.status = "rendering".into();
                    write_meta(&meta);
                    spawn_render(app.clone(), meta);
                } else {
                    meta.status = "failed".into();
                    meta.error = Some("Recording ended because the app quit.".into());
                    write_meta(&meta);
                }
            }
            // Rendered before 10 Dec 2026: the loose copies of its sound
            // still lie next to the .mp4.
            "ready" if !meta.audio.is_empty() => {
                let folder = Path::new(&meta.folder);
                if meta
                    .rendered
                    .as_ref()
                    .is_some_and(|n| folder.join(n).exists())
                {
                    for t in std::mem::take(&mut meta.audio) {
                        let _ = std::fs::remove_file(folder.join(&t.file));
                    }
                    write_meta(&meta);
                }
            }
            _ => {}
        }
    }
    let mut to_mute = std::collections::BTreeSet::new();
    for meta in list() {
        if meta.status == "ready" && !meta.muted && meeting_audio_deleted(app, &meta.meeting_id) {
            to_mute.insert(meta.meeting_id);
        }
    }
    for id in to_mute {
        mute_for_meeting(app, &id);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn launch_asks_once_after_setup_and_when_not_allowed() {
        use super::launch_should_ask;
        assert!(launch_should_ask(true, false, false, false));
        // Setup not done: setup has its own row.
        assert!(!launch_should_ask(false, false, false, false));
        // Allowed: nothing to ask.
        assert!(!launch_should_ask(true, true, false, false));
        // Offered before (a launch, or setup's row): quiet (Robin 8.12.).
        assert!(!launch_should_ask(true, false, true, false));
        // A "Meeting with screen" waits for it: that one asked already.
        assert!(!launch_should_ask(true, false, false, true));
    }

    #[test]
    fn a_waiting_start_counts_for_five_minutes() {
        let text = r#"{"asked_at_s":1000,"source_app":"Zoom"}"#;
        let p = super::pending_from(text, 1000 + 120).expect("fresh");
        assert_eq!(p.source_app.as_deref(), Some("Zoom"));
        assert!(super::pending_from(text, 1000 + 300).is_some());
        assert!(super::pending_from(text, 1000 + 301).is_none());
        assert!(super::pending_from("not json", 1000).is_none());
    }

    use super::*;

    /// The capture gets the measured setting: scaled down, a few frames a
    /// second, a fixed quality (docs/research/screen-recording-size-2026-11.md).
    #[test]
    fn screen_config_carries_the_encoding() {
        let config = screen_config(Path::new("/tmp/sokki-video"), false);
        assert_eq!(config["path"], "/tmp/sokki-video/screen.mov");
        assert_eq!(config["pick"], false);
        assert_eq!(screen_config(Path::new("/tmp/sokki-video"), true)["pick"], true);
        assert_eq!(config["max_height"], ENCODING.max_height);
        assert_eq!(config["fps"], ENCODING.fps);
        assert_eq!(config["quality"], ENCODING.quality);
        assert!(ENCODING.max_height <= 1080 && ENCODING.max_height >= 720);
        assert!(ENCODING.fps > 0.0 && ENCODING.fps <= 5.0);
        assert!(ENCODING.quality > 0.0 && ENCODING.quality < 1.0);
    }

    #[test]
    fn videos_dir_follows_the_override() {
        // Only this test sets it; other tests don't read videos_dir.
        std::env::set_var("SOKKI_VIDEOS_DIR", "/tmp/sokki-test-videos");
        assert_eq!(videos_dir(), PathBuf::from("/tmp/sokki-test-videos"));
        std::env::remove_var("SOKKI_VIDEOS_DIR");
        assert!(videos_dir().ends_with("Movies/Sokki"));
    }

    /// Renders the screen video with sound from sample files. Needs
    /// `SOKKI_VIDEO_FIXTURES=<dir with screen.mov, mic.flac>`; skipped
    /// otherwise.
    #[test]
    fn renders_screen_with_sound() {
        let Some(dir) = std::env::var_os("SOKKI_VIDEO_FIXTURES").map(PathBuf::from) else {
            return;
        };
        let out = std::env::temp_dir().join(format!("sokki-video-test-{}", std::process::id()));
        std::fs::create_dir_all(&out).unwrap();
        for f in [SCREEN_FILE, MIC_FILE] {
            std::fs::copy(dir.join(f), out.join(f)).unwrap();
        }
        let t0 = 1_700_000_000_000_000u64;
        let meta = VideoMeta {
            folder: out.to_string_lossy().into_owned(),
            meeting_id: "test".into(),
            started_at: String::new(),
            duration_s: 0.0,
            screen: Some(VideoTrack {
                file: SCREEN_FILE.into(),
                first_us: t0 + 500_000,
            }),
            audio: vec![VideoTrack {
                file: MIC_FILE.into(),
                first_us: t0,
            }],
            rendered: None,
            status: "rendering".into(),
            error: None,
            muted: false,
        };
        let name = render(&meta).unwrap();
        let size = std::fs::metadata(out.join(&name)).unwrap().len();
        assert!(size > 10_000, "{size} bytes");
        // The video is copied, not encoded again: the .mp4 is the screen
        // video plus its sound (AAC, 32 kbit/s, about the FLAC's size).
        let screen = std::fs::metadata(out.join(SCREEN_FILE)).unwrap().len();
        let sound = std::fs::metadata(out.join(MIC_FILE)).unwrap().len();
        assert!(
            size < screen + 2 * sound + 100_000,
            "{size} > {screen} + 2 × {sound}"
        );
        // The meeting's audio goes: the video keeps its picture, not its sound.
        let mut meta = VideoMeta {
            rendered: Some(name.clone()),
            ..meta
        };
        assert!(mute(&mut meta));
        assert!(meta.muted);
        let muted = std::fs::metadata(out.join(&name)).unwrap().len();
        assert!(muted > 10_000 && muted < size, "{muted} vs {size}");
        assert!(!out.join(format!(".muting-{name}")).exists());
        let _ = std::fs::remove_dir_all(&out);
    }

    fn write_test_video(
        root: &Path,
        name: &str,
        started_at: chrono::DateTime<chrono::Local>,
        status: &str,
    ) -> PathBuf {
        let folder = root.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(format!("{name}.mp4")), b"fake-mp4").unwrap();
        let meta = VideoMeta {
            folder: folder.to_string_lossy().into_owned(),
            meeting_id: format!("m-{name}"),
            started_at: started_at.to_rfc3339(),
            duration_s: 60.0,
            screen: None,
            audio: Vec::new(),
            rendered: Some(format!("{name}.mp4")),
            status: status.into(),
            error: None,
            muted: false,
        };
        write_meta(&meta);
        folder
    }

    #[test]
    fn retention_deletes_expired_videos_and_keeps_fresh_and_active() {
        let root =
            std::env::temp_dir().join(format!("sokki-video-retention-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let now = chrono::Local::now();
        let expired = write_test_video(&root, "old-91d", now - chrono::Duration::days(91), "ready");
        let fresh = write_test_video(&root, "new-89d", now - chrono::Duration::days(89), "ready");
        let failed_old = write_test_video(
            &root,
            "failed-100d",
            now - chrono::Duration::days(100),
            "failed",
        );
        let recording_old = write_test_video(
            &root,
            "rec-100d",
            now - chrono::Duration::days(100),
            "recording",
        );
        let rendering_old = write_test_video(
            &root,
            "ren-100d",
            now - chrono::Duration::days(100),
            "rendering",
        );

        // 0 keeps everything forever.
        let none = apply_retention_in(&root, 0, now);
        assert!(none.is_empty());
        assert!(expired.exists());

        // Default 90 days: expired & failed_old are deleted; fresh & active stay.
        let deleted = apply_retention_in(&root, 90, now);
        assert_eq!(deleted.len(), 2);
        assert!(
            !expired.exists(),
            "91-day-old ready video should be deleted"
        );
        assert!(
            !failed_old.exists(),
            "100-day-old failed video should be deleted"
        );
        assert!(fresh.exists(), "89-day-old video should be kept");
        assert!(
            recording_old.exists(),
            "active recording must not be deleted"
        );
        assert!(rendering_old.exists(), "active render must not be deleted");

        // Shorter retention (30 days) deletes the 89-day-old video too.
        let deleted2 = apply_retention_in(&root, 30, now);
        assert_eq!(deleted2.len(), 1);
        assert!(!fresh.exists());

        let _ = std::fs::remove_dir_all(&root);
    }
}
