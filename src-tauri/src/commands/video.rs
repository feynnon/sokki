//! Tauri commands for "Meeting with screen" (`video/`). macOS and Windows;
//! elsewhere the same commands exist so the bindings match, and report that
//! screen recording is unavailable.

use tauri::AppHandle;

#[cfg(meetings)]
pub use crate::video::{VideoChanged, VideoMeta};

#[cfg(not(meetings))]
mod stubs {
    #[derive(Clone, Debug, serde::Serialize, serde::Deserialize, specta::Type)]
    pub struct VideoMeta {}
    #[derive(
        Clone, Debug, serde::Serialize, serde::Deserialize, specta::Type, tauri_specta::Event,
    )]
    pub struct VideoChanged {
        pub folder: String,
    }
}
#[cfg(not(meetings))]
pub use stubs::*;

/// What the pill says about the screen: macOS's picker is open, or what was
/// chosen there ("window", "application", "display", with the app's name on
/// macOS 15.2+). Empty when the main display is recorded without asking.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize, specta::Type, PartialEq)]
pub struct ScreenChoice {
    pub picking: bool,
    pub kind: Option<String>,
    pub name: Option<String>,
}

#[cfg(not(meetings))]
const UNAVAILABLE: &str = "Screen recording needs macOS or Windows.";

/// Starts a meeting with its screen. Returns the meeting id. Without Screen
/// Recording allowed it asks macOS first and starts the meeting by itself
/// once it is (`video::start_or_ask`; Err "screen_permission_pending"
/// meanwhile). Any other screen failure: the meeting records without it.
/// Stops with the meeting (the recording pill or `stop_meeting_recording`).
#[tauri::command]
#[specta::specta]
pub async fn start_meeting_with_screen(app: AppHandle) -> Result<String, String> {
    #[cfg(meetings)]
    {
        log::info!("Meeting with screen via the Sokki window");
        // Allowed: the meeting records at once; the screen joins it in the
        // background (`video::add_to_meeting`). Not allowed: asks first.
        return tokio::task::spawn_blocking(move || crate::video::start_or_ask(&app, None))
            .await
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(meetings))]
    {
        let _ = app;
        Err(UNAVAILABLE.into())
    }
}

/// Every meeting's screen video, newest first.
#[tauri::command]
#[specta::specta]
pub fn video_list() -> Result<Vec<VideoMeta>, String> {
    #[cfg(meetings)]
    return Ok(crate::video::list());
    #[cfg(not(meetings))]
    Err(UNAVAILABLE.into())
}

/// Shows a file or folder in Finder (Windows: Explorer, the file selected).
#[tauri::command]
#[specta::specta]
pub fn video_reveal(path: String) -> Result<(), String> {
    #[cfg(windows)]
    let child = {
        use std::os::windows::process::CommandExt;
        // Explorer's own quoting: the whole switch is one argument.
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", path.replace('/', "\\")))
            .spawn()
    };
    #[cfg(not(windows))]
    let child = std::process::Command::new("open")
        .arg("-R")
        .arg(&path)
        .spawn();
    child.map(|_| ()).map_err(|e| e.to_string())
}

/// Whether this Mac lets Sokki record the screen. Never asks.
#[tauri::command]
#[specta::specta]
pub fn screen_permission() -> bool {
    #[cfg(meetings)]
    return crate::video::screen_allowed();
    #[cfg(not(meetings))]
    false
}

/// The Screen Recording dialog that is up (Robin's pick B, 8.12.2026):
/// Some(a meeting records), None when there is none. For a window that
/// loaded after the "screen-permission-ask" event.
#[tauri::command]
#[specta::specta]
pub fn screen_permission_asking() -> Option<bool> {
    #[cfg(meetings)]
    return crate::video::asking_now();
    #[cfg(not(meetings))]
    None
}

/// The dialog's answer: "allow" asks macOS, "later" asks nothing more.
#[tauri::command]
#[specta::specta]
pub fn screen_permission_answer(app: AppHandle, answer: String) {
    #[cfg(meetings)]
    crate::video::answer_permission(&app, &answer);
    #[cfg(not(meetings))]
    let _ = (app, answer);
}

/// Setup showed its Screen Recording row: no launch asks for it again,
/// whatever the answer (Robin 8.12.2026: "Ruhe geben").
#[tauri::command]
#[specta::specta]
pub fn screen_permission_offered() {
    #[cfg(meetings)]
    crate::video::mark_offered();
}

/// "Sokki isn't in the list": opens System Settings › Screen Recording and
/// shows Sokki.app in the Finder, to add it with "+" or by dragging it in.
#[tauri::command]
#[specta::specta]
pub fn screen_permission_reveal() {
    #[cfg(target_os = "macos")]
    crate::video::reveal_for_settings();
}

/// Asks macOS for Screen Recording (its own prompt, or System Settings when
/// declined before). True when it is already allowed; once allowed, macOS
/// asks to quit and reopen Sokki.
#[tauri::command]
#[specta::specta]
pub async fn request_screen_permission() -> Result<bool, String> {
    #[cfg(meetings)]
    return tokio::task::spawn_blocking(crate::video::request_screen)
        .await
        .map_err(|e| e.to_string());
    #[cfg(not(meetings))]
    Err(UNAVAILABLE.into())
}

/// The recording pill's screen button: adds the screen to the meeting that
/// records, or takes it out again (Robin's pick A, 7.12.2026). Returns
/// whether the screen is in now. "screen_not_allowed": the meeting goes on
/// without it, and Sokki's window comes forward with the dialog that offers
/// to allow it, once per meeting (`video::ask_for_permission`).
#[tauri::command]
#[specta::specta]
pub fn toggle_meeting_screen(app: AppHandle) -> Result<bool, String> {
    #[cfg(meetings)]
    {
        let begun = std::time::Instant::now();
        let r = crate::video::toggle(&app);
        log::info!(
            "Recording pill: screen button -> {r:?} ({} ms)",
            begun.elapsed().as_millis()
        );
        return r;
    }
    #[cfg(not(meetings))]
    {
        let _ = app;
        Err(UNAVAILABLE.into())
    }
}

/// Whether the meeting that records has its screen in (or starting); None
/// where the screen can't be recorded at all (the pill shows no button).
#[tauri::command]
#[specta::specta]
pub fn meeting_screen_on(app: AppHandle) -> Option<bool> {
    #[cfg(meetings)]
    {
        use std::sync::Arc;
        use tauri::Manager;
        return Some(
            app.state::<Arc<crate::meeting::MeetingManager>>()
                .active_id()
                .is_some_and(|id| crate::video::recording_for(&app, &id)),
        );
    }
    #[cfg(not(meetings))]
    {
        let _ = app;
        None
    }
}

/// What the screen video of the meeting that records shows, for the pill:
/// macOS's picker is open, or what was chosen there.
#[tauri::command]
#[specta::specta]
pub fn meeting_screen_choice(app: AppHandle) -> ScreenChoice {
    #[cfg(meetings)]
    {
        use std::sync::Arc;
        use tauri::Manager;
        return app.state::<Arc<crate::video::VideoManager>>().choice();
    }
    #[cfg(not(meetings))]
    {
        let _ = app;
        ScreenChoice::default()
    }
}
