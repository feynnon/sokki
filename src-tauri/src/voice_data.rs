//! "Your data": the user's own recordings, kept on this Mac, and the three
//! choices about them.
//!
//! Kept for everyone, until the user deletes them: the user's own voice with
//! its text (dictations, and in meetings and videos only the microphone
//! segments labelled with the user's name) in `<app data>/voice-data/`
//! (`clips/*.wav` and `manifest.jsonl`), apart from the recordings'
//! retention. Screen and camera video never go in here.
//!
//! Four choices, all off until the user turns them on. The first two were
//! one, "Help improve Sokki", until 2026-12-03; whoever had it on has both.
//! Both go out once a day under a random id, in one report, with the Mac's
//! model and macOS version (never the Mac's name or serial number, never
//! anyone's words). The counter passes it on to PostHog EU for charts,
//! without the user's IP address.
//! - **Send error reports**: crashes, errors and warnings from Sokki's log,
//!   and how fast dictations and meetings are ready.
//! - **Share usage**: how Sokki is used (setup, features, settings, counts
//!   from [`crate::usage`]) and how much data of which kind the user has.
//! - **Ask me when there's a buyer**: Sokki reads a message from the counter
//!   (a plain download) and matches it against the hours kept here; nothing
//!   leaves the Mac unless the user answers "I'm interested".
//! - **Share all my recordings**: every recording kept here, those from
//!   before the switch too, goes to the counter unchanged with its
//!   transcript. Sokki may use them to improve Sokki, for open-source speech
//!   models, and share or sell them; the user gets no share of a sale.
//!   Sharers get no buyer messages. "Delete what was shared" turns it off.
//!
//! The counter service is set at build time (`SOKKI_COUNTER_URL`).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::AppHandle;

use crate::settings::MeetingClips;

const DIR: &str = "voice-data";
const MANIFEST: &str = "manifest.jsonl";
const CONFIG: &str = "config.json";
/// Shorter clips are mostly "ja", "okay": little use, much noise.
const MIN_SECONDS: f64 = 1.0;
const SAMPLE_RATE: f64 = 16_000.0;

static LOCK: Mutex<()> = Mutex::new(());
/// One typo send at a time: two syncs at once (start, a switch) would send the same pairs twice.
static TYPOS_SENDING: Mutex<()> = Mutex::new(());

/// The counter service, set at build time; `None`: nothing is ever sent.
pub fn counter_url() -> Option<&'static str> {
    if crate::test_mic::active() && std::env::var_os("SOKKI_TEST_NO_COUNTER").is_some() {
        // Test mode: consents can be turned on without reports reaching
        // the real counter.
        return None;
    }
    option_env!("SOKKI_COUNTER_URL").filter(|u| !u.is_empty())
}

/// Buyer messages ("Ask me when there's a buyer"). Off since 4 Dec 2026:
/// Robin, "das verkaufen von Daten so generell rausnehmen. Erstmal
/// rauskommentieren". The code stays; turning this on brings them back.
const BUYERS_OFFERED: bool = false;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Config {
    /// "Share usage" (was "Help improve Sokki", which also held the error
    /// reports).
    #[serde(default)]
    improve: bool,
    /// "Send error reports". `None` in a config from before the split:
    /// read as `improve`, so whoever had "Help improve" on keeps both and
    /// nothing is turned on for anyone else.
    #[serde(default)]
    errors: Option<bool>,
    /// "Share all my recordings" (was "Support Sokki & Open Source", and
    /// before that `donate`).
    #[serde(default, alias = "donate")]
    support: bool,
    /// "Ask me when there's a buyer": buyer messages are shown. Not
    /// offered since 4 Dec 2026 (Robin: no selling of data); kept so whoever
    /// has it on can turn it off.
    #[serde(default)]
    buyers: bool,
    /// "Share my texts": the texts of the user's own recordings (never
    /// audio) go to Sokki, only to improve the models and rules that run
    /// Sokki (Robin, 4 Dec 2026).
    #[serde(default)]
    texts: bool,
    /// "Auch den Ton meiner Diktate" / "Also the sound of my dictations":
    /// the audio of dictations (never of meetings) goes up with their text,
    /// as Opus, only to test and improve Sokki (Robin, 5 Dec 2026).
    #[serde(default)]
    dictation_audio: bool,
    /// "Tell me about paid recording tasks": interest only; nothing is
    /// recorded for it.
    #[serde(default)]
    tasks: bool,
    /// The counter has this install's "tasks" tick.
    #[serde(default)]
    tasks_reported: bool,
    /// Before this version: sell or donate was chosen and the counter knew
    /// this install. Read once, so that install leaves the count.
    #[serde(default, skip_serializing)]
    opt_in: bool,
    /// Random; identifies the install to the counter only (no name, no
    /// machine data). Replaced when the user deletes what was shared.
    #[serde(default)]
    install_id: String,
    /// The counter holds something under `install_id`.
    #[serde(default)]
    shared: bool,
    /// Proof of work for `pow_id` (see [`proof_of_work`]); the counter only
    /// takes ids that carry one.
    #[serde(default)]
    pow: String,
    #[serde(default)]
    pow_id: String,
    /// Unix seconds of the last count that reached the counter.
    #[serde(default)]
    last_report: i64,
    /// Unix seconds of the last daily report ("Help improve").
    #[serde(default)]
    last_usage: i64,
    /// Id of the last counter message already handled.
    #[serde(default)]
    last_notice: i64,
    /// The latest buyer message that matched this Mac's data.
    #[serde(default)]
    buyer: Option<BuyerRequest>,
    /// The latest important message from Sokki, shown as a window in the app.
    #[serde(default)]
    message: Option<StoredMessage>,
    /// A message Sokki makes itself, in the same window: a better speech
    /// model for this Mac (`crate::model_offer`). Kept apart from the
    /// counter's, so neither replaces the other.
    #[serde(default)]
    model_offer: Option<StoredMessage>,
    /// Unix seconds: the counter said "try later" to uploads (its daily
    /// budget); none before this.
    #[serde(default)]
    uploads_paused_until: i64,
    /// "Share my typos" (`crate::typo_share`).
    #[serde(default)]
    typos: bool,
    /// ms since 1970: pairs up to here were sent (or looked at and kept here).
    #[serde(default)]
    typos_until: i64,
    /// Unix seconds of the last typo send.
    #[serde(default)]
    last_typos: i64,
    /// How many pairs went to the counter so far.
    #[serde(default)]
    typos_sent: u32,
}

/// Looks for a new message from Sokki this often.
const NOTICE_EVERY_S: u64 = 6 * 3600;

/// New clips are counted at most this often; turning a choice on or off,
/// and deleting, are sent right away.
const REPORT_EVERY_S: i64 = 3600;

/// "Help improve Sokki" reports once a day.
const USAGE_EVERY_S: i64 = 24 * 3600;

/// "Share my typos" sends once a day.
const TYPOS_EVERY_S: i64 = 24 * 3600;

/// A buyer message is shown only if at least this much of the user's own
/// data in that language fits.
const MIN_BUYER_HOURS: f64 = 1.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Clip {
    file: String,
    text: String,
    /// "de", "en", … when known.
    language: Option<String>,
    seconds: f64,
    /// "dictation" or "meeting".
    source: String,
    created: i64,
}

/// Someone wants data in a language; this Mac has `hours` of it.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct BuyerRequest {
    /// The counter message's id.
    pub id: i64,
    /// "de", "en", …
    pub language: String,
    /// Whole hours of the user's own data in that language.
    pub hours: u32,
    /// Optional words from Sokki about the buyer.
    #[serde(default)]
    pub text: Option<String>,
    /// `None` until answered; then "interested" or "no".
    #[serde(default)]
    pub answer: Option<String>,
}

/// What the "Your data" page shows.
#[derive(Debug, Clone, Default, Serialize, specta::Type)]
pub struct VoiceDataStats {
    /// "Share usage" is on (was "Help improve Sokki").
    pub improve: bool,
    /// "Send error reports" is on.
    pub errors: bool,
    /// "Share all my recordings" is on.
    pub support: bool,
    /// "Ask me when there's a buyer" is on.
    pub buyers: bool,
    /// "Share my texts" is on.
    pub texts: bool,
    /// "Also the sound of my dictations" is on.
    pub dictation_audio: bool,
    /// The counter holds something of this install ("Delete what was shared").
    pub shared: bool,
    pub clips: u32,
    pub total_seconds: f64,
    /// Language code ("de", "en", "other") → seconds.
    pub seconds_by_language: BTreeMap<String, f64>,
    /// Seconds per source ("dictation", "meeting").
    pub seconds_by_source: BTreeMap<String, f64>,
    pub bytes: u64,
    pub folder: String,
    /// The latest buyer message that matched (only with "Ask me when
    /// there's a buyer", and not while sharing everything).
    pub buyer: Option<BuyerRequest>,
    /// Recordings uploaded so far, and their length.
    pub donated_clips: u32,
    pub donated_seconds: f64,
    /// "Share my typos" is on.
    pub typos: bool,
    /// Typo pairs sent so far.
    pub typos_sent: u32,
}

/// The total over all counted installs, from the counter service.
#[derive(Debug, Clone, Default, Serialize, Deserialize, specta::Type)]
pub struct CommunityTotal {
    pub installs: u32,
    pub total_seconds: f64,
    pub seconds_by_language: BTreeMap<String, f64>,
    /// How many of the installs share all their recordings.
    #[serde(default)]
    pub donors: u32,
    /// A message from Sokki. Plain text, or JSON for a buyer:
    /// `{"language": "de", "text": "…"}`.
    #[serde(default)]
    pub notice: Option<String>,
    /// Changes whenever the message is set; each id is handled once.
    #[serde(default)]
    pub notice_id: i64,
}

fn dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(crate::portable::app_data_dir(app)?.join(DIR))
}

