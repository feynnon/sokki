//! Who joined a Google Meet call, from the Google Meet REST API, after the
//! call or while it runs: `conferenceRecords` of the meeting code, then
//! their `participants` (signed-in, anonymous and phone users, with join
//! and leave times). Robin, 16 Dec 2026: "for a google meet, we CAN see all
//! the people in the call … double check the detected speakers against
//! that."
//!
//! - Scope `meetings.space.readonly` ("sensitive": Google's app review).
//!   It rides on the Google Calendar connection (`gcal::SCOPES` plus
//!   [`SCOPE`]); the token is the same.
//! - Two ways to the record: the space's active conference (while the call
//!   runs) and `conferenceRecords.list` filtered by the meeting code (only
//!   for the organizer, Google's guide says). Every participant may read a
//!   record since Feb 2025.
//! - Straight from the Mac to Google; nothing goes through Sokki's server.
//!
//! Research: `docs/research/call-roster-2026-12.md`. Pure apart from the
//! HTTP calls in [`fetch_participants`].

use crate::gcal::FetchError;
use crate::gmail::{Gmail, TokenStore};
use crate::SendError;
use serde_json::Value;

/// Reads meeting spaces and their conference records (participants).
pub const SCOPE: &str = "https://www.googleapis.com/auth/meetings.space.readonly";
const API: &str = "https://meet.googleapis.com/v2";

/// How someone was in the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Signed in to a Google account (`users/{id}`).
    SignedIn,
    /// A guest who typed a name.
    Anonymous,
    /// Dialled in; the name is a partly hidden phone number.
    Phone,
}

/// One person who joined the call.
#[derive(Debug, Clone, PartialEq)]
pub struct Participant {
    pub name: String,
    pub kind: Kind,
    /// `users/{id}` of a signed-in user.
    pub user: Option<String>,
}

/// The URL of the space of meeting `code` ("abc-defg-hij").
pub fn space_url(code: &str) -> String {
    format!("{API}/spaces/{code}")
}

/// The URL listing the conference records of meeting `code`.
pub fn records_url(code: &str) -> String {
    // filter=space.meeting_code = "abc-defg-hij", URL-encoded.
    format!("{API}/conferenceRecords?filter=space.meeting_code%20%3D%20%22{code}%22")
}

/// The URL of one page of a record's participants.
pub fn participants_url(record: &str, page: Option<&str>) -> String {
    let mut url = format!("{API}/{record}/participants?pageSize=250");
    if let Some(p) = page {
        url.push_str("&pageToken=");
        url.push_str(&query_escape(p));
    }
    url
}

/// `s` safe inside a query value: everything but unreserved characters
/// percent-encoded (Google's page tokens may hold `+`, `/` and `=`).
fn query_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The conference record of a space answer: the call running now.
pub fn active_record(space: &Value) -> Option<String> {
    space
        .pointer("/activeConference/conferenceRecord")
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// The records among `conferenceRecords.list`'s answer that overlap the
/// recording (`from`..`to`, unix seconds), most overlap first; a running
/// call (no end) counts as running until `to`. A call that everyone left
/// and joined again is a second record within one recording.
pub fn overlapping_records(list: &Value, from: f64, to: f64) -> Vec<String> {
    let mut found: Vec<(f64, String)> = list
        .get("conferenceRecords")
        .and_then(Value::as_array)
        .map(|records| {
            records
                .iter()
                .filter_map(|r| {
                    let start = r
                        .get("startTime")
                        .and_then(Value::as_str)
                        .and_then(crate::gcal::parse_rfc3339)?;
                    let end = r
                        .get("endTime")
                        .and_then(Value::as_str)
                        .and_then(crate::gcal::parse_rfc3339)
                        .unwrap_or(to);
                    let overlap = end.min(to) - start.max(from);
                    let name = r.get("name")?.as_str()?.to_string();
                    (overlap > 0.0).then_some((overlap, name))
                })
                .collect()
        })
        .unwrap_or_default();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.into_iter().map(|(_, n)| n).collect()
}

/// The record that overlaps the recording the most ([`overlapping_records`]).
pub fn pick_record(list: &Value, from: f64, to: f64) -> Option<String> {
    overlapping_records(list, from, to).into_iter().next()
}

/// One page of `participants.list`: the people and the next page's token.
pub fn parse_participants(page: &Value) -> (Vec<Participant>, Option<String>) {
    let people = page
        .get("participants")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|p| {
                    let (kind, who) = if let Some(u) = p.get("signedinUser") {
                        (Kind::SignedIn, u)
                    } else if let Some(u) = p.get("anonymousUser") {
                        (Kind::Anonymous, u)
                    } else {
                        (Kind::Phone, p.get("phoneUser")?)
                    };
                    // Kept without a name too: they were there, and a list
                    // with a nameless person isn't everyone by name.
                    let name = who.get("displayName").and_then(Value::as_str).unwrap_or("");
                    Some(Participant {
                        name: name.trim().to_string(),
                        kind,
                        user: who.get("user").and_then(Value::as_str).map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let next = page
        .get("nextPageToken")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(str::to_string);
    (people, next)
}

/// Why no list came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeetError {
    /// The token lacks [`SCOPE`] (connected before Sokki asked for it).
    NoPermission,
    /// No record of this call for this account (not its call, or another
    /// organisation's, or not yet there).
    NotFound,
    /// No Google account is connected in Sokki (the calendar may still come
    /// from macOS's Calendar, which knows nothing about who joined).
    NoAccount,
    Fetch(FetchError),
}

impl std::fmt::Display for MeetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MeetError::NoPermission => {
                write!(f, "the Google account doesn't allow reading Meet calls")
            }
            MeetError::NotFound => write!(f, "no record of this call for the account"),
            MeetError::NoAccount => write!(f, "no Google account connected"),
            MeetError::Fetch(e) => write!(f, "{e}"),
        }
    }
}

