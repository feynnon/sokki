//! The local API between Sokki and its clients (the `sokki` CLI, the
//! Omarchy shell plugin, hooks and scripts). This file is the
//! specification. Served by `sokki daemon` on Linux and by the app on
//! macOS (`src-tauri/src/local_api.rs`), the same on both.
//!
//! Transport: a Unix socket ([`socket_path`]), one JSON object per line in
//! each direction:
//! - Linux: `$XDG_RUNTIME_DIR/sokki/sokki.sock`
//! - macOS: `~/Library/Application Support/org.sokki.app/sokki.sock`
//!
//! `SOKKI_SOCKET` overrides both (tests).
//!
//! Searching what Sokki recorded is not part of this API: the CLI reads
//! the index (`crates/sokki-index`) directly, so it works while Sokki is
//! closed.
//!
//! - A client sends one [`Request`] and reads one [`Reply`].
//! - `{"cmd":"subscribe"}` instead keeps the connection open: the daemon
//!   writes an [`Event::State`] at once and then one [`Event`] per line
//!   whenever something changes.
//!
//! Events carry the whole state (a snapshot), never a diff, so a client
//! that reconnects or misses a line is correct with the next one.
//!
//! ## Hook events
//!
//! Subscribers also get one `sokki_engine::hooks::HookEvent` line per event hooks run on
//! (`calendar.upcoming`, `meeting.started`, `meeting.recorded`, `meeting.note_ready`,
//! `meeting.speakers_named`, `meeting.deleted`, `dictation.started`,
//! `dictation.done`, `own_notes.saved`, `schedule`; see
//! `sokki_engine::hooks::event`). Its `event` field is dotted, so it never
//! clashes with `state`, `note`, `error` or `offline`; parse it as a
//! `HookEvent` when the value contains a dot. On the socket `content` is
//! always empty: a hook gets content only within its `scope`, and a client
//! reads the rest with the CLI.
//!
//! ```json
//! {"v":1,"event":"meeting.note_ready","id":"2026-11-26_14-03-00",
//!  "at":"2026-11-26T14:40:12+01:00","note_path":"/…/Team sync.md",
//!  "meta":{"title":"Team sync","started_at":"2026-11-26T14:03:00+01:00",
//!          "duration_s":2040.0,"app":"Zoom","participants":["Ich","Anna"]},
//!  "content":{}}
//! ```

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The macOS app's data folder name (its bundle id).
pub const MAC_APP_ID: &str = "org.sokki.app";

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The user's id for the socket folder. Windows has no uid; its temp
/// directory is per user already.
fn user_id() -> u32 {
    #[cfg(unix)]
    {
        unsafe { libc::getuid() }
    }
    #[cfg(not(unix))]
    {
        0
    }
}

/// Where the socket is on this platform (see the module docs).
pub fn socket_path() -> PathBuf {
    if let Some(p) = std::env::var_os("SOKKI_SOCKET").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    if cfg!(target_os = "macos") {
        return home()
            .join("Library/Application Support")
            .join(MAC_APP_ID)
            .join("sokki.sock");
    }
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| std::env::temp_dir().join(format!("sokki-{}", user_id())));
    runtime.join("sokki/sokki.sock")
}

/// What a client asks for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    /// The current [`State`].
    Status,
    /// Stream events on this connection.
    Subscribe,
    /// Start recording: "yes" to the prompt, or a manual start.
    MeetingRecord,
    /// "Not this time" to the prompt.
    MeetingDismiss,
    /// Stop the recording; the note is written afterwards.
    MeetingStop,
    /// Record if idle or asking, stop if recording.
    MeetingToggle,
    /// Ask "record this call?" as if `app` had just started a call: the row
    /// top right, answered by a click, the meeting key or `MeetingRecord` /
    /// `MeetingDismiss`. For scripts and the night test of that row
    /// (`scripts/night/test-meeting-row.sh`). macOS only.
    MeetingAsk {
        app: String,
    },
    /// A word typed key by key that autocorrect left as it is, with the
    /// paragraph up to it, as autocorrect reports it: it goes to the word
    /// judge (`src-tauri/src/word_judge.rs`) if no dictionary knows it. Only
    /// in test mode, for `scripts/test-word-judge.sh` (typing needs a
    /// keyboard). macOS only.
    WordTyped {
        word: String,
        context: String,
    },
    /// Delete a meeting: its record and audio, as the app's Delete does. The
    /// note stays in the notes folder. Refused while it records or processes.
    MeetingDelete {
        meeting: String,
    },
    /// Someone who was in the meeting but said nothing: into the note's
    /// participants and the notes mail, not a speaker. `emails` are kept
    /// on the person (macOS).
    MeetingAddPerson {
        meeting: String,
        name: String,
        #[serde(default)]
        emails: Vec<String>,
    },
    /// Takes someone added with `MeetingAddPerson` out again (macOS).
    MeetingRemovePerson {
        meeting: String,
        name: String,
    },
    DictationStart,
    DictationStop,
    DictationToggle,
    /// Stop listening and throw the audio away.
    DictationCancel,
    /// Recent meetings, newest first.
    Notes {
        #[serde(default = "default_limit")]
        limit: usize,
    },
    /// The speakers of one meeting, for naming them.
    Speakers {
        meeting: String,
    },
    /// Give a speaker a name. With `remember`, the voice is recognised in
    /// later meetings. The note is rewritten with the name.
    NameSpeaker {
        meeting: String,
        speaker: String,
        name: String,
        #[serde(default = "yes")]
        remember: bool,
    },
    /// Download the speech and speaker models now (progress in the state).
    InstallModels,
    /// Re-read the config file.
    Reload,
    /// One of the coach's pages about the person: the newest one, or a new
    /// one written now when there is none, it is due, or `again`. Answers
    /// when done (a few minutes with a CLI model).
    CoachProfile {
        #[serde(default)]
        again: bool,
        /// "who" ("Wer du bist", the default) or "week" ("Diese Woche").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<String>,
    },
    /// What keeps Sokki from working right now ([`Readiness`]), as the app
    /// itself sees it: its own permissions, not the terminal's (macOS,
    /// Windows; `sokki doctor`).
    Readiness,
    /// Does the one-click fix of the problem with this [`Problem::code`]
    /// (`sokki doctor --fix CODE`): opens the exact settings pane or
    /// Sokki's page for it, or installs the update.
    Fix {
        problem: String,
    },
}

