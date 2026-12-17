//! Google Calendar as a calendar source of its own, next to the Mac's
//! (EventKit). Robin, 2026-11-30: "Ich will eig gar nicht, dass das über
//! apple kalender läuft … Geht das nicht direkt über Google?"
//!
//! - Scope `calendar.events.owned.readonly` only (read the events of the
//!   person's own calendars, nothing else; Sokki reads only `primary`),
//!   plus `openid email` to label the account. Its own sign-in per account
//!   (`gmail::sign_in_for`, loopback + PKCE): the account whose calendar
//!   holds the meetings is often not the one Gmail sends from.
//! - One `events.list` on the primary calendar per poll, straight from the
//!   Mac to Google; nothing goes through a server of Sokki's.
//! - Events come out as [`CalendarEvent`], the shape EventKit gives, so the
//!   reminder, the guests and the event match don't care where they came
//!   from.
//!
//! Research and limits (Google's review, Workspace admins, quota):
//! `docs/research/google-calendar-2026-11.md`. Pure apart from the HTTP
//! call in [`fetch`].

use crate::calendar::{Attendee, CalendarEvent, Kind, Status};
use crate::gmail::{Gmail, TokenStore};
use crate::SendError;
use serde_json::Value;

/// What the calendar connection asks Google for: the narrowest scope that
/// reads `primary` (docs/research/google-calendar-2026-11.md, 9.12.).
pub const SCOPES: &str =
    "https://www.googleapis.com/auth/calendar.events.owned.readonly openid email";

/// Whether Google granted a scope that reads events: the one Sokki asks for,
/// or `calendar.events.readonly` that accounts connected before 9.12. hold.
pub fn grants_calendar(scopes: &[String]) -> bool {
    scopes.iter().any(|s| {
        s.ends_with("/calendar.events.owned.readonly") || s.ends_with("/calendar.events.readonly")
    })
}

const EVENTS_URL: &str = "https://www.googleapis.com/calendar/v3/calendars/primary/events";

/// The `events.list` URL for `from`..`to` (unix seconds): single occurrences
/// of repeating events, in start order, at most 250 (a day and a half of
/// even a full calendar).
pub fn events_url(from: f64, to: f64) -> String {
    format!(
        "{EVENTS_URL}?singleEvents=true&orderBy=startTime&maxResults=250&timeMin={}&timeMax={}",
        rfc3339(from),
        rfc3339(to)
    )
}