fn read_config(dir: &Path) -> Config {
    let path = dir.join(CONFIG);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Config::default();
    };
    let mut c: Config = match serde_json::from_str(&text) {
        Ok(c) => c,
        Err(e) => {
            // One field Sokki can't read (an older or newer shape of a stored
            // message, a cut-off write) must not turn every choice off: the
            // next write would save that. Keep each field that still reads.
            log::warn!("Your data: config.json partly unreadable ({e}); keeping what reads");
            let _ = std::fs::copy(&path, dir.join(format!("{CONFIG}.unreadable")));
            salvage_config(&text)
        }
    };
    if c.errors.is_none() {
        c.errors = Some(c.improve);
    }
    if c.opt_in {
        // Old "sell" or "donate": the counter knew this install. "Donate"
        // carries over as support (alias); "sell" has no successor.
        c.shared = true;
        c.opt_in = false;
    }
    c
}

/// Reads every field of `text` that still parses on its own; the rest gets
/// its default.
fn salvage_config(text: &str) -> Config {
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(text) else {
        return Config::default();
    };
    let mut out = serde_json::Map::new();
    for (k, v) in map {
        let mut one = serde_json::Map::new();
        one.insert(k.clone(), v.clone());
        if serde_json::from_value::<Config>(serde_json::Value::Object(one)).is_ok() {
            out.insert(k, v);
        }
    }
    serde_json::from_value(serde_json::Value::Object(out)).unwrap_or_default()
}

fn write_config(dir: &Path, c: &Config) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(CONFIG), serde_json::to_string_pretty(c)?)?;
    Ok(())
}

fn new_install_id() -> String {
    // Time and address entropy are enough for an anonymous counter key.
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
    );
    let a = h.finish();
    let mut h2 = std::collections::hash_map::RandomState::new().build_hasher();
    h2.write_u64(a ^ 0x9e37_79b9_7f4a_7c15);
    format!("{a:016x}{:016x}", h2.finish())
}

/// Paused 2026-11-19: the paid-tasks tick. Its code stays so it can come
/// back; while paused the app doesn't show it and takes back a tick sent
/// before.
const PAID_TASKS: bool = false;

/// One of the three choices on the "Your data" page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    /// "Share usage" (was "Help improve Sokki").
    Improve,
    /// "Send error reports".
    Errors,
    /// "Share all my recordings". Not offered since 4 Dec 2026.
    Support,
    /// "Share my texts": text only, never audio.
    Texts,
    /// "Also the sound of my dictations": dictations' audio (Opus) with
    /// their text, never meetings'.
    #[serde(rename = "dictation_audio")]
    DictationAudio,
    /// "Ask me when there's a buyer".
    Buyers,
    /// "Share my typos" (`crate::typo_share`).
    Typos,
}

/// Who changed a choice, for the log.
#[derive(Debug, Clone, Copy)]
pub enum ChangedBy {
    /// The user's own switch on the "Your data" page.
    User,
    /// The user pressed "Delete what was shared".
    UserForget,
    /// Test mode (`SOKKI_TEST_FORGET`).
    TestMode,
}

/// Logs a consent that changed, so a switch that goes off can be traced to
/// who turned it off.
fn log_consent(choice: Choice, from: bool, to: bool, by: ChangedBy) {
    if from == to {
        return;
    }
    let onoff = |b: bool| if b { "on" } else { "off" };
    log::info!(
        "Your data: consent changed: {choice:?} {} -> {}, by: {by:?}",
        onoff(from),
        onoff(to)
    );
}

/// Turns one choice on or off. Only the user's own switch calls this, one
/// choice at a time: nothing (setup, an update, a migration) may set the
/// choices as a whole, which once turned "Share all my recordings" off
/// after an update (2026-12-03). Turning the first two off takes this
/// install out of the count; what was shared stays until [`forget`].
pub fn set_choice(app: &AppHandle, choice: Choice, on: bool) -> Result<()> {
    let d = dir(app)?;
    let was = set_choice_in(&d, choice, on)?;
    crate::optin::choice_changed(app, choice, was, on);
    sync_in_background(app.clone(), true);
    Ok(())
}

/// Sets one choice; returns what it was.
fn set_choice_in(d: &Path, choice: Choice, on: bool) -> Result<bool> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = read_config(d);
    let mut errors = c.errors.unwrap_or(c.improve);
    let slot = match choice {
        Choice::Improve => &mut c.improve,
        Choice::Errors => &mut errors,
        Choice::Support => &mut c.support,
        Choice::Texts => &mut c.texts,
        Choice::DictationAudio => &mut c.dictation_audio,
        Choice::Buyers => &mut c.buyers,
        Choice::Typos => &mut c.typos,
    };
    let was = *slot;
    *slot = on;
    c.errors = Some(errors);
    log_consent(choice, was, on, ChangedBy::User);
    c.tasks = false;
    if c.install_id.is_empty() {
        c.install_id = new_install_id();
    }
    if choice == Choice::Typos && on && !was {
        // pairs from the last 30 days go out with the next sync
        c.last_typos = 0;
        let month_ago = chrono::Utc::now().timestamp_millis() - 30 * 24 * 3600 * 1000;
        c.typos_until = c.typos_until.max(month_ago);
    }
    if matches!(choice, Choice::Improve | Choice::Errors) && on && !was {
        // The first daily report goes out with the next sync.
        c.last_usage = 0;
    }
    if c.support {
        // Sharers get no buyer messages.
        c.buyer = None;
    }
    write_config(d, &c)?;
    Ok(was)
}

/// "Send error reports" or "Share usage" is on.
pub fn reports_on(app: &AppHandle) -> bool {
    dir(app)
        .map(|d| {
            let c = read_config(&d);
            c.improve || c.errors.unwrap_or(false)
        })
        .unwrap_or(false)
}

/// "Send error reports" is on.
pub fn errors_on(app: &AppHandle) -> bool {
    dir(app)
        .map(|d| read_config(&d).errors.unwrap_or(false))
        .unwrap_or(false)
}

fn normalize_language(code: Option<&str>) -> String {
    match code.map(|c| c.to_ascii_lowercase()) {
        Some(c) if c.starts_with("de") => "de".into(),
        Some(c) if c.starts_with("en") => "en".into(),
        // Other ISO codes ("fr", "es-ES"): the first two letters.
        Some(c) if c.len() >= 2 && c != "auto" && c != "other" => c.chars().take(2).collect(),
        _ => "other".into(),
    }
}

/// The recording's language: the one dictation was set to, else the one its
/// text is in (German or English), else "other". Dictation set to Auto
/// reports no language, which put English dictations under "other".
fn language_of(set: Option<&str>, text: &str) -> String {
    let set = normalize_language(set);
    if set != "other" {
        return set;
    }
    let detected = meeting_core::lang::detect_language(text).map(|l| match l {
        meeting_core::lang::Language::German => "de",
        meeting_core::lang::Language::English => "en",
    });
    normalize_language(detected)
}

/// Gives recordings kept as "other" their language, where the text shows it.
fn relabel_other(dir: &Path) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut clips = read_clips(dir);
    let mut changed = 0;
    for c in clips.iter_mut() {
        if c.language.as_deref() == Some("other") {
            let l = language_of(None, &c.text);
            if l != "other" {
                c.language = Some(l);
                changed += 1;
            }
        }
    }
    if changed == 0 {
        return;
    }
    let text: String = clips
        .iter()
        .filter_map(|c| serde_json::to_string(c).ok())
        .map(|l| l + "\n")
        .collect();
    let tmp = dir.join(format!("{MANIFEST}.tmp"));
    if std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, dir.join(MANIFEST)))
        .is_ok()
    {
        log::info!("Your data: {changed} recordings got their language");
    }
}

fn append(dir: &Path, clip: &Clip) -> Result<()> {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(MANIFEST))?;
    writeln!(f, "{}", serde_json::to_string(clip)?)?;
    Ok(())
}

fn clip_name(source: &str) -> String {
    let now = chrono::Utc::now();
    format!(
        "{source}-{}-{:04x}.wav",
        now.format("%Y%m%d-%H%M%S%3f"),
        rand_u16()
    )
}

fn rand_u16() -> u16 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u8(0);
    h.finish() as u16
}

/// Keeps a finished dictation: copies its WAV and stores its text.
pub fn add_dictation(app: &AppHandle, wav: &Path, text: &str, language: Option<&str>) {
    if text.trim().is_empty() {
        return;
    }
    let result = (|| -> Result<()> {
        let seconds = hound::WavReader::open(wav)
            .map(|r| r.duration() as f64 / r.spec().sample_rate as f64)
            .with_context(|| format!("reading {}", wav.display()))?;
        if seconds < MIN_SECONDS {
            return Ok(());
        }
        let d = dir(app)?;
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(d.join("clips"))?;
        let name = clip_name("dictation");
        std::fs::copy(wav, d.join("clips").join(&name))?;
        append(
            &d,
            &Clip {
                file: format!("clips/{name}"),
                text: text.trim().to_string(),
                language: Some(language_of(language, text)),
                seconds,
                source: "dictation".into(),
                created: chrono::Utc::now().timestamp(),
            },
        )
    })();
    match result {
        Ok(()) => sync_in_background(app.clone(), false),
        Err(e) => log::warn!("Voice data: dictation not kept: {e:#}"),
    }
}

/// One of the user's own segments from a meeting's microphone track.
pub struct OwnSegment<'a> {
    pub start_s: f64,
    pub end_s: f64,
    pub text: &'a str,
}

/// Keeps the user's own microphone segments of a processed meeting, unless
/// `meetings.meeting_clips` says to keep none.
pub fn add_meeting(app: &AppHandle, mic: &[f32], segments: &[OwnSegment]) {
    if segments.is_empty() {
        return;
    }
    let clips = crate::settings::get_settings(app).meetings.meeting_clips;
    if clips == MeetingClips::None {
        log::info!("Voice data: no clips kept from meetings (setting)");
        return;
    }
    let result = (|| -> Result<usize> {
        let d = dir(app)?;
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(d.join("clips"))?;
        let mut kept = 0;
        for s in segments {
            let seconds = s.end_s - s.start_s;
            if seconds < MIN_SECONDS || s.text.trim().is_empty() {
                continue;
            }
            let a = ((s.start_s * SAMPLE_RATE) as usize).min(mic.len());
            let b = ((s.end_s * SAMPLE_RATE) as usize).min(mic.len());
            if b <= a {
                continue;
            }
            let name = clip_name("meeting");
            crate::audio_toolkit::save_wav_file(d.join("clips").join(&name), &mic[a..b])?;
            append(
                &d,
                &Clip {
                    file: format!("clips/{name}"),
                    text: s.text.trim().to_string(),
                    language: Some(language_of(None, s.text)),
                    seconds: (b - a) as f64 / SAMPLE_RATE,
                    source: "meeting".into(),
                    created: chrono::Utc::now().timestamp(),
                },
            )?;
            kept += 1;
        }
        Ok(kept)
    })();
    match result {
        Ok(n) => {
            log::info!("Voice data: kept {n} own segments of a meeting");
            sync_in_background(app.clone(), false);
        }
        Err(e) => log::warn!("Voice data: meeting segments not kept: {e:#}"),
    }
}

