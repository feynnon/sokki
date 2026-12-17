//! Speakers with real names: the "Sprecher" page and the names Sokki
//! proposes in a meeting (board card `speaker-names`).
//!
//! - Voices across meetings: `sokki_engine::voices::group`, computed when
//!   asked, never stored.
//! - People: `voice-profiles.json` (`diarize::VoiceProfiles`): a name, the
//!   person's email addresses, and their voice only after the user ticked
//!   that they agree.
//! - Who was invited: the calendar event of the meeting, kept as
//!   `event.json` next to its audio, and its guests as `invitees.json`
//!   (only while the calendar is allowed; Sokki never asks for it here).
//!
//! Naming a speaker renames it in the note (transcript, summary, tasks),
//! `speakers.json`, `segments.jsonl` and the meeting list. When that leaves
//! exactly one unnamed speaker and one invitee, Sokki names that one too.
//! [`enrich_meetings`] does the same for meetings processed before Sokki
//! knew a voice or had the event.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use meeting_core::note::transcript_from_note;
use meeting_mail::recipients::There;
use sokki_engine::speakers::{is_placeholder, NamedBy, SavedSpeaker};
use sokki_engine::voices::{self, Invitee, MeetingSpeakers, Person, Proposal};
use tauri::{AppHandle, Manager};

use super::store::{MeetingRecord, MeetingStatus, MeetingStore};
use super::voice_types::VoiceSampleCheck;
use super::{calendar, process};

pub use super::voice_types::*;

pub const INVITEES_FILE: &str = "invitees.json";
/// The meeting's calendar event (`meeting_mail::calendar::CalendarEvent`).
pub const EVENT_FILE: &str = "event.json";

/// Held while Sokki names the speakers of a meeting by itself (after
/// processing, the pass over old meetings, a naming from the card), so two
/// of them never rewrite the same note at once.
static NAMING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn naming() -> std::sync::MutexGuard<'static, ()> {
    NAMING.lock().unwrap_or_else(|e| e.into_inner())
}

/// [`NAMING`], for whatever else rewrites a meeting's note after a naming.
pub(super) fn naming_lock() -> std::sync::MutexGuard<'static, ()> {
    naming()
}

/// Same voice, at least this cosine similarity (the voice-profile threshold).
const SAME_VOICE: f32 = diarize::VoiceProfiles::DEFAULT_THRESHOLD;

/// Voices unused this long are deleted (BIPA/CUBI retention; see
/// side-session notes `speaker-names.md`).
const FORGET_AFTER_DAYS: i64 = 365;

fn store(app: &AppHandle) -> Arc<MeetingStore> {
    app.state::<Arc<MeetingStore>>().inner().clone()
}

fn user_name(app: &AppHandle) -> String {
    crate::settings::get_settings(app).meetings.user_name
}

/// The name Sokki uses for the person called `name`: their own name for an
/// old name or another spelling ("mara" → "Mara Lind"), else `name`.
pub fn person_name(app: &AppHandle, name: &str) -> String {
    match process::voice_profiles(app) {
        Some(p) => p.canonical(name),
        None => name.trim().to_string(),
    }
}

/// Every name of the person using Sokki: theirs and the old ones.
fn user_names(app: &AppHandle) -> Vec<String> {
    let user = user_name(app);
    let mut out = vec![user.clone()];
    if let Some(p) = process::voice_profiles(app)
        .as_ref()
        .and_then(|p| p.person(&user).cloned())
    {
        out.push(p.name);
        out.extend(p.aliases);
    }
    out
}

/// `meetings.only_my_voice` ("Nur meine Stimme merken") is on.
pub fn only_my_voice(app: &AppHandle) -> bool {
    crate::settings::get_settings(app).meetings.only_my_voice
}

/// Whether `name` is the person using Sokki (any of their names).
fn is_user(names: &[String], name: &str) -> bool {
    let n = norm(name);
    !n.is_empty() && names.iter().any(|u| norm(u) == n)
}

/// Whether Sokki may keep `name`'s voice: always the user's; anyone
/// else's only while "Nur meine Stimme merken" is off.
pub fn may_remember(app: &AppHandle, name: &str) -> bool {
    !only_my_voice(app) || is_user(&user_names(app), name)
}

/// "Nur meine Stimme merken" for meeting `id`, once Sokki has named its
/// speakers: every voice but the user's leaves its `speakers.json`.
pub fn drop_other_voices(app: &AppHandle, id: &str) {
    if !only_my_voice(app) {
        return;
    }
    let names = user_names(app);
    let dir = store(app).audio_dir(id);
    match sokki_engine::speakers::drop_voices(&dir, |n| is_user(&names, n)) {
        Ok(0) => {}
        Ok(n) => log::info!("Meeting {id}: {n} voice(s) of other people not kept (only my voice)"),
        Err(e) => log::warn!("Meeting {id}: other voices not dropped: {e}"),
    }
}

/// "Nur meine Stimme merken" was turned on (or is on at launch): deletes
/// every voice but the user's, in every meeting's `speakers.json` and in
/// the voice profiles. Names, addresses and tags stay. Returns
/// (meeting voices, profile voices) deleted.
pub fn forget_other_voices(app: &AppHandle) -> (usize, usize) {
    if !only_my_voice(app) {
        return (0, 0);
    }
    let _naming = naming();
    let names = user_names(app);
    let store = store(app);
    let mut in_meetings = 0;
    for r in store.list() {
        match sokki_engine::speakers::drop_voices(&store.audio_dir(&r.id), |n| is_user(&names, n)) {
            Ok(n) => in_meetings += n,
            Err(e) => log::warn!("Meeting {}: other voices not dropped: {e}", r.id),
        }
    }
    let in_profiles = process::voice_profiles(app)
        .map(|mut p| {
            p.forget_voices_except(|v| {
                is_user(&names, &v.name) || v.aliases.iter().any(|a| is_user(&names, a))
            })
            .unwrap_or_else(|e| {
                log::warn!("Voice profiles: other voices not deleted: {e:#}");
                0
            })
        })
        .unwrap_or(0);
    if in_meetings + in_profiles > 0 {
        log::info!(
            "Only my voice: deleted {in_meetings} voice(s) in meetings and {in_profiles} remembered voice(s)"
        );
    }
    (in_meetings, in_profiles)
}

/// The meeting settings changed (in the app, or the settings file was
/// edited): applies the privacy choices (meeting clips, only my voice, a
/// shorter audio period) in the background, so what they no longer keep
/// goes at once.
pub fn privacy_changed(
    app: &AppHandle,
    was: &crate::settings::MeetingSettings,
    now: &crate::settings::MeetingSettings,
) {
    let clips = now.meeting_clips != was.meeting_clips;
    let voices = now.only_my_voice && !was.only_my_voice;
    let audio = now.keep_audio_days < was.keep_audio_days;
    if !clips && !voices && !audio {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if audio {
            process::apply_retention(&app);
        }
        if clips {
            crate::voice_data::apply_meeting_clips(&app);
        }
        if voices {
            forget_other_voices(&app);
        }
    });
}

/// A name compared without case and extra spaces.
fn norm(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// `to` is another way to write `from`: another case, or the full name for
/// a first name ("Mara" → "Mara Lind") and back. Robin, 27 Nov 2026: one
/// person showed under a first name in some meetings, a full name in others.
fn same_name(from: &str, to: &str) -> bool {
    let (a, b) = (norm(from), norm(to));
    !a.is_empty()
        && !b.is_empty()
        && (a == b || b.starts_with(&format!("{a} ")) || a.starts_with(&format!("{b} ")))
}

/// The person called `from` is now called `to`, everywhere: their profile
/// (merged when `to` is known too), every meeting where a speaker has one
/// of their names, and the user's own name when it's them. Returns the
/// meetings that changed.
fn rename_person(
    app: &AppHandle,
    store: &MeetingStore,
    from: &str,
    to: &str,
    backup: Backup,
) -> Result<Vec<String>> {
    let mut profiles = process::voice_profiles(app).context("Voice profiles unavailable")?;
    // Every name of both records, before anything changes.
    let mut names: Vec<String> = vec![norm(from)];
    for n in [from, to] {
        if let Some(p) = profiles.person(n) {
            names.push(norm(&p.name));
            names.extend(p.aliases.iter().map(|a| norm(a)));
        }
    }
    let plan = rename_plan(store, &names, to);
    let mut settings = crate::settings::get_settings(app);
    let user_changes = is_old_name(&settings.meetings.user_name, &names, to);
    // A copy of everything this touches first (release manager, 27 Nov:
    // the join rewrites real notes in 40 meetings).
    if backup == Backup::Always || plan.len() > 1 {
        let mut files = vec![profiles.path().to_path_buf()];
        if let Some(root) = plan.first().map(|(r, _)| store.audio_dir(&r.id)) {
            if let Some(meetings) = root.parent() {
                files.push(meetings.join("index.json"));
            }
        }
        if user_changes {
            if let Ok(dir) = app.path().app_data_dir() {
                files.push(dir.join("settings_store.json"));
            }
        }
        for (r, _) in &plan {
            files.push(store.audio_dir(&r.id).join(process::SPEAKERS_FILE));
            if let Some(note) = r.note_path.as_deref() {
                files.push(std::path::PathBuf::from(note));
            }
        }
        let dir = app
            .path()
            .app_data_dir()
            .context("No app data folder")?
            .join("backups")
            .join(format!(
                "{}-{}",
                backup.prefix(),
                chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
            ));
        backup_files(&dir, &files)?;
        log::info!(
            "Speakers: {} file(s) backed up to {} before renaming a person in {} meeting(s)",
            files.len(),
            dir.display(),
            plan.len()
        );
    }
    profiles.rename_person(from, to)?;
    if user_changes {
        settings.meetings.user_name = to.to_string();
        crate::settings::write_settings(app, settings);
        log::info!("Speakers: the user's own name follows their person");
    }
    let mut changed = Vec::new();
    for (r, olds) in &plan {
        for old in olds {
            rename_in(app, store, &r.id, old, to, None)?;
        }
        changed.push(r.id.clone());
    }
    Ok(changed)
}

/// `name` is one of the person's `names` (normalised) and not yet written
/// exactly as `to`: another case counts as another spelling, so "mara lind"
/// → "Mara Lind" renames too (second review, 17 Dec 2026: only the profile
/// changed, every meeting kept the old spelling).
fn is_old_name(name: &str, names: &[String], to: &str) -> bool {
    name.split_whitespace().ne(to.split_whitespace()) && names.contains(&norm(name))
}

/// What each meeting renames for [`rename_person`]: the speakers there
/// with one of the person's old `names`. The meeting list and
/// speakers.json can disagree (a meeting of 26 Nov 2026 had a name only in
/// speakers.json and the note), so both are read.
fn rename_plan(
    store: &MeetingStore,
    names: &[String],
    to: &str,
) -> Vec<(MeetingRecord, Vec<String>)> {
    let mut plan = Vec::new();
    for r in store.list().into_iter().filter(processed) {
        let mut olds: Vec<String> = r
            .speakers
            .iter()
            .cloned()
            .chain(
                process::load_speakers(&store.audio_dir(&r.id))
                    .into_iter()
                    .map(|s| s.name),
            )
            .filter(|s| is_old_name(s, names, to))
            .collect();
        olds.sort();
        olds.dedup();
        if !olds.is_empty() {
            plan.push((r, olds));
        }
    }
    plan
}

/// When [`rename_person`] copies the files it changes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backup {
    /// Always (the join at start).
    Always,
    /// When more than one meeting changes (a rename in the card).
    SeveralMeetings,
}

impl Backup {
    fn prefix(self) -> &'static str {
        match self {
            Backup::Always => "speaker-join",
            Backup::SeveralMeetings => "speaker-rename",
        }
    }
}

/// Copies `files` that exist into `dir` (numbered, so equal names don't
/// clash) and writes `manifest.json` there: each original path with its
/// copy, so a restore puts every byte back where it was.
pub fn backup_files(dir: &Path, files: &[std::path::PathBuf]) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("Can't create {}", dir.display()))?;
    let mut manifest = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (i, f) in files.iter().enumerate() {
        if !f.is_file() || !seen.insert(f.clone()) {
            continue;
        }
        let name = f
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let copy = format!("{i:04}-{name}");
        std::fs::copy(f, dir.join(&copy))
            .with_context(|| format!("Backing up {} failed", f.display()))?;
        manifest.push(serde_json::json!({ "original": f, "copy": copy }));
    }
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )
    .with_context(|| format!("Can't write {}", dir.display()))?;
    Ok(())
}

/// Joins the records of one person that came apart before Sokki knew old
/// names (27 Nov 2026: three people each as a first name with the voice
/// and as a full name with the address). A first name joins the one full
/// name that starts with it when both share an address, the first name has
/// none, or it is the user's. Runs at start; does nothing once joined.
pub fn join_name_variants(app: &AppHandle) {
    let Some(profiles) = process::voice_profiles(app) else {
        return;
    };
    let user = norm(&user_name(app));
    let people = profiles.profiles().to_vec();
    let mut pairs = Vec::new();
    for short in &people {
        let longer: Vec<_> = people
            .iter()
            .filter(|p| {
                p.name != short.name
                    && norm(&p.name).starts_with(&format!("{} ", norm(&short.name)))
            })
            .collect();
        let [long] = longer.as_slice() else { continue };
        let shared = short.emails.iter().any(|e| long.emails.contains(e));
        if shared || short.emails.is_empty() || norm(&short.name) == user {
            pairs.push((short.name.clone(), long.name.clone()));
        }
    }
    let store = store(app);
    for (short, long) in &pairs {
        match rename_person(app, &store, short, long, Backup::Always) {
            Ok(ids) => log::info!(
                "Speakers: joined two records of one person ({} meeting(s) renamed)",
                ids.len()
            ),
            Err(e) => log::warn!("Speakers: joining two records of one person failed: {e:#}"),
        }
    }
    if !pairs.is_empty() {
        crate::local_index::refresh(app);
    }
}

/// Who meeting `r` invited, to weigh a voice match by (`None`: no guest
/// list besides the user).
pub fn guest_list(
    app: &AppHandle,
    store: &MeetingStore,
    r: &MeetingRecord,
) -> Option<voices::GuestList> {
    voices::GuestList::new(&invitees(store, r)?, &people(app), &user_name(app))
}

/// Meeting `r`'s complete list of who was in the call, from
/// `call_participants.json` only (no request to Google).
pub fn call_roster(
    app: &AppHandle,
    store: &MeetingStore,
    r: &MeetingRecord,
) -> Option<voices::Roster> {
    let list = super::call_roster::load(&store.audio_dir(&r.id)).filter(|l| l.complete)?;
    let people: Vec<(String, Option<String>)> =
        list.people.into_iter().map(|p| (p.name, p.email)).collect();
    Some(voices::Roster::new(&people, &user_name(app)).with_known(&known_names(app)))
}

/// The names of everyone Sokki knows by voice.
pub fn known_names(app: &AppHandle) -> Vec<String> {
    process::voice_profiles(app)
        .map(|p| p.profiles().iter().map(|v| v.name.clone()).collect())
        .unwrap_or_default()
}

/// The call list for a speaker on `track`: only for the call's sound. On
/// the microphone speak people in the room with the user, who aren't on a
/// call app's list; an unknown track (older meetings) isn't checked.
pub fn roster_for<'a>(
    roster: Option<&'a voices::Roster>,
    track: Option<&str>,
) -> Option<&'a voices::Roster> {
    roster.filter(|_| track == Some("system"))
}

