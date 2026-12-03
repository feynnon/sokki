//! The coach in the app: after a meeting's note is ready, the language
//! model set for summaries reads the transcript once and marks moments
//! where someone showed a conversation pattern (`sokki_engine::coach`).
//! The marks go to `coach.jsonl` next to the meeting's audio, then into the
//! index, and the Coach page reads them from there.
//!
//! Lowest priority of all background work: it waits while a meeting
//! records and takes its turn after every meeting and summary being
//! processed (`meeting::process::take_turn`), on its own thread. Nothing
//! here runs on the main thread or holds up a click.

use anyhow::{bail, Context, Result};
use serde::Serialize;
use sokki_api::CoachReport;
use sokki_engine::coach as engine;
use specta::Type;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

/// Sent when a meeting's marks changed (read, or feedback given), and while
/// "Ältere Meetings auswerten" runs.
#[derive(Clone, Debug, Serialize, serde::Deserialize, Type, Event)]
pub struct CoachChanged {
    pub meeting_id: Option<String>,
}

/// "Ältere Meetings auswerten": how far it is.
#[derive(Clone, Debug, Serialize, Type, PartialEq)]
pub struct CoachProgress {
    pub running: bool,
    pub done: u32,
    pub total: u32,
}

static BACKFILL: AtomicBool = AtomicBool::new(false);
static DONE: AtomicU32 = AtomicU32::new(0);
static TOTAL: AtomicU32 = AtomicU32::new(0);

pub fn progress() -> CoachProgress {
    CoachProgress {
        running: BACKFILL.load(Ordering::SeqCst),
        done: DONE.load(Ordering::SeqCst),
        total: TOTAL.load(Ordering::SeqCst),
    }
}

fn changed(app: &AppHandle, meeting_id: Option<&str>) {
    let _ = CoachChanged {
        meeting_id: meeting_id.map(str::to_string),
    }
    .emit(app);
}

/// Why the coach can't read now, if it can't.
fn not_ready(app: &AppHandle) -> Option<&'static str> {
    let s = crate::settings::get_settings(app);
    if !s.meetings.coach_enabled {
        return Some("the coach is off (meetings.coach_enabled)");
    }
    if !s.meetings.summary_enabled {
        return Some("summaries are off, so there is no language model for the coach");
    }
    let engine = crate::meeting::process::engine_settings(&s);
    if !sokki_engine::llm::is_ready(&engine.llm, &engine.user_name) {
        return Some("the language model is not ready");
    }
    // The coach has no fallback: it reads the meeting after the reset.
    if sokki_engine::llm::cli_limited_until(&engine.llm).is_some() {
        return Some("the CLI's usage limit is used up until it resets");
    }
    None
}

/// Whether the coach can use the language model now.
pub fn can_read(app: &AppHandle) -> bool {
    not_ready(app).is_none()
}

/// Waits while a meeting records: the coach never runs next to one.
fn wait_for_quiet() {
    while crate::meeting::priority::recording() {
        std::thread::sleep(Duration::from_secs(5));
    }
}

/// Reads one meeting now, on the calling (background) thread, holding the
/// processing turn. `Ok(None)`: read before (and not `again`).
fn read_one(app: &AppHandle, id: &str, again: bool) -> Result<Option<engine::Outcome>> {
    let paths = crate::local_index::paths(app).context("no app data folder")?;
    let dir = paths.meetings_dir.join(id);
    if !again && sokki_index::coach::has_run(&dir) {
        return Ok(None);
    }
    if !dir.is_dir() {
        bail!("no meeting {id}");
    }
    wait_for_quiet();
    let _turn = crate::meeting::process::take_turn();
    if let Some(why) = not_ready(app) {
        bail!("{why}");
    }
    // The index has the transcript as the note shows it now.
    crate::local_index::sync_meeting(app, id);
    let s = crate::settings::get_settings(app);
    let llm_settings = crate::meeting::process::engine_settings(&s).llm;
    let t0 = Instant::now();
    let model = sokki_engine::llm::open_with(
        &llm_settings,
        &s.meetings.user_name,
        crate::meeting::priority::recording(),
    )?;
    let cfg = model.config();
    let name = if cfg.model.is_empty() {
        s.meetings.llm_provider.clone()
    } else {
        cfg.model.clone()
    };
    let llm = meeting_core::summary::LlmSummarizer::new(cfg.clone());
    let mut chat = |system: &str, user: &str| llm.chat_plain(system, user);
    let ix = sokki_index::Index::open(&paths.index)?;
    let out = engine::run_meeting(&ix, id, &dir, &mut chat, engine::budget(&cfg), &name)?;
    drop(model);
    log::info!(
        "Coach: meeting {id} read in {:.1} s ({} turns, {} requests): {} marks kept, {} proposed, {} dropped ({} quote not found, {} unknown code, {} no such turn, {} second on a turn)",
        t0.elapsed().as_secs_f64(),
        out.turns,
        out.requests,
        out.marks.len(),
        out.proposed,
        out.dropped.total(),
        out.dropped.quote_not_found,
        out.dropped.unknown_code,
        out.dropped.no_turn,
        out.dropped.second_on_turn
    );
    crate::local_index::sync_meeting(app, id);
    changed(app, Some(id));
    Ok(Some(out))
}