/// Meeting clips are deleted this long after they were kept, with
/// [`MeetingClips::Days30`].
const MEETING_CLIP_DAYS: i64 = 30;

/// Deletes the meeting clips that `clips` no longer keeps: all of them
/// with [`MeetingClips::None`], those older than 30 days with
/// [`MeetingClips::Days30`]. Dictations stay. Runs at launch, after each
/// meeting and when the setting changes.
pub fn apply_meeting_clips(app: &AppHandle) {
    let clips = crate::settings::get_settings(app).meetings.meeting_clips;
    let Ok(d) = dir(app) else { return };
    let n = prune_meeting_clips(&d, clips, chrono::Utc::now().timestamp());
    if n > 0 {
        log::info!("Voice data: deleted {n} clips from meetings ({clips:?})");
    }
}

/// [`apply_meeting_clips`] in `dir` at `now` (Unix seconds). Returns how
/// many clips went.
fn prune_meeting_clips(dir: &Path, clips: MeetingClips, now: i64) -> usize {
    let cutoff = match clips {
        MeetingClips::Keep => return 0,
        MeetingClips::Days30 => now - MEETING_CLIP_DAYS * 24 * 3600,
        MeetingClips::None => i64::MAX,
    };
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let all = read_clips(dir);
    let (gone, kept): (Vec<Clip>, Vec<Clip>) = all
        .into_iter()
        .partition(|c| c.source == "meeting" && c.created < cutoff);
    if gone.is_empty() {
        return 0;
    }
    let text: String = kept
        .iter()
        .filter_map(|c| serde_json::to_string(c).ok())
        .map(|l| l + "\n")
        .collect();
    let tmp = dir.join(format!("{MANIFEST}.tmp"));
    if let Err(e) =
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, dir.join(MANIFEST)))
    {
        log::warn!("Voice data: meeting clips not deleted: {e}");
        return 0;
    }
    for c in &gone {
        let _ = std::fs::remove_file(dir.join(&c.file));
    }
    gone.len()
}

fn read_clips(dir: &Path) -> Vec<Clip> {
    std::fs::read_to_string(dir.join(MANIFEST))
        .map(|t| {
            t.lines()
                .filter_map(|l| serde_json::from_str::<Clip>(l).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn stats_in(dir: &Path) -> VoiceDataStats {
    let clips = read_clips(dir);
    let config = read_config(dir);
    let mut s = VoiceDataStats {
        improve: config.improve,
        errors: config.errors.unwrap_or(false),
        support: config.support,
        buyers: config.buyers,
        texts: config.texts,
        dictation_audio: config.dictation_audio,
        shared: config.shared,
        typos: config.typos,
        typos_sent: config.typos_sent,
        buyer: if !BUYERS_OFFERED || config.support || !config.buyers {
            None
        } else {
            config.buyer
        },
        clips: clips.len() as u32,
        folder: dir.to_string_lossy().into_owned(),
        ..Default::default()
    };
    for c in &clips {
        s.total_seconds += c.seconds;
        *s.seconds_by_language
            .entry(normalize_language(c.language.as_deref()))
            .or_default() += c.seconds;
        *s.seconds_by_source.entry(c.source.clone()).or_default() += c.seconds;
        if let Ok(m) = std::fs::metadata(dir.join(&c.file)) {
            s.bytes += m.len();
        }
    }
    let donated = read_donated(dir);
    for c in &clips {
        if donated.get(&c.file).is_some_and(|s| s == "sent") {
            s.donated_clips += 1;
            s.donated_seconds += c.seconds;
        }
    }
    s
}

/// The page's numbers. Opening the page also sends what is due.
pub fn stats(app: &AppHandle) -> Result<VoiceDataStats> {
    sync_in_background(app.clone(), false);
    Ok(stats_in(&dir(app)?))
}

/// Deletes every kept recording and the manifest; the choices stay.
pub fn delete_all(app: &AppHandle) -> Result<()> {
    let d = dir(app)?;
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _ = std::fs::remove_dir_all(d.join("clips"));
    let _ = std::fs::remove_file(d.join(MANIFEST));
    drop(_g);
    sync_in_background(app.clone(), true);
    Ok(())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(10)))
        .build()
        .into()
}

/// Sends `body` to the counter, with the proof of work for its `id`.
fn post(dir: &Path, path: &str, body: serde_json::Value) -> Result<()> {
    post_json(dir, path, body).map(|_| ())
}

/// [`post`], returning the counter's answer (`null` if it isn't JSON).
fn post_json(dir: &Path, path: &str, mut body: serde_json::Value) -> Result<serde_json::Value> {
    let url = counter_url().context("no counter service in this build")?;
    if let Some(id) = body.get("id").and_then(|v| v.as_str()).map(str::to_owned) {
        body["pow"] = serde_json::Value::String(pow_for(dir, &id));
    }
    let mut res = agent()
        .post(&format!("{}/{path}", url.trim_end_matches('/')))
        .send_json(body)
        .with_context(|| format!("counter /{path}"))?;
    Ok(res
        .body_mut()
        .read_json::<serde_json::Value>()
        .unwrap_or(serde_json::Value::Null))
}

/// The counter's "try later" (503): its daily budget of uploads to the
/// audio store (Workers KV's free limit) is used up until 00:00 UTC.
fn is_try_later(e: &anyhow::Error) -> bool {
    matches!(
        e.downcast_ref::<ureq::Error>(),
        Some(ureq::Error::StatusCode(503))
    )
}

/// Unix seconds of the next 00:00 UTC after `now`, when the counter takes
/// uploads again; plus a few minutes, so not every install comes at once.
fn next_upload_day(now: i64, install_id: &str) -> i64 {
    let spread = install_id
        .bytes()
        .fold(0i64, |a, b| (a * 31 + i64::from(b)) % 3600);
    now - now.rem_euclid(86_400) + 86_400 + 60 + spread
}

fn update_config(dir: &Path, f: impl FnOnce(&mut Config)) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = read_config(dir);
    f(&mut c);
    let _ = write_config(dir, &c);
}

/// Brings the counter up to date, in the background:
/// - with either choice on: this install's hours per language (and whether
///   it supports), at most hourly unless `force`;
/// - with "Send error reports" or "Share usage" on: the daily report, with
///   the parts the user agreed to;
/// - with "Share my typos" on: the day's typo pairs (`crate::typo_share`);
/// - with both off: takes this install out of the count, once.
fn sync_in_background(app: AppHandle, force: bool) {
    if counter_url().is_none() {
        return;
    }
    std::thread::spawn(move || {
        let Ok(d) = dir(&app) else { return };
        let config = read_config(&d);
        if config.install_id.is_empty() {
            return;
        }
        let now = chrono::Utc::now().timestamp();
        let counted = config.improve || config.support || config.texts || config.dictation_audio;
        if counted && (force || now - config.last_report >= REPORT_EVERY_S) {
            let s = stats_in(&d);
            match post(
                &d,
                "report",
                serde_json::json!({
                    "id": config.install_id,
                    "clips": s.clips,
                    "seconds": s.seconds_by_language,
                    "donate": config.support,
                    "texts": config.texts,
                    "dictation_audio": config.dictation_audio,
                }),
            ) {
                Ok(()) => update_config(&d, |c| {
                    c.last_report = now;
                    c.shared = true;
                }),
                Err(e) => log::warn!("Your data: counter not reached: {e:#}"),
            }
        } else if !counted && config.last_report != 0 {
            match post(&d, "leave", serde_json::json!({ "id": config.install_id })) {
                Ok(()) => update_config(&d, |c| c.last_report = 0),
                Err(e) => log::warn!("Your data: counter not reached: {e:#}"),
            }
        }
        let errors = config.errors.unwrap_or(false);
        if (config.improve || errors) && now - config.last_usage >= USAGE_EVERY_S {
            send_usage(&app, &d, &config, now);
        }
        let tasks = config.tasks && PAID_TASKS;
        if tasks != config.tasks_reported {
            // Only the tick, the random id and the languages of the user's
            // own data (so tasks can be offered in them); turning it off
            // removes the tick.
            let body = serde_json::json!({
                "id": config.install_id,
                "on": tasks,
                "languages": task_languages(&app, &d),
            });
            match post(&d, "tasks", body) {
                Ok(()) => update_config(&d, |c| {
                    c.tasks_reported = tasks;
                    if tasks {
                        c.shared = true;
                    }
                }),
                Err(e) => log::warn!("Your data: paid tasks tick not sent: {e:#}"),
            }
        }
        let typos_guard = TYPOS_SENDING.try_lock().ok();
        // read again under the guard: another sync may just have sent
        let config = if typos_guard.is_some() {
            read_config(&d)
        } else {
            config
        };
        if typos_guard.is_some() && config.typos && now - config.last_typos >= TYPOS_EVERY_S {
            let data = d
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| d.clone());
            match crate::typo_share::send(
                &app,
                &data,
                &d,
                config.typos_until,
                &post,
                &config.install_id,
            ) {
                Ok((until, n)) => {
                    log::info!("Your data: {n} typo pairs shared");
                    update_config(&d, |c| {
                        c.typos_until = until;
                        c.last_typos = now;
                        c.typos_sent = c.typos_sent.saturating_add(n as u32);
                        if n > 0 {
                            c.shared = true;
                        }
                    })
                }
                Err(e) => {
                    log::warn!("Your data: typos not sent: {e:#}");
                    if is_try_later(&e) {
                        // the counter's budget for the day is used up: tomorrow, not sooner
                        update_config(&d, |c| c.last_typos = now);
                    }
                }
            }
        }
        if config.uploads_anything() && now >= config.uploads_paused_until {
            donate_pending(&d);
        }
    });
}