/// Whether `name` may name a speaker of a call with a complete `roster`:
/// on it by address (their voice profile's) or by name.
fn in_call(app: &AppHandle, roster: Option<&voices::Roster>, name: &str) -> bool {
    let Some(r) = roster else { return true };
    let emails = process::voice_profiles(app)
        .and_then(|p| p.person(name).map(|p| p.emails.clone()))
        .unwrap_or_default();
    r.has(name, &emails)
}

/// The known person speaker embedding `e` names (`voices::match_voice`),
/// with a log line of the similarities (no names) for meeting `id`.
pub fn name_by_voice(
    profiles: &diarize::VoiceProfiles,
    e: &[f32],
    guests: Option<&voices::GuestList>,
    roster: Option<&voices::Roster>,
    id: &str,
    what: &str,
) -> Option<String> {
    let m = voices::match_voice_in_call(
        &profiles.scores(e),
        profiles.threshold(),
        guests,
        roster,
        |n| {
            profiles
                .person(n)
                .map(|p| p.emails.clone())
                .unwrap_or_default()
        },
    );
    if m.best.is_some() {
        log::info!("Meeting {id}: {what}: {}", m.describe());
    }
    m.name
}

/// Known people, from the voice profiles.
pub fn people(app: &AppHandle) -> Vec<Person> {
    process::voice_profiles(app)
        .map(|p| {
            p.profiles()
                .iter()
                .map(|v| Person {
                    name: v.name.clone(),
                    emails: v.emails.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The meeting's calendar event: `event.json` next to its audio, else the
/// calendar (then kept there). `None` without one, or without access.
pub fn calendar_event(
    store: &MeetingStore,
    r: &MeetingRecord,
) -> Option<meeting_mail::calendar::CalendarEvent> {
    let dir = store.audio_dir(&r.id);
    let path = dir.join(EVENT_FILE);
    if let Some(e) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
    {
        return Some(e);
    }
    if calendar::access() != calendar::CalendarAccess::Allowed {
        return None;
    }
    let event = super::mail::find_event(r)?;
    if dir.is_dir() {
        write_event(&path, &event, &r.id);
    }
    Some(event)
}

/// Keeps `event` as meeting `id`'s calendar event: a recording started from
/// that event's reminder belongs to it whatever the times say
/// (`reminder.rs`). Returns how many guests besides the user it has.
pub fn keep_event(
    store: &MeetingStore,
    id: &str,
    event: &meeting_mail::calendar::CalendarEvent,
) -> usize {
    let dir = store.audio_dir(id);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        log::warn!("Meeting {id}: keeping its calendar event failed: {e}");
        return 0;
    }
    write_event(&dir.join(EVENT_FILE), event, id);
    event
        .organizer
        .iter()
        .chain(event.attendees.iter())
        .filter(|a| !a.is_me)
        .count()
}

fn write_event(path: &Path, event: &meeting_mail::calendar::CalendarEvent, id: &str) {
    let tmp = path.with_extension("json.tmp");
    let saved = serde_json::to_string_pretty(event)
        .map_err(anyhow::Error::from)
        .and_then(|text| Ok(std::fs::write(&tmp, text)?))
        .and_then(|_| Ok(std::fs::rename(&tmp, path)?));
    if let Err(e) = saved {
        log::warn!("Meeting {id}: keeping its calendar event failed: {e:#}");
    }
}

/// Who was invited to the meeting: `invitees.json`, else its calendar
/// event (cached). `None` when unknown.
pub fn invitees(store: &MeetingStore, r: &MeetingRecord) -> Option<Vec<Invitee>> {
    let path = store.audio_dir(&r.id).join(INVITEES_FILE);
    // An empty list counts as unknown: Sokki wrote some before 29 Nov 2026
    // (22 of 31 on Robin's Mac), and they hid the event for good.
    if let Some(list) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<Invitee>>(&text).ok())
        .filter(|l| !l.is_empty())
    {
        return Some(list);
    }
    let event = calendar_event(store, r);
    if event.is_none() && calendar::access() != calendar::CalendarAccess::Allowed {
        return None;
    }
    let list: Vec<Invitee> = event
        .map(|e| {
            // The organizer is invited too (often the one who runs it).
            e.organizer
                .iter()
                .chain(e.attendees.iter())
                .filter(|a| {
                    use meeting_mail::calendar::{Kind, Status};
                    a.status != Status::Declined && !matches!(a.kind, Kind::Room | Kind::Resource)
                })
                .map(|a| Invitee {
                    name: a.name.clone(),
                    email: a.email.as_deref().and_then(meeting_mail::normalize_email),
                    is_me: a.is_me,
                })
                .collect()
        })
        .unwrap_or_default();
    // An empty list isn't kept: the event may come later (a calendar added
    // afterwards, as on 2026-11-26).
    if !list.is_empty() {
        let _ = std::fs::write(&path, serde_json::to_string(&list).unwrap_or_default());
    } else if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    Some(list)
}

fn processed(r: &MeetingRecord) -> bool {
    matches!(r.status, MeetingStatus::Done) && !r.sample
}

fn all_speakers(store: &MeetingStore) -> (Vec<MeetingRecord>, Vec<MeetingSpeakers>) {
    all_speakers_named(store, None)
}

/// [`all_speakers`], each name as the person's own (`profiles`), so one
/// person is one voice on the Sprecher page whatever a note still says.
fn all_speakers_named(
    store: &MeetingStore,
    profiles: Option<&diarize::VoiceProfiles>,
) -> (Vec<MeetingRecord>, Vec<MeetingSpeakers>) {
    let records: Vec<MeetingRecord> = store.list().into_iter().filter(processed).collect();
    let meetings = records
        .iter()
        .map(|r| MeetingSpeakers {
            meeting_id: r.id.clone(),
            started_at: r.started_at.clone(),
            speakers: process::load_speakers(&store.audio_dir(&r.id))
                .into_iter()
                .map(|mut s| {
                    if let Some(p) = profiles.filter(|_| !is_placeholder(&s.name)) {
                        s.name = p.canonical(&s.name);
                    }
                    s
                })
                .collect(),
        })
        .filter(|m| !m.speakers.is_empty())
        .collect();
    (records, meetings)
}

// ------------------------------------------------------------ the page

/// What a speaker said in a meeting: its longest lines, longest first.
fn lines_of(r: &MeetingRecord, store: &MeetingStore, speaker: &str, max: usize) -> Vec<VoiceLine> {
    let Some(md) = r
        .note_path
        .as_deref()
        .and_then(|p| std::fs::read_to_string(p).ok())
    else {
        return Vec::new();
    };
    let audio = !r.audio_deleted && has_audio(store, r);
    let mut lines: Vec<VoiceLine> = transcript_from_note(&md)
        .segments
        .into_iter()
        .filter(|s| s.speaker == speaker && s.text.split_whitespace().count() >= 3)
        .map(|s| VoiceLine {
            meeting_id: r.id.clone(),
            meeting_title: r.title.clone().unwrap_or_default(),
            started_at: r.started_at.clone(),
            speaker: speaker.to_string(),
            start_s: s.start_s,
            text: s.text,
            audio,
        })
        .collect();
    lines.sort_by(|a, b| b.text.len().cmp(&a.text.len()));
    lines.truncate(max);
    lines
}

fn has_audio(store: &MeetingStore, r: &MeetingRecord) -> bool {
    let dir = store.audio_dir(&r.id);
    r.tracks.iter().any(|t| dir.join(t).exists())
}

/// Every voice across meetings, for the Sprecher page.
pub fn page(app: &AppHandle) -> VoicesPage {
    let store = store(app);
    let profiles = process::voice_profiles(app);
    let objections = super::mail::objections(app);
    let user = person_name(app, &user_name(app));
    let (records, meetings) = all_speakers_named(&store, profiles.as_ref());
    let groups = voices::group(&meetings, &user, SAME_VOICE);
    let people = people(app);
    let by_id: HashMap<&str, &MeetingRecord> = records.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut invitee_cache: HashMap<String, Vec<Invitee>> = HashMap::new();
    let tag_ctx = super::people_tags::ctx(app);
    let mut out = Vec::new();
    let mut once = 0;
    for g in &groups {
        let unnamed = g.unnamed().count() as u32;
        if g.name.is_none() && g.members.len() < 2 {
            once += 1;
            continue;
        }
        let profile = g.name.as_deref().and_then(|n| profiles.as_ref()?.person(n));
        let suggestion = if g.name.is_none() {
            for m in &g.members {
                if !invitee_cache.contains_key(&m.meeting_id) {
                    if let Some(list) = by_id
                        .get(m.meeting_id.as_str())
                        .and_then(|r| invitees(&store, r))
                    {
                        invitee_cache.insert(m.meeting_id.clone(), list);
                    }
                }
            }
            let of = g
                .members
                .iter()
                .filter(|m| invitee_cache.contains_key(&m.meeting_id))
                .count() as u32;
            voices::group_candidates(g, &invitee_cache, &people, &user)
                .into_iter()
                .next()
                .map(|(c, n)| VoiceSuggestion {
                    name: c.name,
                    email: c.email,
                    invited: n as u32,
                    of,
                })
        } else {
            None
        };
        // A line from each of the newest meetings, longest first.
        let mut lines: Vec<VoiceLine> = g
            .members
            .iter()
            .take(8)
            .filter_map(|m| by_id.get(m.meeting_id.as_str()).map(|r| (r, m)))
            .flat_map(|(r, m)| lines_of(r, &store, &m.speaker, 1))
            .collect();
        lines.sort_by(|a, b| b.audio.cmp(&a.audio).then(b.text.len().cmp(&a.text.len())));
        lines.truncate(3);
        out.push(VoiceInfo {
            id: g.id.clone(),
            name: g.name.clone(),
            is_user: g.is_user,
            meetings: {
                let mut ids: Vec<&str> = g.members.iter().map(|m| m.meeting_id.as_str()).collect();
                ids.sort_unstable();
                ids.dedup();
                ids.len() as u32
            },
            unnamed,
            last: g.last.clone(),
            members: g
                .members
                .iter()
                .map(|m| VoiceMember {
                    meeting_id: m.meeting_id.clone(),
                    speaker: m.speaker.clone(),
                })
                .collect(),
            emails: profile.map(|p| p.emails.clone()).unwrap_or_default(),
            remembered: profile.is_some_and(|p| !p.embeddings.is_empty()),
            no_mail: profile
                .is_some_and(|p| p.no_mail || p.emails.iter().any(|e| objections.contains(e))),
            suggestion,
            lines,
            tags: match g.name.as_deref() {
                Some(n) => tag_ctx
                    .person(n)
                    .into_iter()
                    .map(super::people_tags::info)
                    .collect(),
                None if g.is_user => tag_ctx
                    .person(&user)
                    .into_iter()
                    .map(super::people_tags::info)
                    .collect(),
                None => Vec::new(),
            },
        });
    }
    VoicesPage { voices: out, once }
}

// ------------------------------------------------------------ naming

/// Renames `from` to `to` in one meeting: note, speakers.json, record;
/// `by` says who gave the name (`None`: as before). Returns the speaker's voice embedding.
fn rename_in(
    app: &AppHandle,
    store: &MeetingStore,
    id: &str,
    from: &str,
    to: &str,
    by: Option<NamedBy>,
) -> Result<Option<Vec<f32>>> {
    let embedding = rename_files(store, id, from, to, by)?;
    super::emit_changed(app, id);
    Ok(embedding)
}

/// [`rename_in`] without telling the app.
fn rename_files(
    store: &MeetingStore,
    id: &str,
    from: &str,
    to: &str,
    by: Option<NamedBy>,
) -> Result<Option<Vec<f32>>> {
    let record = store.get(id).context("Meeting not found")?;
    let dir = store.audio_dir(id);
    let note = record.note_path.as_deref().map(Path::new);
    let embedding = sokki_engine::speakers::rename(&dir, note, from, to, by)?;
    store.update(id, |r| {
        for s in &mut r.speakers {
            if *s == from {
                *s = to.trim().to_string();
            }
        }
        // Someone who already spoke here: one speaker, one chip.
        let mut seen = std::collections::HashSet::new();
        r.speakers.retain(|s| seen.insert(s.clone()));
    })?;
    Ok(embedding)
}

/// The user accepts speaker `name` of meeting `id` as named.
fn confirm_in(store: &MeetingStore, id: &str, name: &str) {
    if let Err(e) = sokki_engine::speakers::confirm(&store.audio_dir(id), name) {
        log::warn!("Meeting {id}: keeping a speaker's name as the user's failed: {e:#}");
    }
}

/// Names the one speaker left once everything else is placed (see
/// `voices::propose`), repeatedly. Returns the names given.
fn name_the_rest(app: &AppHandle, store: &MeetingStore, id: &str) -> Vec<String> {
    let mut given = Vec::new();
    for _ in 0..8 {
        let Some(p) = proposals(app, store, id)
            .into_iter()
            .find(|p| p.left.is_some())
        else {
            break;
        };
        let mut left = p.left.expect("checked");
        left.name = person_name(app, &left.name);
        if rename_in(
            app,
            store,
            id,
            &p.speaker,
            &left.name,
            Some(NamedBy::GuestList),
        )
        .is_err()
        {
            break;
        }
        // Their address names them in the next meeting's guest list too.
        if let (Some(email), Some(mut profiles)) =
            (left.email.as_ref(), process::voice_profiles(app))
        {
            let _ = profiles.update(&left.name, |p| {
                if !p.emails.iter().any(|e| e == email) {
                    p.emails.push(email.clone());
                }
            });
        }
        log::info!("Meeting {id}: the last unnamed speaker is the last invitee");
        given.push(left.name);
    }
    given
}

/// The names a voice carries in other meetings, per unnamed speaker.
fn voice_names(app: &AppHandle, store: &MeetingStore, id: &str) -> HashMap<String, String> {
    let (_, meetings) = all_speakers(store);
    let groups = voices::group(&meetings, &user_name(app), SAME_VOICE);
    let mut out = HashMap::new();
    for g in groups {
        let Some(name) = g.name else { continue };
        for m in g
            .members
            .iter()
            .filter(|m| m.meeting_id == id && is_placeholder(&m.speaker))
        {
            out.insert(m.speaker.clone(), name.clone());
        }
    }
    out
}

impl From<voices::Candidate> for NameCandidate {
    fn from(c: voices::Candidate) -> Self {
        Self {
            name: c.name,
            email: c.email,
            source: match c.source {
                voices::Source::Voice => "voice",
                voices::Source::Invited => "invited",
            }
            .into(),
        }
    }
}

/// [`proposals`] for the app.
pub fn speaker_proposals(app: &AppHandle, id: &str) -> Vec<SpeakerProposal> {
    proposals(app, &store(app), id)
        .into_iter()
        .map(|p| SpeakerProposal {
            speaker: p.speaker,
            candidates: p.candidates.into_iter().map(Into::into).collect(),
        })
        .collect()
}

/// What Sokki proposes for the unnamed speakers of meeting `id`.
pub fn proposals(app: &AppHandle, store: &MeetingStore, id: &str) -> Vec<Proposal> {
    let Some(r) = store.get(id).filter(processed) else {
        return Vec::new();
    };
    let speakers = process::load_speakers(&store.audio_dir(id));
    if !speakers.iter().any(|s| is_placeholder(&s.name)) {
        return Vec::new();
    }
    let invitees = invitees(store, &r).unwrap_or_default();
    let mut proposals = voices::propose(
        &speakers,
        &invitees,
        &people(app),
        &user_name(app),
        &voice_names(app, store, id),
    );
    // A complete call list: nobody who wasn't in the call is proposed.
    if let Some(roster) = call_roster(app, store, &r) {
        let profiles = process::voice_profiles(app);
        let on_list = |c: &voices::Candidate| {
            let mut emails = profiles
                .as_ref()
                .and_then(|p| p.person(&c.name).map(|p| p.emails.clone()))
                .unwrap_or_default();
            emails.extend(c.email.clone());
            roster.has(&c.name, &emails)
        };
        let before: usize = proposals.iter().map(|p| p.candidates.len()).sum();
        for p in &mut proposals {
            let track = speakers
                .iter()
                .find(|s| s.name == p.speaker)
                .and_then(|s| s.track.as_deref());
            if roster_for(Some(&roster), track).is_none() {
                continue;
            }
            p.candidates.retain(|c| on_list(c));
            p.left = p.left.take().filter(|c| on_list(c));
        }
        proposals.retain(|p| !p.candidates.is_empty() || p.left.is_some());
        let after: usize = proposals.iter().map(|p| p.candidates.len()).sum();
        if after < before {
            log::info!(
                "Meeting {id}: {} proposed name(s) not on the call's list, not proposed",
                before - after
            );
        }
    }
    proposals
}

/// Gives the speakers `members` the name `to`, in every meeting. With
/// `consent`, Sokki keeps the voice and recognises it from now on. Returns
/// how many meetings changed, including the ones where that left one name.
pub fn name_voice(
    app: &AppHandle,
    members: &[VoiceMember],
    to: &str,
    emails: &[String],
    consent: bool,
) -> Result<u32> {
    if to.trim().is_empty() {
        bail!("The name is empty.");
    }
    let _naming = naming();
    // "mara lind" for a known "Mara Lind" is them, not someone new.
    let canonical = person_name(app, to);
    let to = canonical.as_str();
    // "Nur meine Stimme merken": only the user's voice is ever kept.
    let consent = consent && may_remember(app, to);
    let store = store(app);
    let mut embeddings = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    // Speakers renamed here, for their summaries: (meeting, old name, merged).
    let mut renamed: Vec<(String, String, bool)> = Vec::new();
    for m in members {
        // A known person given their full name (or another spelling): the
        // person is renamed, in every meeting, not split in two.
        let known = !is_placeholder(&m.speaker)
            && process::voice_profiles(app).is_some_and(|p| p.person(&m.speaker).is_some());
        if m.speaker != to && known && same_name(&m.speaker, to) {
            for id in rename_person(app, &store, &m.speaker, to, Backup::SeveralMeetings)? {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            // Everywhere else the name keeps its reason; here the user gave it.
            confirm_in(&store, &m.meeting_id, to);
            if let Some(e) = process::load_speakers(&store.audio_dir(&m.meeting_id))
                .into_iter()
                .find(|s| s.name == to)
                .and_then(|s| s.embedding)
            {
                embeddings.push(e);
            }
            if !ids.contains(&m.meeting_id) {
                ids.push(m.meeting_id.clone());
            }
            continue;
        }
        if m.speaker != to {
            let merge = store
                .get(&m.meeting_id)
                .is_some_and(|r| r.speakers.iter().any(|s| s == to));
            embeddings.extend(rename_in(
                app,
                &store,
                &m.meeting_id,
                &m.speaker,
                to,
                Some(NamedBy::User),
            )?);
            renamed.push((m.meeting_id.clone(), m.speaker.clone(), merge));
        } else {
            // The name Sokki gave, accepted: now the user's.
            confirm_in(&store, &m.meeting_id, to);
            if let Some(e) = process::load_speakers(&store.audio_dir(&m.meeting_id))
                .into_iter()
                .find(|s| s.name == to)
                .and_then(|s| s.embedding)
            {
                embeddings.push(e);
            }
        }
        if !ids.contains(&m.meeting_id) {
            ids.push(m.meeting_id.clone());
        }
    }
    let mut profiles = process::voice_profiles(app).context("Voice profiles unavailable")?;
    let now = chrono::Utc::now().to_rfc3339();
    if consent {
        for e in embeddings
            .iter()
            .rev()
            .take(diarize::profiles::MAX_EMBEDDINGS_PER_NAME)
        {
            profiles
                .enroll(to, e)
                .map_err(|e| anyhow::anyhow!("{e:#}"))?;
        }
    }
    let known = profiles.person(to).is_some();
    if consent || !emails.is_empty() || known {
        profiles.update(to, |p| {
            for e in emails {
                if !p.emails.iter().any(|x| x.eq_ignore_ascii_case(e.trim())) {
                    p.emails.push(e.clone());
                }
            }
            if consent {
                p.consent_at.get_or_insert_with(|| now.clone());
                p.last_heard = Some(now.clone());
            }
        })?;
    }
    let mut changed = ids.len() as u32;
    // The renamed notes, in the index (in the background).
    crate::local_index::refresh(app);
    // Their summaries follow, in the background.
    for (id, from, merge) in &renamed {
        super::summary_names::after_rename(app, id, from, to, *merge);
    }
    for id in &ids {
        changed += name_the_rest(app, &store, id).len() as u32;
        crate::hooks::meeting_event(app, sokki_engine::hooks::event::MEETING_SPEAKERS_NAMED, id);
    }
    // A voice Sokki may keep now can name it in older meetings too.
    if consent {
        spawn_enrich(app);
    }
    Ok(changed)
}

// ------------------------------------------------- merge: check and undo

/// Speech shorter than this is not learned (research
/// speaker-merge-profile-2026-11.md: "under ~5 s of speech").
const MIN_SAMPLE_S: f64 = 5.0;

/// Whether adding `sample` to a person's `own` embeddings would make one of
/// the `others` (other people's speakers and profiles) match the person.
/// Returns the other person closest to the sample among those, with its
/// similarity: then the sample is not learned. The rule of
/// docs/research/speaker-merge-profile-2026-11.md: it refused the two
/// polluting samples of the real case (5 and 31 wrong matches) and accepted
/// the two good ones.
fn sample_pollutes(
    own: &[Vec<f32>],
    sample: &[f32],
    others: &[(String, Vec<f32>)],
    threshold: f32,
) -> Option<(String, f32)> {
    let best = |e: &[f32]| {
        own.iter()
            .filter(|o| o.len() == e.len())
            .map(|o| diarize::cosine(o, e))
            .fold(f32::MIN, f32::max)
    };
    let mut worst: Option<(String, f32)> = None;
    for (name, e) in others {
        if e.len() != sample.len() {
            continue;
        }
        let with = diarize::cosine(sample, e);
        if with >= threshold && best(e) < threshold && worst.as_ref().is_none_or(|w| with > w.1) {
            worst = Some((name.clone(), with));
        }
    }
    worst
}

const UNDO_DIR: &str = "undo-naming";
/// In [`UNDO_DIR`]: the meeting had no summary mark when it was kept.
const NO_MARK: &str = "no-summary-mark";
/// In [`UNDO_DIR`]: kept by a correction ("Das war jemand anderes"), so
/// its "Rückgängig" never takes back another change kept since.
const BY_CORRECTION: &str = "by-correction";

/// [`keep_for_undo_at`] for a correction: marked as one, for
/// [`undo_at`] (second review, 17 Dec 2026: a naming in between replaced
/// the meeting's undo, and the correction's "Rückgängig (alle)" undid it).
fn keep_correction_at(store: &MeetingStore, profiles: Option<&Path>, id: &str) -> Result<()> {
    keep_for_undo_at(store, profiles, id)?;
    std::fs::write(store.audio_dir(id).join(UNDO_DIR).join(BY_CORRECTION), "")?;
    Ok(())
}

/// Keeps what a naming from the card changes in meeting `id` (its note,
/// speakers, speaker list) and the voice profiles, so "Rückgängig" can put
/// them back. One step deep: the next naming replaces it.
fn keep_for_undo(app: &AppHandle, store: &MeetingStore, id: &str) -> Result<()> {
    keep_for_undo_at(store, Some(&process::profiles_path(app)), id)
}

/// [`keep_for_undo`] with the voice profiles at `profiles` (`None`: the
/// change leaves them alone, as a correction in another meeting does).
fn keep_for_undo_at(store: &MeetingStore, profiles: Option<&Path>, id: &str) -> Result<()> {
    let r = store.get(id).context("Meeting not found")?;
    let dir = store.audio_dir(id);
    let undo = dir.join(UNDO_DIR);
    let _ = std::fs::remove_dir_all(&undo);
    std::fs::create_dir_all(&undo).with_context(|| format!("Can't create {}", undo.display()))?;
    let copy = |from: &Path, name: &str| -> Result<()> {
        if from.exists() {
            std::fs::copy(from, undo.join(name))
                .with_context(|| format!("Can't copy {}", from.display()))?;
        }
        Ok(())
    };
    copy(&dir.join(process::SPEAKERS_FILE), "speakers.json")?;
    copy(
        &dir.join(meeting_core::note::SEGMENTS_FILE),
        "segments.jsonl",
    )?;
    // The summary's mark too: without it the restored summary would count
    // as edited by hand, and a later rename would no longer bring it along.
    let mark = dir.join(sokki_engine::speakers::SUMMARY_MARK_FILE);
    copy(&mark, "summary-mark.txt")?;
    if !mark.exists() {
        // None yet (an older meeting): one written after this goes on undo.
        std::fs::write(undo.join(NO_MARK), "")?;
    }
    if let Some(note) = r.note_path.as_deref() {
        copy(Path::new(note), "note.md")?;
    }
    if let Some(p) = profiles {
        if p.exists() {
            copy(p, "voice-profiles.json")?;
        } else {
            // No profiles yet: an undo takes back the ones the change made.
            std::fs::write(
                undo.join("voice-profiles.json"),
                br#"{"version":1,"profiles":[]}"#,
            )?;
        }
    }
    std::fs::write(
        undo.join("record-speakers.json"),
        serde_json::to_string(&r.speakers)?,
    )?;
    Ok(())
}

/// The voice profiles as a change of meeting `id` left them, next to the
/// copy [`keep_for_undo_at`] kept from before it: with both, an undo takes
/// back only what this change did to them ([`unmerge_profiles`]) and keeps
/// what else changed since (second review, 16 Dec 2026: a voice learned in
/// between was lost). Without it, the undo restores the whole file.
fn seal_undo_at(store: &MeetingStore, profiles: &Path, id: &str) {
    let undo = store.audio_dir(id).join(UNDO_DIR);
    if !undo.join("voice-profiles.json").exists() {
        return;
    }
    let after = undo.join(PROFILES_AFTER);
    let kept = match std::fs::read(profiles) {
        Ok(bytes) => std::fs::write(&after, bytes),
        // No file: the change left no profiles.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            std::fs::write(&after, br#"{"version":1,"profiles":[]}"#)
        }
        Err(e) => Err(e),
    };
    if let Err(e) = kept {
        // The undo then restores the whole file, as before.
        let _ = std::fs::remove_file(&after);
        log::warn!("Meeting {id}: keeping the profiles after a change failed: {e:#}");
    }
}

/// The copy of the voice profiles after a change, in the undo folder.
const PROFILES_AFTER: &str = "voice-profiles-after.json";

/// The voice profiles after an undo: `now`, with what one change did
/// (`before` → `after`) taken back. A person the change touched and nobody
/// touched since is as `before`; one changed since keeps those changes,
/// and only the samples and addresses the change added or removed are
/// taken back or put back.
fn unmerge_profiles(
    before: &serde_json::Value,
    after: &serde_json::Value,
    now: &serde_json::Value,
) -> serde_json::Value {
    use serde_json::Value;
    let people = |v: &Value| -> Vec<Value> {
        v.get("profiles")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let name = |p: &Value| {
        p.get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let find = |list: &[Value], n: &str| list.iter().find(|p| name(p) == n).cloned();
    let items = |p: Option<&Value>, field: &str| -> Vec<Value> {
        p.and_then(|p| p.get(field))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let (b, a, n) = (people(before), people(after), people(now));
    let mut out = Vec::new();
    for p in &n {
        let who = name(p);
        let (pb, pa) = (find(&b, &who), find(&a, &who));
        if pa.as_ref() == Some(p) {
            // Untouched since the change: as before it (gone if it came
            // with the change).
            out.extend(pb);
            continue;
        }
        let mut p = p.clone();
        if let Some(pa) = &pa {
            for field in ["embeddings", "emails"] {
                let was = items(pb.as_ref(), field);
                let made = items(Some(pa), field);
                let mut list = items(Some(&p), field);
                // What the change added goes; what it removed comes back.
                list.retain(|x| was.contains(x) || !made.contains(x));
                for x in &was {
                    if !made.contains(x) && !list.contains(x) {
                        list.push(x.clone());
                    }
                }
                if let Some(o) = p.as_object_mut() {
                    o.insert(field.to_string(), Value::Array(list));
                }
            }
            // Someone only the change made, left with no voice and no
            // address once those go: gone too, though a tag or the last
            // time heard changed since.
            let empty = |f: &str| items(Some(&p), f).is_empty();
            if pb.is_none() && empty("embeddings") && empty("emails") {
                continue;
            }
        }
        out.push(p);
    }
    // Someone the change removed, still gone: back.
    for p in &b {
        let who = name(p);
        if find(&a, &who).is_none() && find(&n, &who).is_none() {
            out.push(p.clone());
        }
    }
    let mut v = now.clone();
    match v.as_object_mut() {
        Some(o) => {
            o.insert("profiles".into(), Value::Array(out));
        }
        None => v = serde_json::json!({ "version": 1, "profiles": out }),
    }
    v
}

/// Puts the voice profiles at `profiles` back from undo folder `undo`:
/// only what the change did when it left its after-copy, else the whole
/// file as it was.
fn restore_profiles(undo: &Path, profiles: &Path) -> Result<()> {
    let before = undo.join("voice-profiles.json");
    if !before.exists() {
        return Ok(());
    }
    let read = |p: &Path| -> Option<serde_json::Value> {
        serde_json::from_slice(&std::fs::read(p).ok()?).ok()
    };
    let merged = match (read(&before), read(&undo.join(PROFILES_AFTER))) {
        (Some(b), Some(a)) => {
            let now = match std::fs::read(profiles) {
                Ok(bytes) => serde_json::from_slice(&bytes)
                    .with_context(|| format!("Can't read {}", profiles.display()))?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    serde_json::json!({ "version": 1, "profiles": [] })
                }
                Err(e) => return Err(e).context("Can't read the voice profiles"),
            };
            Some(unmerge_profiles(&b, &a, &now))
        }
        _ => None,
    };
    match merged {
        Some(v) => {
            let tmp = profiles.with_extension("json.undo-tmp");
            std::fs::write(&tmp, serde_json::to_vec_pretty(&v)?)
                .with_context(|| format!("Can't write {}", tmp.display()))?;
            std::fs::rename(&tmp, profiles)
                .with_context(|| format!("Can't restore {}", profiles.display()))?;
        }
        None => {
            std::fs::copy(&before, profiles)
                .with_context(|| format!("Can't restore {}", profiles.display()))?;
        }
    }
    Ok(())
}

/// Puts back what [`keep_for_undo_at`] kept for meeting `id`. Returns
/// false when nothing was kept.
fn restore_undo_at(store: &MeetingStore, profiles: &Path, id: &str) -> Result<bool> {
    let r = store.get(id).context("Meeting not found")?;
    let dir = store.audio_dir(id);
    let undo = dir.join(UNDO_DIR);
    let Some(speakers) = std::fs::read_to_string(undo.join("record-speakers.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
    else {
        return Ok(false);
    };
    // The profiles first: when they can't be read or written, the meeting
    // stays as it is, whole, and the undo can be tried again.
    restore_profiles(&undo, profiles)?;
    let back = |name: &str, to: &Path| -> Result<()> {
        let from = undo.join(name);
        if from.exists() {
            std::fs::copy(&from, to).with_context(|| format!("Can't restore {}", to.display()))?;
        }
        Ok(())
    };
    back("speakers.json", &dir.join(process::SPEAKERS_FILE))?;
    back(
        "segments.jsonl",
        &dir.join(meeting_core::note::SEGMENTS_FILE),
    )?;
    back(
        "summary-mark.txt",
        &dir.join(sokki_engine::speakers::SUMMARY_MARK_FILE),
    )?;
    if undo.join(NO_MARK).exists() {
        let _ = std::fs::remove_file(dir.join(sokki_engine::speakers::SUMMARY_MARK_FILE));
    }
    if let Some(note) = r.note_path.as_deref() {
        back("note.md", Path::new(note))?;
    }
    store.update(id, |r| r.speakers = speakers)?;
    let _ = std::fs::remove_dir_all(&undo);
    Ok(true)
}

/// Before a speaker of meeting `id` is given to `name`, someone Sokki knows:
/// keeps the meeting for "Rückgängig", then adds the speaker's voice to
/// the person's profile only when the person agreed to be recognised, the
/// sample is long enough, and it can't be mistaken for anyone else.
pub fn learn_voice_sample(
    app: &AppHandle,
    id: &str,
    speaker: &str,
    name: &str,
) -> Result<VoiceSampleCheck> {
    let store = store(app);
    keep_for_undo(app, &store, id)?;
    learn_checked(app, &store, id, speaker, name)
}

/// [`learn_voice_sample`] without keeping the meeting for "Rückgängig".
fn learn_checked(
    app: &AppHandle,
    store: &MeetingStore,
    id: &str,
    speaker: &str,
    name: &str,
) -> Result<VoiceSampleCheck> {
    let name = person_name(app, name);
    if !may_remember(app, &name) {
        return Ok(VoiceSampleCheck::not("no_consent"));
    }
    let dir = store.audio_dir(id);
    let Some(s) = process::load_speakers(&dir)
        .into_iter()
        .find(|s| s.name == speaker)
    else {
        return Ok(VoiceSampleCheck::not("no_sample"));
    };
    let Some(sample) = s.embedding else {
        return Ok(VoiceSampleCheck::not("no_sample"));
    };
    if s.speech_s.is_some_and(|t| t < MIN_SAMPLE_S) {
        return Ok(VoiceSampleCheck::not("short"));
    }
    let mut profiles = process::voice_profiles(app).context("Voice profiles unavailable")?;
    let Some(person) = profiles.person(&name).filter(|p| !p.embeddings.is_empty()) else {
        return Ok(VoiceSampleCheck::not("no_profile"));
    };
    if person.consent_at.is_none() {
        return Ok(VoiceSampleCheck::not("no_consent"));
    }
    let own = person.embeddings.clone();
    // Everyone else Sokki knows: other people's named speakers in every
    // meeting, and their profiles.
    let mut others: Vec<(String, Vec<f32>)> = Vec::new();
    for r in store.list().iter().filter(|r| processed(r)) {
        for o in process::load_speakers(&store.audio_dir(&r.id)) {
            if is_placeholder(&o.name) || (r.id == id && o.name == speaker) {
                continue;
            }
            let who = profiles.canonical(&o.name);
            if who != name {
                if let Some(e) = o.embedding {
                    others.push((who, e));
                }
            }
        }
    }
    for p in profiles.profiles() {
        if p.name != name {
            others.extend(p.embeddings.iter().map(|e| (p.name.clone(), e.clone())));
        }
    }
    if let Some((closer, score)) = sample_pollutes(&own, &sample, &others, profiles.threshold()) {
        log::info!("Meeting {id}: a speaker's voice was not learned, {score:.2} to someone else");
        return Ok(VoiceSampleCheck {
            learned: false,
            closer_to: Some(closer),
            reason: "closer".into(),
        });
    }
    profiles.enroll(&name, &sample)?;
    profiles.update(&name, |p| {
        p.last_heard = Some(chrono::Utc::now().to_rfc3339())
    })?;
    log::info!("Meeting {id}: a speaker's voice was added to a known person");
    spawn_enrich(app);
    Ok(VoiceSampleCheck {
        learned: true,
        closer_to: None,
        reason: "learned".into(),
    })
}

/// Undoes the last naming from the card in meeting `id` (`speaker` given
/// to `name`): the note, the speakers and the voice profiles as they were.
pub fn undo_naming(app: &AppHandle, id: &str, speaker: &str, _name: &str) -> Result<()> {
    let store = store(app);
    let undo = store.audio_dir(id).join(UNDO_DIR);
    let speakers: Vec<String> = std::fs::read_to_string(undo.join("record-speakers.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .context("Nothing to undo")?;
    if !speakers.iter().any(|s| s == speaker) {
        bail!("Nothing to undo for {speaker}");
    }
    restore_undo_at(&store, &process::profiles_path(app), id)?;
    log::info!("Meeting {id}: a naming was undone");
    super::emit_changed(app, id);
    crate::local_index::refresh(app);
    Ok(())
}

// --------------------------------------- the chip card: correct a speaker

/// How each speaker of meeting `id` got its name, for the chips: a name
/// Sokki guessed shows as one (KNOWN_ISSUES P26).
pub fn speaker_naming(app: &AppHandle, id: &str) -> Vec<SpeakerNaming> {
    let store = store(app);
    let Some(r) = store.get(id).filter(processed) else {
        return Vec::new();
    };
    let saved = process::load_speakers(&store.audio_dir(id));
    let profiles = process::voice_profiles(app);
    let canonical = |n: &str| match profiles.as_ref() {
        Some(p) => p.canonical(n),
        None => n.trim().to_string(),
    };
    // The guest list read once, for both checks (no second calendar
    // lookup when the meeting has none stored).
    let invited = invitees(&store, &r).unwrap_or_default();
    let people = people(app);
    let guests = voices::GuestList::new(&invited, &people, &user_name(app));
    let lists = super::mail::lists_with(app, &r, &invited);
    // Meetings per person, in one pass over every meeting.
    let mut count: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    for m in store.list().into_iter().filter(processed) {
        let mut seen = std::collections::HashSet::new();
        for x in m.speakers.iter().filter(|x| !is_placeholder(x)) {
            let c = canonical(x);
            if seen.insert(c.clone()) {
                *count.entry(c).or_default() += 1;
            }
        }
    }
    r.speakers
        .iter()
        .map(|name| {
            let s = saved.iter().find(|s| s.name == *name);
            let placeholder = is_placeholder(name);
            let person = canonical(name);
            let profile = profiles.as_ref().and_then(|p| p.person(&person));
            let emails = profile.map(|p| p.emails.clone()).unwrap_or_default();
            let on_list = if placeholder {
                None
            } else {
                match super::mail::listed(&lists, &people, &person) {
                    There::Invited => Some("invited"),
                    There::InCall | There::Huddle => Some("in_call"),
                    There::Confirmed | There::Guess => None,
                }
            };
            SpeakerNaming {
                speaker: name.clone(),
                named_by: s.and_then(|s| s.named_by).map(|b| b.as_str().to_string()),
                invited: guests
                    .as_ref()
                    .filter(|_| !placeholder)
                    .map(|g| g.has(&person, &emails) || on_list == Some("invited")),
                on_list: on_list.map(str::to_string),
                meetings: if placeholder {
                    1
                } else {
                    count.get(&person).copied().unwrap_or(1)
                },
                remembered: profile.is_some_and(|p| !p.embeddings.is_empty()),
                speech_s: s.and_then(|s| s.speech_s),
            }
        })
        .collect()
}

/// "Stimmt": the user accepts the name Sokki gave speaker `speaker` of
/// meeting `id`. It is the user's name from now on; nothing else changes.
pub fn confirm_speaker(app: &AppHandle, id: &str, speaker: &str) -> Result<()> {
    let started = std::time::Instant::now();
    let _naming = naming();
    let store = store(app);
    store
        .get(id)
        .filter(processed)
        .context("Meeting not found")?;
    if is_placeholder(speaker) {
        bail!("A speaker without a name can't be confirmed.");
    }
    // The user's own voice ("me") or a name the user gave stays as it is.
    let saved = process::load_speakers(&store.audio_dir(id));
    let here: Vec<_> = saved.iter().filter(|s| s.name == speaker).collect();
    if !here.is_empty()
        && here
            .iter()
            .all(|s| s.named_by.is_some_and(NamedBy::confirmed))
    {
        // A view that still showed "Stimmt" catches up.
        super::emit_changed(app, id);
        return Ok(());
    }
    if !sokki_engine::speakers::confirm(&store.audio_dir(id), speaker)? {
        bail!("No speaker {speaker} in this meeting");
    }
    log::info!(
        "Meeting {id}: the user confirmed a speaker's name ({} ms)",
        started.elapsed().as_millis()
    );
    super::emit_changed(app, id);
    crate::local_index::refresh(app);
    Ok(())
}

/// The transcript lines of `who` in note `md`.
fn lines_of_speaker(md: &str, who: &str) -> u32 {
    md.lines()
        .filter(|l| {
            l.starts_with("**[")
                && l.split_once("] ")
                    .is_some_and(|(_, r)| r.starts_with(&format!("{who}:**")))
        })
        .count() as u32
}

/// What [`reassign_files`] did.
#[derive(Debug)]
struct Moved {
    lines: u32,
    merged: bool,
}

/// Speaker `speaker` of meeting `id` was `to` (someone else than its name
/// says): renamed in this meeting only, as the user's word. The person the
/// name belonged to stays as they are everywhere else; when `to` spoke here
/// too, the two speakers become one.
fn reassign_files(
    store: &MeetingStore,
    id: &str,
    speaker: &str,
    to: &str,
    by: NamedBy,
) -> Result<Moved> {
    let r = store
        .get(id)
        .filter(processed)
        .context("Meeting not found")?;
    let to = to.trim();
    if to.is_empty() {
        bail!("The name is empty.");
    }
    if !r.speakers.iter().any(|s| s == speaker) {
        bail!("No speaker {speaker} in this meeting");
    }
    if to == speaker {
        bail!("{speaker} is already called that.");
    }
    let lines = r
        .note_path
        .as_deref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|md| lines_of_speaker(&md, speaker))
        .unwrap_or(0);
    let merged = r.speakers.iter().any(|s| s == to);
    rename_files(store, id, speaker, to, Some(by))?;
    Ok(Moved { lines, merged })
}

/// The other meetings where the voice `embedding` carries the name `name`
/// as Sokki's guess ([`voices::same_guess_elsewhere`]).
fn same_guess_in(store: &MeetingStore, id: &str, name: &str, embedding: &[f32]) -> Vec<SameGuess> {
    let (records, meetings) = all_speakers(store);
    voices::same_guess_elsewhere(&meetings, id, name, embedding, SAME_VOICE)
        .into_iter()
        .filter_map(|m| {
            let r = records.iter().find(|r| r.id == m.meeting_id)?;
            let s = meetings
                .iter()
                .find(|x| x.meeting_id == m.meeting_id)?
                .speakers
                .iter()
                .find(|s| s.name == m.speaker)?;
            let sample = r
                .samples_until
                .as_deref()
                .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                .is_some_and(|t| t > chrono::Utc::now());
            Some(SameGuess {
                meeting_id: m.meeting_id,
                speaker: m.speaker,
                title: r.title.clone().unwrap_or_default(),
                started_at: r.started_at.clone(),
                source_app: r.source_app.clone(),
                speech_s: s.speech_s,
                audio: (!r.audio_deleted && has_audio(store, r)) || sample,
                guessed: s.named_by.is_some(),
            })
        })
        .collect()
}

/// Who gives `to` when the user picks it: `Me` for the user's own name.
fn given_by(app: &AppHandle, to: &str) -> NamedBy {
    let user = crate::settings::get_settings(app).meetings.user_name;
    if !user.trim().is_empty() && norm(&user) == norm(to) {
        NamedBy::Me
    } else {
        NamedBy::User
    }
}

/// "Das war jemand anderes": speaker `speaker` of meeting `id` was `to`,
/// in this meeting only (design B, Robin 16 Dec 2026). The person whose
/// name the speaker had stays as they are everywhere else and learns
/// nothing from this voice (a sample of it they hold goes); `to` learns the
/// voice only with their consent and when it can't be mistaken for anyone
/// else ([`learn_voice_sample`]). Returns the other meetings where Sokki
/// gave the same voice the same name, for the same correction there.
pub fn reassign_speaker(
    app: &AppHandle,
    id: &str,
    speaker: &str,
    to: &str,
    emails: &[String],
) -> Result<Reassigned> {
    let started = std::time::Instant::now();
    let _naming = naming();
    let store = store(app);
    let to = person_name(app, to);
    // Checked before anything is kept: a refused pick keeps the last undo.
    let r = store
        .get(id)
        .filter(processed)
        .context("Meeting not found")?;
    if to.trim().is_empty() {
        bail!("The name is empty.");
    }
    if is_placeholder(&to) {
        bail!("Give the speaker a person's name.");
    }
    if !r.speakers.iter().any(|s| s == speaker) {
        bail!("No speaker {speaker} in this meeting");
    }
    if to == speaker {
        bail!("{speaker} is already called that.");
    }
    let by = given_by(app, &to);
    let profiles_path = process::profiles_path(app);
    keep_correction_at(&store, Some(&profiles_path), id)?;
    let before = process::load_speakers(&store.audio_dir(id))
        .into_iter()
        .find(|s| s.name == speaker);
    let voice = before.as_ref().and_then(|s| s.embedding.clone());
    let elsewhere = match (&voice, is_placeholder(speaker)) {
        (Some(e), false) => same_guess_in(&store, id, speaker, e),
        _ => Vec::new(),
    };
    // All of it or nothing: an error puts the meeting and the profiles back.
    let done = (|| -> Result<(Option<VoiceSampleCheck>, Moved)> {
        // The voice was never theirs: a sample of it they learned goes.
        if let (Some(v), Some(mut p)) = (&voice, process::voice_profiles(app)) {
            if !is_placeholder(speaker) {
                match unlearn(&mut p, speaker, v) {
                    Ok(0) => {}
                    Ok(n) => log::info!("Meeting {id}: {n} wrongly learned sample(s) removed"),
                    Err(e) => {
                        log::warn!("Meeting {id}: removing a wrongly learned sample failed: {e:#}")
                    }
                }
            }
        }
        let known = process::voice_profiles(app).is_some_and(|p| p.person(&to).is_some());
        let check = if known {
            Some(learn_checked(app, &store, id, speaker, &to)?)
        } else {
            None
        };
        Ok((check, reassign_files(&store, id, speaker, &to, by)?))
    })();
    let (check, moved) = match done {
        Ok(x) => x,
        Err(e) => {
            let _ = restore_undo_at(&store, &profiles_path, id);
            return Err(e);
        }
    };
    // The speaker is renamed: an address that can't be kept doesn't undo it.
    if !emails.is_empty() {
        if let Some(mut p) = process::voice_profiles(app) {
            let kept = p.update(&to, |p| {
                for e in emails.iter().map(|e| e.trim()).filter(|e| !e.is_empty()) {
                    if !p.emails.iter().any(|x| x.eq_ignore_ascii_case(e)) {
                        p.emails.push(e.to_string());
                    }
                }
            });
            if let Err(e) = kept {
                log::warn!("Meeting {id}: the new person's address wasn't kept: {e:#}");
            }
        }
    }
    seal_undo_at(&store, &profiles_path, id);
    log::info!(
        "Meeting {id}: a speaker was someone else ({} line(s), merged: {}); {} other meeting(s) offered ({} ms)",
        moved.lines,
        moved.merged,
        elsewhere.len(),
        started.elapsed().as_millis()
    );
    super::emit_changed(app, id);
    crate::local_index::refresh(app);
    super::summary_names::after_rename(app, id, speaker, &to, moved.merged);
    crate::hooks::meeting_event(app, sokki_engine::hooks::event::MEETING_SPEAKERS_NAMED, id);
    Ok(Reassigned {
        lines: moved.lines,
        merged: moved.merged,
        check,
        elsewhere,
    })
}

/// Takes `voice` out of the profile of the person called `name` (a sample
/// of it they learned), nobody else's: the same voice kept for another
/// person stays (second review, 16 Dec 2026). Returns how many went.
fn unlearn(profiles: &mut diarize::VoiceProfiles, name: &str, voice: &[f32]) -> Result<usize> {
    let same = |e: &Vec<f32>| e.len() == voice.len() && diarize::cosine(e, voice) >= 0.999;
    let Some(person) = profiles.person(name) else {
        return Ok(0);
    };
    let n = person.embeddings.iter().filter(|e| same(e)).count();
    if n > 0 {
        let who = person.name.clone();
        profiles.update(&who, |p| p.embeddings.retain(|e| !same(e)))?;
    }
    Ok(n)
}

/// One meeting of "In N Meetings korrigieren": kept for undo with the
/// voice profiles; a sample of this meeting's voice that the wrong person
/// learned goes from their profile (the bar says they learn nothing from
/// this voice, second review 16 Dec 2026); the speaker renamed. An error
/// after the meeting was kept puts it and the profiles back.
fn correct_elsewhere_at(
    store: &MeetingStore,
    profiles: &Path,
    id: &str,
    speaker: &str,
    to: &str,
    by: NamedBy,
) -> Result<Moved> {
    // Checked before the undo is kept: a speaker renamed meanwhile keeps
    // the meeting's last undo (second review, 16 Dec 2026).
    let here = process::load_speakers(&store.audio_dir(id))
        .into_iter()
        .find(|s| s.name == speaker);
    let listed = store
        .get(id)
        .is_some_and(|r| r.speakers.iter().any(|s| s == speaker));
    if here.is_none() || !listed {
        bail!("No speaker {speaker} in meeting {id} any more");
    }
    keep_correction_at(store, Some(profiles), id)?;
    let voice = here.and_then(|s| s.embedding);
    if let Some(v) = voice.as_deref().filter(|_| !is_placeholder(speaker)) {
        match diarize::VoiceProfiles::open(profiles).and_then(|mut p| unlearn(&mut p, speaker, v)) {
            Ok(0) => {}
            Ok(n) => log::info!("Meeting {id}: {n} wrongly learned sample(s) removed"),
            // The rename still goes: the sample stays, as it did before.
            Err(e) => {
                log::warn!("Meeting {id}: removing a wrongly learned sample failed: {e:#}")
            }
        }
    }
    let done = reassign_files(store, id, speaker, to, by);
    match &done {
        Ok(_) => seal_undo_at(store, profiles, id),
        Err(_) => {
            let _ = restore_undo_at(store, profiles, id);
        }
    }
    done
}

/// The same correction in other meetings (`members`: the speakers there
/// that still carry the wrong name): each renamed to `to`, the user's word,
/// and each one's voice out of the wrong person's profile
/// ([`correct_elsewhere_at`]). Every meeting is kept for "Rückgängig
/// (alle)". Returns the meetings that changed.
pub fn reassign_elsewhere(
    app: &AppHandle,
    members: &[VoiceMember],
    to: &str,
) -> Result<Vec<String>> {
    let started = std::time::Instant::now();
    let _naming = naming();
    let store = store(app);
    let to = person_name(app, to);
    // Checked here too: the offer comes back from the page.
    if to.trim().is_empty() || is_placeholder(&to) {
        bail!("Give the speaker a person's name.");
    }
    let by = given_by(app, &to);
    let profiles_path = process::profiles_path(app);
    let mut changed = Vec::new();
    for m in members {
        // Once per meeting: a second pass would keep the corrected meeting
        // as its "before" and the undo would lose the original.
        if changed.contains(&m.meeting_id) {
            continue;
        }
        // The offer may be stale: a name the user confirmed since stays.
        let confirmed = process::load_speakers(&store.audio_dir(&m.meeting_id))
            .iter()
            .find(|s| s.name == m.speaker)
            .is_some_and(|s| s.named_by.is_some_and(NamedBy::confirmed));
        if confirmed {
            log::info!(
                "Meeting {}: the name was confirmed since; skipped",
                m.meeting_id
            );
            continue;
        }
        // One meeting that fails is put back and skipped; the others go
        // on, and the ids that did change come back for "Rückgängig (alle)".
        match correct_elsewhere_at(&store, &profiles_path, &m.meeting_id, &m.speaker, &to, by) {
            Ok(moved) => {
                super::emit_changed(app, &m.meeting_id);
                super::summary_names::after_rename(
                    app,
                    &m.meeting_id,
                    &m.speaker,
                    &to,
                    moved.merged,
                );
                changed.push(m.meeting_id.clone());
            }
            // Already put back (or never touched): skipped.
            Err(e) => log::warn!(
                "Meeting {}: the same correction failed, skipped: {e:#}",
                m.meeting_id
            ),
        }
    }
    log::info!(
        "A speaker correction applied in {} more meeting(s) ({} ms)",
        changed.len(),
        started.elapsed().as_millis()
    );
    crate::local_index::refresh(app);
    for id in &changed {
        crate::hooks::meeting_event(app, sokki_engine::hooks::event::MEETING_SPEAKERS_NAMED, id);
    }
    Ok(changed)
}

/// Puts back every meeting in `ids` (in the order they were corrected),
/// the last one first: each kept the voice profiles as they were just
/// before it, so the first meeting's copy, from before the whole
/// correction, is the one that stays. Returns the meetings put back and
/// how many failed.
fn undo_at(store: &MeetingStore, profiles: &Path, ids: &[String]) -> (Vec<String>, usize) {
    let mut back = Vec::new();
    let mut failed = 0;
    for id in ids.iter().rev() {
        let undo = store.audio_dir(id).join(UNDO_DIR);
        if undo.exists() && !undo.join(BY_CORRECTION).exists() {
            // Another change took the meeting's undo since: it stays.
            log::info!("Meeting {id}: its undo belongs to a later change, kept");
            continue;
        }
        match restore_undo_at(store, profiles, id) {
            Ok(true) => back.push(id.clone()),
            Ok(false) => {}
            Err(e) => {
                failed += 1;
                log::warn!("Meeting {id}: undoing a speaker correction failed: {e:#}");
            }
        }
    }
    (back, failed)
}

/// "Rückgängig" after a correction: every meeting in `ids` as it was
/// before, and the voice profiles (KNOWN_ISSUES P21: the whole file).
pub fn undo_correction(app: &AppHandle, ids: &[String]) -> Result<()> {
    let started = std::time::Instant::now();
    let _naming = naming();
    let store = store(app);
    let profiles = process::profiles_path(app);
    let (back, failed) = undo_at(&store, &profiles, ids);
    let undone = back.len();
    for id in &back {
        super::emit_changed(app, id);
    }
    log::info!(
        "A speaker correction was undone in {undone} meeting(s), {failed} failed ({} ms)",
        started.elapsed().as_millis()
    );
    if undone > 0 {
        crate::local_index::refresh(app);
    }
    if failed > 0 {
        bail!("{failed} meeting(s) couldn't be undone; {undone} were.");
    }
    if undone == 0 {
        // Undone already, or a later change took the meeting's undo: no
        // error for the user, nothing changed (second review, 17 Dec 2026).
        log::info!("Speaker correction: nothing left to undo");
    }
    Ok(())
}

/// "Sprecher bearbeiten" with another name: the person is called `to` from
/// now on, in every meeting (their profile, every speaker with one of their
/// names). Their summaries follow in the background. Returns how many
/// meetings changed.
pub fn rename_person_everywhere(app: &AppHandle, from: &str, to: &str) -> Result<u32> {
    let started = std::time::Instant::now();
    let to = to.trim();
    if to.is_empty() {
        bail!("The name is empty.");
    }
    if is_placeholder(from) {
        bail!("A speaker without a name is named in its meeting.");
    }
    if is_placeholder(to) {
        bail!("Give the person a name.");
    }
    if from.split_whitespace().eq(to.split_whitespace()) {
        return Ok(0);
    }
    let _naming = naming();
    let store = store(app);
    // Per meeting, before anything changes: the name the person has there
    // (an alias or an old spelling), and whether `to` spoke there already,
    // so the summary follows that name and merges the two.
    let profiles = process::voice_profiles(app);
    let person = |n: &str| match profiles.as_ref() {
        Some(p) => norm(&p.canonical(n)),
        None => norm(n),
    };
    let them = person(from);
    // Every old name of theirs in a meeting ("Mara" and "mara lind"): the
    // summary follows each (second review, 17 Dec 2026).
    let before: std::collections::HashMap<String, (Vec<String>, bool)> = store
        .list()
        .into_iter()
        .filter(processed)
        .filter_map(|r| {
            let olds: Vec<String> = r
                .speakers
                .iter()
                .filter(|s| {
                    s.split_whitespace().ne(to.split_whitespace())
                        && (norm(s) == norm(from) || person(s) == them)
                })
                .cloned()
                .collect();
            if olds.is_empty() {
                return None;
            }
            let merge = r
                .speakers
                .iter()
                .any(|s| norm(s) == norm(to) && !olds.contains(s));
            Some((r.id, (olds, merge)))
        })
        .collect();
    let ids = rename_person(app, &store, from, to, Backup::SeveralMeetings)?;
    crate::local_index::refresh(app);
    for id in &ids {
        let (olds, merge) = before
            .get(id)
            .cloned()
            .unwrap_or_else(|| (vec![from.to_string()], false));
        // After the first, `to` is in the summary already: a merge.
        for (i, old) in olds.iter().enumerate() {
            super::summary_names::after_rename(app, id, old, to, merge || i > 0);
        }
    }
    log::info!(
        "A person was renamed everywhere: {} meeting(s) ({} ms)",
        ids.len(),
        started.elapsed().as_millis()
    );
    Ok(ids.len() as u32)
}

/// "Stimme merken" turned off: Sokki forgets the person's voice (and the
/// consent); their name, addresses and tags stay.
pub fn forget_voice(app: &AppHandle, name: &str) -> Result<()> {
    let _naming = naming();
    let mut profiles = process::voice_profiles(app).context("Voice profiles unavailable")?;
    let canonical = profiles.canonical(name);
    if profiles.person(&canonical).is_none() {
        return Ok(());
    }
    profiles.update(&canonical, |p| {
        p.embeddings.clear();
        p.consent_at = None;
    })?;
    log::info!("A person's voice was forgotten at the user's request");
    Ok(())
}

/// Speaker `speaker` of meeting `id` is no person ("Kein Sprecher"): the
/// call's echo from the Mac's speakers, or noise. Their lines leave the
/// transcript, the speaker leaves the meeting, and a voice sample learned
/// from them leaves the profile it went into. "Rückgängig" ([`undo_naming`])
/// puts everything back. The summary stays as written: rewriting it would
/// send the notes again. Returns how many transcript lines went.
pub fn not_a_speaker(app: &AppHandle, id: &str, speaker: &str) -> Result<u32> {
    let _naming = naming();
    let store = store(app);
    let r = store
        .get(id)
        .filter(processed)
        .context("Meeting not found")?;
    if !r.speakers.iter().any(|s| s == speaker) {
        bail!("No speaker {speaker} in this meeting");
    }
    if r.speakers.len() < 2 {
        bail!("The only speaker of a meeting stays.");
    }
    keep_for_undo(app, &store, id)?;
    let dir = store.audio_dir(id);
    let note = r.note_path.as_deref().map(Path::new);
    let (voice, lines) = sokki_engine::speakers::drop(&dir, note, speaker)?;
    store.update(id, |r| r.speakers.retain(|s| s != speaker))?;
    let forgotten = match (voice, process::voice_profiles(app)) {
        (Some(v), Some(mut p)) => p.remove_sample(&v)?,
        _ => 0,
    };
    log::info!(
        "Meeting {id}: a speaker was marked as no person; {lines} line(s) and {forgotten} learned sample(s) removed"
    );
    super::emit_changed(app, id);
    crate::local_index::refresh(app);
    Ok(lines as u32)
}

/// Marks a meeting whose "remember these voices?" question was answered.
const VOICE_OFFER_DONE: &str = "voice_offer_done";

/// Whom to ask, once, whether Sokki may keep their voice: everyone named
/// in meeting `id` whose voice Sokki doesn't know yet
/// ([`voices::voice_offer`]). Empty once the question was answered.
pub fn voice_offer(app: &AppHandle, id: &str) -> Vec<String> {
    let store = store(app);
    if store.get(id).filter(processed).is_none() {
        return Vec::new();
    }
    let dir = store.audio_dir(id);
    // "Nur meine Stimme merken": no one else's voice is offered.
    if dir.join(VOICE_OFFER_DONE).exists() || only_my_voice(app) {
        return Vec::new();
    }
    let profiles = process::voice_profiles(app);
    let has_voice = |name: &str| {
        profiles
            .as_ref()
            .and_then(|p| p.person(name))
            .is_some_and(|p| !p.embeddings.is_empty())
    };
    voices::voice_offer(&process::load_speakers(&dir), &user_name(app), has_voice)
}

/// The question of [`voice_offer`] was answered for meeting `id`.
pub fn voice_offer_done(app: &AppHandle, id: &str) -> Result<()> {
    let dir = store(app).audio_dir(id);
    std::fs::write(dir.join(VOICE_OFFER_DONE), b"")
        .with_context(|| format!("Can't write to {}", dir.display()))
}

/// A person's email addresses (empty when Sokki knows none).
pub fn emails(app: &AppHandle, name: &str) -> Vec<String> {
    process::voice_profiles(app)
        .and_then(|p| p.person(name.trim()).map(|v| v.emails.clone()))
        .unwrap_or_default()
}

/// Sets a person's email addresses (all of them).
pub fn set_emails(app: &AppHandle, name: &str, emails: Vec<String>) -> Result<()> {
    let mut profiles = process::voice_profiles(app).context("Voice profiles unavailable")?;
    let canonical = profiles.canonical(name);
    profiles.update(&canonical, |p| p.emails = emails)?;
    if let Some(p) = profiles.person(&canonical).filter(|p| p.no_mail) {
        for email in &p.emails {
            if let Err(e) = super::mail::set_email_objection(app, email, true) {
                log::warn!("Syncing mail opt-out for updated email failed: {e}");
            }
        }
    }
    Ok(())
}

/// Whether `name` is opted out of receiving meeting summaries by mail.
pub fn mail_opt_out(app: &AppHandle, name: &str) -> bool {
    let objections = super::mail::objections(app);
    process::voice_profiles(app)
        .and_then(|p| p.person(name.trim()).cloned())
        .is_some_and(|p| p.no_mail || p.emails.iter().any(|e| objections.contains(e)))
}

/// Sets whether `name` is opted out of receiving meeting summaries by mail.
/// Kept on the person's profile and synced with the mail objection list.
pub fn set_mail_opt_out(app: &AppHandle, name: &str, no_mail: bool) -> Result<()> {
    let mut profiles = process::voice_profiles(app).context("Voice profiles unavailable")?;
    let canonical = profiles.canonical(name);
    profiles.update(&canonical, |p| p.no_mail = no_mail)?;
    let emails = profiles
        .person(&canonical)
        .map(|p| p.emails.clone())
        .unwrap_or_default();
    for email in &emails {
        if let Err(e) = super::mail::set_email_objection(app, email, no_mail) {
            log::warn!("Syncing mail opt-out to objection list failed: {e}");
        }
    }
    super::emit_changed(app, "");
    Ok(())
}

// ------------------------------------------------------------ processing

/// After a meeting is processed: remember who was invited, give the last
/// speaker the last invitee's name, note when known voices were heard, and
/// drop voices unused for a year.
pub fn after_processing(app: &AppHandle, id: &str, recognised: &[String]) {
    let store = store(app);
    if let Some(r) = store.get(id).filter(processed) {
        let _naming = naming();
        let _ = invitees(&store, &r);
        let named = name_from_call(app, &store, &r);
        if named > 0 {
            log::info!("Meeting {id}: {named} speaker(s) named from the call app");
        }
        let given = name_the_rest(app, &store, id);
        if !given.is_empty() {
            log::info!(
                "Meeting {id}: {} speaker(s) named from the guest list",
                given.len()
            );
        }
    }
    // Naming is done: with "Nur meine Stimme merken", the others' voices go.
    drop_other_voices(app, id);
    let Some(mut profiles) = process::voice_profiles(app) else {
        return;
    };
    let now = chrono::Utc::now();
    for name in recognised {
        let _ = profiles.update(name, |p| p.last_heard = Some(now.to_rfc3339()));
    }
    let cutoff = (now - chrono::Duration::days(FORGET_AFTER_DAYS)).to_rfc3339();
    match profiles.forget_unused(&cutoff) {
        Ok(0) => {}
        Ok(n) => log::info!("Deleted {n} voice(s) unused for a year"),
        Err(e) => log::warn!("Forgetting unused voices failed: {e:#}"),
    }
}

/// Names from the call app (`call_speakers.json`): Meet's captions or
/// Zoom's active speaker, laid over the transcript's turns.
fn name_from_call(app: &AppHandle, store: &MeetingStore, r: &MeetingRecord) -> usize {
    let dir = store.audio_dir(&r.id);
    let spans = super::call_speakers::load(&dir);
    if spans.is_empty() {
        return 0;
    }
    let Some(md) = r
        .note_path
        .as_deref()
        .and_then(|p| std::fs::read_to_string(p).ok())
    else {
        return 0;
    };
    let turns: Vec<voices::Turn> = transcript_from_note(&md)
        .segments
        .into_iter()
        .map(|s| voices::Turn {
            speaker: s.speaker,
            start_s: s.start_s,
            end_s: s.end_s.max(s.start_s),
        })
        .collect();
    let mut self_names: Vec<String> = meeting_chat::SELF_NAMES
        .iter()
        .map(|s| s.to_string())
        .collect();
    self_names.extend(user_names(app));
    // At least a few seconds together, so one stray caption names nobody.
    let pairs = voices::names_from_call(&turns, &spans, &self_names, 3.0);
    let roster = call_roster(app, store, r);
    let mut n = 0;
    for (speaker, name) in pairs {
        // The call's "Lena Vogt" is the known "Lena Vogt", however
        // the call writes it.
        let shown = name;
        let name = person_name(app, &shown);
        // The call's own spelling or the known person's: either on the list.
        if !in_call(app, roster.as_ref(), &shown) && !in_call(app, roster.as_ref(), &name) {
            log::info!(
                "Meeting {}: a name from the call app isn't on the call's list; not given",
                r.id
            );
            continue;
        }
        if rename_in(app, store, &r.id, &speaker, &name, Some(NamedBy::CallApp)).is_ok() {
            n += 1;
        }
    }
    n
}

// ------------------------------------------------------------ older meetings

/// Set while [`enrich_meetings`] runs.
static ENRICHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What one pass of [`enrich_meetings`] did.
#[derive(Debug, Default)]
pub struct Enriched {
    pub meetings: usize,
    pub events: usize,
    pub by_voice: usize,
    pub from_call: usize,
    pub from_guests: usize,
    pub changed: Vec<String>,
}

/// [`enrich_meetings`] in the background.
pub fn spawn_enrich(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        enrich_meetings(&app);
    });
}

/// Brings every processed meeting up to what Sokki knows now, with the
/// rules a new meeting gets: keeps its calendar event and guest list, then
/// names each "Speaker N" a known voice matches (`voices::recognise`, the
/// same threshold as processing), then the names from the call app, then
/// the last unnamed speaker after the last invitee. A rename reaches the
/// note, `speakers.json`, `segments.jsonl`, the meeting list and the
/// index; every changed meeting's files are copied to
/// `backups/speaker-names-<time>/<id>/` first. Nobody is mailed again.
/// Runs at start and after a voice is learned; once at a time.
pub fn enrich_meetings(app: &AppHandle) -> Enriched {
    let mut out = Enriched::default();
    if ENRICHING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return out;
    }
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            ENRICHING.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }
    let _done = Done;
    let started = std::time::Instant::now();
    let store = store(app);
    let backups = app.path().app_data_dir().ok().map(|d| {
        d.join("backups").join(format!(
            "speaker-names-{}",
            chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
        ))
    });
    for r in store.list().into_iter().filter(processed) {
        // A recording outranks this; it waits until the meeting ends.
        while super::priority::recording() {
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        out.meetings += 1;
        let dir = store.audio_dir(&r.id);
        let had_event = dir.join(EVENT_FILE).exists();
        if calendar_event(&store, &r).is_some() && !had_event {
            out.events += 1;
        }
        let _ = invitees(&store, &r);
        if !process::load_speakers(&dir)
            .iter()
            .any(|s| is_placeholder(&s.name))
        {
            continue;
        }
        let _naming = naming();
        let backup = backups.as_ref().map(|b| b.join(&r.id));
        if let Some(b) = &backup {
            let mut files = vec![
                dir.join(process::SPEAKERS_FILE),
                dir.join(meeting_core::note::SEGMENTS_FILE),
            ];
            if let Some(meetings) = dir.parent() {
                files.push(meetings.join("index.json"));
            }
            if let Some(note) = r.note_path.as_deref() {
                files.push(std::path::PathBuf::from(note));
            }
            if let Err(e) = backup_files(b, &files) {
                log::warn!(
                    "Meeting {}: no backup, speakers left as they are: {e:#}",
                    r.id
                );
                continue;
            }
        }
        let by_voice = recognise_voices(app, &store, &r.id);
        let from_call = store
            .get(&r.id)
            .map(|r| name_from_call(app, &store, &r))
            .unwrap_or(0);
        let from_guests = name_the_rest(app, &store, &r.id).len();
        if by_voice.is_empty() && from_call == 0 && from_guests == 0 {
            if let Some(b) = &backup {
                let _ = std::fs::remove_dir_all(b);
            }
            continue;
        }
        log::info!(
            "Meeting {}: {} speaker(s) named by a known voice, {from_call} from the call app, {from_guests} from the guest list",
            r.id,
            by_voice.len()
        );
        out.by_voice += by_voice.len();
        out.from_call += from_call;
        out.from_guests += from_guests;
        out.changed.push(r.id.clone());
    }
    if let Some(b) = backups.as_ref().filter(|b| b.is_dir()) {
        if std::fs::read_dir(b)
            .map(|mut d| d.next().is_none())
            .unwrap_or(false)
        {
            let _ = std::fs::remove_dir(b);
        }
    }
    if !out.changed.is_empty() {
        crate::local_index::refresh(app);
        for id in &out.changed {
            crate::hooks::meeting_event(
                app,
                sokki_engine::hooks::event::MEETING_SPEAKERS_NAMED,
                id,
            );
        }
    } else if out.events > 0 {
        crate::local_index::refresh(app);
    }
    log::info!(
        "Older meetings: {} checked, {} calendar event(s) kept, speakers named: {} by voice, {} from the call app, {} from the guest list, in {} meeting(s), {} ms",
        out.meetings,
        out.events,
        out.by_voice,
        out.from_call,
        out.from_guests,
        out.changed.len(),
        started.elapsed().as_millis()
    );
    out
}

/// Names the placeholder speakers of meeting `id` that a known voice
/// matches. Returns the names given.
fn recognise_voices(app: &AppHandle, store: &MeetingStore, id: &str) -> Vec<String> {
    let Some(profiles) = process::voice_profiles(app) else {
        return Vec::new();
    };
    let speakers = process::load_speakers(&store.audio_dir(id));
    let guests = store.get(id).and_then(|r| guest_list(app, store, &r));
    let roster = store.get(id).and_then(|r| call_roster(app, store, &r));
    let mut given = Vec::new();
    for (speaker, name) in voices::recognise(&speakers, |s, e| {
        name_by_voice(
            &profiles,
            e,
            guests.as_ref(),
            roster_for(roster.as_ref(), s.track.as_deref()),
            id,
            "an unnamed speaker",
        )
    }) {
        let name = person_name(app, &name);
        match rename_in(app, store, id, &speaker, &name, Some(NamedBy::Voice)) {
            Ok(_) => given.push(name),
            Err(e) => log::warn!("Meeting {id}: naming a speaker by voice failed: {e:#}"),
        }
    }
    given
}

// ------------------------------------------------------------ clips

/// How long a clip plays at most, seconds.
const CLIP_MAX_S: f64 = 8.0;

/// A few seconds of `speaker` in meeting `id` as a WAV data URL: from
/// `start_s` (a transcript line), else from the speaker's longest line.
pub fn clip(app: &AppHandle, id: &str, speaker: &str, start_s: Option<f64>) -> Result<String> {
    let store = store(app);
    let r = store.get(id).context("Meeting not found")?;
    if r.audio_deleted || !has_audio(&store, &r) {
        // The sound is gone; the speaker's sample may still be there
        // (`meetings.speaker_sample_hours`).
        let dir = store.audio_dir(id);
        if let Some(file) = process::load_speakers(&dir)
            .into_iter()
            .find(|s| s.name == speaker)
            .and_then(|s| s.sample)
        {
            let samples =
                crate::audio_toolkit::read_wav_samples(dir.join(process::SAMPLES_DIR).join(file))?;
            return wav_data_url(&samples);
        }
        bail!("The audio of this meeting is deleted.");
    }
    let md = r
        .note_path
        .as_deref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .context("The note is missing.")?;
    let segments = transcript_from_note(&md).segments;
    let seg = match start_s {
        Some(t) => segments
            .iter()
            .filter(|s| s.speaker == speaker)
            .min_by(|a, b| (a.start_s - t).abs().total_cmp(&(b.start_s - t).abs())),
        None => segments
            .iter()
            .filter(|s| s.speaker == speaker)
            .max_by(|a, b| (a.end_s - a.start_s).total_cmp(&(b.end_s - b.start_s))),
    }
    .context("This speaker says nothing in the transcript.")?;
    let mut end = seg.end_s;
    if end <= seg.start_s {
        end = seg.start_s + CLIP_MAX_S;
    }
    let end = end.min(seg.start_s + CLIP_MAX_S);

    let dir = store.audio_dir(id);
    let saved = process::load_speakers(&dir);
    let track = track_of(&saved, speaker, &r, &user_name(app));
    let file = r
        .tracks
        .iter()
        .find(|t| t.starts_with(track))
        .or_else(|| r.tracks.first())
        .context("No audio track.")?;
    let samples = crate::audio_toolkit::decode_audio_file(&dir.join(file))?;
    let pad = std::fs::read_to_string(dir.join(super::TIMING_FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<super::TrackTiming>(&t).ok())
        .and_then(|t| sokki_engine::tracks::track_pads(t.mic_first_us, t.system_first_us))
        .map(|(mic, system)| {
            if file.starts_with("system") {
                system
            } else {
                mic
            }
        })
        .unwrap_or(0);
    const RATE: f64 = 16_000.0;
    let at = |t: f64| ((t * RATE) as usize).saturating_sub(pad).min(samples.len());
    let part = &samples[at(seg.start_s)..at(end)];
    if part.is_empty() {
        bail!("No audio at that point.");
    }
    wav_data_url(part)
}

/// At most this much audio for a cited stretch of a meeting.
const SPAN_MAX_S: f64 = 60.0;

/// The meeting from `start_s` to `end_s` (at most [`SPAN_MAX_S`]), every
/// track mixed, as a WAV data URL: "listen from here" on a summary point.
pub fn span(app: &AppHandle, id: &str, start_s: f64, end_s: f64) -> Result<String> {
    let store = store(app);
    let r = store.get(id).context("Meeting not found")?;
    if r.audio_deleted || !has_audio(&store, &r) {
        bail!("The audio of this meeting is deleted.");
    }
    let start = start_s.max(0.0);
    let end = end_s.clamp(start + 1.0, start + SPAN_MAX_S);
    let dir = store.audio_dir(id);
    let timing = std::fs::read_to_string(dir.join(super::TIMING_FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<super::TrackTiming>(&t).ok())
        .and_then(|t| sokki_engine::tracks::track_pads(t.mic_first_us, t.system_first_us));
    let files: Vec<(std::path::PathBuf, usize)> = r
        .tracks
        .iter()
        .map(|file| {
            let pad = timing
                .map(|(mic, system)| {
                    if file.starts_with("system") {
                        system
                    } else {
                        mic
                    }
                })
                .unwrap_or(0);
            (dir.join(file), pad)
        })
        .collect();
    let t0 = std::time::Instant::now();
    let mix = mix_span(&files, start, end)?;
    log::info!(
        "Clip {start:.0}-{end:.0} s of {} tracks in {:?}",
        files.len(),
        t0.elapsed()
    );
    wav_data_url(&mix)
}

/// `start..end` seconds of every track (file, samples it starts late by),
/// summed and clipped to [-1, 1]. Tracks that can't be read are skipped.
fn mix_span(files: &[(std::path::PathBuf, usize)], start: f64, end: f64) -> Result<Vec<f32>> {
    const RATE: f64 = 16_000.0;
    let from = (start * RATE) as usize;
    let len = ((end - start) * RATE) as usize;
    let mut mix = vec![0.0f32; len];
    let mut any = false;
    for (path, pad) in files {
        // A track that started `pad` samples late holds time t at t - pad;
        // before it began, the clip has silence (`lead`).
        let at = from as i64 - *pad as i64;
        let lead = (-at).max(0) as usize;
        if lead >= len {
            continue;
        }
        let samples = match crate::audio_toolkit::decode_audio_span(
            path,
            at.max(0) as f64 / RATE,
            (len - lead) as f64 / RATE,
        ) {
            Ok(s) => s,
            Err(e) => {
                log::warn!("Clip: can't read {}: {e:#}", path.display());
                continue;
            }
        };
        for (i, x) in samples.iter().take(len - lead).enumerate() {
            mix[lead + i] += x;
            any = true;
        }
    }
    if !any {
        bail!("No audio at that point.");
    }
    for x in &mut mix {
        *x = x.clamp(-1.0, 1.0);
    }
    Ok(mix)
}

/// The track a speaker is on: saved since 26.11.2026; before, the user's
/// voice is the microphone and everyone else the call when there is one.
fn track_of(saved: &[SavedSpeaker], speaker: &str, r: &MeetingRecord, user: &str) -> &'static str {
    match saved
        .iter()
        .find(|s| s.name == speaker)
        .and_then(|s| s.track.as_deref())
    {
        Some("system") => "system",
        Some(_) => "mic",
        None if speaker.trim().eq_ignore_ascii_case(user.trim()) => "mic",
        None if r.tracks.iter().any(|t| t.starts_with("system")) => "system",
        None => "mic",
    }
}

fn wav_data_url(samples: &[f32]) -> Result<String> {
    use base64::Engine;
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 16_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::new(&mut buf, spec)?;
        // Quiet calls get louder, never clipped: peak to -3 dBFS at most 4×.
        let peak = samples.iter().fold(0f32, |m, s| m.max(s.abs())).max(1e-4);
        let gain = (0.7 / peak).min(4.0);
        for s in samples {
            w.write_sample(((s * gain).clamp(-1.0, 1.0) * i16::MAX as f32) as i16)?;
        }
        w.finalize()?;
    }
    Ok(format!(
        "data:audio/wav;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(buf.into_inner())
    ))
}

#[cfg(test)]
mod span_tests {
    use super::mix_span;

    fn wav(dir: &std::path::Path, name: &str, samples: &[f32]) -> std::path::PathBuf {
        let p = dir.join(name);
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 16_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&p, spec).unwrap();
        for s in samples {
            w.write_sample(*s).unwrap();
        }
        w.finalize().unwrap();
        p
    }

    #[test]
    fn mixes_tracks_at_their_own_offsets() {
        let dir = tempfile::tempdir().unwrap();
        // Mic: 0.1 from 0 s to 3 s. System started 1 s late: its 0.2 plays
        // from 1 s on.
        let mic = wav(dir.path(), "mic.wav", &vec![0.1; 48_000]);
        let sys = wav(dir.path(), "system.wav", &vec![0.2; 32_000]);
        let m = mix_span(&[(mic, 0), (sys, 16_000)], 0.5, 2.5).unwrap();
        assert_eq!(m.len(), 32_000);
        assert!((m[0] - 0.1).abs() < 1e-6, "0.5 s: mic only");
        assert!((m[16_000] - 0.3).abs() < 1e-6, "1.5 s: both");
        let late = mix_span(&[(dir.path().join("mic.wav"), 0)], 2.0, 4.0).unwrap();
        assert_eq!(late[16_000 + 10], 0.0, "after the track: silence");
    }

    #[test]
    fn a_span_is_the_same_samples_as_the_whole_file() {
        let dir = tempfile::tempdir().unwrap();
        let ramp: Vec<f32> = (0..160_000).map(|i| (i % 1000) as f32 / 1000.0).collect();
        let p = wav(dir.path(), "ramp.wav", &ramp);
        let span = crate::audio_toolkit::decode_audio_span(&p, 3.0, 2.0).unwrap();
        assert_eq!(span, ramp[48_000..80_000]);
        let tail = crate::audio_toolkit::decode_audio_span(&p, 9.5, 2.0).unwrap();
        assert_eq!(tail.len(), 8_000, "the file ends after half a second");
        assert!(crate::audio_toolkit::decode_audio_span(&p, 20.0, 1.0)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn no_readable_track_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(mix_span(&[(dir.path().join("gone.flac"), 0)], 0.0, 1.0).is_err());
    }

    /// On a real recording (the test app's sample meeting):
    /// SOKKI_SPAN_DIR=<meeting audio dir> cargo test span_of_a_real_meeting -- --ignored
    #[test]
    #[ignore]
    fn span_of_a_real_meeting() {
        let dir = std::path::PathBuf::from(std::env::var("SOKKI_SPAN_DIR").unwrap());
        let files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "flac" || x == "wav"))
            .map(|p| (p, 0))
            .collect();
        for (p, _) in &files {
            let t0 = std::time::Instant::now();
            let whole = crate::audio_toolkit::decode_audio_file(p).unwrap();
            let t_whole = t0.elapsed();
            let t0 = std::time::Instant::now();
            let span = crate::audio_toolkit::decode_audio_span(p, 30.0, 15.0).unwrap();
            println!(
                "{}: whole file {t_whole:?}, 15 s span {:?}",
                p.display(),
                t0.elapsed()
            );
            assert_eq!(span, whole[30 * 16_000..45 * 16_000], "seek is exact");
        }
        let t0 = std::time::Instant::now();
        let m = mix_span(&files, 30.0, 45.0).unwrap();
        let rms = (m.iter().map(|x| x * x).sum::<f32>() / m.len() as f32).sqrt();
        println!(
            "span: {} tracks, {} samples, rms {rms:.4}, {:?}",
            files.len(),
            m.len(),
            t0.elapsed()
        );
        assert_eq!(m.len(), 15 * 16_000);
        assert!(rms > 0.001, "speech in the sample meeting at 30-45 s");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_close_to_someone_else_is_not_learned() {
        let own = vec![vec![1.0, 0.0, 0.0]];
        let other = ("Jonas Weber".to_string(), vec![0.0, 1.0, 0.0]);
        // Close to Jonas, far from the person: refused, Jonas named.
        let bad = [0.1, 0.99, 0.0];
        let got = sample_pollutes(&own, &bad, std::slice::from_ref(&other), 0.6);
        assert_eq!(got.map(|g| g.0).as_deref(), Some("Jonas Weber"));
        // The person further from the mic: far from Jonas, learned.
        let good = [0.7, 0.1, 0.7];
        assert!(sample_pollutes(&own, &good, &[other], 0.6).is_none());
    }

    #[test]
    fn a_backup_holds_every_file_byte_for_byte() {
        let root = std::env::temp_dir().join(format!("sokki-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::create_dir_all(root.join("b")).unwrap();
        let one = root.join("a/speakers.json");
        let two = root.join("b/speakers.json");
        std::fs::write(&one, b"[{\"name\":\"Mara\"}]").unwrap();
        std::fs::write(&two, [0u8, 159, 146, 150]).unwrap();
        let missing = root.join("c/none.json");
        let dir = root.join("backup");
        backup_files(&dir, &[one.clone(), two.clone(), missing, one.clone()]).unwrap();
        let manifest: Vec<serde_json::Value> =
            serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(manifest.len(), 2);
        for m in manifest {
            let original = std::path::PathBuf::from(m["original"].as_str().unwrap());
            let copy = dir.join(m["copy"].as_str().unwrap());
            assert_eq!(
                std::fs::read(original).unwrap(),
                std::fs::read(copy).unwrap()
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    // ------------------------------------------- "Das war jemand anderes"
    // Made-up people and meetings only.

    const STRANGER: [f32; 3] = [1.0, 0.1, 0.0];
    const MARA: [f32; 3] = [0.0, 0.2, 1.0];
    const JONAS: [f32; 3] = [0.0, 1.0, 0.1];

    struct Fixture {
        root: std::path::PathBuf,
        store: MeetingStore,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("sokki-correct-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("notes")).unwrap();
            let store = MeetingStore::open(&root.join("meetings")).unwrap();
            Self { root, store }
        }

        fn profiles(&self) -> std::path::PathBuf {
            self.root.join("voice-profiles.json")
        }

        /// A processed meeting with these speakers (name, voice, who named
        /// them) and two transcript lines each.
        fn meeting(&self, id: &str, at: &str, speakers: &[(&str, [f32; 3], Option<NamedBy>)]) {
            let dir = self.store.audio_dir(id);
            std::fs::create_dir_all(&dir).unwrap();
            let saved: Vec<SavedSpeaker> = speakers
                .iter()
                .map(|(n, e, by)| SavedSpeaker {
                    name: n.to_string(),
                    embedding: Some(e.to_vec()),
                    track: Some("system".into()),
                    speech_s: Some(30.0),
                    sample: None,
                    named_by: *by,
                })
                .collect();
            std::fs::write(
                dir.join(process::SPEAKERS_FILE),
                serde_json::to_string(&saved).unwrap(),
            )
            .unwrap();
            let mut md = String::from("# Kennenlernen\n\n## Transkript\n\n");
            for (i, (n, _, _)) in speakers.iter().enumerate() {
                md.push_str(&format!(
                    "**[00:0{i}] {n}:** Hallo, schön, dass es klappt.\n\n"
                ));
                md.push_str(&format!("**[00:1{i}] {n}:** Bis Freitag dann.\n\n"));
            }
            let note = self.root.join("notes").join(format!("{id}.md"));
            std::fs::write(&note, md).unwrap();
            let record: MeetingRecord = serde_json::from_value(serde_json::json!({
                "id": id,
                "started_at": at,
                "duration_s": 600.0,
                "status": { "kind": "done" },
                "tracks": [],
                "source_app": "Meet",
                "title": format!("Meeting {id}"),
                "note_path": note.to_string_lossy(),
                "speakers": speakers.iter().map(|s| s.0).collect::<Vec<_>>(),
                "warnings": [],
                "audio_deleted": false,
            }))
            .unwrap();
            self.store.insert(record).unwrap();
        }

        fn note(&self, id: &str) -> String {
            std::fs::read_to_string(self.root.join("notes").join(format!("{id}.md"))).unwrap()
        }

        fn saved(&self, id: &str) -> Vec<SavedSpeaker> {
            process::load_speakers(&self.store.audio_dir(id))
        }
    }

    #[test]
    fn someone_else_changes_this_meeting_only() {
        let f = Fixture::new("only-here");
        f.meeting(
            "here",
            "2026-12-16T14:00:00+01:00",
            &[
                ("Mara Lind", STRANGER, Some(NamedBy::Voice)),
                ("Alex Muster", JONAS, Some(NamedBy::Me)),
            ],
        );
        f.meeting(
            "real",
            "2026-12-10T10:00:00+01:00",
            &[("Mara Lind", MARA, Some(NamedBy::User))],
        );
        let real_note = f.note("real");
        let real_speakers =
            std::fs::read(f.store.audio_dir("real").join(process::SPEAKERS_FILE)).unwrap();
        let moved =
            reassign_files(&f.store, "here", "Mara Lind", "Tom Kessler", NamedBy::User).unwrap();
        assert_eq!(moved.lines, 2);
        assert!(!moved.merged);
        let r = f.store.get("here").unwrap();
        assert_eq!(r.speakers, ["Tom Kessler", "Alex Muster"]);
        let tom = f
            .saved("here")
            .into_iter()
            .find(|s| s.name == "Tom Kessler")
            .unwrap();
        assert_eq!(tom.named_by, Some(NamedBy::User));
        // The voice moves with the speaker.
        assert_eq!(tom.embedding.as_deref(), Some(&STRANGER[..]));
        assert!(f.note("here").contains("] Tom Kessler:**"));
        assert!(!f.note("here").contains("Mara Lind"));
        // Mara stays Mara everywhere else, byte for byte.
        assert_eq!(f.note("real"), real_note);
        assert_eq!(
            std::fs::read(f.store.audio_dir("real").join(process::SPEAKERS_FILE)).unwrap(),
            real_speakers
        );
        assert_eq!(f.store.get("real").unwrap().speakers, ["Mara Lind"]);
    }

    #[test]
    fn someone_else_who_spoke_here_leaves_one_chip() {
        let f = Fixture::new("merge");
        f.meeting(
            "here",
            "2026-12-16T14:00:00+01:00",
            &[
                ("Mara Lind", STRANGER, Some(NamedBy::Voice)),
                ("Alex Muster", MARA, Some(NamedBy::Me)),
                ("Jonas Berg", JONAS, Some(NamedBy::CallApp)),
            ],
        );
        let moved =
            reassign_files(&f.store, "here", "Mara Lind", "Jonas Berg", NamedBy::User).unwrap();
        assert!(moved.merged);
        assert_eq!(moved.lines, 2);
        assert_eq!(
            f.store.get("here").unwrap().speakers,
            ["Jonas Berg", "Alex Muster"]
        );
        let saved = f.saved("here");
        assert_eq!(saved.len(), 2, "{saved:?}");
        let jonas = saved.iter().find(|s| s.name == "Jonas Berg").unwrap();
        // The user said so: the joined speaker's name is theirs.
        assert_eq!(jonas.named_by, Some(NamedBy::User));
        assert_eq!(jonas.speech_s, Some(60.0));
        assert_eq!(f.note("here").matches("] Jonas Berg:**").count(), 4);
        // A speaker can't become itself, and an unknown one is refused.
        assert!(
            reassign_files(&f.store, "here", "Jonas Berg", "Jonas Berg", NamedBy::User).is_err()
        );
        assert!(
            reassign_files(&f.store, "here", "Mara Lind", "Tom Kessler", NamedBy::User).is_err()
        );
    }

    #[test]
    fn stimmt_makes_a_guess_the_users_name_here_only() {
        let f = Fixture::new("confirm");
        f.meeting(
            "here",
            "2026-12-16T14:00:00+01:00",
            &[("Mara Lind", STRANGER, Some(NamedBy::Voice))],
        );
        f.meeting(
            "older",
            "2026-12-10T10:00:00+01:00",
            &[("Mara Lind", STRANGER, Some(NamedBy::Voice))],
        );
        confirm_in(&f.store, "here", "Mara Lind");
        assert_eq!(f.saved("here")[0].named_by, Some(NamedBy::User));
        assert_eq!(f.saved("older")[0].named_by, Some(NamedBy::Voice));
        assert!(f.note("here").contains("] Mara Lind:**"));
    }

    #[test]
    fn older_meetings_offered_are_the_same_voice_under_the_same_guess() {
        let f = Fixture::new("elsewhere");
        f.meeting(
            "here",
            "2026-12-16T14:00:00+01:00",
            &[("Mara Lind", STRANGER, Some(NamedBy::Voice))],
        );
        f.meeting(
            "guess",
            "2026-12-11T10:00:00+01:00",
            &[("Mara Lind", [0.97, 0.15, 0.05], Some(NamedBy::Voice))],
        );
        f.meeting(
            "confirmed",
            "2026-12-09T10:00:00+01:00",
            &[("Mara Lind", STRANGER, Some(NamedBy::User))],
        );
        f.meeting(
            "real",
            "2026-12-05T10:00:00+01:00",
            &[("Mara Lind", MARA, Some(NamedBy::GuestList))],
        );
        let found = same_guess_in(&f.store, "here", "Mara Lind", &STRANGER);
        let ids: Vec<&str> = found.iter().map(|g| g.meeting_id.as_str()).collect();
        assert_eq!(ids, ["guess"]);
        assert_eq!(found[0].title, "Meeting guess");
        assert_eq!(found[0].speech_s, Some(30.0));
        assert!(!found[0].audio, "no tracks in the fixture");
    }

    #[test]
    fn one_undo_restores_every_meeting_of_a_correction() {
        let f = Fixture::new("undo-all");
        for (id, at) in [
            ("here", "2026-12-16T14:00:00+01:00"),
            ("a", "2026-12-11T10:00:00+01:00"),
            ("b", "2026-12-05T10:00:00+01:00"),
        ] {
            f.meeting(
                id,
                at,
                &[
                    ("Mara Lind", STRANGER, Some(NamedBy::Voice)),
                    ("Alex Muster", JONAS, Some(NamedBy::Me)),
                ],
            );
        }
        std::fs::write(f.profiles(), br#"{"profiles":[]}"#).unwrap();
        let before: Vec<(String, Vec<u8>, Vec<String>)> = ["here", "a", "b"]
            .iter()
            .map(|id| {
                (
                    f.note(id),
                    std::fs::read(f.store.audio_dir(id).join(process::SPEAKERS_FILE)).unwrap(),
                    f.store.get(id).unwrap().speakers,
                )
            })
            .collect();
        let profiles_before = std::fs::read(f.profiles()).unwrap();
        // This meeting, with the voice profiles kept; then the others.
        keep_correction_at(&f.store, Some(&f.profiles()), "here").unwrap();
        reassign_files(&f.store, "here", "Mara Lind", "Tom Kessler", NamedBy::User).unwrap();
        std::fs::write(f.profiles(), br#"{"profiles":[{"name":"Tom Kessler"}]}"#).unwrap();
        for id in ["a", "b"] {
            keep_correction_at(&f.store, None, id).unwrap();
            reassign_files(&f.store, id, "Mara Lind", "Tom Kessler", NamedBy::User).unwrap();
        }
        assert!(!f.note("b").contains("Mara Lind"));
        for id in ["here", "a", "b"] {
            assert!(restore_undo_at(&f.store, &f.profiles(), id).unwrap());
        }
        for (id, (note, speakers, record)) in ["here", "a", "b"].iter().zip(&before) {
            assert_eq!(&f.note(id), note, "{id}");
            assert_eq!(
                &std::fs::read(f.store.audio_dir(id).join(process::SPEAKERS_FILE)).unwrap(),
                speakers,
                "{id}"
            );
            assert_eq!(&f.store.get(id).unwrap().speakers, record, "{id}");
        }
        assert_eq!(std::fs::read(f.profiles()).unwrap(), profiles_before);
        // Once: a second undo finds nothing.
        assert!(!restore_undo_at(&f.store, &f.profiles(), "a").unwrap());
    }

    #[test]
    fn the_wrong_person_unlearns_the_voice_elsewhere_too_until_undo() {
        // Second review, 16 Dec 2026: the bar says Mara learns nothing from
        // this voice, but a sample of it learned from another meeting
        // stayed in her profile, so her name came back.
        let f = Fixture::new("elsewhere-samples");
        const B_VOICE: [f32; 3] = [0.97, 0.15, 0.05];
        f.meeting(
            "here",
            "2026-12-16T14:00:00+01:00",
            &[("Mara Lind", STRANGER, Some(NamedBy::Voice))],
        );
        f.meeting(
            "b",
            "2026-12-11T10:00:00+01:00",
            &[("Mara Lind", B_VOICE, Some(NamedBy::Voice))],
        );
        // Mara's own voice, and the stranger's, learned from meeting b.
        let profiles = serde_json::json!({ "version": 1, "profiles": [
            { "name": "Mara Lind", "embeddings": [MARA, B_VOICE] },
        ]});
        std::fs::write(f.profiles(), profiles.to_string()).unwrap();
        let before = std::fs::read(f.profiles()).unwrap();
        let mara = || {
            diarize::VoiceProfiles::open(f.profiles())
                .unwrap()
                .person("Mara Lind")
                .map(|p| p.embeddings.clone())
        };
        keep_correction_at(&f.store, Some(&f.profiles()), "here").unwrap();
        reassign_files(&f.store, "here", "Mara Lind", "Tom Kessler", NamedBy::User).unwrap();
        // Tom learned the voice in this meeting meanwhile.
        let learned = serde_json::json!({ "version": 1, "profiles": [
            { "name": "Mara Lind", "embeddings": [MARA, B_VOICE] },
            { "name": "Tom Kessler", "embeddings": [STRANGER] },
        ]});
        std::fs::write(f.profiles(), learned.to_string()).unwrap();

        correct_elsewhere_at(
            &f.store,
            &f.profiles(),
            "b",
            "Mara Lind",
            "Tom Kessler",
            NamedBy::User,
        )
        .unwrap();
        assert_eq!(mara(), Some(vec![MARA.to_vec()]));
        assert_eq!(f.store.get("b").unwrap().speakers, ["Tom Kessler"]);

        // "Rückgängig (alle)", in the order the meetings were corrected:
        // the profiles as before the whole correction, sample included.
        let (back, failed) = undo_at(&f.store, &f.profiles(), &["here".into(), "b".into()]);
        assert_eq!((back.len(), failed), (2, 0));
        assert_eq!(std::fs::read(f.profiles()).unwrap(), before);
        assert_eq!(mara(), Some(vec![MARA.to_vec(), B_VOICE.to_vec()]));
        assert_eq!(f.store.get("b").unwrap().speakers, ["Mara Lind"]);
        assert_eq!(f.store.get("here").unwrap().speakers, ["Mara Lind"]);
    }

    #[test]
    fn a_rename_in_another_case_renames_every_meeting() {
        let f = Fixture::new("rename-case");
        f.meeting(
            "a",
            "2026-12-10T10:00:00+01:00",
            &[("mara lind", MARA, Some(NamedBy::User))],
        );
        f.meeting(
            "b",
            "2026-12-11T10:00:00+01:00",
            &[("Mara Lind", MARA, Some(NamedBy::User))],
        );
        let names = vec![norm("mara lind")];
        let plan: Vec<(String, Vec<String>)> = rename_plan(&f.store, &names, "Mara Lind")
            .into_iter()
            .map(|(r, olds)| (r.id, olds))
            .collect();
        // Only the old spelling; the meeting already written so stays.
        assert_eq!(plan, [("a".to_string(), vec!["mara lind".to_string()])]);
    }

    #[test]
    fn a_corrections_undo_leaves_a_later_naming_alone() {
        let f = Fixture::new("undo-later-naming");
        f.meeting(
            "b",
            "2026-12-11T10:00:00+01:00",
            &[
                ("Mara Lind", STRANGER, Some(NamedBy::Voice)),
                ("Speaker 2", JONAS, None),
            ],
        );
        correct_elsewhere_at(
            &f.store,
            &f.profiles(),
            "b",
            "Mara Lind",
            "Tom Kessler",
            NamedBy::User,
        )
        .unwrap();
        // Then a naming in b, from another view: it keeps its own undo.
        keep_for_undo_at(&f.store, Some(&f.profiles()), "b").unwrap();
        reassign_files(&f.store, "b", "Speaker 2", "Jonas Berg", NamedBy::User).unwrap();
        // The correction's "Rückgängig (alle)" doesn't undo the naming.
        let (back, failed) = undo_at(&f.store, &f.profiles(), &["b".into()]);
        assert_eq!((back.len(), failed), (0, 0));
        assert_eq!(
            f.store.get("b").unwrap().speakers,
            ["Tom Kessler", "Jonas Berg"]
        );
    }

    #[test]
    fn a_speaker_gone_meanwhile_keeps_the_meetings_last_undo() {
        let f = Fixture::new("elsewhere-stale");
        f.meeting(
            "b",
            "2026-12-11T10:00:00+01:00",
            &[("Mara Lind", STRANGER, Some(NamedBy::Voice))],
        );
        // An earlier change in b, still to be undone.
        keep_for_undo_at(&f.store, Some(&f.profiles()), "b").unwrap();
        reassign_files(&f.store, "b", "Mara Lind", "Jonas Berg", NamedBy::User).unwrap();
        let kept = f.store.audio_dir("b").join(UNDO_DIR).join("speakers.json");
        assert!(kept.exists());
        // The page still offers b's "Mara Lind": refused, undo untouched.
        let r = correct_elsewhere_at(
            &f.store,
            &f.profiles(),
            "b",
            "Mara Lind",
            "Tom Kessler",
            NamedBy::User,
        );
        assert!(r.is_err());
        assert!(kept.exists());
        assert!(restore_undo_at(&f.store, &f.profiles(), "b").unwrap());
        assert_eq!(f.store.get("b").unwrap().speakers, ["Mara Lind"]);
    }

    #[test]
    fn an_undo_on_a_fresh_install_takes_back_the_person_it_made() {
        let f = Fixture::new("undo-no-profiles");
        f.meeting(
            "b",
            "2026-12-11T10:00:00+01:00",
            &[("Mara Lind", STRANGER, Some(NamedBy::Voice))],
        );
        let _ = std::fs::remove_file(f.profiles());
        keep_for_undo_at(&f.store, Some(&f.profiles()), "b").unwrap();
        reassign_files(&f.store, "b", "Mara Lind", "Tom Kessler", NamedBy::User).unwrap();
        // The correction made Tom, with his address.
        let made = serde_json::json!({ "version": 1, "profiles": [
            { "name": "Tom Kessler", "embeddings": [], "emails": ["tom@example.net"] },
        ]});
        std::fs::write(f.profiles(), made.to_string()).unwrap();
        seal_undo_at(&f.store, &f.profiles(), "b");
        assert!(restore_undo_at(&f.store, &f.profiles(), "b").unwrap());
        let p = diarize::VoiceProfiles::open(f.profiles()).unwrap();
        assert!(p.person("Tom Kessler").is_none());
        assert_eq!(f.store.get("b").unwrap().speakers, ["Mara Lind"]);
    }

    #[test]
    fn an_undo_takes_back_its_own_change_and_keeps_the_rest() {
        // Second review, 16 Dec 2026: an undo copied the whole profiles
        // file back, so a voice learned or an address added in between was
        // lost; and the voice went from everyone who held it.
        let f = Fixture::new("undo-merge");
        const B_VOICE: [f32; 3] = [0.97, 0.15, 0.05];
        const JONAS_2: [f32; 3] = [0.1, 0.9, 0.3];
        f.meeting(
            "b",
            "2026-12-11T10:00:00+01:00",
            &[("Mara Lind", B_VOICE, Some(NamedBy::Voice))],
        );
        let profiles = serde_json::json!({ "version": 1, "profiles": [
            { "name": "Mara Lind", "embeddings": [MARA, B_VOICE] },
            { "name": "Jonas Berg", "embeddings": [JONAS], "emails": ["jonas@example.net"] },
            // The same voice, kept for someone else: not Mara's to lose.
            { "name": "Sam Ott", "embeddings": [B_VOICE] },
        ]});
        std::fs::write(f.profiles(), profiles.to_string()).unwrap();
        let samples = |who: &str| {
            diarize::VoiceProfiles::open(f.profiles())
                .unwrap()
                .person(who)
                .map(|p| p.embeddings.clone())
        };
        correct_elsewhere_at(
            &f.store,
            &f.profiles(),
            "b",
            "Mara Lind",
            "Tom Kessler",
            NamedBy::User,
        )
        .unwrap();
        assert_eq!(samples("Mara Lind"), Some(vec![MARA.to_vec()]));
        assert_eq!(samples("Sam Ott"), Some(vec![B_VOICE.to_vec()]));

        // Meanwhile: Jonas learns a voice and gets an address, Lea is new.
        let mut p = diarize::VoiceProfiles::open(f.profiles()).unwrap();
        p.update("Jonas Berg", |p| {
            p.embeddings.push(JONAS_2.to_vec());
            p.emails.push("jonas@example.org".into());
        })
        .unwrap();
        p.update("Lea Sommer", |p| p.emails.push("lea@example.com".into()))
            .unwrap();

        let (back, failed) = undo_at(&f.store, &f.profiles(), &["b".into()]);
        assert_eq!((back.len(), failed), (1, 0));
        assert_eq!(f.store.get("b").unwrap().speakers, ["Mara Lind"]);
        // The change is taken back ...
        assert_eq!(
            samples("Mara Lind"),
            Some(vec![MARA.to_vec(), B_VOICE.to_vec()])
        );
        assert_eq!(samples("Sam Ott"), Some(vec![B_VOICE.to_vec()]));
        // ... and what happened since stays.
        let p = diarize::VoiceProfiles::open(f.profiles()).unwrap();
        let jonas = p.person("Jonas Berg").unwrap();
        assert_eq!(jonas.embeddings.len(), 2, "{:?}", jonas.embeddings);
        assert!(jonas.embeddings.contains(&JONAS_2.to_vec()));
        assert_eq!(jonas.emails, ["jonas@example.net", "jonas@example.org"]);
        assert_eq!(p.person("Lea Sommer").unwrap().emails, ["lea@example.com"]);
    }

    #[test]
    fn an_undo_that_cant_write_the_profiles_leaves_the_meeting_whole() {
        let f = Fixture::new("undo-broken-profiles");
        f.meeting(
            "b",
            "2026-12-11T10:00:00+01:00",
            &[("Mara Lind", STRANGER, Some(NamedBy::Voice))],
        );
        std::fs::write(f.profiles(), br#"{"version":1,"profiles":[]}"#).unwrap();
        correct_elsewhere_at(
            &f.store,
            &f.profiles(),
            "b",
            "Mara Lind",
            "Tom Kessler",
            NamedBy::User,
        )
        .unwrap();
        std::fs::write(f.profiles(), b"not json").unwrap();
        assert!(restore_undo_at(&f.store, &f.profiles(), "b").is_err());
        // Nothing half done: note, speakers and record all still say Tom.
        assert!(f.note("b").contains("] Tom Kessler:**"));
        assert_eq!(f.saved("b")[0].name, "Tom Kessler");
        assert_eq!(f.store.get("b").unwrap().speakers, ["Tom Kessler"]);
        // Once the profiles can be read again, the undo goes through.
        std::fs::write(f.profiles(), br#"{"version":1,"profiles":[]}"#).unwrap();
        assert!(restore_undo_at(&f.store, &f.profiles(), "b").unwrap());
        assert_eq!(f.store.get("b").unwrap().speakers, ["Mara Lind"]);
        assert!(f.note("b").contains("] Mara Lind:**"));
    }

    #[test]
    fn unmerge_takes_back_a_new_person_nobody_touched_since() {
        let v = |x: serde_json::Value| x;
        let before = v(serde_json::json!({ "version": 1, "profiles": [
            { "name": "Mara Lind", "embeddings": [[1.0, 0.0]] },
        ]}));
        let after = v(serde_json::json!({ "version": 1, "profiles": [
            { "name": "Mara Lind", "embeddings": [] },
            { "name": "Tom Kessler", "embeddings": [[1.0, 0.0]], "emails": ["tom@example.net"] },
        ]}));
        // Tom untouched since: gone with the undo.
        let now = after.clone();
        assert_eq!(unmerge_profiles(&before, &after, &now), before);
        // Tom got another address since: he stays with that one only.
        let now = v(serde_json::json!({ "version": 1, "profiles": [
            { "name": "Mara Lind", "embeddings": [] },
            { "name": "Tom Kessler", "embeddings": [[1.0, 0.0]],
              "emails": ["tom@example.net", "tom@example.org"] },
        ]}));
        let undone = unmerge_profiles(&before, &after, &now);
        assert_eq!(
            undone,
            serde_json::json!({ "version": 1, "profiles": [
                { "name": "Mara Lind", "embeddings": [[1.0, 0.0]] },
                { "name": "Tom Kessler", "embeddings": [], "emails": ["tom@example.org"] },
            ]})
        );
        // Only a tag or the last time heard changed since: Tom goes all
        // the same, no voice and no address left of him.
        let now = v(serde_json::json!({ "version": 1, "profiles": [
            { "name": "Mara Lind", "embeddings": [] },
            { "name": "Tom Kessler", "embeddings": [[1.0, 0.0]],
              "emails": ["tom@example.net"], "tags": ["Kunde"] },
        ]}));
        assert_eq!(unmerge_profiles(&before, &after, &now), before);
    }
}
