//! The coach's marks: coach.jsonl in the made-up fixture, indexed by sync,
//! read as patterns, per person and per meeting; feedback hides a mark;
//! a renamed speaker's marks follow the new name. Made-up data only.

use sokki_index::coach::{self, CoachMark};
use sokki_index::fixtures::MEETINGS;
use sokki_index::{sync, sync_meeting, Index, Paths};
use std::path::PathBuf;

fn fixture(name: &str) -> (PathBuf, Paths) {
    let root = std::env::temp_dir().join(format!("sokki-coach-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    sokki_index::fixtures::write(&root).unwrap();
    let paths = Paths {
        index: root.join("index.sqlite"),
        meetings_dir: root.join("meetings"),
        history_db: Some(root.join("history.db")),
        user_name: "Ich".into(),
        voice_profiles: Some(root.join("voice-profiles.json")),
        tag_rules: Default::default(),
    };
    (root, paths)
}

fn count(ix: &Index, sql: &str) -> i64 {
    ix.conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn sync_fills_the_coach_tables() {
    let (root, p) = fixture("sync");
    let ix = Index::open(&p.index).unwrap();
    sync(&ix, &p).unwrap();
    assert_eq!(count(&ix, "SELECT count(*) FROM coach_marks"), 5);
    assert_eq!(count(&ix, "SELECT count(*) FROM coach_runs"), 2);
    assert_eq!(
        count(
            &ix,
            "SELECT count(*) FROM coach_marks WHERE person_id = 'me'"
        ),
        3
    );
    assert_eq!(
        count(
            &ix,
            "SELECT count(*) FROM coach_marks WHERE person_id = 'tom-muster'"
        ),
        1
    );
    // The third meeting is still to read.
    assert_eq!(
        coach::unread_meetings(&ix).unwrap(),
        vec![MEETINGS[2].to_string()]
    );

    // Two takes_task in two meetings: not yet a pattern.
    let o = coach::overview(&ix, None).unwrap();
    assert_eq!(o.meetings_read, 2);
    assert_eq!(o.unread, 1);
    let tt = o.patterns.iter().find(|p| p.code == "takes_task").unwrap();
    assert_eq!((tt.count, tt.meetings, tt.shown), (2, 2, false));
    assert!(!tt.positive);
    // Newest meeting first, with what was said before.
    assert_eq!(tt.examples[0].meeting_id, MEETINGS[1]);
    assert_eq!(
        tt.examples[1].before_speaker.as_deref(),
        Some("Jana Beispiel")
    );
    assert!(o
        .people
        .iter()
        .any(|x| x.person_id == "tom-muster" && x.shared == 1));

    // A third one in the third meeting: now it is.
    let dir = p.meetings_dir.join(MEETINGS[2]);
    coach::write_marks(
        &dir,
        &[CoachMark {
            code: "takes_task".into(),
            at_ms: 0,
            speaker: "Ich".into(),
            speaker_id: Some("s1".into()),
            person_id: Some("me".into()),
            quote: "Let's go through the onboarding numbers.".into(),
            model: "test".into(),
            created_at: "2026-11-20T10:00:00+01:00".into(),
            feedback: None,
        }],
    )
    .unwrap();
    sync_meeting(&ix, &p, MEETINGS[2]).unwrap();
    let o = coach::overview(&ix, None).unwrap();
    let tt = o.patterns.iter().find(|p| p.code == "takes_task").unwrap();
    assert_eq!((tt.count, tt.meetings, tt.shown), (3, 3, true));
    assert_eq!(o.unread, 0);

    // You and Tom: takes_task once with him, twice otherwise; his own mark.
    let v = coach::person(&ix, "tom-muster", None).unwrap();
    assert_eq!(v.name, "Tom Muster");
    assert_eq!((v.shared_meetings, v.other_meetings), (1, 2));
    let mine = v.mine.iter().find(|p| p.code == "takes_task").unwrap();
    assert_eq!(
        (mine.with_count, mine.else_count, mine.else_meetings),
        (1, 2, 2)
    );
    assert_eq!(v.theirs.len(), 1);
    assert_eq!(v.theirs[0].code, "takes_task");
    assert!(!v.theirs[0].shown);

    // Margin notes of one meeting, in order; "Trifft nicht zu" hides one.
    let m = coach::meeting_marks(&ix, MEETINGS[0]).unwrap();
    assert_eq!(
        m.iter().map(|x| x.at_ms as i64).collect::<Vec<_>>(),
        vec![0, 65_000, 81_000]
    );
    assert!(m[0].is_me && !m[2].is_me);
    let d0 = p.meetings_dir.join(MEETINGS[0]);
    assert!(coach::set_feedback(&d0, 65_000, "takes_task", Some(coach::FEEDBACK_WRONG)).unwrap());
    sync_meeting(&ix, &p, MEETINGS[0]).unwrap();
    assert_eq!(coach::meeting_marks(&ix, MEETINGS[0]).unwrap().len(), 2);
    let o = coach::overview(&ix, None).unwrap();
    assert_eq!(
        o.patterns
            .iter()
            .find(|p| p.code == "takes_task")
            .unwrap()
            .count,
        2
    );

    // A rebuild keeps everything: the files are the truth.
    sokki_index::rebuild(&ix, &p).unwrap();
    assert_eq!(count(&ix, "SELECT count(*) FROM coach_marks"), 6);
    assert_eq!(
        count(
            &ix,
            "SELECT count(*) FROM coach_marks WHERE feedback = 'wrong'"
        ),
        1
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_speaker_named_later_takes_the_marks_along() {
    let (root, p) = fixture("rename");
    let ix = Index::open(&p.index).unwrap();
    sync(&ix, &p).unwrap();
    assert_eq!(
        count(
            &ix,
            "SELECT count(*) FROM coach_marks WHERE speaker = 'Speaker 3' AND person_id IS NULL"
        ),
        1
    );
    // Name "Speaker 3" in the note and in segments.jsonl, as the app does.
    let record = sokki_index::sync::records(&p.meetings_dir)
        .into_iter()
        .find(|r| r.id == MEETINGS[0])
        .unwrap();
    let note = PathBuf::from(record.note_path.unwrap());
    let md = std::fs::read_to_string(&note)
        .unwrap()
        .replace("Speaker 3", "Kai Beispiel");
    std::fs::write(&note, md).unwrap();
    let seg = p.meetings_dir.join(MEETINGS[0]).join("segments.jsonl");
    let lines = std::fs::read_to_string(&seg)
        .unwrap()
        .replace("Speaker 3", "Kai Beispiel");
    std::fs::write(&seg, lines).unwrap();
    sync_meeting(&ix, &p, MEETINGS[0]).unwrap();
    assert_eq!(
        count(
            &ix,
            "SELECT count(*) FROM coach_marks WHERE person_id = 'kai-beispiel'"
        ),
        1
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_profile_reads_the_newest_meetings_the_person_spoke_in() {
    let (root, p) = fixture("recent");
    let ix = Index::open(&p.index).unwrap();
    sync(&ix, &p).unwrap();
    let all = coach::recent_meetings(&ix, 20).unwrap();
    assert!(!all.is_empty());
    // Newest first, each with the person's own turns.
    let starts: Vec<i64> = all.iter().filter_map(|m| m.started_ms).collect();
    assert!(starts.windows(2).all(|w| w[0] >= w[1]), "{starts:?}");
    for m in &all {
        let turns = coach::meeting_turns(&ix, &m.id).unwrap();
        assert!(turns.iter().any(|t| t.person_id.as_deref() == Some("me")), "{}", m.id);
    }
    assert_eq!(coach::recent_meetings(&ix, 1).unwrap(), all[..1].to_vec());
    let _ = std::fs::remove_dir_all(root);
}
