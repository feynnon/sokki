//! After a speaker is named again, the summary follows, in the background
//! (Robin, 3 Dec 2026: the transcript said B, the summary still A). The
//! steps are in [`meeting_core::summary_names`]; this runs them one meeting
//! at a time, shows "updating" on the meeting while they run, and writes
//! the result only when nothing changed the summary meanwhile (an undo, a
//! hand edit). The notes are not mailed again: a meeting mailed already
//! keeps the mail as it went.

use super::store::MeetingStore;
use meeting_core::summary_names::{self, Plan, Rename};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

/// One summary at a time; the next waits.
static QUEUE: Mutex<()> = Mutex::new(());

/// Jobs waiting or running, per meeting, so "updating" ends with the last.
static PENDING: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);

fn pending(id: &str, delta: isize) -> usize {
    let mut p = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    let map = p.get_or_insert_with(HashMap::new);
    let n = map.entry(id.to_string()).or_insert(0);
    *n = (*n as isize + delta).max(0) as usize;
    let left = *n;
    if left == 0 {
        map.remove(id);
    }
    left
}

/// Speaker `from` of meeting `id` is now `to` (note and transcript renamed
/// already). `merge`: `to` spoke in the meeting before. Returns at once.
pub fn after_rename(app: &AppHandle, id: &str, from: &str, to: &str, merge: bool) {
    let (from, to) = (from.trim().to_string(), to.trim().to_string());
    if from == to || sokki_engine::speakers::is_placeholder(&from) || from.is_empty() {
        // "Speaker 2" is replaced word by word with the transcript.
        return;
    }
    let store = app.state::<Arc<MeetingStore>>().inner().clone();
    if store.get(id).and_then(|r| r.note_path).is_none() {
        return;
    }
    pending(id, 1);
    let _ = store.update(id, |r| {
        r.summary_updating = true;
        // "Vorherige zurück" would bring the old name back.
        if r.summary_redo != Some(super::store::SummaryRedo::Running) {
            r.summary_redo = None;
        }
    });
    super::emit_changed(app, id);
    let (app, id) = (app.clone(), id.to_string());
    let rename = Rename { from, to, merge };
    let spawned = std::thread::Builder::new()
        .name(format!("summary-names-{id}"))
        .spawn({
            let app = app.clone();
            let id = id.clone();
            move || {
                super::priority::follow_recording();
                let _turn = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(&app, &store, &id, &rename)
                }));
                match result {
                    Ok(Ok(true)) => crate::local_index::sync_meeting(&app, &id),
                    Ok(Ok(false)) => {}
                    Ok(Err(e)) => log::warn!("Meeting {id}: summary not brought along: {e:#}"),
                    Err(_) => log::error!("Meeting {id}: bringing the summary along panicked"),
                }
                finish(&app, &store, &id);
            }
        });
    if spawned.is_err() {
        log::warn!("Meeting {id}: no thread to bring the summary along");
        let store = app.state::<Arc<MeetingStore>>().inner().clone();
        finish(&app, &store, &id);
    }
}

fn finish(app: &AppHandle, store: &MeetingStore, id: &str) {
    if pending(id, -1) == 0 {
        let _ = store.update(id, |r| r.summary_updating = false);
    }
    super::emit_changed(app, id);
}

/// One rename's summary. Returns whether the note changed.
fn run(app: &AppHandle, store: &MeetingStore, id: &str, rename: &Rename) -> anyhow::Result<bool> {
    use anyhow::Context;
    let started = std::time::Instant::now();
    let record = store.get(id).context("Meeting not found")?;
    let path = record.note_path.clone().context("No note")?;
    let path = Path::new(&path);
    let dir = store.audio_dir(id);
    let md =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let hand_edited = sokki_engine::speakers::summary_edited(&dir, &md);
    let transcript = meeting_core::note::transcript_from_note(&md);
    let plan = summary_names::plan(rename, &summary_names::summary_text(&md), &transcript);
    // The model waits for a meeting being processed, like a summary does.
    let _turn = matches!(plan, Plan::Model(_)).then(super::process::processing_turn);
    let settings = super::process::engine_settings(&crate::settings::get_settings(app));
    let outcome = sokki_engine::process::summary_after_rename(&md, rename, hand_edited, &settings);
    drop(_turn);
    if let Some(e) = &outcome.model_error {
        log::warn!("Meeting {id}: summary model pass after a rename: {e}");
    }
    let Some(change) = outcome.change.as_ref() else {
        log::info!("Meeting {id}: the summary doesn't name the renamed speaker");
        return Ok(false);
    };
    let _naming = super::voices::naming_lock();
    // An undo (or another naming) since: the speaker isn't `to` any more.
    let now = store.get(id).context("Meeting not found")?;
    if !now.speakers.iter().any(|s| *s == rename.to)
        || now.speakers.iter().any(|s| *s == rename.from)
    {
        log::info!("Meeting {id}: the naming was undone; the summary stays");
        return Ok(false);
    }
    let path = now.note_path.clone().context("No note")?;
    let path = Path::new(&path);
    let current =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let Some(new) = summary_names::apply(&current, &outcome.based_on, change) else {
        log::info!("Meeting {id}: the summary changed meanwhile; left as it is");
        return Ok(false);
    };
    let tmp = path.with_extension("md.tmp");
    std::fs::write(&tmp, &new).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("replacing {}", path.display()))?;
    if !hand_edited {
        sokki_engine::speakers::mark_summary(&dir, &new);
    }
    log::info!(
        "Meeting {id}: summary follows a renamed speaker ({}, {:?}) in {} ms{}",
        outcome.how.as_str(),
        plan,
        started.elapsed().as_millis(),
        if now.mailed.is_some() {
            "; the notes went out by mail before and are not sent again"
        } else {
            ""
        }
    );
    Ok(true)
}
