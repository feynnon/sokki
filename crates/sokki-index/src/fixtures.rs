//! Made-up meetings and dictations in the macOS app's layout, for the CLI's
//! tests and for trying `sokki search` without real data. Every name,
//! company and sentence is invented.
//!
//! `cargo run --example make_fixture --features fixtures -- DIR` in crates/sokki-index
//! writes one to DIR; then `SOKKI_DATA_DIR=DIR sokki search Vertrag`.

use anyhow::Result;
use meeting_core::note::{render_note, write_segment_lines, NoteOptions};
use meeting_core::{ActionItem, MeetingMeta, MeetingNote, MeetingSummary, Segment, TrackKind, Transcript};
use serde_json::json;
use std::path::Path;

fn seg(t: f64, end: f64, track: TrackKind, sp: &str, text: &str) -> Segment {
    Segment {
        start_s: t,
        end_s: end,
        track,
        speaker: sp.into(),
        text: text.into(),
    }
}

/// The ids of the made-up meetings, oldest first.
pub const MEETINGS: [&str; 3] = [
    "meeting-20261103-100000-001",
    "meeting-20261110-140000-002",
    "meeting-20261117-090000-003",
];

fn notes() -> Vec<(&'static str, &'static str, MeetingNote)> {
    let meta = |app: &str, d: f64| MeetingMeta {
        id: None,
        started_at: String::new(),
        duration_s: d,
        source_app: Some(app.into()),
    };
    vec![
        (
            MEETINGS[0],
            "2026-11-03T10:00:00+01:00",
            MeetingNote {
                meta: meta("Zoom", 600.0),
                transcript: Transcript {
                    segments: vec![
                        seg(0.0, 4.0, TrackKind::Mic, "Ich", "Hallo zusammen, heute geht es um die Druckerei."),
                        seg(5.0, 30.0, TrackKind::System, "Jana Beispiel", "Der Rahmenvertrag mit der Druckerei läuft im März aus."),
                        seg(31.0, 50.0, TrackKind::System, "Jana Beispiel", "Die Kündigungsfrist beträgt drei Monate."),
                        seg(65.0, 80.0, TrackKind::Mic, "Ich", "Dann prüfe ich bis Freitag das neue Angebot der Druckerei."),
                        seg(81.0, 95.0, TrackKind::System, "Speaker 3", "Und ich schicke die Datenschutzerklärung an die Rechtsabteilung."),
                    ],
                },
                summary: Some(MeetingSummary {
                    tldr: String::new(),
                    title: "Rahmenvertrag Druckerei".into(),
                    summary: "- Der Rahmenvertrag mit der Druckerei läuft im März aus.\n- Die Kündigungsfrist beträgt drei Monate.".into(),
                    decisions: vec!["Wir verlängern den Rahmenvertrag nicht automatisch.".into()],
                    action_items: vec![
                        ActionItem { owner: Some("Ich".into()), text: "Angebot der Druckerei prüfen".into() },
                        ActionItem { owner: Some("Speaker 3".into()), text: "Datenschutzerklärung bis Freitag an die Rechtsabteilung schicken".into() },
                    ],
                }),
            },
        ),
        (
            MEETINGS[1],
            "2026-11-10T14:00:00+01:00",
            MeetingNote {
                meta: meta("Google Meet", 300.0),
                transcript: Transcript {
                    segments: vec![
                        seg(0.0, 10.0, TrackKind::Mic, "Ich", "Das Budget für die Herbstaktion steht, viertausend Euro."),
                        seg(12.0, 30.0, TrackKind::System, "Tom Muster", "Die Landingpage bauen wir erst nach dem Launch."),
                        seg(31.0, 45.0, TrackKind::System, "Tom Muster", "Ich kümmere mich um die Anzeigenschaltung."),
                        seg(46.0, 55.0, TrackKind::System, "Speaker 2", "Die Texte für die Anzeigen schreibe ich."),
                    ],
                },
                summary: Some(MeetingSummary {
                    tldr: String::new(),
                    title: "Herbstaktion".into(),
                    summary: "- Budget für die Herbstaktion: 4.000 Euro.".into(),
                    decisions: vec!["Die Landingpage kommt erst nach dem Launch.".into()],
                    action_items: vec![ActionItem { owner: Some("Tom Muster".into()), text: "Anzeigenschaltung vorbereiten".into() }],
                }),
            },
        ),
        (
            MEETINGS[2],
            "2026-11-17T09:00:00+01:00",
            MeetingNote {
                meta: meta("Microsoft Teams", 420.0),
                transcript: Transcript {
                    segments: vec![
                        seg(0.0, 8.0, TrackKind::Mic, "Ich", "Let's go through the onboarding numbers."),
                        seg(9.0, 25.0, TrackKind::System, "Sam Example", "About forty customers finished the new onboarding, most in under ten minutes."),
                        seg(26.0, 40.0, TrackKind::System, "Sam Example", "The main drop-off is at the payment step."),
                        seg(41.0, 50.0, TrackKind::System, "Speaker 2", "I can share the funnel numbers after the call."),
                    ],
                },
                summary: Some(MeetingSummary {
                    tldr: String::new(),
                    title: "Onboarding review".into(),
                    summary: "- About 40 customers finished the new onboarding.".into(),
                    decisions: vec![],
                    action_items: vec![ActionItem { owner: Some("Sam Example".into()), text: "Look into the payment step drop-off".into() }],
                }),
            },
        ),
    ]
}

