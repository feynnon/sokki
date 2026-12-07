//! The app's search (`sokki_index::passages`) on made-up meetings, own notes
//! and dictations: passages with context and marked words, the kind, person
//! and date filters, the hint for no results, and the thread of one topic
//! across meetings. All names and texts are invented.

use meeting_core::note::{render_note, write_segment_lines, NoteOptions};
use meeting_core::{MeetingMeta, MeetingNote, MeetingSummary, Segment, TrackKind, Transcript};
use serde_json::Value;
use sokki_index::passages::{self, PassageQuery};
use sokki_index::{sync, Index, Paths};
use std::path::{Path, PathBuf};

fn seg(t: f64, track: TrackKind, sp: &str, text: &str) -> Segment {
    Segment {
        start_s: t,
        end_s: t + 10.0,
        track,
        speaker: sp.into(),
        text: text.into(),
    }
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sokki-passages-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("data/meetings")).unwrap();
    d
}

fn note(segments: Vec<Segment>, summary: Option<MeetingSummary>) -> MeetingNote {
    MeetingNote {
        meta: MeetingMeta {
            id: None,
            started_at: String::new(),
            duration_s: 1800.0,
            source_app: Some("Zoom".into()),
        },
        transcript: Transcript { segments },
        summary,
    }
}

/// Writes a meeting's note and its exact times; returns its record.
fn meeting(
    root: &Path,
    paths: &Paths,
    id: &str,
    at: &str,
    mut n: MeetingNote,
    sidecar: bool,
) -> Value {
    n.meta.id = Some(id.into());
    n.meta.started_at = at.into();
    let notes = root.join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    let path = notes.join(format!("{id}.md"));
    std::fs::write(&path, render_note(&n, &NoteOptions::default())).unwrap();
    if sidecar {
        write_segment_lines(&paths.meetings_dir.join(id), &n.transcript).unwrap();
    }
    serde_json::json!({
        "id": id, "started_at": at, "duration_s": 1800.0, "status": {"kind": "done"},
        "tracks": ["mic.flac", "system.flac"], "source_app": "Zoom", "title": null,
        "note_path": path.to_string_lossy(), "speakers": [], "warnings": [], "audio_deleted": false,
    })
}

struct F {
    paths: Paths,
    ix: Index,
}

const M1: &str = "meeting-20261112-150000-001";
const M2: &str = "meeting-20261119-100000-002";
const M3: &str = "meeting-20261121-110000-003";