fn get<S: TokenStore>(api: &Gmail<S>, url: &str) -> Result<Value, MeetError> {
    match api.authorized_get(url) {
        Ok(v) => Ok(v),
        Err(SendError::SignIn) => Err(MeetError::Fetch(FetchError::SignInAgain)),
        Err(SendError::Failed(m)) if m.contains("HTTP 403") && m.contains("insufficient") => {
            Err(MeetError::NoPermission)
        }
        Err(SendError::Failed(m))
            if m.contains("HTTP 403")
                && (m.contains("SERVICE_DISABLED") || m.contains("accessNotConfigured")) =>
        {
            Err(MeetError::Fetch(FetchError::Failed(
                "the Meet API is off in Sokki's Google project".into(),
            )))
        }
        Err(SendError::Failed(m)) if m.contains("HTTP 429") => Err(MeetError::Fetch(
            FetchError::Failed("Google asks to slow down (HTTP 429)".into()),
        )),
        Err(SendError::Failed(m)) if m.contains("HTTP 403") || m.contains("HTTP 404") => {
            Err(MeetError::NotFound)
        }
        Err(SendError::Failed(m)) => Err(MeetError::Fetch(FetchError::Failed(m))),
        Err(other) => Err(MeetError::Fetch(FetchError::Failed(format!("{other:?}")))),
    }
}

/// Everyone who joined meeting `code` in the call that overlaps the
/// recording (`from`..`to`, unix seconds), with the token in `api`.
pub fn fetch_participants<S: TokenStore>(
    api: &Gmail<S>,
    code: &str,
    from: f64,
    to: f64,
) -> Result<(Vec<Participant>, bool), MeetError> {
    let active = match get(api, &space_url(code)) {
        Ok(space) => active_record(&space),
        Err(MeetError::NotFound) => None,
        Err(e) => return Err(e),
    };
    // The call running now counts only if it overlaps the recording: a
    // recurring event's code is reused, and a recording processed again
    // later must not get the next call's list.
    let active = match active {
        Some(r) => match get(api, &format!("{API}/{r}")) {
            Ok(rec) => pick_record(&serde_json::json!({ "conferenceRecords": [rec] }), from, to),
            // Not readable: the list of records may still have it.
            Err(MeetError::NotFound) => None,
            Err(e) => return Err(e),
        },
        None => None,
    };
    // Every record that overlaps the recording: a dropped call joined again
    // is a new record, and its people were in this meeting too.
    let mut records: Vec<String> = active.into_iter().collect();
    let mut all = true;
    match get(api, &records_url(code)) {
        Ok(list) => {
            for r in overlapping_records(&list, from, to) {
                if !records.contains(&r) {
                    records.push(r);
                }
            }
        }
        // Listing may be for the organizer only: the running call alone.
        Err(MeetError::NotFound) if !records.is_empty() => {}
        Err(e) if records.is_empty() => return Err(e),
        // Other records may be missing: not everyone for sure.
        Err(_) => all = false,
    }
    if records.is_empty() {
        return Err(MeetError::NotFound);
    }
    let mut people = Vec::new();
    for record in &records {
        let (mut more, every_page) = read_pages(|page| get(api, &participants_url(record, page)))?;
        people.append(&mut more);
        all &= every_page;
    }
    Ok((people, all))
}

/// Everyone on a record's participant pages, `fetch` reading one page by
/// its token, and whether every page was read: 250 a page, at most 20
/// pages; a token still open after that means the list isn't everyone.
pub fn read_pages(
    mut fetch: impl FnMut(Option<&str>) -> Result<Value, MeetError>,
) -> Result<(Vec<Participant>, bool), MeetError> {
    let mut people = Vec::new();
    let mut page: Option<String> = None;
    for _ in 0..20 {
        let (mut more, next) = parse_participants(&fetch(page.as_deref())?);
        people.append(&mut more);
        match next {
            Some(n) => page = Some(n),
            None => return Ok((people, true)),
        }
    }
    Ok((people, false))
}