/// After a meeting's note is ready (and after a summary added later): reads
/// it in the background, once.
pub fn after_note(app: &AppHandle, id: &str) {
    let store = app.state::<std::sync::Arc<crate::meeting::store::MeetingStore>>();
    if store.get(id).is_some_and(|r| r.sample) {
        return;
    }
    if let Some(why) = not_ready(app) {
        log::info!("Coach: not reading meeting {id}: {why}");
        return;
    }
    let app = app.clone();
    let id = id.to_string();
    let _ = std::thread::Builder::new()
        .name(format!("coach-{id}"))
        .spawn(move || {
            crate::meeting::priority::follow_recording();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                read_one(&app, &id, false)
            }));
            match r {
                Ok(Ok(_)) => {}
                Ok(Err(e)) => log::warn!("Coach: meeting {id} not read: {e:#}"),
                Err(_) => log::warn!("Coach: meeting {id} not read: it panicked"),
            }
            // The weekly profile, when it is due.
            profile_start(&app, true);
        });
}

/// The meetings the index has that the coach has not read, newest first.
fn unread(app: &AppHandle) -> Result<Vec<String>> {
    let paths = crate::local_index::paths(app).context("no app data folder")?;
    let ix = sokki_index::Index::open(&paths.index)?;
    sokki_index::sync(&ix, &paths)?;
    // The index leaves the sample meeting out.
    sokki_index::coach::unread_meetings(&ix)
}

/// Reads the meetings one after another, counting progress. Stops when the
/// coach is turned off or can't read.
fn read_all(app: &AppHandle, ids: &[String], again: bool) -> CoachReport {
    let mut report = CoachReport::default();
    for id in ids {
        if let Some(why) = not_ready(app) {
            report.skipped.push(format!("{id}: {why}"));
            break;
        }
        match read_one(app, id, again) {
            Ok(Some(out)) => {
                report.meetings += 1;
                report.marks += out.marks.len();
                report.dropped += out.dropped.total();
            }
            Ok(None) => report.skipped.push(format!("{id}: read before")),
            Err(e) => {
                log::warn!("Coach: meeting {id} not read: {e:#}");
                report.skipped.push(format!("{id}: {e:#}"));
            }
        }
        DONE.fetch_add(1, Ordering::SeqCst);
        changed(app, None);
    }
    report
}

/// "Ältere Meetings auswerten": reads every unread meeting in the
/// background. Returns at once; a second call while it runs does nothing.
pub fn backfill(app: &AppHandle) -> CoachProgress {
    if BACKFILL.swap(true, Ordering::SeqCst) {
        return progress();
    }
    DONE.store(0, Ordering::SeqCst);
    TOTAL.store(0, Ordering::SeqCst);
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("coach-backfill".into())
        .spawn(move || {
            crate::meeting::priority::follow_recording();
            let t0 = Instant::now();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let ids = unread(&app)?;
                TOTAL.store(ids.len() as u32, Ordering::SeqCst);
                changed(&app, None);
                anyhow::Ok(read_all(&app, &ids, false))
            }));
            match r {
                Ok(Ok(rep)) => log::info!(
                    "Coach: older meetings read in {:.0} s: {} meetings, {} marks, {} dropped, {} skipped",
                    t0.elapsed().as_secs_f64(),
                    rep.meetings,
                    rep.marks,
                    rep.dropped,
                    rep.skipped.len()
                ),
                Ok(Err(e)) => log::warn!("Coach: reading older meetings failed: {e:#}"),
                Err(_) => log::warn!("Coach: reading older meetings panicked"),
            }
            BACKFILL.store(false, Ordering::SeqCst);
            changed(&app, None);
        });
    if spawned.is_err() {
        BACKFILL.store(false, Ordering::SeqCst);
    }
    progress()
}

/// `sokki coach run [ID|--all] [--again]`: reads now and answers when done.
pub fn run_now(app: &AppHandle, meeting: Option<String>, again: bool) -> Result<CoachReport> {
    if let Some(why) = not_ready(app) {
        bail!("{why}");
    }
    let ids = match meeting {
        Some(id) => vec![id],
        None => unread(app)?,
    };
    crate::meeting::priority::follow_recording();
    Ok(read_all(app, &ids, again))
}

