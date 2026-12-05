//! A program that may not read the notes folder (macOS blocks ~/Documents for
//! an app that was never allowed in, e.g. an AI client that started
//! `sokki mcp`) must not change what the index holds: unreadable is not
//! deleted, and not "no longer private". Made-up data.
#![cfg(unix)]

use sokki_index::{sync, Index, Paths};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> (PathBuf, Paths) {
    let root = std::env::temp_dir().join(format!("sokki-unreadable-{name}-{}", std::process::id()));
    unlock(&root.join("notes"));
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

fn mode(dir: &Path, bits: u32) {
    if dir.exists() {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(bits)).unwrap();
    }
}

fn lock(dir: &Path) {
    mode(dir, 0o000);
}

fn unlock(dir: &Path) {
    mode(dir, 0o755);
}

fn count(ix: &Index, kind: &str) -> i64 {
    let sql = format!("SELECT count(*) AS n FROM sources WHERE kind = '{kind}'");
    sokki_index::sql::run(&ix.path, &sql, 1).unwrap()["rows"][0]["n"]
        .as_i64()
        .unwrap()
}

#[test]
fn notes_that_cannot_be_read_stay_in_the_index() {
    let (root, paths) = fixture("keep");
    let ix = Index::open(&paths.index).unwrap();
    sync(&ix, &paths).unwrap();
    let meetings = count(&ix, "meeting");
    assert!(meetings >= 3);
    lock(&root.join("notes"));
    let r = sync(&ix, &paths);
    unlock(&root.join("notes"));
    let r = r.unwrap();
    assert_eq!(r.removed, 0, "{r:?}");
    assert_eq!(count(&ix, "meeting"), meetings);
    assert!(!r.errors.is_empty(), "the failed reads are reported");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_private_note_that_cannot_be_read_keeps_its_own_notes_out() {
    let (root, paths) = fixture("private");
    let id = sokki_index::fixtures::MEETINGS[0];
    let note = std::fs::read_dir(root.join("notes"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains(id)))
        .unwrap();
    let md = std::fs::read_to_string(&note).unwrap();
    std::fs::write(&note, md.replacen("---\n", "---\nprivate: true\n", 1)).unwrap();
    let ix = Index::open(&paths.index).unwrap();
    sync(&ix, &paths).unwrap();
    assert_eq!(count(&ix, "notes"), 0, "private: own notes left out");
    lock(&root.join("notes"));
    let r = sync(&ix, &paths);
    unlock(&root.join("notes"));
    r.unwrap();
    assert_eq!(count(&ix, "notes"), 0, "unreadable is not 'not private'");
    let _ = std::fs::remove_dir_all(&root);
}
