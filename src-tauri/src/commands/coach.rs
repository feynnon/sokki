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
pub(crate) fn sends_to(provider: &str) -> Option<String> {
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

/// The person's newest profile, as the page shows it.
#[derive(Debug, Clone, Serialize, Type)]
pub struct CoachProfileView {
    /// The fragment, cleaned when it was written; the page cleans it again
    /// and shows it without JavaScript.
    pub html: String,
    pub created_ms: f64,
    pub model: String,
    pub meetings: u32,
    /// The oldest and newest meeting it read (Unix ms).
    pub from_ms: Option<f64>,
    pub to_ms: Option<f64>,
    pub cites_kept: u32,
    /// Quotes the model gave that aren't in the transcript (shown struck).
    pub cites_unverified: u32,
}

/// "Profil · Du" on the Coach page.
#[derive(Debug, Clone, Serialize, Type)]
pub struct CoachProfilePage {
    pub profile: Option<CoachProfileView>,
    /// A profile is being written now.
    pub running: bool,
    /// The coach is on and the language model ready, so one can be written.
    pub can_write: bool,
    /// Why the last one couldn't be written, until one is.
    pub error: Option<String>,
    /// When the next one is written on its own (Unix ms).
    pub next_ms: Option<f64>,
    /// Who reads the meetings for it, as on the page's privacy line.
    pub sends_to: Option<String>,
}

fn profile_page(app: &AppHandle) -> CoachProfilePage {
    let latest = crate::coach::profile_dir(app).and_then(|d| sokki_engine::profile::latest(&d));
    let settings = crate::settings::get_settings(app);
    CoachProfilePage {
        next_ms: latest
            .as_ref()
            .map(|p| (p.created_ms + sokki_engine::profile::EVERY_DAYS * 86_400_000) as f64),
        profile: latest.map(|p| CoachProfileView {
            html: p.html,
            created_ms: p.created_ms as f64,
            model: p.model,
            meetings: p.meeting_ids.len() as u32,
            from_ms: p.from_ms.map(|v| v as f64),
            to_ms: p.to_ms.map(|v| v as f64),
            cites_kept: (p.cites.kept + p.cites.moved) as u32,
            cites_unverified: p.cites.unverified as u32,
        }),
        running: crate::coach::profile_running(),
        can_write: crate::coach::can_read(app),
        error: crate::coach::profile_error(),
        sends_to: sends_to(&settings.meetings.llm_provider),
    }
}

/// The person's profile. Starts the weekly one in the background when it
/// is due; never waits for it.
#[tauri::command]
#[specta::specta]
pub async fn coach_profile(app: AppHandle) -> Result<CoachProfilePage, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::coach::profile_start(&app, true);
        profile_page(&app)
    })
    .await
    .map_err(|e| e.to_string())
}

/// "Neu schreiben": writes a new profile in the background; returns at once.
#[tauri::command]
#[specta::specta]
pub async fn coach_profile_rewrite(app: AppHandle) -> Result<CoachProfilePage, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::coach::profile_start(&app, false);
        profile_page(&app)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Sokki's own profile prompt, shown in Einstellungen › Coach when the
/// person has none of their own (`meetings.coach_profile_prompt` empty).
#[tauri::command]
#[specta::specta]
pub fn coach_default_prompt() -> String {
    sokki_engine::profile::DEFAULT_PROMPT.to_string()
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
