//! The coach in the app: its two pages about the person, "Wer du bist" and
//! "Diese Woche" (`sokki_engine::profile`), written in the background when
//! they are due.
//!
//! Until 8 Dec 2026 the coach also read every meeting after its note and
//! marked conversation patterns ("Belege", margin notes). Robin dropped
//! that: the Coach keeps only the two pages (docs/research/coach-2026-11.md,
//! "Only the two pages"), so no model time goes to marks any more.
//!
//! Lowest priority of all background work: it waits while a meeting
//! records and takes its turn after every meeting and summary being
//! processed (`meeting::process::take_turn`), on its own thread. Nothing
//! here runs on the main thread or holds up a click.

use anyhow::{bail, Context, Result};
use serde::Serialize;
use sokki_engine::coach as engine;
use specta::Type;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

/// Sent when a page starts or ends being written.
#[derive(Clone, Debug, Serialize, serde::Deserialize, Type, Event)]
pub struct CoachChanged {
    pub meeting_id: Option<String>,
}

fn changed(app: &AppHandle, meeting_id: Option<&str>) {
    let _ = CoachChanged {
        meeting_id: meeting_id.map(str::to_string),
    }
    .emit(app);
}

/// Why the coach can't write now, if it can't.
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
    // The coach has no fallback: it writes after the reset.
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

/// After a meeting's note is ready (and after a summary added later): the
/// coach's pages, when they are due. Returns at once; the meeting itself
/// is not read (no marks since 8 Dec 2026).
pub fn after_note(app: &AppHandle, id: &str) {
    let store = app.state::<std::sync::Arc<crate::meeting::store::MeetingStore>>();
    if store.get(id).is_some_and(|r| r.sample) {
        return;
    }
    profile_start(app, None);
}

// ------------------------------------------------------------ the profile

/// The coach's two pages about the person (`sokki_engine::profile`): "Wer
/// du bist" every four weeks and "Diese Woche" every Monday, written on
/// their own when due, or when the person presses "Neu schreiben" / runs
/// `sokki coach profile [--week] --again`. Same rules as reading a meeting:
/// off with the coach, waits while a meeting records, holds the processing
/// turn, on its own thread. One page at a time: the pages wait in a queue.
use sokki_engine::profile::Kind;

/// Pages waiting or being written, in order; the first is being written
/// while `PROFILE_BUSY`.
static PROFILE_QUEUE: std::sync::Mutex<Vec<Kind>> = std::sync::Mutex::new(Vec::new());
static PROFILE_BUSY: AtomicBool = AtomicBool::new(false);
static PROFILE_ERROR: std::sync::Mutex<[Option<String>; 2]> = std::sync::Mutex::new([None, None]);
/// When a page last ended without one (failed, or a week without
/// meetings), per page; 0 after one was written. A page that is due is
/// tried again on its own after a day, not after every note.
static NO_PAGE_AT: [std::sync::atomic::AtomicI64; 2] = [
    std::sync::atomic::AtomicI64::new(0),
    std::sync::atomic::AtomicI64::new(0),
];

fn slot(kind: Kind) -> usize {
    match kind {
        Kind::Who => 0,
        Kind::Week => 1,
    }
}

/// The folder with every version of one page.
pub fn profile_dir(app: &AppHandle, kind: Kind) -> Option<std::path::PathBuf> {
    let data = app.path().app_data_dir().ok()?;
    Some(sokki_engine::profile::dir(
        &data.join("coach").join("profiles"),
        kind.subject(),
    ))
}

/// The page waits or is being written.
pub fn profile_running(kind: Kind) -> bool {
    PROFILE_QUEUE.lock().is_ok_and(|q| q.contains(&kind))
}

/// Why the page couldn't be written last time, until it is.
pub fn profile_error(kind: Kind) -> Option<String> {
    PROFILE_ERROR
        .lock()
        .ok()
        .and_then(|e| e[slot(kind)].clone())
}

fn set_profile_error(kind: Kind, e: Option<String>) {
    if let Ok(mut g) = PROFILE_ERROR.lock() {
        g[slot(kind)] = e;
    }
}

