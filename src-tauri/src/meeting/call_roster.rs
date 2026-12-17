//! Who was in an online call, per meeting: `call_participants.json` next
//! to the audio. Robin, 16 Dec 2026: "for a google meet, we CAN see all the
//! people in the call … double check the detected speakers against that."
//!
//! Sources, best first:
//! - `meet_api`: the Google Meet REST API's participants of the call
//!   (`meeting_mail::meet`), read when processing starts, with a Google
//!   account connected for the calendar that allows it. Everyone who
//!   joined: `complete: true`.
//! - `meet_ax` / `zoom_ax`: the names the call window showed while Sokki
//!   recorded (video tiles, Meet's People panel; `call_speakers.rs`). Not
//!   everyone: `complete: false`.
//!
//! The notes mail reads the same file for who gets the notes
//! (`mail.rs`, `in_call`: anyone on a complete list counts as "was
//! there"; names off the call window don't, KNOWN_ISSUES P32), so its
//! shape stays:
//! `{"source": "meet_api" | "meet_ax" | "zoom_ax", "complete": bool,
//! "people": [{"name": string, "email": string | null}]}`.
//!
//! With a complete list, a voice matching a known person who isn't on it
//! names nobody, and the call app's and the guest list's names count only
//! when they are on it (`voices.rs`). Names stay in the meeting folder;
//! the log gets counts only.
//!
//! Test mode: `SOKKI_TEST_MEET_API=<file>` is the participants answer of
//! Google's API (`participants.list`), read instead of asking Google.

use std::path::Path;

use meeting_mail::gcal::FetchError;
use meeting_mail::meet::{self, MeetError};
use serde::{Deserialize, Serialize};
use sokki_engine::voices::{Invitee, Roster};
use tauri::AppHandle;

use super::store::{MeetingRecord, MeetingStore};