/// Sends the daily report now (usage and, with its choice on, problems),
/// covering the time since the last one.
fn send_usage(app: &AppHandle, d: &Path, config: &Config, now: i64) -> bool {
    let (body, taken) = usage_report(app, d, config);
    match post(d, "usage", body) {
        Ok(()) => {
            crate::usage::sent(app, taken);
            crate::optin::report_sent(app);
            update_config(d, |c| {
                c.last_usage = now;
                c.shared = true;
            });
            true
        }
        Err(e) => {
            log::warn!("Your data: daily report not sent: {e:#}");
            false
        }
    }
}

/// A report sent early for a problem goes at most this often.
const PROBLEM_EVERY_S: i64 = 3600;

/// A problem a tester should not have to wait a day for (a screen that
/// wasn't recorded): with "Send error reports" on, the report goes now
/// instead of with the next daily one, at most once an hour. The report is
/// the same as the daily one, and the next daily report counts from here.
pub fn report_problem_now(app: &AppHandle) {
    if crate::test_mic::active() {
        log::info!("Test mode: a problem report would go now (not sent)");
        return;
    }
    if counter_url().is_none() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        // The problem's own log line is written by now.
        std::thread::sleep(std::time::Duration::from_secs(2));
        static SENDING: Mutex<()> = Mutex::new(());
        let _one = SENDING.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(d) = dir(&app) else { return };
        let config = read_config(&d);
        let now = chrono::Utc::now().timestamp();
        if config.install_id.is_empty()
            || !config.errors.unwrap_or(false)
            || now - config.last_usage < PROBLEM_EVERY_S
        {
            return;
        }
        if send_usage(&app, &d, &config, now) {
            log::info!("Your data: report sent now, for a problem");
        }
    });
}

/// The languages a paid task could be in: those of the user's own
/// recordings (most first, at most three), else the app's language.
fn task_languages(app: &AppHandle, dir: &Path) -> Vec<String> {
    let mut by: Vec<(String, f64)> = stats_in(dir)
        .seconds_by_language
        .into_iter()
        .filter(|(l, s)| l != "other" && *s >= 60.0)
        .collect();
    by.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut langs: Vec<String> = by.into_iter().take(3).map(|(l, _)| l).collect();
    if langs.is_empty() {
        let ui = crate::settings::get_settings(app).app_language;
        langs.push(normalize_language(Some(&ui)));
    }
    langs
}

/// "Delete what was shared": removes everything the counter holds under this
/// install's id, then starts over with a new id. `true`: the counter took it,
/// but some audio is still being deleted (it deletes within Workers KV's
/// daily limit and finishes over the next days on its own).
pub fn forget(app: &AppHandle) -> Result<bool> {
    let d = dir(app)?;
    let config = read_config(&d);
    let mut pending = false;
    if !config.install_id.is_empty() {
        let answer = post_json(&d, "forget", serde_json::json!({ "id": config.install_id }))?;
        pending = answer["pending"].as_u64().is_some_and(|n| n > 0);
        if pending {
            log::info!(
                "Your data: shared data is being deleted ({} audio files left)",
                answer["pending"]
            );
        }
    }
    update_config(&d, |c| {
        log_consent(Choice::Support, c.support, false, ChangedBy::UserForget);
        log_consent(Choice::Texts, c.texts, false, ChangedBy::UserForget);
        log_consent(
            Choice::DictationAudio,
            c.dictation_audio,
            false,
            ChangedBy::UserForget,
        );
        c.install_id = new_install_id();
        c.shared = false;
        c.last_report = 0;
        c.last_usage = 0;
        c.tasks_reported = false;
        // Otherwise the new id would upload everything again.
        c.support = false;
        c.texts = false;
        c.dictation_audio = false;
        c.uploads_paused_until = 0;
        // typo pairs sent before are gone too; "Share my typos" goes on with the new id
        c.typos_sent = 0;
    });
    // The counter deleted the uploads too.
    let _ = std::fs::remove_file(d.join(DONATED));
    // With a choice still on, the new id starts reporting again.
    sync_in_background(app.clone(), true);
    Ok(pending)
}

/// Test mode (`SOKKI_TEST_FORGET`): turns sharing on under a new id, without
/// uploading anything, presses "Delete what was shared" and logs whether
/// sharing is off afterwards. `SOKKI_TEST_FORGET=current` keeps the id and
/// what it already shared, so the counter has audio to delete.
pub fn test_forget(app: &AppHandle) {
    let Ok(d) = dir(app) else { return };
    let current = std::env::var("SOKKI_TEST_FORGET").is_ok_and(|v| v == "current");
    let id = match read_config(&d).install_id {
        old if current && !old.is_empty() => old,
        _ => new_install_id(),
    };
    update_config(&d, |c| {
        log_consent(Choice::Support, c.support, true, ChangedBy::TestMode);
        c.support = true;
        c.install_id = id.clone();
    });
    let result = forget(app).map_err(|e| format!("{e:#}"));
    let c = read_config(&d);
    log::info!(
        "Test mode: forget {result:?}; sharing {}; new id {}",
        if c.support { "on" } else { "off" },
        c.install_id != id
    );
}

/// The answer to the current buyer message: "interested" sends the random
/// id, the language and the matching hours (nothing else); "no" stays here.
pub fn answer_buyer(app: &AppHandle, answer: &str) -> Result<()> {
    let d = dir(app)?;
    let config = read_config(&d);
    let buyer = config.buyer.clone().context("no buyer message")?;
    if answer == "interested" {
        let id = if config.install_id.is_empty() {
            new_install_id()
        } else {
            config.install_id.clone()
        };
        post(
            &d,
            "interest",
            serde_json::json!({
                "id": id,
                "notice": buyer.id,
                "language": buyer.language,
                "hours": buyer.hours,
            }),
        )?;
        update_config(&d, |c| {
            c.install_id = id;
            c.shared = true;
        });
    }
    update_config(&d, |c| {
        if let Some(b) = c.buyer.as_mut() {
            b.answer = Some(answer.to_string());
        }
    });
    Ok(())
}

// ----- Proof of work -----

/// Leading zero bits the counter asks for; about a second of work, once per
/// install id. The counter (`counter/src/index.js`, `POW_BITS`) must agree.
const POW_BITS: u32 = 24;

fn leading_zero_bits(hash: &[u8]) -> u32 {
    let mut bits = 0;
    for b in hash {
        if *b == 0 {
            bits += 8;
        } else {
            return bits + b.leading_zeros();
        }
    }
    bits
}

/// The first nonce (hex) for which sha256("sokki:<id>:<nonce>") starts with
/// `bits` zero bits. Hashes the fixed prefix once and only the nonce per try.
fn proof_of_work(id: &str, bits: u32) -> String {
    use sha2::{Digest, Sha256};
    let prefix = Sha256::new_with_prefix(format!("sokki:{id}:").as_bytes());
    let mut buf = [0u8; 16];
    let mut nonce: u64 = 0;
    loop {
        let hex = hex_into(nonce, &mut buf);
        let mut h = prefix.clone();
        h.update(hex);
        if leading_zero_bits(&h.finalize()) >= bits {
            return String::from_utf8_lossy(hex).into_owned();
        }
        nonce += 1;
    }
}

/// `n` in lower-case hex without leading zeros, as `format!("{n:x}")`.
fn hex_into(mut n: u64, buf: &mut [u8; 16]) -> &[u8] {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = DIGITS[(n & 0xf) as usize];
        n >>= 4;
        if n == 0 {
            return &buf[i..];
        }
    }
}

/// One proof of work at a time: syncs running side by side wait for it
/// instead of each working it out.
static POW_LOCK: Mutex<()> = Mutex::new(());

/// The proof of work for `id`, worked out once and kept in the config.
fn pow_for(dir: &Path, id: &str) -> String {
    let _g = POW_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let c = read_config(dir);
    if c.pow_id == id && !c.pow.is_empty() {
        return c.pow;
    }
    let started = std::time::Instant::now();
    let pow = proof_of_work(id, POW_BITS);
    log::info!(
        "Your data: proof of work for a new id took {:.1} s",
        started.elapsed().as_secs_f64()
    );
    update_config(dir, |c| {
        c.pow = pow.clone();
        c.pow_id = id.to_string();
    });
    pow
}

// ----- "Share all my recordings": uploading the user's own recordings -----

/// Which recordings were uploaded ("sent") or can't be read
/// ("kept:unreadable"). Older versions also kept some back for a name or a
/// number ("kept:name", …); those go out now.
const DONATED: &str = "donated.jsonl";

