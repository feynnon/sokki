//! Commands for the "Your data" page (`crate::voice_data`).

use crate::voice_data::{self, CommunityTotal, VoiceDataStats};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

/// How much of the user's own data is kept, and the two choices.
#[tauri::command]
#[specta::specta]
pub fn voice_data_stats(app: AppHandle) -> Result<VoiceDataStats, String> {
    voice_data::stats(&app).map_err(|e| format!("{e:#}"))
}

/// The user's own switch for one choice on "Your data" ("Help improve
/// Sokki", "Share all my recordings", "Ask me when there's a buyer", "Share my
/// typos"). There
/// is no command that sets all three: only the switch the user touched
/// changes.
#[tauri::command]
#[specta::specta]
pub fn voice_data_set_choice(
    app: AppHandle,
    choice: voice_data::Choice,
    on: bool,
) -> Result<(), String> {
    voice_data::set_choice(&app, choice, on).map_err(|e| format!("{e:#}"))
}

/// Whether the card "Sokki besser machen?" shows now (`crate::optin`).
#[tauri::command]
#[specta::specta]
pub fn optin_due(app: AppHandle) -> bool {
    crate::optin::due(&app)
}

/// The card was shown: one of the at most two asks is used.
#[tauri::command]
#[specta::specta]
pub fn optin_shown(app: AppHandle) {
    crate::optin::shown(&app);
}

/// The card's answer. "Yes" turns on "Send error reports" and "Share
/// usage"; "No" changes nothing and stays on this Mac.
#[tauri::command]
#[specta::specta]
pub fn optin_answer(app: AppHandle, yes: bool) {
    crate::optin::answer(&app, yes);
}

/// Whether setup asks (once, only if nothing was asked or turned on).
#[tauri::command]
#[specta::specta]
pub fn optin_setup_due(app: AppHandle) -> bool {
    crate::optin::setup_due(&app)
}

/// Setup's answer; `None`: went on without answering (counts as no).
#[tauri::command]
#[specta::specta]
pub fn optin_setup_answer(app: AppHandle, yes: Option<bool>) {
    crate::optin::setup_answer(&app, yes);
}

/// Whether to offer "Send this error to Sokki?": only with "Send error
/// reports" off (with it on, the daily report carries the error) and a
/// counter in this build.
#[tauri::command]
#[specta::specta]
pub fn error_report_offer(app: AppHandle) -> bool {
    voice_data::counter_url().is_some() && !voice_data::errors_on(&app)
}

/// Sends one report of this one error (or crash), because the user pressed
/// "Send" on it: consent for this case only. `code` is the notice's code
/// or "crash"; `detail` what the notice showed.
#[tauri::command]
#[specta::specta]
pub fn send_error_report(app: AppHandle, code: String, detail: Option<String>) {
    let code: String = code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(40)
        .collect();
    let what = if code == "crash" {
        // What the crash offer read: kind, place in Sokki's code, version.
        let crash = OFFERED_CRASH
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        serde_json::json!({ "code": code, "crash": crash })
    } else {
        let detail = detail.map(|d| voice_data::scrub_line(&d));
        serde_json::json!({ "code": code, "detail": detail })
    };
    voice_data::send_one_report(&app, what);
}

/// The crash [`crash_report_offer`] last offered, until "Send" or the next
/// start.
static OFFERED_CRASH: std::sync::Mutex<Option<serde_json::Value>> = std::sync::Mutex::new(None);

/// A crash since the last start, offered once: "Sokki quit unexpectedly.
/// Send the crash report?" Only when the offer applies (see
/// [`error_report_offer`]); with "Send error reports" on, the daily report
/// carries it.
#[tauri::command]
#[specta::specta]
pub fn crash_report_offer(app: AppHandle) -> bool {
    // Marked as offered either way, so it isn't asked about later.
    let crash = crate::usage::new_crash(&app);
    if !error_report_offer(app.clone()) {
        return false;
    }
    let offered = crash.is_some();
    *OFFERED_CRASH.lock().unwrap_or_else(|e| e.into_inner()) = crash;
    offered
}

/// A setup screen was shown: counted on this Mac for "Help improve Sokki"
/// (`crate::usage`). Names other than setup's screens are ignored.
#[tauri::command]
#[specta::specta]
pub fn usage_setup_step(app: AppHandle, step: String) {
    crate::test_mic::note_setup_step(&step);
    crate::usage::setup_step(&app, &step);
}

/// Deletes every kept recording on this Mac.
#[tauri::command]
#[specta::specta]
pub fn voice_data_delete(app: AppHandle) -> Result<(), String> {
    voice_data::delete_all(&app).map_err(|e| format!("{e:#}"))
}

/// Deletes everything the counter holds of this install. `true`: some of it
/// is still being deleted (the counter finishes over the next days).
#[tauri::command]
#[specta::specta]
pub async fn voice_data_forget(app: AppHandle) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || voice_data::forget(&app))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

/// Answers the current buyer message: "interested" or "no".
#[tauri::command]
#[specta::specta]
pub async fn voice_data_answer_buyer(app: AppHandle, answer: String) -> Result<(), String> {
    if !["interested", "no"].contains(&answer.as_str()) {
        return Err(format!("Unknown answer: {answer}"));
    }
    tauri::async_runtime::spawn_blocking(move || voice_data::answer_buyer(&app, &answer))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

/// The total over all counted installs; `None` without a counter or offline.
#[tauri::command]
#[specta::specta]
pub async fn voice_data_community() -> Result<Option<CommunityTotal>, String> {
    tauri::async_runtime::spawn_blocking(voice_data::community_total)
        .await
        .map_err(|e| e.to_string())
}

/// Opens the folder with the kept recordings in Finder.
#[tauri::command]
#[specta::specta]
pub fn voice_data_open_folder(app: AppHandle) -> Result<(), String> {
    let stats = voice_data::stats(&app).map_err(|e| format!("{e:#}"))?;
    std::fs::create_dir_all(&stats.folder).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(stats.folder, None::<String>)
        .map_err(|e| e.to_string())
}

/// "Your data": hours, words dictated and meetings, all time.
#[tauri::command]
#[specta::specta]
pub async fn usage_totals(app: AppHandle) -> Result<crate::milestones::Totals, String> {
    tauri::async_runtime::spawn_blocking(move || crate::milestones::totals(&app))
        .await
        .map_err(|e| e.to_string())
}

/// The important message from Sokki to show in the window now, if any.
#[tauri::command]
#[specta::specta]
pub fn pending_message(app: AppHandle) -> Result<Option<voice_data::MessageView>, String> {
    voice_data::pending_message(&app).map_err(|e| format!("{e:#}"))
}

/// Answers the message window: "later" (again in a day) or "done".
#[tauri::command]
#[specta::specta]
pub fn answer_message(app: AppHandle, id: i64, answer: String) -> Result<(), String> {
    voice_data::answer_message(&app, id, &answer).map_err(|e| format!("{e:#}"))
}

/// Test mode (`SOKKI_TEST_FIRST_RUN`): setup simulates macOS's permissions
/// instead of asking for them, so a fresh install is tested without a
/// permission window (`scripts/test-first-run.sh`).
#[tauri::command]
#[specta::specta]
pub fn test_simulated_permissions() -> bool {
    crate::test_mic::simulated_permissions()
}