pub const FILE: &str = "call_participants.json";
/// The Meet code the call window's address bar showed (no calendar event
/// needed): one line.
pub const CODE_FILE: &str = "meet_code.txt";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallParticipants {
    pub source: String,
    pub complete: bool,
    pub people: Vec<RosterPerson>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RosterPerson {
    pub name: String,
    pub email: Option<String>,
}

pub fn load(dir: &Path) -> Option<CallParticipants> {
    std::fs::read_to_string(dir.join(FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
}

fn save(dir: &Path, list: &CallParticipants) {
    let tmp = dir.join(format!("{FILE}.tmp"));
    let ok = serde_json::to_string_pretty(list)
        .ok()
        .and_then(|t| std::fs::write(&tmp, t).ok())
        .and_then(|_| std::fs::rename(&tmp, dir.join(FILE)).ok());
    if ok.is_none() {
        log::warn!("Call participants: not saved");
    }
}

/// The names the call window showed (`source` "meet_ax" or "zoom_ax"),
/// unless a complete list is already there.
pub fn save_seen(dir: &Path, source: &str, names: &[String]) {
    if names.is_empty() || load(dir).is_some_and(|l| l.complete) {
        return;
    }
    save(
        dir,
        &CallParticipants {
            source: source.to_string(),
            complete: false,
            people: names
                .iter()
                .map(|n| RosterPerson {
                    name: n.clone(),
                    email: None,
                })
                .collect(),
        },
    );
}

/// The participants with addresses where the guest list has exactly one
/// guest of that exact name (the user: their own address).
pub fn with_addresses(people: &[meet::Participant], invitees: &[Invitee]) -> Vec<RosterPerson> {
    let norm = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let mut out: Vec<RosterPerson> = Vec::new();
    for p in people {
        let n = norm(&p.name);
        let matching: Vec<&Invitee> = invitees
            .iter()
            .filter(|i| i.name.as_deref().is_some_and(|x| norm(x) == n))
            .collect();
        let email = match (p.kind, matching.as_slice()) {
            (meet::Kind::SignedIn, [one]) => one.email.clone(),
            _ => None,
        };
        // One entry per person: a second device of the same account joins
        // as the same user.
        if !out.iter().any(|o| norm(&o.name) == n && o.email == email) {
            out.push(RosterPerson {
                name: p.name.clone(),
                email,
            });
        }
    }
    out
}

/// The Meet code of meeting `r`: its calendar event's Meet link, else the
/// one its call window showed.
fn meet_code(store: &MeetingStore, r: &MeetingRecord) -> Option<String> {
    let event = super::voices::calendar_event(store, r);
    event
        .iter()
        .flat_map(meeting_mail::calendar::meeting_links)
        .find_map(|(_, link)| meeting_chat::meet_code(&link))
        .or_else(|| {
            std::fs::read_to_string(store.audio_dir(&r.id).join(CODE_FILE))
                .ok()
                .and_then(|t| meeting_chat::meet_code(&format!("meet.google.com/{}", t.trim())))
        })
}

/// Meeting `r`'s complete list of who was in the call, asking Google's Meet
/// API first when it is a Meet call and no complete list is there yet.
/// `None` when Sokki doesn't know everyone who was there.
pub fn complete_roster(app: &AppHandle, store: &MeetingStore, r: &MeetingRecord) -> Option<Roster> {
    let dir = store.audio_dir(&r.id);
    // Google's list, once there, is kept (complete or not); without one
    // (no permission, no record yet) the next processing asks again.
    if !load(&dir).is_some_and(|l| l.complete || l.source == "meet_api") {
        fetch_meet(app, store, r);
    }
    let list = load(&dir).filter(|l| l.complete)?;
    let people: Vec<(String, Option<String>)> = list
        .people
        .iter()
        .map(|p| (p.name.clone(), p.email.clone()))
        .collect();
    let user = crate::settings::get_settings(app).meetings.user_name;
    Some(Roster::new(&people, &user).with_known(&super::voices::known_names(app)))
}

/// Asks the Meet API who joined meeting `r`'s call and saves the list.
fn fetch_meet(app: &AppHandle, store: &MeetingStore, r: &MeetingRecord) {
    let test = test_answer();
    let Some(code) =
        meet_code(store, r).or_else(|| test.as_ref().map(|_| "tst-test-tst".to_string()))
    else {
        return;
    };
    let started = std::time::Instant::now();
    let Ok(from) =
        chrono::DateTime::parse_from_rfc3339(&r.started_at).map(|t| t.timestamp() as f64)
    else {
        log::info!(
            "Meeting {}: no start time to find the Meet call by; not asked",
            r.id
        );
        return;
    };
    let to = from + r.duration_s.max(60.0);
    let people = match test {
        Some(p) => Ok((p, true)),
        None => ask_google(app, store, r, &code, from, to),
    };
    match people {
        Ok((people, all_pages)) if !people.is_empty() => {
            let invitees = super::voices::invitees(store, r).unwrap_or_default();
            // Someone without a name, or on the phone (a masked number), was
            // there under no name a voice could carry: the names aren't
            // everyone, so the list doesn't rule anyone out.
            let unnamed = people
                .iter()
                .filter(|p| p.name.is_empty() || p.kind == meet::Kind::Phone)
                .count();
            let named: Vec<meet::Participant> = people
                .into_iter()
                .filter(|p| !p.name.is_empty() && p.kind != meet::Kind::Phone)
                .collect();
            let list = CallParticipants {
                source: "meet_api".into(),
                // Cut off after Google's last page we read: not everyone.
                complete: unnamed == 0 && all_pages,
                people: with_addresses(&named, &invitees),
            };
            log::info!(
                "Meeting {}: {} people in the Meet call ({} with an address, {unnamed} by phone or without a name: list {}) from Google in {} ms",
                r.id,
                list.people.len(),
                list.people.iter().filter(|p| p.email.is_some()).count(),
                if list.complete { "complete" } else { "not complete" },
                started.elapsed().as_millis()
            );
            save(&store.audio_dir(&r.id), &list);
        }
        Ok(_) => log::info!("Meeting {}: Google lists nobody in the Meet call", r.id),
        Err(e) => log::info!("Meeting {}: who was in the Meet call not read: {e}", r.id),
    }
}

/// The participants from `SOKKI_TEST_MEET_API` in test mode.
fn test_answer() -> Option<Vec<meet::Participant>> {
    if !crate::test_mic::active() {
        return None;
    }
    let file = std::env::var_os("SOKKI_TEST_MEET_API")?;
    let text = std::fs::read_to_string(&file).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    log::info!(
        "Test mode: Meet participants from {}",
        Path::new(&file).display()
    );
    Some(meet::parse_participants(&v).0)
}

/// Each connected Google account in turn, the meeting's own first.
fn ask_google(
    app: &AppHandle,
    store: &MeetingStore,
    r: &MeetingRecord,
    code: &str,
    from: f64,
    to: f64,
) -> Result<(Vec<meet::Participant>, bool), MeetError> {
    let mut accounts = super::gcal_account::accounts(app);
    if let Some(own) = super::voices::calendar_event(store, r).and_then(|e| e.account) {
        accounts.sort_by_key(|a| *a != own);
    }
    // 17 Dec 2026: with no account at all this said "no record of this
    // call for the account", which read like a Google problem.
    let mut last = MeetError::NoAccount;
    for account in accounts {
        let Some(api) = super::gcal_account::api_for(&account) else {
            // Connected, but no client for it: not "no account".
            last = meet::more_telling(last, MeetError::Fetch(FetchError::SignInAgain));
            continue;
        };
        match meet::fetch_participants(&api, code, from, to) {
            Ok(people) => return Ok(people),
            Err(e) => last = meet::more_telling(last, e),
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str, kind: meet::Kind) -> meet::Participant {
        meet::Participant {
            name: name.into(),
            kind,
            user: None,
        }
    }

    #[test]
    fn addresses_only_for_one_signed_in_guest_of_that_name() {
        let inv = |n: &str, e: &str| Invitee {
            name: Some(n.into()),
            email: Some(e.into()),
            is_me: false,
        };
        let invitees = [
            inv("Lena Vogt", "lena@example.com"),
            inv("Jo Berg", "jo@example.org"),
            inv("Jo Berg", "jo2@example.org"),
        ];
        let out = with_addresses(
            &[
                p("Lena Vogt", meet::Kind::SignedIn),
                p("Lena Vogt", meet::Kind::SignedIn),
                p("Jo Berg", meet::Kind::SignedIn),
                p("Lena  vogt", meet::Kind::Anonymous),
            ],
            &invitees,
        );
        assert_eq!(
            out.len(),
            3,
            "the second device of the same person is one entry"
        );
        assert_eq!(out[0].email.as_deref(), Some("lena@example.com"));
        assert_eq!(out[1].email, None, "two guests of that name: no address");
        assert_eq!(out[2].email, None, "a guest who typed the name: no address");
    }

    #[test]
    fn a_seen_list_never_replaces_a_complete_one() {
        let dir = std::env::temp_dir().join(format!("sokki-roster-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        save_seen(&dir, "meet_ax", &["Lena Vogt".into()]);
        assert_eq!(load(&dir).unwrap().source, "meet_ax");
        save(
            &dir,
            &CallParticipants {
                source: "meet_api".into(),
                complete: true,
                people: vec![],
            },
        );
        save_seen(&dir, "meet_ax", &["Jo Berg".into()]);
        assert_eq!(load(&dir).unwrap().source, "meet_api");
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(text.contains("\"complete\": true"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