/// One upload at a time.
static DONATING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn read_donated(dir: &Path) -> std::collections::HashMap<String, String> {
    std::fs::read_to_string(dir.join(DONATED))
        .map(|t| {
            t.lines()
                .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                .filter_map(|v| {
                    Some((
                        v["file"].as_str()?.to_string(),
                        v["status"].as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn mark_donated(dir: &Path, file: &str, status: &str) {
    let line = serde_json::json!({ "file": file, "status": status }).to_string();
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(DONATED))
        .and_then(|mut f| writeln!(f, "{line}"));
}

/// A kept recording as FLAC (lossless, about half the size of WAV).
/// One upload to the counter's `/donate`: the clip's text, and its audio
/// only with "Share all my recordings" (`audio` is `None` for "Share my
/// texts").
fn upload_body(
    install_id: &str,
    stem: &str,
    language: &str,
    clip: &Clip,
    audio: Option<&[u8]>,
) -> serde_json::Value {
    use base64::Engine;
    let mut body = serde_json::json!({
        "id": install_id,
        "clip": stem,
        "language": language,
        "source": clip.source,
        "seconds": clip.seconds,
        "text": clip.text,
    });
    if let Some(audio) = audio {
        body["audio"] = base64::engine::general_purpose::STANDARD
            .encode(audio)
            .into();
    }
    body
}

/// What goes up for one kept recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Upload {
    /// Its text only ("Share my texts").
    Text,
    /// Text and lossless audio ("Share all my recordings", no longer offered).
    Flac,
    /// Text and Opus audio ("Also the sound of my dictations").
    Opus,
}

impl Config {
    /// Something is set to go up.
    fn uploads_anything(&self) -> bool {
        self.support || self.texts || self.dictation_audio
    }

    /// What goes up for a recording from `source` ("dictation", "meeting").
    fn upload_for(&self, source: &str) -> Option<Upload> {
        if self.support {
            Some(Upload::Flac)
        } else if self.dictation_audio && source == "dictation" {
            Some(Upload::Opus)
        } else if self.texts {
            Some(Upload::Text)
        } else {
            None
        }
    }
}

fn audio_bytes(wav: &Path, kind: Upload) -> Result<Vec<u8>> {
    match kind {
        Upload::Opus => {
            let samples = crate::audio_toolkit::read_wav_samples(wav)?;
            crate::audio_toolkit::audio::encode_ogg_opus(
                &samples,
                crate::audio_toolkit::audio::SPEECH_BITRATE,
            )
        }
        _ => flac_bytes(wav),
    }
}

fn flac_bytes(wav: &Path) -> Result<Vec<u8>> {
    let mut reader = hound::WavReader::open(wav)?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let scale = (1_i64 << (spec.bits_per_sample.max(1) - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|v| v as f32 / scale))
                .collect::<Result<_, _>>()?
        }
    };
    // Mono: the clips are, but be safe.
    let mono: Vec<f32> = samples
        .chunks(channels)
        .map(|c| c.iter().sum::<f32>() / c.len() as f32)
        .collect();
    let path = std::env::temp_dir().join(format!(
        "sokki-donate-{}-{:04x}.flac",
        std::process::id(),
        rand_u16()
    ));
    let mut w = crate::meeting::flac::FlacWriter::create(&path, spec.sample_rate)?;
    w.write_interleaved(&mono, 1)?;
    w.finish()?;
    let bytes = std::fs::read(&path);
    let _ = std::fs::remove_file(&path);
    Ok(bytes?)
}

/// Uploads the recordings not sent yet, one after another, while "Share
/// all my recordings" stays on.
fn donate_pending(dir: &Path) {
    use std::sync::atomic::Ordering;
    if DONATING.swap(true, Ordering::SeqCst) {
        return;
    }
    // Recordings the old name and number check kept back go out now too;
    // only unreadable ones are skipped.
    let done = read_donated(dir);
    let mut sent = 0;
    for clip in read_clips(dir) {
        if done
            .get(&clip.file)
            .is_some_and(|s| s == "sent" || s == "kept:unreadable")
        {
            continue;
        }
        let config = read_config(dir);
        if !config.uploads_anything() || config.install_id.is_empty() {
            break;
        }
        let language = normalize_language(clip.language.as_deref());
        // "Share my texts" alone sends the text, never the audio; the sound
        // of dictations only dictations' audio, as Opus.
        let audio = match config.upload_for(&clip.source) {
            None => continue,
            Some(Upload::Text) => None,
            Some(kind) => match audio_bytes(&dir.join(&clip.file), kind) {
                Ok(a) => Some(a),
                Err(e) => {
                    log::warn!("Your data: {} not readable: {e:#}", clip.file);
                    mark_donated(dir, &clip.file, "kept:unreadable");
                    continue;
                }
            },
        };
        let stem = clip
            .file
            .trim_start_matches("clips/")
            .trim_end_matches(".wav")
            .to_string();
        let body = upload_body(
            &config.install_id,
            &stem,
            &language,
            &clip,
            audio.as_deref(),
        );
        match post(dir, "donate", body) {
            Ok(()) => {
                mark_donated(dir, &clip.file, "sent");
                sent += 1;
            }
            Err(e) if is_try_later(&e) => {
                let until = next_upload_day(chrono::Utc::now().timestamp(), &config.install_id);
                update_config(dir, |c| c.uploads_paused_until = until);
                log::info!(
                    "Your data: Sokki's uploads for today are used up; the rest goes after {}",
                    chrono::DateTime::from_timestamp(until, 0)
                        .map(|t| t.to_rfc3339())
                        .unwrap_or_default()
                );
                break;
            }
            Err(e) => {
                // Offline, rate limited or the store is full: try again at
                // the next sync.
                log::warn!("Your data: upload stopped: {e:#}");
                break;
            }
        }
        // Stays under the counter's limit of uploads per minute.
        std::thread::sleep(std::time::Duration::from_millis(600));
    }
    if sent > 0 {
        update_config(dir, |c| c.shared = true);
    }
    if sent > 0 {
        log::info!(
            "Your data: uploaded {sent} recordings ({})",
            match read_config(dir) {
                c if c.support => "with audio",
                c if c.dictation_audio => "dictations with Opus audio",
                _ => "text only",
            }
        );
    }
    DONATING.store(false, Ordering::SeqCst);
}

// ----- The daily report ("Help improve") -----

/// The computer's model, chip, memory and OS version (`crate::machine`).
/// Never its name or serial number.
fn device() -> serde_json::Value {
    crate::machine::device()
}

/// Warnings and errors from the app's log since `since` (unix seconds), at
/// most 30, cut short. Quoted words and the home folder are blanked, so no
/// names, file names or transcript words go out with them. Reads the rotated
/// log files too: on a busy day the log rotates every hour or two, and a
/// problem from the morning was missing from the evening's report.
fn problems(app: &AppHandle, since: i64) -> Vec<String> {
    let Ok(log_dir) = crate::portable::app_log_dir(app) else {
        return vec![];
    };
    let since_time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(since.max(0) as u64);
    // Rotated files are named by their start (sokki_<date>_<time>.log), so
    // their names sort by time; sokki.log is the newest.
    let mut rotated: Vec<PathBuf> = std::fs::read_dir(&log_dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("sokki_") && n.ends_with(".log"))
                })
                .filter(|p| {
                    std::fs::metadata(p)
                        .and_then(|m| m.modified())
                        .is_ok_and(|t| t >= since_time)
                })
                .collect()
        })
        .unwrap_or_default();
    rotated.sort();
    rotated.push(log_dir.join("sokki.log"));
    let text: String = rotated
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect::<Vec<_>>()
        .join("\n");
    let since = chrono::DateTime::from_timestamp(since, 0)
        // The log's times are UTC.
        .map(|t| t.format("[%Y-%m-%d][%H:%M:%S]").to_string())
        .unwrap_or_default();
    problems_in(&text, &since, &crate::utils::home_string())
}

/// The problem lines of `text` from `since` on: the same line repeated
/// (numbers aside) is sent once, with how often it came, so one noisy
/// warning can't push every other problem out of the 30.
fn problems_in(text: &str, since: &str, home: &str) -> Vec<String> {
    let shape = |l: &str| -> String { l.chars().filter(|c| !c.is_ascii_digit()).collect() };
    let mut order: Vec<String> = Vec::new();
    let mut seen: std::collections::HashMap<String, (String, usize)> =
        std::collections::HashMap::new();
    for l in text
        .lines()
        .filter(|l| l.contains("][WARN] ") || l.contains("][ERROR] "))
        .filter(|l| l.get(..22).is_some_and(|stamp| stamp >= since))
    {
        let line = scrub(l.get(22..).unwrap_or(l), home);
        let key = shape(&line);
        match seen.get_mut(&key) {
            Some((last, n)) => {
                *last = line;
                *n += 1;
                // The newest comes last.
                order.retain(|k| k != &key);
                order.push(key);
            }
            None => {
                seen.insert(key.clone(), (line, 1));
                order.push(key);
            }
        }
    }
    let skip = order.len().saturating_sub(30);
    order
        .into_iter()
        .skip(skip)
        .filter_map(|k| seen.remove(&k))
        .map(|(line, n)| {
            if n > 1 {
                let mut short: String = line.chars().take(228).collect();
                short.push_str(&format!(" (×{n})"));
                short
            } else {
                line
            }
        })
        .collect()
}

fn scrub(line: &str, home: &str) -> String {
    let mut s = if home.len() > 1 {
        line.replace(home, "~")
    } else {
        line.to_string()
    };
    // Not single quotes: they are apostrophes too ("couldn't").
    for q in ['"', '„', '“', '«'] {
        let close = match q {
            '„' => '“',
            '“' => '”',
            '«' => '»',
            c => c,
        };
        let mut out = String::with_capacity(s.len());
        let mut inside = false;
        for ch in s.chars() {
            if !inside && ch == q {
                inside = true;
                out.push_str("\"…\"");
            } else if inside && ch == close {
                inside = false;
            } else if !inside {
                out.push(ch);
            }
        }
        s = out;
    }
    s.chars().take(240).collect()
}

/// What happened since the last report: dictations and meetings, as counts
/// and lengths only.
fn activity(app: &AppHandle, dir: &Path, since: i64) -> serde_json::Value {
    let mut dictations = 0u32;
    let mut dictation_seconds = 0.0;
    let mut own_meeting_seconds = 0.0;
    let mut by_language: BTreeMap<String, f64> = BTreeMap::new();
    for c in read_clips(dir).iter().filter(|c| c.created >= since) {
        if c.source == "dictation" {
            dictations += 1;
            dictation_seconds += c.seconds;
        } else {
            own_meeting_seconds += c.seconds;
        }
        *by_language
            .entry(normalize_language(c.language.as_deref()))
            .or_default() += c.seconds;
    }
    serde_json::json!({
        "dictations": dictations,
        "dictation_seconds": dictation_seconds.round(),
        "own_meeting_seconds": own_meeting_seconds.round(),
        "seconds_by_language": by_language,
        "meetings": meetings_since(app, since),
    })
}

#[cfg(meetings)]
fn meetings_since(app: &AppHandle, since: i64) -> serde_json::Value {
    use crate::meeting::store::{MeetingStatus, MeetingStore};
    use tauri::Manager;
    let Some(store) = app.try_state::<std::sync::Arc<MeetingStore>>() else {
        return serde_json::json!([]);
    };
    let mut meetings: Vec<_> = store
        .list()
        .into_iter()
        .filter(|m| {
            chrono::DateTime::parse_from_rfc3339(&m.started_at)
                .map(|t| t.timestamp() >= since)
                .unwrap_or(false)
        })
        .map(|m| {
            serde_json::json!({
                "minutes": (m.duration_s / 60.0).round(),
                "speakers": m.speakers.len(),
                "online": m.online,
                "app": m.source_app,
                "status": match m.status {
                    MeetingStatus::Recording => "recording",
                    MeetingStatus::Processing { .. } => "processing",
                    MeetingStatus::Done => "done",
                    MeetingStatus::Failed { .. } => "failed",
                },
                "warnings": m.warnings.len(),
                "started": m.started_at.get(..10),
            })
        })
        .collect();
    // The first report covers all past meetings; the newest are enough to
    // keep it small (the counter takes up to 32 KB). The list is newest first.
    meetings.truncate(MAX_REPORTED_MEETINGS);
    serde_json::Value::Array(meetings)
}