fn fixture(name: &str) -> F {
    let root = temp(name);
    let paths = Paths {
        index: root.join("data/index.sqlite"),
        meetings_dir: root.join("data/meetings"),
        history_db: Some(root.join("data/history.db")),
        user_name: "Ich".into(),
        voice_profiles: None,
        tag_rules: Default::default(),
    };
    use TrackKind::{Mic, System};
    let m1 = note(
        vec![
            seg(0.0, Mic, "Ich", "Danke, dass ihr Zeit habt."),
            seg(
                1862.0,
                System,
                "Mara Beispiel",
                "Für Anzeigen sollten wir dieses Jahr mehr einplanen als letztes.",
            ),
            seg(1875.0, Mic, "Ich", "Notiere ich mir."),
        ],
        None,
    );
    let m2 = note(
        vec![
            seg(180.0, Mic, "Ich", "Haben wir schon eine Zahl?"),
            seg(
                192.0,
                System,
                "Lena Muster",
                "Viertausend insgesamt, fünfzehnhundert davon für Anzeigen.",
            ),
            seg(
                1131.0,
                System,
                "Lena Muster",
                "Wir haben keine eigenen Bilder, die alten passen nicht mehr.",
            ),
            seg(
                1145.0,
                System,
                "Jonas Probe",
                "Ich hole ein Angebot von der Agentur für die Fotos, bis Mittwoch.",
            ),
            seg(1158.0, Mic, "Ich", "Gut. Dann entscheiden wir Freitag."),
        ],
        Some(MeetingSummary {
            tldr: String::new(),
            title: "Herbstaktion planen".into(),
            summary: "- Die Fotos kommen von einer Agentur.".into(),
            decisions: vec![],
            action_items: vec![],
        }),
    );
    let m3 = note(
        vec![
            seg(
                588.0,
                System,
                "Mara Beispiel",
                "Der Druck wird dreihundert teurer, das müssen wir irgendwo wegnehmen.",
            ),
            seg(
                665.0,
                System,
                "Lena Muster",
                "Dann gehen wir bei den Anzeigen auf zwölfhundert runter.",
            ),
            seg(
                700.0,
                System,
                "Lena Muster",
                "Die Fotos zahlen wir nicht aus dem Anzeigenbudget, das ist extra.",
            ),
        ],
        Some(MeetingSummary {
            tldr: String::new(),
            title: "Abstimmung Druckerei".into(),
            summary: "- Anzeigen werden gekürzt.".into(),
            decisions: vec![
                "Bei den Anzeigen gehen wir auf zwölfhundert runter".into(),
                "Druckerei bleibt dieselbe".into(),
            ],
            action_items: vec![],
        }),
    );
    let recs = vec![
        meeting(&root, &paths, M1, "2026-11-12T15:00:00+01:00", m1, true),
        meeting(&root, &paths, M2, "2026-11-19T10:00:00+01:00", m2, true),
        // Written before exact times existed (KNOWN_ISSUES IX4).
        meeting(&root, &paths, M3, "2026-11-21T11:00:00+01:00", m3, false),
    ];
    std::fs::write(
        paths.meetings_dir.join("index.json"),
        serde_json::to_string(&recs).unwrap(),
    )
    .unwrap();
    std::fs::write(
        paths.meetings_dir.join(M2).join("notes.md"),
        format!("---\nid: {M2}\nsource: own-notes\n---\nFotos: aus Budget oder extra? <!-- t=00:20:12 -->\n"),
    )
    .unwrap();
    let c = rusqlite::Connection::open(paths.history_db.as_ref().unwrap()).unwrap();
    c.execute_batch(
        "CREATE TABLE transcription_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT, file_name TEXT NOT NULL, timestamp INTEGER NOT NULL,
            saved BOOLEAN NOT NULL DEFAULT 0, title TEXT NOT NULL, transcription_text TEXT NOT NULL,
            post_processed_text TEXT, post_process_prompt TEXT, post_process_requested BOOLEAN NOT NULL DEFAULT 0,
            source_name TEXT, language TEXT, language_source TEXT, meeting_id TEXT, meeting_track TEXT, target_app TEXT);
         INSERT INTO transcription_history(file_name, timestamp, title, transcription_text, target_app)
           VALUES ('a.wav', 1795683060, '', 'Hallo Jonas, kam schon das Angebot der Agentur für die Fotos?', 'Mail');",
    )
    .unwrap();
    let ix = Index::open(&paths.index).unwrap();
    let r = sync(&ix, &paths).unwrap();
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    F { paths, ix }
}

fn q(s: &str) -> PassageQuery {
    PassageQuery {
        query: s.into(),
        ..Default::default()
    }
}

fn hit_words(p: &passages::Passage) -> Vec<String> {
    p.parts
        .iter()
        .filter(|x| x.hit)
        .map(|x| x.text.to_lowercase())
        .collect()
}