/// Of two accounts' errors, the one that says more about why no list
/// came: no permission or a failed request before "not this account's
/// call".
pub fn more_telling(kept: MeetError, new: MeetError) -> MeetError {
    match (&kept, &new) {
        (MeetError::NotFound | MeetError::NoAccount, _) => new,
        _ => kept,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_list_cut_off_after_twenty_pages_is_not_everyone() {
        let page = |next: Option<&str>| json!({"participants": [{"anonymousUser": {"displayName": "Gast"}}], "nextPageToken": next});
        let (people, all) = read_pages(|_| Ok(page(Some("more")))).unwrap();
        assert_eq!((people.len(), all), (20, false));
        let mut n = 0;
        let (people, all) = read_pages(|_| {
            n += 1;
            Ok(page((n < 3).then_some("more")))
        })
        .unwrap();
        assert_eq!((people.len(), all), (3, true));
    }

    #[test]
    fn the_error_that_says_more_is_kept() {
        use MeetError::*;
        assert_eq!(more_telling(NoPermission, NotFound), NoPermission);
        assert_eq!(more_telling(NotFound, NoPermission), NoPermission);
        let failed = Fetch(FetchError::Failed("HTTP 500".into()));
        assert_eq!(more_telling(failed.clone(), NotFound), failed);
        // No account asked yet: whatever the first account says wins.
        assert_eq!(more_telling(NoAccount, NotFound), NotFound);
        assert_eq!(NoAccount.to_string(), "no Google account connected");
    }

    #[test]
    fn page_tokens_are_escaped() {
        let url = participants_url("conferenceRecords/r1", Some("a+b/c=="));
        assert!(url.ends_with("&pageToken=a%2Bb%2Fc%3D%3D"), "{url}");
    }

    #[test]
    fn urls() {
        assert_eq!(
            space_url("abc-defg-hij"),
            "https://meet.googleapis.com/v2/spaces/abc-defg-hij"
        );
        assert!(records_url("abc-defg-hij")
            .ends_with("filter=space.meeting_code%20%3D%20%22abc-defg-hij%22"));
        assert_eq!(
            participants_url("conferenceRecords/r1", Some("t2")),
            "https://meet.googleapis.com/v2/conferenceRecords/r1/participants?pageSize=250&pageToken=t2"
        );
    }

    #[test]
    fn participants_of_every_kind() {
        // Made up, in the shape of Google's reference.
        let page = json!({
            "participants": [
                {"name": "conferenceRecords/r1/participants/1", "signedinUser": {"user": "users/111", "displayName": "Lena Vogt"}, "earliestStartTime": "2026-12-16T10:00:00Z"},
                {"name": "conferenceRecords/r1/participants/2", "anonymousUser": {"displayName": "Jonas"}},
                {"name": "conferenceRecords/r1/participants/3", "phoneUser": {"displayName": "+49 ••• ••• 12"}},
                {"name": "conferenceRecords/r1/participants/4", "signedinUser": {"user": "users/222"}}
            ],
            "nextPageToken": "next"
        });
        let (people, next) = parse_participants(&page);
        assert_eq!(next.as_deref(), Some("next"));
        assert_eq!(people.len(), 4, "one without a name is kept");
        assert_eq!(people[3].name, "");
        assert_eq!(people[0].kind, Kind::SignedIn);
        assert_eq!(people[0].user.as_deref(), Some("users/111"));
        assert_eq!(people[1].kind, Kind::Anonymous);
        assert_eq!(people[2].kind, Kind::Phone);
        assert_eq!(parse_participants(&json!({})).0, Vec::new());
    }

    #[test]
    fn the_record_that_overlaps_the_recording() {
        let list = json!({"conferenceRecords": [
            {"name": "conferenceRecords/old", "startTime": "2026-12-15T10:00:00Z", "endTime": "2026-12-15T10:30:00Z"},
            {"name": "conferenceRecords/now", "startTime": "2026-12-16T09:58:00Z"}
        ]});
        let from = crate::gcal::parse_rfc3339("2026-12-16T10:00:00Z").unwrap();
        assert_eq!(
            pick_record(&list, from, from + 1800.0).as_deref(),
            Some("conferenceRecords/now")
        );
        assert_eq!(pick_record(&list, from - 7200.0, from - 3600.0), None);
        // Everyone left and joined again: two records in one recording.
        let rejoined = json!({"conferenceRecords": [
            {"name": "conferenceRecords/a", "startTime": "2026-12-16T10:00:00Z", "endTime": "2026-12-16T10:05:00Z"},
            {"name": "conferenceRecords/b", "startTime": "2026-12-16T10:06:00Z"},
            {"name": "conferenceRecords/old", "startTime": "2026-12-15T10:00:00Z", "endTime": "2026-12-15T10:30:00Z"}
        ]});
        assert_eq!(
            overlapping_records(&rejoined, from, from + 1800.0),
            ["conferenceRecords/b", "conferenceRecords/a"]
        );
        assert_eq!(
            active_record(
                &json!({"activeConference": {"conferenceRecord": "conferenceRecords/now"}})
            )
            .as_deref(),
            Some("conferenceRecords/now")
        );
    }
}