/// Writes and stores a page now, on the calling (background) thread. None:
/// nothing to write ("Diese Woche" after a week without meetings).
fn write_profile(
    app: &AppHandle,
    kind: Kind,
) -> Result<Option<(sokki_engine::profile::Profile, std::path::PathBuf)>> {
    use sokki_engine::profile;
    let dir = profile_dir(app, kind).context("no app data folder")?;
    let paths = crate::local_index::paths(app).context("no app data folder")?;
    wait_for_quiet();
    let _turn = crate::meeting::process::take_turn();
    if let Some(why) = not_ready(app) {
        bail!("{why}");
    }
    let ix = sokki_index::Index::open(&paths.index)?;
    sokki_index::sync(&ix, &paths)?;
    // Every meeting with the person: the numbers count over all of them.
    let meetings = profile::read_meetings(&ix, profile::ALL_MEETINGS)?;
    if meetings.is_empty() {
        bail!("no meeting with the person's own voice yet");
    }
    if kind == Kind::Week
        && profile::week_meetings(&meetings, chrono::Utc::now().timestamp_millis()).is_empty()
    {
        log::info!("Coach: no meeting with the person in the last seven days, no week page");
        return Ok(None);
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
            prompt: match kind {
                Kind::Who => &s.meetings.coach_profile_prompt,
                Kind::Week => &s.meetings.coach_week_prompt,
            },
            kind,
        },
        chrono::Local::now(),
    )?;
    drop(model);
    let path = profile::save(&dir, &p)?;
    log::info!(
        "Coach: page {} written in {:.1} s from {} meetings ({} left out for the context), {} bytes of HTML; cites {} kept, {} moved, {} not in the transcript",
        kind.as_str(),
        t0.elapsed().as_secs_f64(),
        p.meeting_ids.len(),
        p.left_out,
        p.html.len(),
        p.cites.kept,
        p.cites.moved,
        p.cites.unverified
    );
    Ok(Some((p, path)))
}

/// Writes one page, catching a panic, and keeps its error for the page.
fn run_one(
    app: &AppHandle,
    kind: Kind,
) -> Result<Option<(sokki_engine::profile::Profile, std::path::PathBuf)>> {
    changed(app, None);
    let r =
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| write_profile(app, kind))) {
            Ok(r) => r,
            Err(_) => Err(anyhow::anyhow!("it panicked")),
        };
    let now = chrono::Utc::now().timestamp_millis();
    match &r {
        Ok(page) => {
            set_profile_error(kind, None);
            NO_PAGE_AT[slot(kind)].store(if page.is_some() { 0 } else { now }, Ordering::SeqCst);
        }
        Err(e) => {
            log::warn!("Coach: page {} not written: {e:#}", kind.as_str());
            set_profile_error(kind, Some(format!("{e:#}")));
            NO_PAGE_AT[slot(kind)].store(now, Ordering::SeqCst);
        }
    }
    r
}

/// Takes `kind` off the queue. True when another page waits (the caller
/// writes it); false when the queue is empty and nothing is busy any more.
fn finish_one(kind: Kind) -> bool {
    let Ok(mut q) = PROFILE_QUEUE.lock() else {
        PROFILE_BUSY.store(false, Ordering::SeqCst);
        return false;
    };
    if let Some(i) = q.iter().position(|k| *k == kind) {
        q.remove(i);
    }
    if q.is_empty() {
        PROFILE_BUSY.store(false, Ordering::SeqCst);
        false
    } else {
        true
    }
}

/// Writes the queued pages, one after the other, until none waits.
fn spawn_worker(app: &AppHandle) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("coach-profile".into())
        .spawn(move || {
            crate::meeting::priority::follow_recording();
            loop {
                let next = PROFILE_QUEUE.lock().ok().and_then(|q| q.first().copied());
                let Some(kind) = next else {
                    PROFILE_BUSY.store(false, Ordering::SeqCst);
                    break;
                };
                let _ = run_one(&app, kind);
                if !finish_one(kind) {
                    break;
                }
            }
            changed(&app, None);
        });
    if spawned.is_err() {
        if let Ok(mut q) = PROFILE_QUEUE.lock() {
            q.clear();
        }
        PROFILE_BUSY.store(false, Ordering::SeqCst);
    }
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