/// At most this many meetings per daily report (newest kept).
#[cfg(meetings)]
const MAX_REPORTED_MEETINGS: usize = 150;

#[cfg(not(meetings))]
fn meetings_since(_app: &AppHandle, _since: i64) -> serde_json::Value {
    serde_json::json!([])
}

fn usage_report(
    app: &AppHandle,
    dir: &Path,
    config: &Config,
) -> (serde_json::Value, crate::usage::Taken) {
    // The first report after turning a choice on covers everything that
    // happened before; later ones only the time since the last. Each part
    // only with its own choice on.
    let since = config.last_usage.max(0);
    let usage_on = config.improve;
    let errors_on = config.errors.unwrap_or(false);
    let settings = crate::settings::get_settings(app);
    let (usage, taken) = crate::usage::report(app, usage_on, errors_on);
    let mut report = serde_json::json!({
        "id": config.install_id,
        "app": {
            // The app's own version (0.2.0), not the crate's (0.10.1, from upstream).
            "version": app.package_info().version.to_string(),
            "model": settings.selected_model,
            "language": settings.selected_language,
            "ui_language": settings.app_language,
        },
        "device": device(),
        "consent": { "usage": usage_on, "errors": errors_on },
        "since": since,
        "usage": usage,
    });
    if usage_on {
        let s = stats_in(dir);
        report["data"] = serde_json::json!({
            "clips": s.clips,
            "seconds_by_language": s.seconds_by_language,
            "seconds_by_source": s.seconds_by_source,
        });
        report["activity"] = activity(app, dir, since);
    }
    if errors_on {
        report["problems"] = serde_json::json!(problems(app, since));
    }
    if let Some(how) = crate::optin::how_turned_on(app) {
        // Which ask (or Settings) turned it on: only in reports the user
        // agreed to; a "No" never leaves the Mac.
        report["optin"] = how;
    }
    (report, taken)
}

/// One report of a single error or crash, sent because the user pressed
/// "Send" on it; for people with "Send error reports" off. A fresh random
/// id each time, so reports can't be put together; nothing is kept.
pub fn send_one_report(app: &AppHandle, what: serde_json::Value) {
    if counter_url().is_none() {
        log::info!("Your data: no counter in this build; error report not sent");
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let settings = crate::settings::get_settings(&app);
        let since = chrono::Utc::now().timestamp() - 1800;
        let id = new_install_id();
        let pow = proof_of_work(&id, POW_BITS);
        let body = serde_json::json!({
            "id": id,
            "pow": pow,
            "kind": "error_report",
            "app": {
                "version": app.package_info().version.to_string(),
                "model": settings.selected_model,
                "language": settings.selected_language,
            },
            "device": device(),
            "error": what,
            "problems": problems(&app, since),
        });
        match post_raw("usage", body) {
            Ok(()) => log::info!("Your data: one error report sent, as the user asked"),
            Err(e) => log::warn!("Your data: error report not sent: {e:#}"),
        }
    });
}

/// Sends `body` as it is (it carries its own proof of work).
fn post_raw(path: &str, body: serde_json::Value) -> Result<()> {
    let url = counter_url().context("no counter service in this build")?;
    agent()
        .post(&format!("{}/{path}", url.trim_end_matches('/')))
        .send_json(body)
        .with_context(|| format!("counter /{path}"))?;
    Ok(())
}

/// The log's warnings and errors since `since` (unix seconds), scrubbed as
/// for "Send error reports": for a feedback the person sends.
pub fn problem_lines(app: &AppHandle, since: i64) -> Vec<String> {
    problems(app, since)
}

/// Sends a feedback (`crate::feedback`) to the counter under a fresh random
/// id with its proof of work, so it can't be put together with anything
/// else the install sent. Returns the counter's answer (`{"ok", "ref"}`).
pub fn send_feedback(mut body: serde_json::Value) -> Result<serde_json::Value> {
    let url = counter_url().context("no counter service in this build")?;
    let id = new_install_id();
    body["pow"] = serde_json::Value::String(proof_of_work(&id, POW_BITS));
    body["id"] = serde_json::Value::String(id);
    let mut res = agent()
        .post(&format!("{}/feedback", url.trim_end_matches('/')))
        .send_json(body)
        .context("counter /feedback")?;
    Ok(res
        .body_mut()
        .read_json::<serde_json::Value>()
        .unwrap_or(serde_json::Value::Null))
}

/// Blanks quoted words and the home folder of a line that goes out.
pub fn scrub_line(line: &str) -> String {
    scrub(line, &crate::utils::home_string())
}

// ----- Messages from Sokki -----

/// The total over all counted installs, with Sokki's current message;
/// `None` without a counter or offline.
pub fn community_total() -> Option<CommunityTotal> {
    let url = counter_url()?;
    let mut resp = agent()
        .get(&format!("{}/total", url.trim_end_matches('/')))
        .call()
        .ok()?;
    resp.body_mut().read_json().ok()
}

/// A buyer message is JSON: `{"language": "de", "text": "…"}`.
#[derive(Deserialize)]
struct BuyerNotice {
    language: String,
    #[serde(default)]
    text: Option<String>,
}

/// German and English of one text; other languages read English.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Localized {
    #[serde(default)]
    pub de: Option<String>,
    pub en: String,
}

impl Localized {
    fn pick(&self, german: bool) -> String {
        match (&self.de, german) {
            (Some(de), true) if !de.trim().is_empty() => de.clone(),
            _ => self.en.clone(),
        }
    }
}

/// What the message's main button does: open a page, or install the update.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MessageAction {
    pub label: Localized,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub update: bool,
    /// Download this catalog model (its id) and use it.
    #[serde(default)]
    pub model: Option<String>,
}

/// An important message from Sokki, as the counter serves it in `notice`:
/// `{"kind": "message", "title": {"de", "en"}, "text": {"de", "en"},
/// "action": {"label": {…}, "url": "…" | "update": true}, "until":
/// "2026-12-31"}`. Robin (2026-11-23): only important messages, as a window
/// the user answers; plain-text notices are no longer shown.
#[derive(Debug, Clone, Deserialize)]
struct MessageJson {
    kind: String,
    title: Localized,
    text: Localized,
    #[serde(default)]
    action: Option<MessageAction>,
    #[serde(default)]
    until: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct StoredMessage {
    id: i64,
    title: Localized,
    text: Localized,
    #[serde(default)]
    action: Option<MessageAction>,
    /// Last day it may show, "YYYY-MM-DD" (local); none: no end.
    #[serde(default)]
    until: Option<String>,
    /// After "Later": not before this (unix seconds).
    #[serde(default)]
    later_until: i64,
    /// Answered with its action or "OK": never again.
    #[serde(default)]
    done: bool,
}

/// The message window's content, in the app's language.
#[derive(Debug, Clone, Serialize, specta::Type, PartialEq)]
pub struct MessageView {
    pub id: i64,
    pub title: String,
    pub text: String,
    /// The main button; none: just "OK".
    pub action_label: Option<String>,
    pub action_url: Option<String>,
    pub action_update: bool,
    /// The catalog model to download and use.
    pub action_model: Option<String>,
}

/// "Later" brings the message back after a day.
const MESSAGE_LATER_S: i64 = 24 * 3600;

/// The message to show now, if any: not answered, not put off, not past
/// its last day (`today` is the local date, "YYYY-MM-DD").
fn due_message(m: &StoredMessage, now: i64, today: &str, german: bool) -> Option<MessageView> {
    if m.done || m.later_until > now {
        return None;
    }
    if let Some(until) = m.until.as_deref() {
        // ISO dates compare as text.
        if today > until {
            return None;
        }
    }
    Some(MessageView {
        id: m.id,
        title: m.title.pick(german),
        text: m.text.pick(german),
        action_label: m.action.as_ref().map(|a| a.label.pick(german)),
        action_url: m.action.as_ref().and_then(|a| a.url.clone()),
        action_update: m.action.as_ref().is_some_and(|a| a.update),
        action_model: m.action.as_ref().and_then(|a| a.model.clone()),
    })
}

fn german(app: &AppHandle) -> bool {
    crate::settings::get_settings(app)
        .app_language
        .starts_with("de")
}

/// The important message to show in the window now, if any.
pub fn pending_message(app: &AppHandle) -> Result<Option<MessageView>> {
    let config = read_config(&dir(app)?);
    let now = chrono::Local::now();
    let today = now.format("%Y-%m-%d").to_string();
    let german = german(app);
    // Sokki's own message waits until the counter's is answered.
    let due = [config.message.as_ref(), config.model_offer.as_ref()]
        .into_iter()
        .flatten()
        .find_map(|m| due_message(m, now.timestamp(), &today, german));
    Ok(due)
}

/// Puts up a message Sokki makes itself, once per `id`: one answered or
/// already up is left as it is.
pub fn offer_message(
    app: &AppHandle,
    id: i64,
    title: Localized,
    text: Localized,
    action: MessageAction,
) -> Result<bool> {
    let d = dir(app)?;
    if read_config(&d)
        .model_offer
        .as_ref()
        .is_some_and(|m| m.id == id)
    {
        return Ok(false);
    }
    update_config(&d, |c| {
        c.model_offer = Some(StoredMessage {
            id,
            title,
            text,
            action: Some(action),
            until: None,
            later_until: 0,
            done: false,
        })
    });
    use tauri::Emitter;
    let _ = app.emit("sokki-message", ());
    Ok(true)
}

/// "later" puts the message off for a day; "done" ends it for good.
pub fn answer_message(app: &AppHandle, id: i64, answer: &str) -> Result<()> {
    let d = dir(app)?;
    let now = chrono::Local::now().timestamp();
    update_config(&d, |c| {
        for m in [c.message.as_mut(), c.model_offer.as_mut()]
            .into_iter()
            .flatten()
            .filter(|m| m.id == id)
        {
            match answer {
                "later" => m.later_until = now + MESSAGE_LATER_S,
                _ => m.done = true,
            }
        }
    });
    Ok(())
}

/// Looks for a new message from Sokki a minute after start and then every
/// few hours (a plain download; nothing is sent). A buyer message is matched
/// against the hours kept here and shown only if enough fits; other
/// messages are shown as they are.
pub fn start_notice_watch(app: AppHandle) {
    if counter_url().is_none() {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(60));
        if let Ok(d) = dir(&app) {
            relabel_other(&d);
        }
        // Sends what is due (and, after an update from the old choices,
        // takes this install out of the count).
        sync_in_background(app.clone(), false);
        loop {
            check_notice(&app);
            std::thread::sleep(std::time::Duration::from_secs(NOTICE_EVERY_S));
        }
    });
}