/// "Trifft zu" / "Trifft nicht zu" on a mark: kept in its `coach.jsonl`.
pub fn feedback(
    app: &AppHandle,
    meeting_id: &str,
    at_ms: i64,
    code: &str,
    feedback: Option<&str>,
) -> Result<()> {
    if let Some(f) = feedback {
        if f != sokki_index::coach::FEEDBACK_FITS && f != sokki_index::coach::FEEDBACK_WRONG {
            bail!("unknown feedback {f:?}");
        }
    }
    let paths = crate::local_index::paths(app).context("no app data folder")?;
    let dir = paths.meetings_dir.join(meeting_id);
    if !sokki_index::coach::set_feedback(&dir, at_ms, code, feedback)? {
        bail!("no such mark");
    }
    log::info!(
        "Coach: feedback {} on a {code} mark in meeting {meeting_id}",
        feedback.unwrap_or("cleared")
    );
    crate::local_index::sync_meeting(app, meeting_id);
    changed(app, Some(meeting_id));
    Ok(())
}

// ------------------------------------------------------------ the profile

/// The coach's weekly profile of the person (`sokki_engine::profile`):
/// written on its own once a week, or when the person presses "Neu
/// schreiben" / runs `sokki coach profile --again`. Same rules as reading a
/// meeting: off with the coach, waits while a meeting records, holds the
/// processing turn, on its own thread.
static PROFILE_RUNNING: AtomicBool = AtomicBool::new(false);
static PROFILE_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The folder with every version of the person's profile.
pub fn profile_dir(app: &AppHandle) -> Option<std::path::PathBuf> {
    let data = app.path().app_data_dir().ok()?;
    Some(sokki_engine::profile::dir(
        &data.join("coach").join("profiles"),
        "me",
    ))
}

pub fn profile_running() -> bool {
    PROFILE_RUNNING.load(Ordering::SeqCst)
}

/// Why the last profile couldn't be written, until one is.
pub fn profile_error() -> Option<String> {
    PROFILE_ERROR.lock().ok().and_then(|e| e.clone())
}

fn set_profile_error(e: Option<String>) {
    if let Ok(mut g) = PROFILE_ERROR.lock() {
        *g = e;
    }
}

/// Writes and stores a new profile now, on the calling (background) thread.
fn write_profile(app: &AppHandle) -> Result<(sokki_engine::profile::Profile, std::path::PathBuf)> {
    use sokki_engine::profile;
    let dir = profile_dir(app).context("no app data folder")?;
    let paths = crate::local_index::paths(app).context("no app data folder")?;
    wait_for_quiet();
    let _turn = crate::meeting::process::take_turn();
    if let Some(why) = not_ready(app) {
        bail!("{why}");
    }
    let ix = sokki_index::Index::open(&paths.index)?;
    sokki_index::sync(&ix, &paths)?;
    let meetings = profile::read_meetings(&ix, profile::MEETINGS)?;
    if meetings.is_empty() {
        bail!("no meeting with the person's own voice yet");
    }
    let s = crate::settings::get_settings(app);
    let mut m = s.meetings.clone();
    profile_model(&mut m);
    let llm_settings = crate::meeting::process::llm_settings(&m, &s.post_process_api_keys);
    let t0 = Instant::now();
    let model = sokki_engine::llm::open_with(
        &llm_settings,
        &s.meetings.user_name,
        crate::meeting::priority::recording(),
    )?;
    let cfg = model.config();
    let name = if cfg.model.is_empty() {
        m.llm_provider.clone()
    } else {
        cfg.model.clone()
    };
    let llm = meeting_core::summary::LlmSummarizer::new(cfg.clone());
    let mut chat = |system: &str, user: &str| llm.chat_plain(system, user);
    let p = profile::write(
        &meetings,
        profile::Writer {
            chat: &mut chat,
            budget_tokens: engine::budget(&cfg),
            model: &name,
            provider: &m.llm_provider,
            prompt: &s.meetings.coach_profile_prompt,
        },
        chrono::Local::now(),
    )?;
    drop(model);
    let path = profile::save(&dir, &p)?;
    log::info!(
        "Coach: profile written in {:.1} s from {} meetings ({} left out for the context), {} bytes of HTML; cites {} kept, {} moved, {} not in the transcript",
        t0.elapsed().as_secs_f64(),
        p.meeting_ids.len(),
        p.left_out,
        p.html.len(),
        p.cites.kept,
        p.cites.moved,
        p.cites.unverified
    );
    Ok((p, path))
}

