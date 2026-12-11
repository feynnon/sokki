//! The computer's calendar: on the Mac EventKit (`swift/calendar.swift`),
//! on Windows classic Outlook (`meeting_mail::outlook`, read only once the
//! person connected it: `meetings.outlook_calendar`). The events around a
//! meeting, with their attendees, as `meeting_mail::calendar::CalendarEvent`.
//!
//! The base for every feature that needs to know who is in a meeting:
//! mailing the notes afterwards (`meeting/mail.rs`).
//!
//! Test mode: `SOKKI_TEST_CALENDAR=<events.json>` reads the events from
//! that file instead of the calendar, and access counts as allowed, so the
//! test app never asks for the calendar.

use meeting_mail::calendar::CalendarEvent;
#[cfg(not(windows))]
use std::ffi::{c_char, CStr};

#[cfg(target_os = "macos")]
extern "C" {
    fn sokki_calendar_status() -> *mut c_char;
    fn sokki_calendar_request() -> bool;
    fn sokki_calendar_events(from: f64, to: f64) -> *mut c_char;
    fn sokki_calendar_free(s: *mut c_char);
}

// Other OSes have no EventKit. Windows reads classic Outlook instead
// (below); Linux has no system calendar: "restricted" and empty. Both read
// Google Calendar too (`gcal_account.rs`).
#[cfg(not(any(target_os = "macos", windows)))]
unsafe fn sokki_calendar_status() -> *mut c_char {
    std::ptr::null_mut()
}
#[cfg(not(any(target_os = "macos", windows)))]
unsafe fn sokki_calendar_request() -> bool {
    false
}
#[cfg(not(any(target_os = "macos", windows)))]
unsafe fn sokki_calendar_events(_from: f64, _to: f64) -> *mut c_char {
    std::ptr::null_mut()
}
#[cfg(not(any(target_os = "macos", windows)))]
unsafe fn sokki_calendar_free(_s: *mut c_char) {}

/// Google Calendar accounts (`gcal_account.rs`, macOS and Windows).
#[cfg(meetings)]
use super::gcal_account;
#[cfg(not(meetings))]
mod gcal_account {
    use meeting_mail::calendar::CalendarEvent;
    pub fn any_connected() -> bool {
        false
    }
    pub fn events_global(_from: f64, _to: f64) -> Option<Result<Vec<CalendarEvent>, String>> {
        None
    }
    pub fn app() -> Option<&'static tauri::AppHandle> {
        None
    }
}

/// Whether Sokki may read the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum CalendarAccess {
    Allowed,
    /// Never asked: [`request`] shows macOS's prompt.
    NotDetermined,
    /// Declined: only System Settings can change it.
    Denied,
    Restricted,
    WriteOnly,
}

#[cfg(not(windows))]
fn take(s: *mut c_char) -> String {
    if s.is_null() {
        return String::new();
    }
    // SAFETY: the Swift side returns a NUL-terminated malloc'd string.
    let text = unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned();
    unsafe { sokki_calendar_free(s) };
    text
}

fn test_file() -> Option<std::path::PathBuf> {
    std::env::var_os("SOKKI_TEST_CALENDAR")
        .filter(|p| !p.is_empty())
        .map(Into::into)
}

/// Whether Sokki may read a calendar: the Mac's, or a connected Google
/// account (`gcal_account.rs`). Never asks.
pub fn access() -> CalendarAccess {
    match eventkit_access() {
        CalendarAccess::Allowed => CalendarAccess::Allowed,
        _ if gcal_account::any_connected() => CalendarAccess::Allowed,
        other => other,
    }
}