/// Unix seconds as RFC 3339 in UTC, URL-safe ("2026-11-30T08:00:00Z").
fn rfc3339(t: f64) -> String {
    let secs = t.floor() as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// An RFC 3339 time ("2026-11-30T09:00:00+01:00", "…Z", with or without
/// fractions) to unix seconds.
fn parse_time(s: &str) -> Option<f64> {
    let (date, rest) = s.split_once('T')?;
    let day = parse_date(date)?;
    let (clock, offset) = match rest.find(['Z', 'z', '+', '-']) {
        Some(i) => rest.split_at(i),
        None => (rest, ""),
    };
    let mut parts = clock.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let mi: f64 = parts.next()?.parse().ok()?;
    let sec: f64 = parts.next().unwrap_or("0").parse().ok()?;
    let off = match offset.chars().next() {
        None | Some('Z') | Some('z') => 0.0,
        Some(sign) => {
            let (oh, om) = offset[1..].split_once(':').unwrap_or((&offset[1..], "0"));
            let o = oh.parse::<f64>().ok()? * 3600.0 + om.parse::<f64>().ok()? * 60.0;
            if sign == '-' {
                -o
            } else {
                o
            }
        }
    };
    Some(day as f64 * 86_400.0 + h * 3600.0 + mi * 60.0 + sec - off)
}

/// An RFC 3339 time to unix seconds (for `crate::meet`).
pub fn parse_rfc3339(s: &str) -> Option<f64> {
    parse_time(s)
}

/// "2026-11-30" to days since 1970.
fn parse_date(s: &str) -> Option<i64> {
    let mut p = s.split('-');
    let y = p.next()?.parse().ok()?;
    let m = p.next()?.parse().ok()?;
    let d = p.next()?.parse().ok()?;
    Some(days_from_civil(y, m, d))
}

/// When an event starts or ends: `dateTime`, or `date` for an all-day
/// event (taken as midnight UTC; all-day events never get a reminder).
fn when(v: &Value) -> Option<(f64, bool)> {
    if let Some(t) = v.get("dateTime").and_then(Value::as_str) {
        return parse_time(t).map(|t| (t, false));
    }
    let d = v.get("date").and_then(Value::as_str)?;
    parse_date(d).map(|days| (days as f64 * 86_400.0, true))
}

fn status(s: Option<&str>) -> Status {
    match s {
        Some("accepted") => Status::Accepted,
        Some("declined") => Status::Declined,
        Some("tentative") => Status::Tentative,
        Some("needsAction") => Status::Pending,
        _ => Status::Unknown,
    }
}

fn person(v: &Value) -> Attendee {
    let s = |k: &str| v.get(k).and_then(Value::as_str);
    Attendee {
        name: s("displayName").map(str::to_string),
        // EventKit gives "mailto:" URLs; keep the same shape.
        email: s("email").map(|e| format!("mailto:{e}")),
        is_me: v.get("self").and_then(Value::as_bool).unwrap_or(false),
        status: status(s("responseStatus")),
        kind: if v.get("resource").and_then(Value::as_bool).unwrap_or(false) {
            Kind::Room
        } else {
            Kind::Person
        },
    }
}

/// The call link: Meet's `hangoutLink`, else a video entry point of
/// `conferenceData` (Zoom and Teams add-ons put theirs there).
fn call_link(v: &Value) -> Option<String> {
    if let Some(l) = v.get("hangoutLink").and_then(Value::as_str) {
        return Some(l.to_string());
    }
    v.pointer("/conferenceData/entryPoints")?
        .as_array()?
        .iter()
        .find(|e| e.get("entryPointType").and_then(Value::as_str) == Some("video"))
        .and_then(|e| e.get("uri"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// `events.list`'s answer as calendar events of `account`. Cancelled
/// occurrences are left out.
pub fn parse_events(reply: &Value, account: &str) -> Vec<CalendarEvent> {
    let Some(items) = reply.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|e| e.get("status").and_then(Value::as_str) != Some("cancelled"))
        .filter_map(|e| {
            let (start, all_day) = when(e.get("start")?)?;
            let (end, _) = when(e.get("end")?)?;
            let s = |k: &str| e.get(k).and_then(Value::as_str).map(str::to_string);
            Some(CalendarEvent {
                title: s("summary").unwrap_or_default(),
                start,
                end,
                all_day,
                url: call_link(e),
                location: s("location"),
                notes: s("description"),
                organizer: e.get("organizer").map(person),
                attendees: e
                    .get("attendees")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().map(person).collect())
                    .unwrap_or_default(),
                account: Some(account.to_string()),
                series_id: s("recurringEventId"),
                // Only the primary calendar is read: the account's own.
                calendar_owner: Some(account.to_string()),
                calendar_self: Some(account.to_string()),
                calendar: None,
            })
        })
        .collect()
}

/// Why a fetch failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    /// Google no longer accepts the token: connect again (in Google's test
    /// mode after 7 days).
    SignInAgain,
    /// Network or Google error, with Google's message.
    Failed(String),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::SignInAgain => write!(f, "Google needs you to connect again"),
            FetchError::Failed(m) => write!(f, "{m}"),
        }
    }
}

