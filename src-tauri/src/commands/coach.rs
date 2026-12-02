//! The Coach page and the margin notes (`crate::coach`): patterns over the
//! last days, you and one person, one meeting's marks, feedback, and
//! reading older meetings. Reads `index.sqlite` on the search's cached
//! connection, never on the main thread; nothing here waits for a model.

use serde::Serialize;
use sokki_index::coach::{self, CoachMarkRow, CoachOverview, CoachPersonView};
use specta::Type;
use tauri::AppHandle;

use super::search::with_index;
use crate::coach::CoachProgress;

/// What the Coach page shows.
#[derive(Debug, Clone, Serialize, Type)]
pub struct CoachPage {
    pub overview: CoachOverview,
    pub backfill: CoachProgress,
    pub enabled: bool,
    /// Who reads the transcripts when the model is a cloud API or a CLI
    /// ("Anthropic", "OpenAI", "OpenRouter"); null when it runs on this Mac.
    pub sends_to: Option<String>,
}

/// The company a provider sends transcripts to, if it leaves the Mac.
fn sends_to(provider: &str) -> Option<String> {
    let name = match provider.trim() {
        "anthropic" | "claude_cli" => "Anthropic",
        "openai" | "codex_cli" => "OpenAI",
        "openrouter" => "OpenRouter",
        // Whichever provider the person signed in to in OpenCode.
        "opencode_cli" => "OpenCode",
        _ => return None,
    };
    Some(name.to_string())
}

fn since(days: u32) -> Option<i64> {
    (days > 0).then(|| chrono::Utc::now().timestamp_millis() - days as i64 * 86_400_000)
}

/// Your patterns over the last `days` (0: all), and who you share
/// meetings with.
#[tauri::command]
#[specta::specta]
pub async fn coach_overview(app: AppHandle, days: u32) -> Result<CoachPage, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let t = std::time::Instant::now();
        let overview = with_index(&app, |ix| coach::overview(ix, since(days)))?;
        log::debug!(
            "Coach: page read in {:.1} ms",
            t.elapsed().as_secs_f64() * 1000.0
        );
        let settings = crate::settings::get_settings(&app);
        Ok(CoachPage {
            overview,
            backfill: crate::coach::progress(),
            enabled: settings.meetings.coach_enabled,
            sends_to: sends_to(&settings.meetings.llm_provider),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// You and one person: your patterns with them vs otherwise, and theirs.
#[tauri::command]
#[specta::specta]
pub async fn coach_person(
    app: AppHandle,
    person_id: String,
    days: u32,
) -> Result<CoachPersonView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        with_index(&app, |ix| coach::person(ix, &person_id, since(days)))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// One meeting's marks, for the margin notes in its transcript.
#[tauri::command]
#[specta::specta]
pub async fn meeting_coach_marks(
    app: AppHandle,
    meeting_id: String,
) -> Result<Vec<CoachMarkRow>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        with_index(&app, |ix| coach::meeting_marks(ix, &meeting_id))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// "Trifft zu" ("fits"), "Trifft nicht zu" ("wrong", hides the mark), or
/// null to take it back.
#[tauri::command]
#[specta::specta]
pub async fn coach_feedback(
    app: AppHandle,
    meeting_id: String,
    at_ms: f64,
    code: String,
    feedback: Option<String>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::coach::feedback(
            &app,
            &meeting_id,
            at_ms.round() as i64,
            &code,
            feedback.as_deref(),
        )
        .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// "Ältere Meetings auswerten": starts reading every meeting the coach has
/// not read, in the background; returns at once with the progress.
#[tauri::command]
#[specta::specta]
pub fn coach_backfill(app: AppHandle) -> CoachProgress {
    crate::coach::backfill(&app)
}

#[cfg(test)]
mod tests {
    use super::sends_to;

    #[test]
    fn sends_to_names_the_company_only_off_the_mac() {
        assert_eq!(sends_to("claude_cli").as_deref(), Some("Anthropic"));
        assert_eq!(sends_to("anthropic").as_deref(), Some("Anthropic"));
        assert_eq!(sends_to("codex_cli").as_deref(), Some("OpenAI"));
        assert_eq!(sends_to("openrouter").as_deref(), Some("OpenRouter"));
        assert_eq!(sends_to("builtin"), None);
        assert_eq!(sends_to("local"), None);
    }
}