#[test]
fn a_half_remembered_moment_comes_back_as_passages() {
    let f = fixture("moment");
    let r = passages::search(&f.ix, &q("Fotos Agentur")).unwrap();
    // The turn, the own note and the dictation; never the summary bullet.
    let kinds: Vec<&str> = r.passages.iter().map(|p| p.kind.as_str()).collect();
    assert!(
        kinds.contains(&"meeting") && kinds.contains(&"notes") && kinds.contains(&"dictation"),
        "{kinds:?}"
    );
    assert!(r
        .passages
        .iter()
        .all(|p| !p.parts.iter().any(|x| x.text.contains("kommen von einer"))));
    // Ranked by the words alone: the short dictation may come first.
    let best = r.passages.iter().find(|p| p.kind == "meeting").unwrap();
    assert_eq!(best.cite, format!("m:{M2}@19:05"));
    assert_eq!(best.speaker.as_deref(), Some("Jonas Probe"));
    assert_eq!(best.title.as_deref(), Some("Herbstaktion planen"));
    assert_eq!(best.start_ms, Some(1_145_000));
    assert!(!best.approx_time);
    assert_eq!(hit_words(best), vec!["agentur", "fotos"]);
    // The turn before and after, for context.
    assert!(best
        .before
        .as_ref()
        .unwrap()
        .text
        .contains("keine eigenen Bilder"));
    assert!(best
        .after
        .as_ref()
        .unwrap()
        .text
        .contains("entscheiden wir Freitag"));
    assert_eq!(r.sources, 4);
    assert!(r.hint.is_none());
}

#[test]
fn compounds_match_and_old_notes_say_their_times_are_rough() {
    let f = fixture("compound");
    let r = passages::search(&f.ix, &q("budget")).unwrap();
    let p = r
        .passages
        .iter()
        .find(|p| p.source_ref == M3)
        .expect("'Anzeigenbudget' found by 'budget'");
    assert_eq!(hit_words(p), vec!["budget"]);
    assert!(
        p.approx_time,
        "a note without segments.jsonl has no exact times"
    );
}

#[test]
fn filters_narrow_by_kind_person_and_date() {
    let f = fixture("filters");
    let only = |kinds: &[&str]| PassageQuery {
        kinds: kinds.iter().map(|k| k.to_string()).collect(),
        ..q("Fotos")
    };
    let r = passages::search(&f.ix, &only(&["dictation"])).unwrap();
    assert!(!r.passages.is_empty() && r.passages.iter().all(|p| p.kind == "dictation"));
    let r = passages::search(&f.ix, &only(&["notes"])).unwrap();
    assert!(!r.passages.is_empty() && r.passages.iter().all(|p| p.kind == "notes"));

    let lena = PassageQuery {
        person: Some("Lena".into()),
        ..q("Fotos Anzeigen")
    };
    let r = passages::search(&f.ix, &lena).unwrap();
    assert!(!r.passages.is_empty());
    assert!(
        r.passages
            .iter()
            .all(|p| p.speaker.as_deref() == Some("Lena Muster")),
        "{:?}",
        r.passages.iter().map(|p| &p.speaker).collect::<Vec<_>>()
    );

    // From 20 Nov on: only the third meeting.
    let since = sokki_index::time::rfc3339_ms("2026-11-20T00:00:00+01:00").unwrap();
    let late = PassageQuery {
        since_ms: Some(since),
        kinds: vec!["meeting".into()],
        ..q("Anzeigen")
    };
    let r = passages::search(&f.ix, &late).unwrap();
    assert!(!r.passages.is_empty() && r.passages.iter().all(|p| p.source_ref == M3));
}

#[test]
fn no_results_say_which_filter_to_drop() {
    let f = fixture("hint");
    let none = PassageQuery {
        person: Some("Jonas".into()),
        ..q("Druck")
    };
    let r = passages::search(&f.ix, &none).unwrap();
    assert!(r.passages.is_empty());
    assert_eq!(r.hint.as_deref(), Some("relax person:1"));
    let r = passages::search(&f.ix, &q("Quartalszahlen")).unwrap();
    assert_eq!(r.hint.as_deref(), Some("no_match"));
    // An empty field is no search, and no hint.
    let r = passages::search(&f.ix, &q("  ")).unwrap();
    assert!(r.passages.is_empty() && r.hint.is_none());
}