/// Starts writing pages in the background: `kind`, or (None) every page
/// that is due on its own (the coach's weekly runs). Returns at once; true
/// when something was queued.
pub fn profile_start(app: &AppHandle, kind: Option<Kind>) -> bool {
    if not_ready(app).is_some() {
        return false;
    }
    if kind.is_none()
        && !crate::settings::get_settings(app)
            .meetings
            .coach_profile_auto
    {
        return false;
    }
    // What is due is read under the queue's lock: a page the worker has just
    // written is on disk before it leaves the queue, so it can't be queued a
    // second time.
    let Ok(mut q) = PROFILE_QUEUE.lock() else {
        return false;
    };
    let wanted: Vec<Kind> = match kind {
        Some(k) => vec![k],
        None => {
            let now = chrono::Utc::now().timestamp_millis();
            Kind::ALL
                .into_iter()
                .filter(|k| {
                    profile_dir(app, *k).is_some_and(|d| sokki_engine::profile::due(&d, *k, now))
                        && now - NO_PAGE_AT[slot(*k)].load(Ordering::SeqCst) >= 86_400_000
                })
                .collect()
        }
    };
    let before = q.len();
    for k in wanted {
        if !q.contains(&k) {
            q.push(k);
        }
    }
    if q.len() == before {
        return false;
    }
    if !PROFILE_BUSY.swap(true, Ordering::SeqCst) {
        drop(q);
        spawn_worker(app);
    } else {
        drop(q);
    }
    changed(app, None);
    true
}

/// `sokki coach profile [--week] [--again]`: the newest page, or (when
/// none is there, it is due, or `again`) a new one written now, with the
/// folder of every version. The bool says whether it was written now.
pub fn profile_now(
    app: &AppHandle,
    kind: Kind,
    again: bool,
) -> Result<(sokki_engine::profile::Profile, std::path::PathBuf, bool)> {
    let dir = profile_dir(app, kind).context("no app data folder")?;
    let newest_if_not_due = || {
        let due = sokki_engine::profile::due(&dir, kind, chrono::Utc::now().timestamp_millis());
        (!again && !due)
            .then(|| sokki_engine::profile::latest(&dir))
            .flatten()
    };
    if let Some(p) = newest_if_not_due() {
        return Ok((p, dir, false));
    }
    if let Some(why) = not_ready(app) {
        bail!("{why}");
    }
    crate::meeting::priority::follow_recording();
    // One page at a time: while the background writes one (maybe this very
    // page, due on its own), wait for it, then look again; written twice
    // otherwise (6 Dec 2026, scripts/test-coach.sh: two week pages 120 ms
    // apart).
    let waited = Instant::now();
    loop {
        {
            let mut q = PROFILE_QUEUE
                .lock()
                .map_err(|_| anyhow::anyhow!("the coach's queue is broken"))?;
            if !PROFILE_BUSY.swap(true, Ordering::SeqCst) {
                if let Some(p) = newest_if_not_due() {
                    // Written meanwhile. Hand back the turn just taken.
                    let pending = !q.is_empty();
                    drop(q);
                    if pending {
                        spawn_worker(app);
                    } else {
                        PROFILE_BUSY.store(false, Ordering::SeqCst);
                    }
                    return Ok((p, dir, false));
                }
                q.retain(|k| *k != kind);
                q.insert(0, kind);
                break;
            }
        }
        if waited.elapsed() > Duration::from_secs(30 * 60) {
            bail!("another coach page has been written for 30 minutes; try again later");
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let r = run_one(app, kind);
    if finish_one(kind) {
        spawn_worker(app);
    }
    changed(app, None);
    match r? {
        Some((p, _file)) => Ok((p, dir, true)),
        None => bail!("no meeting with your own voice in the last seven days"),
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
