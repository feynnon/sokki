//! Asking people who have both report choices off ("Send error reports",
//! "Share usage") whether to turn them on. Robin, 2026-12-03; the rules and
//! their sources: `docs/research/optin-nudge-2026-12.md`.
//!
//! - At most [`MAX_ASKS`] asks in all: once in setup (or, for someone set up
//!   before, the card after a finished note), and after a "No" one more,
//!   at the earliest [`BETWEEN_S`] later (CNIL: 6 months; EDPB 03/2022
//!   "Continuous prompting").
//! - Never for someone with a choice on, a supporter licence, or who turned
//!   a choice off themselves after having had it on.
//! - The card only right after a finished meeting or dictation, never while
//!   something records, not in the first week, not before the
//!   [`MIN_STARTS`]th start, not in the first 30 s after a start (KDE).
//! - "Yes" turns both choices on through the user's own switch path
//!   (`voice_data::set_choice`, logged). "No" changes no consent and never
//!   leaves the Mac: this file only holds when Sokki asked.
//!
//! Kept in `optin.json` in the app data folder, apart from the consents.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

use crate::voice_data::{self, Choice};

/// Event the window gets when the card is due now.
pub const ASK_EVENT: &str = "sokki-optin-ask";

/// Asks in all, setup's included.
pub const MAX_ASKS: u32 = 2;
/// Not in the first week after the first start (CEO brief, 3 Dec 2026).
const FIRST_WEEK_S: i64 = 7 * 86_400;
/// Not before this many app starts (KDE Plasma asks after 5).
const MIN_STARTS: u32 = 5;
/// After a "No", the next ask at the earliest this much later (6 months).
pub const BETWEEN_S: i64 = 182 * 86_400;
/// Not in the first seconds after a start (KDE: 30 s).
const AFTER_START: Duration = Duration::from_secs(30);

const FILE: &str = "optin.json";

static LOCK: Mutex<()> = Mutex::new(());
static STARTED: OnceLock<Instant> = OnceLock::new();

/// How the choices were turned on, for the first report after it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct How {
    /// "setup", "ask" (the card) or "settings".
    source: String,
    /// Which ask it answered (1 or 2); 0 from Settings without an ask.
    ask: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct State {
    #[serde(default)]
    starts: u32,
    /// Asks shown so far, setup's included.
    #[serde(default)]
    asks: u32,
    /// Unix seconds of the last ask.
    #[serde(default)]
    last_asked: i64,
    /// Setup has asked (it asks once, also if setup runs again).
    #[serde(default)]
    setup_asked: bool,
    /// The user turned a choice off after having had it on: never asked.
    #[serde(default)]
    turned_off: bool,
    /// Set when a choice is turned on, sent with the next report, then
    /// cleared.
    #[serde(default)]
    how: Option<How>,
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    Some(crate::portable::app_data_dir(app).ok()?.join(FILE))
}

fn load(app: &AppHandle) -> State {
    path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn with_state<T>(app: &AppHandle, f: impl FnOnce(&mut State) -> T) -> T {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = load(app);
    let out = f(&mut s);
    if let Some(p) = path(app) {
        if let Ok(text) = serde_json::to_string(&s) {
            let _ = std::fs::write(p, text);
        }
    }
    out
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// At start: counts the start.
pub fn init(app: &AppHandle) {
    let _ = STARTED.set(Instant::now());
    with_state(app, |s| s.starts = s.starts.saturating_add(1));
    if crate::test_mic::active() && test_due() {
        // Test mode (scripts/night/test-optin.sh): the card as after a
        // finished note, a few seconds after start.
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(4));
            finished(&app);
        });
    }
}

/// Test mode: `SOKKI_TEST_OPTIN=due` shows the card regardless of its
/// timing rules (those have unit tests).
fn test_due() -> bool {
    crate::test_mic::active() && std::env::var_os("SOKKI_TEST_OPTIN").is_some_and(|v| v == "due")
}

/// Someone Sokki never asks: a choice is on, or they hold a supporter
/// licence (the licence ends the asking; it is never the alternative to
/// consent, Robin 3 Dec 2026).
fn never_ask(app: &AppHandle) -> bool {
    if voice_data::reports_on(app) {
        return true;
    }
    let code = crate::settings::get_settings(app).meetings.supporter_code;
    sokki_engine::supporter::verify(&code).is_some()
}

/// Whether the card shows now (after a finished meeting or dictation).
pub fn due(app: &AppHandle) -> bool {
    if test_due() {
        // Test mode: the card's own rules are tested below; this shows it.
        return !voice_data::reports_on(app);
    }
    if never_ask(app) || crate::milestones::recording(app) {
        return false;
    }
    if STARTED.get().is_none_or(|t| t.elapsed() < AFTER_START) {
        return false;
    }
    let s = load(app);
    due_at(&s, now(), crate::usage::first_start(app))
}

