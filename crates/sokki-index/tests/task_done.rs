//! Ticking a task in a meeting's note says whether the box changed, so the
//! Aufgaben page's hand-over only undoes its own tick. Made-up data only.

use sokki_index::write::task_set_done;
use sokki_index::{sync, Index, Paths};

#[test]
fn a_tick_reports_whether_the_box_changed() {
    let root = std::env::temp_dir().join(format!("sokki-task-done-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    sokki_index::fixtures::write(&root).unwrap();
    let p = Paths {
        index: root.join("index.sqlite"),
        meetings_dir: root.join("meetings"),
        history_db: Some(root.join("history.db")),
        user_name: "Ich".into(),
        voice_profiles: Some(root.join("voice-profiles.json")),
        tag_rules: Default::default(),
    };
    let id = sokki_index::fixtures::MEETINGS[0];
    let note = sync::records(&p.meetings_dir)
        .into_iter()
        .find(|r| r.id == id)
        .and_then(|r| r.note_path)
        .expect("the fixture meeting has a note");
    let md = std::fs::read_to_string(&note).unwrap();
    std::fs::write(
        &note,
        format!(
            "{md}\n## Aufgaben\n\n- [ ] **Ich**: Muster bestellen\n- [x] **Ich**: Raum buchen\n"
        ),
    )
    .unwrap();
    let ix = Index::open(&p.index).unwrap();
    sync(&ix, &p).unwrap();

    let at = task_set_done(&ix, &p, id, "Muster bestellen", true, None).unwrap();
    assert!(at.is_some());
    assert_eq!(
        task_set_done(&ix, &p, id, "Muster bestellen", true, None).unwrap(),
        None
    );
    assert_eq!(
        task_set_done(&ix, &p, id, "Raum buchen", true, None).unwrap(),
        None
    );
    assert_eq!(
        task_set_done(&ix, &p, id, "Muster bestellen", false, at).unwrap(),
        at
    );
    assert!(task_set_done(&ix, &p, id, "Gibt es nicht", true, None).is_err());
    let _ = std::fs::remove_dir_all(&root);
}