/// Runs `f` as the one profile job, catching a panic; false when one runs.
fn profile_job<T>(app: &AppHandle, f: impl FnOnce() -> Result<T>) -> Option<Result<T>> {
    if PROFILE_RUNNING.swap(true, Ordering::SeqCst) {
        return None;
    }
    changed(app, None);
    let r = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(_) => Err(anyhow::anyhow!("it panicked")),
    };
    match &r {
        Ok(_) => set_profile_error(None),
        Err(e) => {
            log::warn!("Coach: profile not written: {e:#}");
            set_profile_error(Some(format!("{e:#}")));
        }
    }
    PROFILE_RUNNING.store(false, Ordering::SeqCst);
    changed(app, None);
    Some(r)
}

/// The profile's own model (`meetings.coach_profile_model`, "provider|model"
/// as the model picker names it) in place of the summary's; empty keeps the
/// summary's.
fn profile_model(m: &mut crate::settings::MeetingSettings) {
    let pick = m.coach_profile_model.trim().to_string();
    if pick.is_empty() {
        return;
    }
    let (provider, model) = pick.split_once('|').unwrap_or((pick.as_str(), ""));
    m.llm_provider = provider.to_string();
    match provider {
        "builtin" => {}
        "local" => m.llm_model = model.to_string(),
        p if sokki_engine::llm::CLI_PROVIDERS.contains(&p) => m.cli_model = model.to_string(),
        _ => m.cloud_model = model.to_string(),
    }
}

/// Starts writing a profile in the background. `only_if_due`: only when the
/// newest is a week old (the weekly run). Returns at once; true when it
/// started.
pub fn profile_start(app: &AppHandle, only_if_due: bool) -> bool {
    if profile_running() || not_ready(app).is_some() {
        return false;
    }
    if only_if_due {
        if !crate::settings::get_settings(app)
            .meetings
            .coach_profile_auto
        {
            return false;
        }
        let Some(dir) = profile_dir(app) else {
            return false;
        };
        let now = chrono::Utc::now().timestamp_millis();
        // A failed weekly run is tried again after a day, not after every note.
        if !sokki_engine::profile::due(&dir, now) || profile_error().is_some() && !retry_due(now) {
            return false;
        }
    }
    let app = app.clone();
    std::thread::Builder::new()
        .name("coach-profile".into())
        .spawn(move || {
            crate::meeting::priority::follow_recording();
            LAST_TRY.store(chrono::Utc::now().timestamp_millis(), Ordering::SeqCst);
            let _ = profile_job(&app, || write_profile(&app));
        })
        .is_ok()
}

static LAST_TRY: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

fn retry_due(now_ms: i64) -> bool {
    now_ms - LAST_TRY.load(Ordering::SeqCst) >= 86_400_000
}

/// `sokki coach profile [--again]`: the newest profile, or (when none is
/// there, it is a week old, or `again`) a new one written now, with the
/// folder of every version. The bool says whether it was written now.
pub fn profile_now(
    app: &AppHandle,
    again: bool,
) -> Result<(sokki_engine::profile::Profile, std::path::PathBuf, bool)> {
    let dir = profile_dir(app).context("no app data folder")?;
    if !again && !sokki_engine::profile::due(&dir, chrono::Utc::now().timestamp_millis()) {
        if let Some(p) = sokki_engine::profile::latest(&dir) {
            return Ok((p, dir, false));
        }
    }
    if let Some(why) = not_ready(app) {
        bail!("{why}");
    }
    crate::meeting::priority::follow_recording();
    match profile_job(app, || write_profile(app)) {
        Some(r) => r.map(|(p, _file)| (p, dir, true)),
        None => bail!("a profile is being written right now; try again in a few minutes"),
    }
}

#[cfg(test)]
mod tests {
    use super::profile_model;
    use crate::settings::MeetingSettings;

    #[test]
    fn the_profile_model_replaces_the_summary_model_only_when_set() {
        let mut m = MeetingSettings {
            llm_provider: "local".into(),
            llm_model: "qwen3.5:9b".into(),
            ..Default::default()
        };
        profile_model(&mut m);
        assert_eq!(
            (m.llm_provider.as_str(), m.llm_model.as_str()),
            ("local", "qwen3.5:9b")
        );

        m.coach_profile_model = "claude_cli|sonnet".into();
        profile_model(&mut m);
        assert_eq!(
            (m.llm_provider.as_str(), m.cli_model.as_str()),
            ("claude_cli", "sonnet")
        );

        let mut m = MeetingSettings {
            coach_profile_model: "builtin|gemma-4-e4b".into(),
            ..Default::default()
        };
        profile_model(&mut m);
        assert_eq!(m.llm_provider, "builtin");

        let mut m = MeetingSettings {
            coach_profile_model: "anthropic|claude-opus-5-5".into(),
            ..Default::default()
        };
        profile_model(&mut m);
        assert_eq!(
            (m.llm_provider.as_str(), m.cloud_model.as_str()),
            ("anthropic", "claude-opus-5-5")
        );
    }
}