fn default_limit() -> usize {
    10
}

fn yes() -> bool {
    true
}

/// The answer to a [`Request`] (not used for `subscribe`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<State>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<NoteInfo>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speakers: Option<Vec<SpeakerInfo>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<ProfileReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readiness: Option<Readiness>,
}

/// What keeps Sokki from working, as the app writes it to
/// `<app data>/readiness.json` at every start and on every change, and
/// answers [`Request::Readiness`]. Problems only: an empty list means
/// ready. Never text, transcripts, names or keys, so the feedback button
/// may attach it and an agent may read it to set Sokki up for someone.
///
/// ```json
/// {"v":1,"version":"0.2.176","checked_at":"2026-12-25T22:41:07+01:00",
///  "problems":[{"code":"accessibility","level":"error",
///               "fix":"sokki doctor --fix accessibility"}]}
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Readiness {
    /// The file's format, 1.
    pub v: u32,
    /// The running Sokki's version.
    pub version: String,
    /// RFC 3339, local time: in the socket's answer, now; in the file, when
    /// the problems last changed (the app checks every few seconds and
    /// rewrites it only then).
    pub checked_at: String,
    pub problems: Vec<Problem>,
}

/// One thing that keeps Sokki from working ([`Readiness`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Problem {
    /// One of [`problem`]'s codes.
    pub code: String,
    /// "error": a part of Sokki can't work; "warning": it works, but not
    /// as set up (a newer version, an optional permission).
    pub level: String,
    /// The command that fixes it, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    /// For `disk_low`: the bytes free where Sokki keeps its recordings,
    /// rounded down to whole GB.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_bytes: Option<u64>,
    /// For `update_available`: the newest version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newest: Option<String>,
    /// For `summary_model`: its state ("no_cli", "logged_out", "limited",
    /// "no_key", "no_ollama", "not_running", "model_missing", "error").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

/// The codes of [`Problem::code`]. The app and `sokki doctor` share them;
/// the doctor says each one in words.
pub mod problem {
    /// Sokki isn't running (only `sokki doctor` says this).
    pub const NOT_RUNNING: &str = "not_running";
    /// The running Sokki is older than `sokki doctor` and can't check
    /// itself (only `sokki doctor` says this).
    pub const APP_TOO_OLD: &str = "app_too_old";
    /// The microphone is denied to Sokki (dictation and meetings).
    pub const MICROPHONE: &str = "microphone";
    /// macOS hasn't asked about the microphone yet.
    pub const MICROPHONE_NOT_ASKED: &str = "microphone_not_asked";
    /// Accessibility (macOS): pasting dictations, the keyboard shortcuts.
    pub const ACCESSIBILITY: &str = "accessibility";
    /// Screen Recording (macOS): only "Meeting with screen" needs it.
    pub const SCREEN_RECORDING: &str = "screen_recording";
    /// The chosen speech model isn't on disk (or none is chosen).
    pub const SPEECH_MODEL: &str = "speech_model";
    /// The speech model is being downloaded.
    pub const SPEECH_MODEL_DOWNLOADING: &str = "speech_model_downloading";
    /// Meeting summaries are on, but the language model can't be used.
    pub const SUMMARY_MODEL: &str = "summary_model";
    /// The dictation shortcut isn't registered.
    pub const SHORTCUT: &str = "shortcut";
    /// Little disk space left for recordings and models.
    pub const DISK_LOW: &str = "disk_low";
    /// A newer Sokki is out.
    pub const UPDATE_AVAILABLE: &str = "update_available";
}