/// A made-up voice: a unit vector along axis `i` (8 dimensions).
fn voice(i: usize, wobble: f32) -> Vec<f32> {
    let mut v = vec![0.0f32; 8];
    v[i] = 1.0;
    v[(i + 1) % 8] = wobble;
    v
}

/// Writes the made-up data dir: `settings_store.json`, `meetings/index.json` with each meeting's folder
/// (`segments.jsonl`, `speakers.json`, own notes and `event.json` for the first), `notes/*.md`,
/// `voice-profiles.json`, `test-calendar.json` (for `SOKKI_TEST_CALENDAR`: the third meeting's event)
/// and `history.db` with two dictations.
///
/// Waiting for the app to name them: the second meeting's "Speaker 2" has the known voice of Lars Probe
/// (who agreed to be recognised), the third meeting's "Speaker 2" is its one guest not yet placed (Pia
/// Probe). The first meeting's "Speaker 3" stays unnamed.
pub fn write(root: &Path) -> Result<()> {
    let meetings = root.join("meetings");
    let notes_dir = root.join("notes");
    std::fs::create_dir_all(&meetings)?;
    std::fs::create_dir_all(&notes_dir)?;
    let mut records = Vec::new();
    for (id, started, mut note) in notes() {
        note.meta.id = Some(id.into());
        note.meta.started_at = started.into();
        let md = render_note(&note, &NoteOptions::default());
        let title = note.summary.as_ref().map(|s| s.title.clone()).unwrap_or_default();
        let path = notes_dir.join(format!("{} {}.md", &started[..10], title));
        std::fs::write(&path, md)?;
        write_segment_lines(&meetings.join(id), &note.transcript)?;
        let axis = |name: &str| match name {
            "Ich" => 0,
            "Jana Beispiel" => 1,
            "Speaker 3" => 2,
            "Tom Muster" => 3,
            "Speaker 2" if id == MEETINGS[1] => 4,
            "Sam Example" => 5,
            _ => 6,
        };
        let speakers: Vec<serde_json::Value> = note
            .transcript
            .speakers()
            .iter()
            .map(|name| {
                let track = note
                    .transcript
                    .segments
                    .iter()
                    .find(|s| &s.speaker == name)
                    .map(|s| if s.track == TrackKind::Mic { "mic" } else { "system" });
                json!({ "name": name, "embedding": voice(axis(name), 0.0), "track": track, "speech_s": 12.0 })
            })
            .collect();
        std::fs::write(meetings.join(id).join("speakers.json"), serde_json::to_string(&speakers)?)?;
        records.push(json!({
            "id": id, "started_at": started, "duration_s": note.meta.duration_s,
            "status": {"kind": "done"}, "tracks": ["mic.flac", "system.flac"],
            "source_app": note.meta.source_app, "title": title, "note_path": path.to_string_lossy(),
            "speakers": note.transcript.speakers(), "warnings": [], "audio_deleted": false,
            "online": true, "title_by_hand": false, "title_provisional": false, "sample": false,
        }));
    }
    std::fs::write(meetings.join("index.json"), serde_json::to_string_pretty(&records)?)?;
    std::fs::write(
        meetings.join(MEETINGS[0]).join("notes.md"),
        "---\nid: meeting-20261103-100000-001\nsource: own-notes\n---\nKündigung schriftlich? <!-- t=00:00:40 -->\n  - Ja, per Einschreiben\n",
    )?;
    let person = |name: &str, email: &str, me: bool, status: &str| {
        json!({ "name": name, "email": format!("mailto:{email}"), "is_me": me, "status": status, "kind": "person" })
    };
    let me = person("Ich", "ich@example.com", true, "accepted");
    let unix = |rfc: &str| chrono::DateTime::parse_from_rfc3339(rfc).map(|t| t.timestamp() as f64);
    std::fs::write(
        meetings.join(MEETINGS[0]).join("event.json"),
        serde_json::to_string_pretty(&json!({
            "title": "Jour fixe Druckerei",
            "start": unix("2026-11-03T10:00:00+01:00")?,
            "end": unix("2026-11-03T10:30:00+01:00")?,
            "all_day": false,
            "url": "https://zoom.us/j/100000001",
            "notes": "Agenda: Rahmenvertrag, Kündigungsfrist",
            "organizer": me,
            "attendees": [
                me,
                person("Jana Beispiel", "Jana@Example.com", false, "accepted"),
                person("Uwe Absage", "uwe@example.net", false, "declined"),
                { "name": "Raum Elbe", "email": "mailto:raum@example.com", "is_me": false, "status": "accepted", "kind": "room" },
            ],
            "account": "ich@example.com",
            "series_id": "fixture-series-druckerei",
        }))?,
    )?;
    // The coach read the first two meetings (coach.jsonl); the third not yet.
    let mark = |code: &str, at_ms: i64, speaker: &str, sid: &str, quote: &str| crate::coach::CoachMark {
        code: code.into(),
        at_ms,
        speaker: speaker.into(),
        speaker_id: Some(sid.into()),
        person_id: crate::sync::person_id(speaker, "Ich"),
        quote: quote.into(),
        model: "fixture".into(),
        created_at: "2026-11-20T10:00:00+01:00".into(),
        feedback: None,
    };
    let sid = |id: &str, name: &str| -> String {
        std::fs::read_to_string(meetings.join(id).join(meeting_core::note::SEGMENTS_FILE))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<meeting_core::note::SegmentLine>(l).ok())
            .find(|l| l.speaker == name)
            .map(|l| l.speaker_id)
            .unwrap_or_default()
    };
    crate::coach::write_marks(
        &meetings.join(MEETINGS[0]),
        &[
            mark("steers", 0, "Ich", &sid(MEETINGS[0], "Ich"), "heute geht es um die Druckerei"),
            mark("takes_task", 65_000, "Ich", &sid(MEETINGS[0], "Ich"), "Dann prüfe ich bis Freitag das neue Angebot"),
            mark("takes_task", 81_000, "Speaker 3", &sid(MEETINGS[0], "Speaker 3"), "Und ich schicke die Datenschutzerklärung"),
        ],
    )?;
    crate::coach::write_marks(
        &meetings.join(MEETINGS[1]),
        &[
            mark("takes_task", 0, "Ich", &sid(MEETINGS[1], "Ich"), "Das Budget für die Herbstaktion steht"),
            mark("takes_task", 31_000, "Tom Muster", &sid(MEETINGS[1], "Tom Muster"), "Ich kümmere mich um die Anzeigenschaltung."),
        ],
    )?;
    // A guest list whose event is no longer in the calendar.
    std::fs::write(
        meetings.join(MEETINGS[1]).join("invitees.json"),
        serde_json::to_string(&json!([
            { "name": "Ich", "email": "ich@example.com", "is_me": true },
            { "name": "Tom Muster", "email": "tom@example.org", "is_me": false },
        ]))?,
    )?;
    std::fs::write(
        root.join("test-calendar.json"),
        serde_json::to_string_pretty(&json!([{
            "title": "Onboarding review",
            "start": unix("2026-11-17T09:00:00+01:00")?,
            "end": unix("2026-11-17T09:30:00+01:00")?,
            "all_day": false,
            "url": "https://teams.microsoft.com/l/meetup-join/fixture",
            "organizer": me,
            "attendees": [
                me,
                person("Sam Example", "sam@example.com", false, "accepted"),
                person("Pia Probe", "pia@example.net", false, "accepted"),
            ],
        }]))?,
    )?;
    std::fs::write(
        root.join("voice-profiles.json"),
        serde_json::to_string_pretty(&json!({
            "version": 1,
            "profiles": [
                { "name": "Jana Beispiel", "embeddings": [], "emails": ["jana@example.com"] },
                {
                    "name": "Lars Probe",
                    "embeddings": [voice(4, 0.05)],
                    "emails": ["lars@example.org"],
                    "consent_at": "2026-11-20T10:00:00Z",
                    "last_heard": "2026-11-20T10:00:00Z"
                },
            ]
        }))?,
    )?;
    let settings = json!({
        "settings": {
            "meetings": {
                "user_name": "Ich",
                "notes_dir": notes_dir.to_string_lossy(),
                "llm_base_url": "http://127.0.0.1:9",
                "llm_model": "none",
            }
        }
    });
    std::fs::write(root.join("settings_store.json"), serde_json::to_string_pretty(&settings)?)?;
    let db = root.join("history.db");
    let _ = std::fs::remove_file(&db);
    let c = rusqlite::Connection::open(&db)?;
    c.execute_batch(
        "CREATE TABLE transcription_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT, file_name TEXT NOT NULL, timestamp INTEGER NOT NULL,
            saved BOOLEAN NOT NULL DEFAULT 0, title TEXT NOT NULL, transcription_text TEXT NOT NULL,
            post_processed_text TEXT, post_process_prompt TEXT, post_process_requested BOOLEAN NOT NULL DEFAULT 0,
            source_name TEXT, language TEXT, language_source TEXT, meeting_id TEXT, meeting_track TEXT, target_app TEXT);
         INSERT INTO transcription_history(file_name, timestamp, title, transcription_text, post_processed_text, target_app)
           VALUES ('a.wav', 1795166390, '', 'äh die steuererklärung bis ende mai abgeben', 'Die Steuererklärung bis Ende Mai abgeben.', 'Notes');
         INSERT INTO transcription_history(file_name, timestamp, title, transcription_text, target_app)
           VALUES ('b.wav', 1795166490, '', 'Einkaufsliste Milch Brot Kaffee', 'Mail');
         -- The app's migrations are at 4 for this schema
         -- (src-tauri/src/managers/history.rs); 0 makes it migrate again.
         PRAGMA user_version = 4;",
    )?;
    Ok(())
}