/// The events of `account` from `from` to `to` (unix seconds), with the
/// token in `api` (refreshed as needed).
pub fn fetch<S: TokenStore>(
    api: &Gmail<S>,
    account: &str,
    from: f64,
    to: f64,
) -> Result<Vec<CalendarEvent>, FetchError> {
    match api.authorized_get(&events_url(from, to)) {
        Ok(reply) => Ok(parse_events(&reply, account)),
        Err(SendError::SignIn) => Err(FetchError::SignInAgain),
        Err(SendError::Failed(m)) => Err(FetchError::Failed(m)),
        Err(other) => Err(FetchError::Failed(format!("{other:?}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reminder::due;
    use serde_json::json;

    #[test]
    fn asks_for_the_owned_scope_and_accepts_the_old_one() {
        assert!(SCOPES.contains("/auth/calendar.events.owned.readonly"));
        assert!(!SCOPES.contains("/auth/calendar.events.readonly"));
        let g = |s: &str| grants_calendar(&[s.to_string(), "openid".to_string()]);
        assert!(g("https://www.googleapis.com/auth/calendar.events.owned.readonly"));
        assert!(g("https://www.googleapis.com/auth/calendar.events.readonly"));
        assert!(!g("https://www.googleapis.com/auth/calendar.calendarlist.readonly"));
        assert!(!grants_calendar(&["openid".to_string(), "email".to_string()]));
    }

    const T: f64 = 1_796_025_600.0; // 2026-11-30T08:00:00Z

    #[test]
    fn times_round_trip() {
        assert_eq!(rfc3339(T), "2026-11-30T08:00:00Z");
        assert_eq!(parse_time("2026-11-30T09:00:00+01:00"), Some(T));
        assert_eq!(parse_time("2026-11-30T08:00:00Z"), Some(T));
        assert_eq!(parse_time("2026-11-30T03:00:00.000-05:00"), Some(T));
        assert_eq!(rfc3339(0.0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(951_782_400.0), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn the_url_asks_for_single_occurrences_in_the_window() {
        let u = events_url(T, T + 3600.0);
        assert!(u.starts_with(EVENTS_URL));
        assert!(u.contains("singleEvents=true"));
        assert!(u.contains("timeMin=2026-11-30T08:00:00Z&timeMax=2026-11-30T09:00:00Z"));
    }

    fn reply() -> Value {
        json!({"items": [
            {"summary": "Wochenplanung", "status": "confirmed",
             "start": {"dateTime": "2026-11-30T09:00:00+01:00"},
             "end": {"dateTime": "2026-11-30T09:30:00+01:00"},
             "hangoutLink": "https://meet.google.com/abc-defg-hij",
             "description": "Agenda: Budget",
             "recurringEventId": "series1",
             "organizer": {"email": "lena@example.com", "displayName": "Lena"},
             "attendees": [
                {"email": "mara@example.com", "self": true, "responseStatus": "accepted"},
                {"email": "jonas@example.com", "displayName": "Jonas", "responseStatus": "needsAction"},
                {"email": "raum@resource.example.com", "resource": true, "responseStatus": "accepted"}]},
            {"summary": "Zoom-Termin", "start": {"dateTime": "2026-11-30T10:00:00Z"},
             "end": {"dateTime": "2026-11-30T11:00:00Z"},
             "conferenceData": {"entryPoints": [
                {"entryPointType": "phone", "uri": "tel:+49-30-0000"},
                {"entryPointType": "video", "uri": "https://zoom.us/j/123"}]}},
            {"summary": "Abgesagt", "status": "cancelled",
             "start": {"dateTime": "2026-11-30T12:00:00Z"}, "end": {"dateTime": "2026-11-30T13:00:00Z"}},
            {"summary": "Urlaub", "start": {"date": "2026-11-30"}, "end": {"date": "2026-12-01"}}
        ]})
    }

    #[test]
    fn events_come_out_in_eventkits_shape() {
        let e = parse_events(&reply(), "mara@example.com");
        assert_eq!(e.len(), 3, "the cancelled one is left out");
        let w = &e[0];
        assert_eq!((w.start, w.end), (T, T + 1800.0));
        assert_eq!(w.url.as_deref(), Some("https://meet.google.com/abc-defg-hij"));
        assert_eq!(w.notes.as_deref(), Some("Agenda: Budget"));
        assert_eq!(w.series_id.as_deref(), Some("series1"));
        assert_eq!(w.account.as_deref(), Some("mara@example.com"));
        assert_eq!(w.attendees.len(), 3);
        assert!(w.attendees[0].is_me);
        assert_eq!(w.attendees[0].email.as_deref(), Some("mailto:mara@example.com"));
        assert_eq!(w.attendees[1].status, Status::Pending);
        assert_eq!(w.attendees[2].kind, Kind::Room);
        assert_eq!(w.organizer.as_ref().unwrap().name.as_deref(), Some("Lena"));
        assert_eq!(e[1].url.as_deref(), Some("https://zoom.us/j/123"));
        assert!(e[2].all_day);
    }

    #[test]
    fn a_google_event_brings_a_reminder() {
        let e = parse_events(&reply(), "mara@example.com");
        let r = due(&e, T - 30.0);
        assert_eq!(r.len(), 1, "the all-day event gets none");
        assert_eq!(r[0].service.as_deref(), Some("Meet"));
    }
}