fn due_at(s: &State, now: i64, first_start: i64) -> bool {
    if s.turned_off || s.asks >= MAX_ASKS {
        return false;
    }
    if s.asks == 0 {
        // 0: set up before this was counted, so older than a week.
        if first_start > 0 && now - first_start < FIRST_WEEK_S {
            return false;
        }
        s.starts >= MIN_STARTS
    } else {
        now - s.last_asked >= BETWEEN_S
    }
}

/// A meeting or dictation just finished: tells the window when the card is
/// due. The star card goes first (`milestones::finished`).
pub fn finished(app: &AppHandle) {
    if due(app) {
        if let Err(e) = app.emit(ASK_EVENT, ()) {
            log::warn!("Could not ask for the opt-in card: {e}");
        }
    }
}

/// The card was shown: one ask used, whatever the answer.
pub fn shown(app: &AppHandle) {
    with_state(app, |s| {
        s.asks = s.asks.saturating_add(1);
        s.last_asked = now();
    });
    log::info!("Opt-in: asked");
}

/// Whether setup asks: once, and only if nothing was asked or turned on.
pub fn setup_due(app: &AppHandle) -> bool {
    if never_ask(app) {
        return false;
    }
    let s = load(app);
    !s.setup_asked && s.asks == 0 && !s.turned_off
}

/// Setup's answer: `Some(true)` "Yes", `Some(false)` "No", `None` the user
/// went on without answering (counts as no). Setup's ask is the first one.
pub fn setup_answer(app: &AppHandle, yes: Option<bool>) {
    let first = with_state(app, |s| {
        if s.setup_asked {
            return false;
        }
        s.setup_asked = true;
        s.asks = s.asks.max(1);
        s.last_asked = now();
        true
    });
    if first && yes == Some(true) {
        turn_on(app, "setup");
    }
}

/// The card's answer: "Yes" turns both choices on.
pub fn answer(app: &AppHandle, yes: bool) {
    if yes {
        turn_on(app, "ask");
    }
}

fn turn_on(app: &AppHandle, source: &str) {
    with_state(app, |s| {
        s.how = Some(How {
            source: source.into(),
            ask: s.asks,
        })
    });
    for choice in [Choice::Errors, Choice::Improve] {
        if let Err(e) = voice_data::set_choice(app, choice, true) {
            log::warn!("Opt-in: {choice:?} not turned on: {e:#}");
        }
    }
}

/// Called by `voice_data::set_choice` after the user changed a choice.
pub fn choice_changed(app: &AppHandle, choice: Choice, was: bool, on: bool) {
    if !matches!(choice, Choice::Improve | Choice::Errors) || was == on {
        return;
    }
    with_state(app, |s| {
        if !on {
            // Turned off by hand: never asked again (Art. 7(3) GDPR).
            s.turned_off = true;
        } else if s.how.is_none() {
            s.how = Some(How {
                source: "settings".into(),
                ask: s.asks,
            });
        }
    });
}

/// How the choices were turned on, for the next report; `None` once sent.
pub fn how_turned_on(app: &AppHandle) -> Option<serde_json::Value> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    load(app)
        .how
        .map(|h| serde_json::json!({ "source": h.source, "ask": h.ask }))
}

/// A report went out: it carried [`how_turned_on`].
pub fn report_sent(app: &AppHandle) {
    with_state(app, |s| s.how = None);
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;
    const NOW: i64 = 1_800_000_000;

    fn state(starts: u32, asks: u32, last_asked: i64) -> State {
        State {
            starts,
            asks,
            last_asked,
            ..Default::default()
        }
    }

    #[test]
    fn first_ask_waits_a_week_and_five_starts() {
        assert!(!due_at(&state(10, 0, 0), NOW, NOW - 6 * DAY));
        assert!(!due_at(&state(4, 0, 0), NOW, NOW - 30 * DAY));
        assert!(due_at(&state(5, 0, 0), NOW, NOW - 8 * DAY));
        // Set up before first_start was counted.
        assert!(due_at(&state(5, 0, 0), NOW, 0));
    }

    #[test]
    fn second_ask_six_months_after_the_first() {
        assert!(!due_at(&state(50, 1, NOW - 100 * DAY), NOW, 0));
        assert!(due_at(&state(50, 1, NOW - 183 * DAY), NOW, 0));
    }

    #[test]
    fn never_more_than_two_asks() {
        assert!(!due_at(&state(500, 2, NOW - 1000 * DAY), NOW, 0));
    }

    #[test]
    fn never_after_turning_it_off() {
        let mut s = state(50, 0, 0);
        s.turned_off = true;
        assert!(!due_at(&s, NOW, 0));
    }
}