/// Whether Sokki may read the computer's calendar (the Mac's EventKit,
/// Windows' Outlook). Never asks.
pub fn eventkit_access() -> CalendarAccess {
    if test_file().is_some() {
        return CalendarAccess::Allowed;
    }
    #[cfg(windows)]
    {
        outlook_access()
    }
    #[cfg(not(windows))]
    match take(unsafe { sokki_calendar_status() }).as_str() {
        "allowed" => CalendarAccess::Allowed,
        "not_determined" => CalendarAccess::NotDetermined,
        "denied" => CalendarAccess::Denied,
        "write_only" => CalendarAccess::WriteOnly,
        _ => CalendarAccess::Restricted,
    }
}

/// Asks for the calendar (macOS's prompt, once). Blocks until answered;
/// call it off the main thread, and only after the person's own action.
/// Windows has no prompt: the person's action is the permission, and
/// Sokki connects Outlook's calendar.
pub fn request() -> CalendarAccess {
    if test_file().is_some() {
        return CalendarAccess::Allowed;
    }
    #[cfg(windows)]
    connect_outlook();
    #[cfg(not(windows))]
    unsafe {
        sokki_calendar_request()
    };
    eventkit_access()
}

/// Outlook's calendar: "restricted" without classic Outlook (or without
/// an account in it), "not determined" until the person connects it.
#[cfg(windows)]
fn outlook_access() -> CalendarAccess {
    use meeting_mail::outlook::{presence, Presence};
    if presence() != Presence::Ready {
        return CalendarAccess::Restricted;
    }
    let on = gcal_account::app()
        .is_some_and(|app| crate::settings::get_settings(app).meetings.outlook_calendar);
    if on {
        CalendarAccess::Allowed
    } else {
        CalendarAccess::NotDetermined
    }
}

#[cfg(windows)]
fn connect_outlook() {
    use meeting_mail::outlook::{presence, Presence};
    let Some(app) = gcal_account::app() else {
        return;
    };
    if presence() != Presence::Ready {
        return;
    }
    let mut settings = crate::settings::get_settings(app);
    if !settings.meetings.outlook_calendar {
        settings.meetings.outlook_calendar = true;
        crate::settings::write_settings(app, settings);
        log::info!("Calendar: Outlook connected");
    }
}

/// The events from `from` to `to` (unix seconds). Empty without access or
/// when EventKit fails (logged, see [`fetch`]).
pub fn events(from: f64, to: f64) -> Vec<CalendarEvent> {
    fetch(from, to).unwrap_or_default()
}

/// The last calendar failure, so a failure that repeats on every tick is
/// logged once, and its end too.
static LAST_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn note_result(error: Option<&str>) {
    let mut last = LAST_ERROR.lock().unwrap_or_else(|e| e.into_inner());
    match (error, last.as_deref()) {
        (Some(e), Some(l)) if e == l => {}
        (Some(e), _) => {
            log::warn!("Calendar unreadable: {e}");
            *last = Some(e.to_string());
        }
        (None, Some(_)) => {
            log::info!("Calendar readable again");
            *last = None;
        }
        (None, None) => {}
    }
}

/// [`events`], telling "no events" from "every calendar failed": the
/// Mac's calendar (when allowed) and the connected Google accounts
/// (`gcal_account.rs`), an event in both counted once. On 2026-11-30
/// EventKit refused every fetch for a day ("too many connections to
/// calaccessd") and Sokki's log said nothing; now that is a warning.
pub fn fetch(from: f64, to: f64) -> Result<Vec<CalendarEvent>, String> {
    let mac = (eventkit_access() == CalendarAccess::Allowed).then(|| fetch_eventkit(from, to));
    let google = gcal_account::events_global(from, to);
    let mut errors = Vec::new();
    let mut out: Vec<CalendarEvent> = Vec::new();
    for source in [google, mac].into_iter().flatten() {
        match source {
            Ok(list) => {
                for e in list {
                    if !out.iter().any(|o| same_event(o, &e)) {
                        out.push(e);
                    }
                }
            }
            Err(e) => errors.push(e),
        }
    }
    if out.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(out)
}