fn language_name(code: &str, german: bool) -> String {
    let (de, en) = match code {
        "de" => ("Deutsch", "German"),
        "en" => ("Englisch", "English"),
        "fr" => ("Französisch", "French"),
        "es" => ("Spanisch", "Spanish"),
        "it" => ("Italienisch", "Italian"),
        "nl" => ("Niederländisch", "Dutch"),
        _ => return code.to_uppercase(),
    };
    (if german { de } else { en }).to_string()
}

/// The notification's title and text, as on the "Your data" page.
fn buyer_message(language: &str, hours: u32, german: bool) -> (String, String) {
    let name = language_name(language, german);
    match (german, hours == 1) {
        (true, one) => (
            format!("Jemand möchte Daten auf {name}"),
            format!(
                "{hours} {} deiner Aufnahmen {}. Du bekämst einen Anteil am Gewinn.",
                if one { "Stunde" } else { "Stunden" },
                if one { "passt" } else { "passen" },
            ),
        ),
        (false, one) => (
            format!("Someone wants {name} data"),
            format!(
                "{hours} {} of your recordings {}. You'd get a share of the profit.",
                if one { "hour" } else { "hours" },
                if one { "fits" } else { "fit" },
            ),
        ),
    }
}

fn check_notice(app: &AppHandle) {
    let Ok(d) = dir(app) else { return };
    let Some(total) = community_total() else {
        return;
    };
    let Some(text) = total.notice.filter(|t| !t.trim().is_empty()) else {
        return;
    };
    let config = read_config(&d);
    if total.notice_id <= config.last_notice {
        return;
    }
    update_config(&d, |c| c.last_notice = total.notice_id);
    if let Ok(m) = serde_json::from_str::<MessageJson>(&text) {
        if m.kind == "message" {
            update_config(&d, |c| {
                c.message = Some(StoredMessage {
                    id: total.notice_id,
                    title: m.title,
                    text: m.text,
                    action: m.action,
                    until: m.until,
                    later_until: 0,
                    done: false,
                })
            });
            log::info!("Your data: new message from Sokki, shown in the window");
            use tauri::Emitter;
            let _ = app.emit("sokki-message", total.notice_id);
        }
        return;
    }
    let german = german(app);
    let (title, body) = match serde_json::from_str::<BuyerNotice>(&text) {
        Ok(notice) => {
            if !BUYERS_OFFERED || config.support || !config.buyers {
                return;
            }
            let lang = normalize_language(Some(&notice.language));
            let seconds = stats_in(&d)
                .seconds_by_language
                .get(&lang)
                .copied()
                .unwrap_or(0.0);
            let hours = (seconds / 3600.0).floor();
            if hours < MIN_BUYER_HOURS {
                log::info!("Your data: a buyer message didn't match this Mac's data");
                return;
            }
            let hours = hours as u32;
            update_config(&d, |c| {
                c.buyer = Some(BuyerRequest {
                    id: total.notice_id,
                    language: lang.clone(),
                    hours,
                    text: notice.text.clone(),
                    answer: None,
                })
            });
            buyer_message(&lang, hours, german)
        }
        // Plain text (old messages, e.g. 0.2.2's) is no longer shown.
        Err(_) => {
            log::info!("Your data: a plain-text message from Sokki, not shown");
            return;
        }
    };
    log::info!("Your data: new message from Sokki");
    #[cfg(meetings)]
    crate::meeting::detect::notify(&title, &body);
    #[cfg(not(meetings))]
    let _ = (title, body);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(json: &str) -> StoredMessage {
        let m: MessageJson = serde_json::from_str(json).unwrap();
        StoredMessage {
            id: 7,
            title: m.title,
            text: m.text,
            action: m.action,
            until: m.until,
            later_until: 0,
            done: false,
        }
    }

    #[test]
    fn a_message_shows_until_answered_put_off_or_past_its_day() {
        let mut m = message(
            r#"{"kind":"message","title":{"de":"Bitte aktualisiere Sokki.","en":"Please update Sokki."},
                "text":{"en":"Long meetings could get lost."},
                "action":{"label":{"de":"Jetzt aktualisieren","en":"Update now"},"update":true},
                "until":"2026-12-31"}"#,
        );
        let v = due_message(&m, 1000, "2026-11-23", true).unwrap();
        assert_eq!(v.title, "Bitte aktualisiere Sokki.");
        // No German text: English.
        assert_eq!(v.text, "Long meetings could get lost.");
        assert_eq!(v.action_label.as_deref(), Some("Jetzt aktualisieren"));
        assert!(v.action_update);
        assert_eq!(
            due_message(&m, 1000, "2026-11-23", false).unwrap().title,
            "Please update Sokki."
        );
        // The last day still shows; the day after doesn't.
        assert!(due_message(&m, 1000, "2026-12-31", true).is_some());
        assert!(due_message(&m, 1000, "2027-01-01", true).is_none());
        m.later_until = 2000;
        assert!(due_message(&m, 1999, "2026-11-23", true).is_none());
        assert!(due_message(&m, 2000, "2026-11-23", true).is_some());
        m.done = true;
        assert!(due_message(&m, 5000, "2026-11-23", true).is_none());
    }

    #[test]
    fn plain_text_and_buyer_notices_are_not_messages() {
        assert!(serde_json::from_str::<MessageJson>("Run the command once more").is_err());
        assert!(
            serde_json::from_str::<MessageJson>(r#"{"language":"de","text":"500 hours"}"#).is_err()
        );
    }

    #[test]
    fn meeting_clips_go_by_the_setting_and_dictations_stay() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("clips")).unwrap();
        let day = 24 * 3600;
        let now = 100 * day;
        for (name, src, created) in [
            ("dictation-old", "dictation", now - 90 * day),
            ("meeting-old", "meeting", now - 31 * day),
            ("meeting-new", "meeting", now - 2 * day),
        ] {
            let file = format!("clips/{name}.wav");
            std::fs::write(d.path().join(&file), b"x").unwrap();
            append(
                d.path(),
                &Clip {
                    file,
                    text: "made-up words".into(),
                    language: Some("en".into()),
                    seconds: 2.0,
                    source: src.into(),
                    created,
                },
            )
            .unwrap();
        }
        let names =
            |d: &Path| -> Vec<String> { read_clips(d).into_iter().map(|c| c.file).collect() };
        assert_eq!(prune_meeting_clips(d.path(), MeetingClips::Keep, now), 0);
        assert_eq!(prune_meeting_clips(d.path(), MeetingClips::Days30, now), 1);
        assert_eq!(
            names(d.path()),
            ["clips/dictation-old.wav", "clips/meeting-new.wav"]
        );
        assert!(!d.path().join("clips/meeting-old.wav").exists());
        assert_eq!(prune_meeting_clips(d.path(), MeetingClips::None, now), 1);
        assert_eq!(names(d.path()), ["clips/dictation-old.wav"]);
        assert!(d.path().join("clips/dictation-old.wav").exists());
        assert!(!d.path().join("clips/meeting-new.wav").exists());
    }

    #[test]
    fn stats_sum_seconds_per_language_and_source() {
        let d = tempfile::tempdir().unwrap();
        for (lang, src, secs) in [
            (Some("de"), "dictation", 4.0),
            (Some("de-DE"), "meeting", 6.0),
            (Some("en"), "meeting", 2.5),
            (None, "dictation", 1.5),
        ] {
            append(
                d.path(),
                &Clip {
                    file: "clips/x.wav".into(),
                    text: "hallo".into(),
                    language: Some(normalize_language(lang)),
                    seconds: secs,
                    source: src.into(),
                    created: 0,
                },
            )
            .unwrap();
        }
        let s = stats_in(d.path());
        assert_eq!(s.clips, 4);
        assert_eq!(s.total_seconds, 14.0);
        assert_eq!(s.seconds_by_language["de"], 10.0);
        assert_eq!(s.seconds_by_language["en"], 2.5);
        assert_eq!(s.seconds_by_language["other"], 1.5);
        assert_eq!(s.seconds_by_source["meeting"], 8.5);
        assert!(!s.improve && !s.support);
    }

    /// "Share all my recordings" stays on through anything but the user's
    /// own switch (2026-12-03: a colleague's switch went off after updates).
    /// A warning repeated a hundred times goes once, with its count, and
    /// the screen line before it isn't pushed out of the 30 (7.12.2026: a
    /// tester's report held 30 copies of one microphone warning).
    #[test]
    fn repeated_problems_go_once_with_their_count() {
        let mut log = String::from("[2026-12-07][08:00:00][a][WARN] too early\n");
        log.push_str(
            "[2026-12-07][09:00:00][sokki_app_lib::video][WARN] Screen video: not recorded for meeting m-1 (not_allowed): no\n",
        );
        for i in 0..100 {
            log.push_str(&format!(
                "[2026-12-07][10:{:02}:00][rec][WARN] recorder failed after {i}.0 s\n",
                i % 60
            ));
        }
        log.push_str("[2026-12-07][11:00:00][x][INFO] not a problem\n");
        let out = problems_in(&log, "[2026-12-07][08:30:00]", "/Users/someone");
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(out[0].contains("Screen video: not recorded"));
        assert!(out[1].ends_with("(×100)"), "{}", out[1]);
        assert!(out[1].contains("after 99.0 s"), "the newest copy is kept");
    }

    #[test]
    fn a_choice_stays_until_the_user_changes_it() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join(CONFIG),
            r#"{"improve": true, "support": true, "buyers": false, "install_id": "ab"}"#,
        )
        .unwrap();
        // The user turns another switch on: the others stay as they were.
        set_choice_in(d.path(), Choice::Buyers, true).unwrap();
        let c = read_config(d.path());
        assert!(c.improve && c.support && c.buyers);
        set_choice_in(d.path(), Choice::Improve, false).unwrap();
        let c = read_config(d.path());
        assert!(!c.improve && c.support && c.buyers);
        assert_eq!(c.install_id, "ab");
    }

    /// "Share my texts" (2026-12-04): its own switch, and its uploads carry
    /// the text but never audio.
    #[test]
    fn texts_switch_sends_text_never_audio() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join(CONFIG),
            r#"{"improve": true, "install_id": "ab"}"#,
        )
        .unwrap();
        set_choice_in(d.path(), Choice::Texts, true).unwrap();
        let c = read_config(d.path());
        assert!(c.texts && c.improve && !c.support);
        let clip: Clip = serde_json::from_value(serde_json::json!({
            "file": "clips/dictation-x.wav",
            "source": "dictation",
            "seconds": 4.0,
            "text": "Ein erfundener Satz.",
            "language": "de",
            "created": 0,
        }))
        .unwrap();
        let text_only = upload_body("ab", "dictation-x", "de", &clip, None);
        assert_eq!(text_only["text"], "Ein erfundener Satz.");
        assert!(text_only.get("audio").is_none());
        let with_audio = upload_body("ab", "dictation-x", "de", &clip, Some(b"fLaC...."));
        assert!(with_audio.get("audio").is_some());
    }

    /// "Also the sound of my dictations": dictations go up with Opus audio,
    /// meetings never with audio (only their text, and only with "Share my
    /// texts"); "Share all my recordings" keeps sending FLAC.
    #[test]
    fn dictation_audio_sends_dictations_as_opus_never_meetings() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(CONFIG), r#"{"install_id": "ab"}"#).unwrap();
        set_choice_in(d.path(), Choice::DictationAudio, true).unwrap();
        let c = read_config(d.path());
        assert!(c.dictation_audio && c.uploads_anything() && !c.texts && !c.support);
        assert_eq!(c.upload_for("dictation"), Some(Upload::Opus));
        assert_eq!(c.upload_for("meeting"), None);
        set_choice_in(d.path(), Choice::Texts, true).unwrap();
        let c = read_config(d.path());
        assert_eq!(c.upload_for("dictation"), Some(Upload::Opus));
        assert_eq!(c.upload_for("meeting"), Some(Upload::Text));
        let all = Config {
            support: true,
            dictation_audio: true,
            ..Default::default()
        };
        assert_eq!(all.upload_for("meeting"), Some(Upload::Flac));
        // Two made-up seconds of noisy sound (a pure tone would suit FLAC
        // too well), as a kept clip, come out as Ogg Opus, much smaller.
        let wav = d.path().join("dictation-x.wav");
        let mut seed = 12345u32;
        let tone: Vec<f32> = (0..32_000)
            .map(|i| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let noise = (seed >> 16) as f32 / 65_536.0 - 0.5;
                0.2 * (i as f32 * 0.07).sin() + 0.2 * noise
            })
            .collect();
        crate::audio_toolkit::save_wav_file(&wav, &tone).unwrap();
        let bytes = audio_bytes(&wav, Upload::Opus).unwrap();
        assert_eq!(&bytes[..4], b"OggS");
        assert!(bytes.len() < flac_bytes(&wav).unwrap().len() / 2);
        // the setup's ladder key reaches the frontend as "dictation_audio"
        assert_eq!(
            serde_json::to_string(&Choice::DictationAudio).unwrap(),
            "\"dictation_audio\""
        );
    }

    /// "Help improve Sokki" split in two (2026-12-03): whoever had it on
    /// keeps both, nobody else gets anything turned on, and after that
    /// each switch saves only itself.
    #[test]
    fn help_improve_becomes_two_switches() {
        let on = tempfile::tempdir().unwrap();
        std::fs::write(
            on.path().join(CONFIG),
            r#"{"improve": true, "install_id": "ab"}"#,
        )
        .unwrap();
        let c = read_config(on.path());
        assert!(c.improve && c.errors == Some(true));
        // Turning usage off leaves error reports on.
        set_choice_in(on.path(), Choice::Improve, false).unwrap();
        let c = read_config(on.path());
        assert!(!c.improve && c.errors == Some(true));

        let off = tempfile::tempdir().unwrap();
        std::fs::write(
            off.path().join(CONFIG),
            r#"{"improve": false, "support": true}"#,
        )
        .unwrap();
        let c = read_config(off.path());
        assert!(!c.improve && c.errors == Some(false) && c.support);
        // Turning error reports on leaves usage off.
        assert!(!set_choice_in(off.path(), Choice::Errors, true).unwrap());
        let c = read_config(off.path());
        assert!(!c.improve && c.errors == Some(true) && c.support);
    }

    /// A field a newer or older Sokki wrote in another shape (here a stored
    /// message without its text) must not reset the choices when Sokki next
    /// saves the file.
    #[test]
    fn an_unreadable_field_does_not_turn_the_choices_off() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join(CONFIG),
            r#"{"improve": true, "support": true, "buyers": true, "install_id": "ab",
                "shared": true, "message": {"id": 7, "title": "x"}, "last_report": 5}"#,
        )
        .unwrap();
        update_config(d.path(), |c| c.last_report = 9);
        let c = read_config(d.path());
        assert!(c.improve && c.support && c.buyers && c.shared);
        assert_eq!(c.install_id, "ab");
        assert_eq!(c.last_report, 9);
        assert!(c.message.is_none());
        assert!(d.path().join(format!("{CONFIG}.unreadable")).is_file());
    }

    #[test]
    fn install_ids_are_random() {
        let a = new_install_id();
        assert_eq!(a.len(), 32);
        assert_ne!(a, new_install_id());
    }

    #[test]
    fn old_choices_carry_over() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join(CONFIG),
            r#"{"opt_in": true, "donate": true, "install_id": "ab", "last_report": 5}"#,
        )
        .unwrap();
        let c = read_config(d.path());
        assert!(c.support && !c.improve && c.shared);
        std::fs::write(
            d.path().join(CONFIG),
            r#"{"opt_in": true, "install_id": "ab"}"#,
        )
        .unwrap();
        let c = read_config(d.path());
        assert!(!c.support && !c.improve && c.shared);
        write_config(d.path(), &c).unwrap();
        let text = std::fs::read_to_string(d.path().join(CONFIG)).unwrap();
        assert!(!text.contains("opt_in"));
    }

    #[test]
    fn buyer_message_matches_the_page() {
        assert_eq!(
            buyer_message("de", 12, false),
            (
                "Someone wants German data".to_string(),
                "12 hours of your recordings fit. You'd get a share of the profit.".to_string()
            )
        );
        assert_eq!(
            buyer_message("de", 1, true).0,
            "Jemand möchte Daten auf Deutsch"
        );
        assert!(buyer_message("en", 1, true)
            .1
            .starts_with("1 Stunde deiner"));
    }

    #[test]
    fn proof_of_work_meets_the_bits() {
        use sha2::{Digest, Sha256};
        let id = "0123456789abcdef0123456789abcdef";
        let nonce = proof_of_work(id, 12);
        let hash = Sha256::digest(format!("sokki:{id}:{nonce}").as_bytes());
        assert!(leading_zero_bits(&hash) >= 12);
        assert_eq!(leading_zero_bits(&[0, 0b0001_0000]), 11);
        let mut buf = [0u8; 16];
        for n in [0u64, 9, 10, 255, 4096, u64::MAX] {
            assert_eq!(hex_into(n, &mut buf), format!("{n:x}").as_bytes());
        }
    }

    #[test]
    #[ignore] // Timing only: cargo test --release -- --ignored pow_timing
    fn pow_timing() {
        let t = std::time::Instant::now();
        for i in 0..5 {
            proof_of_work(&format!("{i:032x}"), POW_BITS);
        }
        println!(
            "POW_TIMING average {:.2} s",
            t.elapsed().as_secs_f64() / 5.0
        );
    }

    #[test]
    fn problems_lose_quotes_and_home() {
        let line = r#"[a][WARN] couldn't open "/Users/rob/Meeting mit Anna.flac" in /Users/rob/x: „Hallo“"#;
        assert_eq!(
            scrub(line, "/Users/rob"),
            r#"[a][WARN] couldn't open "…" in ~/x: "…""#
        );
    }

    #[test]
    fn dictations_set_to_auto_get_their_language_from_the_text() {
        assert_eq!(language_of(Some("de-DE"), "whatever"), "de");
        assert_eq!(
            language_of(
                None,
                "Let's improve this, so please show me also what is shared."
            ),
            "en"
        );
        assert_eq!(
            language_of(
                Some("auto"),
                "Ich glaube, das ist halt immer so der Winkel von mir."
            ),
            "de"
        );
    }

    #[test]
    fn uploads_resume_after_the_next_utc_midnight() {
        // 2026-11-25 20:00 UTC
        let now = 1_795_636_800;
        let t = next_upload_day(now, "0123456789abcdef0123456789abcdef");
        let midnight = 1_795_651_200; // 2026-11-26 00:00 UTC
        assert!(t > midnight && t <= midnight + 60 + 3600, "{t}");
        // Exactly at midnight: the day after.
        assert!(next_upload_day(midnight, "ab") > midnight + 86_400);
    }

    #[test]
    fn only_a_503_is_try_later() {
        let busy = anyhow::Error::from(ureq::Error::StatusCode(503)).context("counter /donate");
        assert!(is_try_later(&busy));
        let full = anyhow::Error::from(ureq::Error::StatusCode(507)).context("counter /donate");
        assert!(!is_try_later(&full));
        assert!(!is_try_later(&anyhow::anyhow!("offline")));
    }
}