/// The command that fixes `code` through the app.
pub fn fix_command(code: &str) -> String {
    format!("sokki doctor --fix {code}")
}

/// The coach's profile ([`Request::CoachProfile`]).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProfileReport {
    /// The folder with every version (one JSON file each, `html` inside).
    pub dir: String,
    /// RFC 3339.
    pub created_at: String,
    pub model: String,
    pub meetings: usize,
    /// Quotes found in the transcript (moved to where they are, if needed).
    pub cites_kept: usize,
    /// Quotes not in the transcript, shown struck through.
    pub cites_unverified: usize,
    /// Written now (false: the newest one, not due yet).
    pub fresh: bool,
    pub html: String,
    /// "who" or "week".
    #[serde(default)]
    pub page: String,
}

impl Reply {
    pub fn ok() -> Self {
        Reply {
            ok: true,
            error: None,
            state: None,
            notes: None,
            speakers: None,
            profile: None,
            readiness: None,
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Reply {
            ok: false,
            error: Some(message.into()),
            ..Reply::ok()
        }
    }
}

/// What the daemon pushes to subscribers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    /// Everything a UI shows, whole.
    State(State),
    /// A note was written.
    Note(NoteInfo),
    /// Something failed that the person should know about.
    Error { message: String },
    /// Written by `sokki events` (not the daemon) while the daemon cannot
    /// be reached; the next `State` follows once it can.
    Offline,
}

/// The daemon's whole visible state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub meeting: MeetingState,
    /// The meeting being turned into a note, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub processing: Option<Processing>,
    /// Meetings waiting to be processed after the current one.
    #[serde(default)]
    pub queued: usize,
    pub dictation: DictationState,
    pub models: ModelsState,
    /// What shows on screen while dictating (Linux, `dictation.indicator`):
    /// "glow", "pill" or "off". Empty where the host draws its own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub indicator: String,
}

/// Where the meeting lifecycle is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum MeetingState {
    #[default]
    Idle,
    /// A call app uses the mic; the person is asked whether to record.
    Asking {
        /// Display name, e.g. "Google Meet", "Zoom".
        app: String,
        /// Unix time in ms when the question appeared.
        since_ms: u64,
        /// Unix time in ms when an unanswered question counts as "no".
        expires_ms: u64,
    },
    Recording {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        app: Option<String>,
        since_ms: u64,
        /// Whether the call's audio is recorded too (else only the mic).
        call_audio: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Processing {
    pub id: String,
    /// "preparing", "diarizing", "transcribing", "summarizing",
    /// "writing".
    pub stage: String,
    /// 0.0–1.0 when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<f32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DictationState {
    #[default]
    Idle,
    Listening,
    Transcribing,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelsState {
    /// Speech, speaker and voice models are all on disk.
    pub ready: bool,
    /// A download is running (the speech models, then the language model).
    #[serde(default)]
    pub busy: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloading: Option<Download>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Download {
    pub file: String,
    pub done: u64,
    pub total: u64,
}

/// One meeting in the list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoteInfo {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// RFC 3339, local time.
    pub started_at: String,
    pub duration_s: f64,
    /// "recording", "queued", "processing", "done", "failed".
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
}

/// One speaker of a meeting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeakerInfo {
    /// As in the note, e.g. "Speaker 2" or "Anna".
    pub name: String,
    /// Whether this speaker still has a placeholder name.
    pub unnamed: bool,
    /// Whether a voice sample exists, so the name can be remembered.
    pub has_voice: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_flat_json_with_cmd() {
        let r: Request = serde_json::from_str(r#"{"cmd":"meeting_record"}"#).unwrap();
        assert_eq!(r, Request::MeetingRecord);
        let r: Request = serde_json::from_str(r#"{"cmd":"notes"}"#).unwrap();
        assert_eq!(r, Request::Notes { limit: 10 });
        let r: Request = serde_json::from_str(
            r#"{"cmd":"name_speaker","meeting":"m1","speaker":"Speaker 2","name":"Anna"}"#,
        )
        .unwrap();
        assert!(matches!(r, Request::NameSpeaker { remember: true, .. }));
        assert_eq!(
            serde_json::to_string(&Request::DictationToggle).unwrap(),
            r#"{"cmd":"dictation_toggle"}"#
        );
    }

    #[test]
    fn state_event_shape() {
        let e = Event::State(State {
            meeting: MeetingState::Asking {
                app: "Google Meet".into(),
                since_ms: 1,
                expires_ms: 2,
            },
            ..Default::default()
        });
        let v: serde_json::Value = serde_json::to_value(&e).unwrap();
        assert_eq!(v["event"], "state");
        assert_eq!(v["meeting"]["phase"], "asking");
        assert_eq!(v["meeting"]["app"], "Google Meet");
        assert_eq!(v["dictation"], "idle");
        assert_eq!(v["models"]["ready"], false);
    }
}