/// One event seen through two sources (Google directly and Google through
/// the Mac's accounts): same start and title.
fn same_event(a: &CalendarEvent, b: &CalendarEvent) -> bool {
    a.start as i64 == b.start as i64 && a.title.trim() == b.title.trim()
}

/// The computer's calendar alone. Its errors are logged once per change.
fn fetch_eventkit(from: f64, to: f64) -> Result<Vec<CalendarEvent>, String> {
    let events = match test_file() {
        Some(path) => parse(&std::fs::read_to_string(&path).unwrap_or_else(|e| {
            log::warn!("SOKKI_TEST_CALENDAR {}: {e}", path.display());
            "[]".into()
        })),
        None => system_events(from, to),
    };
    let result = events.map(|list| {
        let list: Vec<CalendarEvent> = list
            .into_iter()
            .filter(|e| e.end > from && e.start < to)
            .collect();
        own_only(list)
    });
    note_result(result.as_ref().err().map(String::as_str));
    result
}

#[cfg(not(windows))]
fn system_events(from: f64, to: f64) -> Result<Vec<CalendarEvent>, String> {
    parse(&take(unsafe { sokki_calendar_events(from, to) }))
}

#[cfg(windows)]
fn system_events(from: f64, to: f64) -> Result<Vec<CalendarEvent>, String> {
    meeting_mail::outlook::Outlook.events(from, to)
}

/// Leaves out events from other people's calendars
/// (`meeting_mail::calendar::own_events`), with the user's addresses and
/// picked calendars from the settings. Logs which calendars it leaves out
/// when that changes (names only, the count of events).
fn own_only(list: Vec<CalendarEvent>) -> Vec<CalendarEvent> {
    let (own, picked) = match gcal_account::app() {
        Some(app) => {
            let m = crate::settings::get_settings(app).meetings;
            let own: Vec<String> = m
                .google_calendars
                .into_iter()
                .chain(m.gmail_address)
                .collect();
            (own, m.own_calendars)
        }
        None => (Vec::new(), Vec::new()),
    };
    let all: Vec<Option<String>> = list.iter().map(|e| e.calendar.clone()).collect();
    let kept = meeting_mail::calendar::own_events(list, &own, &picked);
    let mut left: Vec<String> = all
        .into_iter()
        .flatten()
        .filter(|c| !kept.iter().any(|e| e.calendar.as_deref() == Some(c)))
        .collect();
    left.sort();
    left.dedup();
    note_left_out(left.len());
    kept
}

/// How many calendars the last fetch left out, logged when it changes.
static LEFT_OUT: std::sync::Mutex<Option<usize>> = std::sync::Mutex::new(None);

fn note_left_out(n: usize) {
    let mut last = LEFT_OUT.lock().unwrap_or_else(|e| e.into_inner());
    if *last != Some(n) {
        log::info!("Calendar: {n} calendar(s) of other people left out");
        *last = Some(n);
    }
}

/// The Swift side's answer: the events, or `{"error": "..."}`.
fn parse(text: &str) -> Result<Vec<CalendarEvent>, String> {
    #[derive(serde::Deserialize)]
    struct Failed {
        error: String,
    }
    if let Ok(f) = serde_json::from_str::<Failed>(text) {
        return Err(f.error);
    }
    serde_json::from_str(text).map_err(|e| format!("events unreadable: {e}"))
}

/// [`events`] for callers that need to tell "no access" from "no events".
/// Never asks for access.
pub fn events_between(from: f64, to: f64) -> Result<Vec<CalendarEvent>, String> {
    match access() {
        CalendarAccess::Allowed => fetch(from, to),
        other => Err(format!("calendar access: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn an_eventkit_failure_is_not_an_empty_calendar() {
        assert_eq!(parse("[]").unwrap().len(), 0);
        assert_eq!(
            parse(r#"{"error":"EventKit returned no calendars"}"#).unwrap_err(),
            "EventKit returned no calendars"
        );
        assert!(parse("nonsense").is_err());
    }
}