#[test]
fn a_topic_thread_runs_across_meetings_in_date_order() {
    let f = fixture("thread");
    let t = passages::thread(&f.ix, &q("Anzeigen")).unwrap();
    let roles: Vec<(&str, &str)> = t
        .steps
        .iter()
        .map(|s| (s.role.as_str(), s.passage.source_ref.as_str()))
        .collect();
    assert_eq!(roles.first(), Some(&("first", M1)), "{roles:?}");
    assert!(roles.contains(&("mention", M2)), "{roles:?}");
    let decision = t
        .steps
        .iter()
        .find(|s| s.role == "decision")
        .expect("the decision");
    assert_eq!(
        decision.item.as_deref(),
        Some("Bei den Anzeigen gehen wir auf zwölfhundert runter")
    );
    assert_eq!(decision.passage.speaker.as_deref(), Some("Lena Muster"));
    assert_eq!(decision.passage.source_ref, M3);
    // Code found its turn by matching words: a pointer, not proof (IX1).
    assert!(decision.pointer);
    // Dates only go forward.
    let keys: Vec<(i64, i64)> = t
        .steps
        .iter()
        .map(|s| {
            (
                s.passage.started_ms.unwrap(),
                s.passage.start_ms.unwrap_or(i64::MAX),
            )
        })
        .collect();
    assert!(keys.windows(2).all(|w| w[0] <= w[1]), "{keys:?}");
    assert_eq!(t.meetings, 3);
    // A decision whose turn code can't find still shows, as the notes' line.
    let t = passages::thread(&f.ix, &q("Druckerei")).unwrap();
    let d = t
        .steps
        .iter()
        .find(|s| s.role == "decision")
        .expect("decision without a turn");
    assert_eq!(d.passage.cite, format!("m:{M3}#decisions"));
    // With no time it closes its meeting: after every turn from there.
    let pos = t.steps.iter().position(|s| s.role == "decision").unwrap();
    assert!(
        t.steps[pos + 1..]
            .iter()
            .all(|s| s.passage.source_ref != M3),
        "{:?}",
        t.steps
            .iter()
            .map(|s| (&s.role, &s.passage.cite))
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_person_filter_lists_people_by_meetings() {
    let f = fixture("people");
    let p = passages::people(&f.ix).unwrap();
    let names: Vec<&str> = p.iter().map(|p| p.name.as_str()).collect();
    assert!(
        names.contains(&"Lena Muster") && names.contains(&"Mara Beispiel"),
        "{names:?}"
    );
    assert!(p[0].is_me);
    let _ = &f.paths;
}

/// Keystroke to results on a large made-up archive: 300 meetings of 200
/// turns (60,000 turns, years of meetings). Target under 100 ms per query.
/// `cargo test --release --test passages -- --ignored --nocapture latency`
#[test]
#[ignore]
fn latency_on_a_large_archive() {
    let root = temp("latency");
    let paths = Paths {
        index: root.join("data/index.sqlite"),
        meetings_dir: root.join("data/meetings"),
        history_db: None,
        user_name: "Ich".into(),
        voice_profiles: None,
        tag_rules: Default::default(),
    };
    let words = [
        "Angebot",
        "Druckerei",
        "Rahmenvertrag",
        "Kündigungsfrist",
        "Budget",
        "Anzeigen",
        "Agentur",
        "Fotos",
        "Lieferung",
        "Rechnung",
        "Termin",
        "Plakate",
        "Kampagne",
        "Freigabe",
        "Entwurf",
        "Zahlungsziel",
        "Beratung",
        "Projekt",
        "Team",
        "Kunde",
        "Woche",
        "Montag",
        "Freitag",
        "Bericht",
        "Zahlen",
    ];
    let names = [
        "Lena Muster",
        "Jonas Probe",
        "Mara Beispiel",
        "Tom Test",
        "Ich",
    ];
    let mut recs = Vec::new();
    let mut seed: u64 = 7;
    let mut next = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    for m in 0..300 {
        let segs: Vec<Segment> = (0..200)
            .map(|i| {
                let text: Vec<&str> = (0..12).map(|_| words[next() % words.len()]).collect();
                let sp = names[next() % names.len()];
                let track = if sp == "Ich" {
                    TrackKind::Mic
                } else {
                    TrackKind::System
                };
                seg(
                    i as f64 * 9.0,
                    track,
                    sp,
                    &format!("Wir sprechen über {}.", text.join(" ")),
                )
            })
            .collect();
        let day = 1 + m % 28;
        let month = 1 + (m / 28) % 12;
        let id = format!("meeting-2025{month:02}{day:02}-1{:05}-{m:03}", m);
        let at = format!("2025-{month:02}-{day:02}T10:00:00+01:00");
        recs.push(meeting(&root, &paths, &id, &at, note(segs, None), true));
    }
    std::fs::write(
        paths.meetings_dir.join("index.json"),
        serde_json::to_string(&recs).unwrap(),
    )
    .unwrap();
    let ix = Index::open(&paths.index).unwrap();
    let t = std::time::Instant::now();
    sync(&ix, &paths).unwrap();
    println!("sync: {:.1} s", t.elapsed().as_secs_f64());
    // What a person types, letter by letter, plus filters.
    let typed = [
        "Ag",
        "Age",
        "Agen",
        "Agentur",
        "Agentur Fo",
        "Agentur Fotos",
        "vertrag",
        "zahlung",
        "Budget Anzeigen",
    ];
    let mut times = Vec::new();
    for q in typed {
        for person in [None, Some("Lena")] {
            let pq = PassageQuery {
                query: q.into(),
                person: person.map(Into::into),
                limit: 50,
                ..Default::default()
            };
            let t = std::time::Instant::now();
            let r = passages::search(&ix, &pq).unwrap();
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            println!("{q:>16} person={person:?}: {} hits, {ms:.1} ms", r.total);
            times.push(ms);
        }
    }
    let t = std::time::Instant::now();
    let th = passages::thread(&ix, &q("Anzeigen Budget")).unwrap();
    println!(
        "thread: {} steps, {:.1} ms",
        th.steps.len(),
        t.elapsed().as_secs_f64() * 1000.0
    );
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p50 = times[times.len() / 2];
    let max = times[times.len() - 1];
    println!("search: median {p50:.1} ms, max {max:.1} ms");
    assert!(max < 100.0, "a search took {max:.1} ms");
}

#[test]
fn a_single_letter_does_not_match_every_word() {
    let f = fixture("letter");
    // "L-Bank" once matched every word starting with l (503 hits on a real
    // archive): the "D" of "D-Fotos" must not find "Danke", "Dann", "Der".
    let r = passages::search(&f.ix, &q("D-Fotos")).unwrap();
    assert!(r.total > 0);
    for p in &r.passages {
        let text: String = p.parts.iter().map(|x| x.text.as_str()).collect();
        assert!(text.to_lowercase().contains("foto"), "{text}");
    }
}

#[test]
fn turns_with_more_of_the_words_come_first() {
    let f = fixture("rerank");
    // "Fotos" alone is in two turns; "Fotos" and "Agentur" together only in
    // Jonas's. The turn with both words ranks first.
    let r = passages::search(&f.ix, &q("Fotos Agentur")).unwrap();
    let first: String = r.passages[0]
        .parts
        .iter()
        .map(|x| x.text.as_str())
        .collect();
    assert!(
        first.contains("Agentur") && first.contains("Fotos"),
        "{first}"
    );
    // The speaker counts as a word: Lena's turn about the photos first.
    let r = passages::search(&f.ix, &q("Lena Fotos")).unwrap();
    assert_eq!(r.passages[0].speaker.as_deref(), Some("Lena Muster"));
}
