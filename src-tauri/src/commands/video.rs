//! Tauri commands for "Meeting with screen" (`video/`). macOS only;
//! elsewhere the same commands exist so the bindings match, and report that
//! screen recording is unavailable.

use tauri::AppHandle;

#[cfg(target_os = "macos")]
pub use crate::video::{VideoChanged, VideoMeta};

#[cfg(not(target_os = "macos"))]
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
#[cfg(not(target_os = "macos"))]
pub use stubs::*;

#[cfg(not(target_os = "macos"))]
const UNAVAILABLE: &str = "Screen recording needs macOS.";

/// Starts a meeting with its screen. Returns the meeting id. If the screen
/// can't be recorded (not allowed yet, or any other failure), the meeting
/// records without it: a meeting is never lost.
/// Stops with the meeting (the recording pill or `stop_meeting_recording`).
#[tauri::command]
#[specta::specta]
pub async fn start_meeting_with_screen(app: AppHandle) -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        log::info!("Meeting with screen via the Sokki window");
        return tokio::task::spawn_blocking(move || {
            crate::video::start(&app, None).or_else(|e| {
                // Without Screen Recording, the bar offers to allow it once
                // the meeting ends (`screen_offer`).
                log::warn!("Meeting with screen: {e}; recording the meeting without it");
                crate::meeting::start_meeting(&app, None)
            })
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Err(UNAVAILABLE.into())
    }
}

/// Every meeting's screen video, newest first.
#[tauri::command]
#[specta::specta]
pub fn video_list() -> Result<Vec<VideoMeta>, String> {
    #[cfg(target_os = "macos")]
    return Ok(crate::video::list());
    #[cfg(not(target_os = "macos"))]
    Err(UNAVAILABLE.into())
}

/// Shows a file or folder in Finder.
#[tauri::command]
#[specta::specta]
pub fn video_reveal(path: String) -> Result<(), String> {
    std::process::Command::new("open")
        .arg("-R")
        .arg(&path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Whether this Mac lets Sokki record the screen. Never asks.
#[tauri::command]
#[specta::specta]
pub fn screen_permission() -> bool {
    #[cfg(target_os = "macos")]
    return crate::video::screen_allowed();
    #[cfg(not(target_os = "macos"))]
    false
}

/// A meeting just recorded without its screen because Screen Recording
/// isn't allowed: the idle bar offers "Allow now". False once allowed or
/// dismissed.
#[tauri::command]
#[specta::specta]
pub fn screen_offer() -> bool {
    #[cfg(target_os = "macos")]
    return crate::video::SCREEN_SKIPPED.load(std::sync::atomic::Ordering::Relaxed)
        && !crate::video::screen_allowed();
    #[cfg(not(target_os = "macos"))]
    false
}

/// The bar's offer is closed (X, or "Allow now" was pressed).
#[tauri::command]
#[specta::specta]
pub fn screen_offer_dismiss() {
    #[cfg(target_os = "macos")]
    crate::video::SCREEN_SKIPPED.store(false, std::sync::atomic::Ordering::Relaxed);
}

/// Asks macOS for Screen Recording (its own prompt, or System Settings when
/// declined before). True when it is already allowed; once allowed, macOS
/// asks to quit and reopen Sokki.
#[tauri::command]
#[specta::specta]
pub async fn request_screen_permission() -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    return tokio::task::spawn_blocking(crate::video::request_screen)
        .await
        .map_err(|e| e.to_string());
    #[cfg(not(target_os = "macos"))]
    Err(UNAVAILABLE.into())
}
