//! "Neu zusammenfassen" on a meeting that has a summary (Robin, 7 Dec 2026:
//! change the prompt, write the summary again, quickly). The note stays
//! readable while the model writes; the summary it replaces is kept next to
//! the meeting's audio for "Vorherige zurück". Nothing is mailed or posted
//! again, and no workflow runs a second time.

use super::store::{MeetingStatus, MeetingStore, SummaryRedo};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

const PREVIOUS_FILE: &str = "summary-previous.json";

#[derive(Serialize, Deserialize)]
struct Previous {
    /// The whole note as it was; only its summary comes back.
    note: String,
    model: Option<String>,
}

/// Starts the rewrite and returns at once: the meeting says "running".
pub fn start(app: &AppHandle, id: &str) -> Result<(), String> {
    let store = app.state::<Arc<MeetingStore>>().inner().clone();
    let record = store.get(id).ok_or("Meeting not found")?;
    if record.status != MeetingStatus::Done || record.note_path.is_none() {
        return Err("This meeting has no note yet.".into());
    }
    if record.summary_missing.is_some() {
        // No summary to replace: the usual way adds one.
        super::process::spawn_summarize(app.clone(), id.to_string(), true);
        return Ok(());
    }
    if record.summary_redo == Some(SummaryRedo::Running) {
        return Ok(());
    }
    store
        .update(id, |r| r.summary_redo = Some(SummaryRedo::Running))
        .map_err(|e| e.to_string())?;
    super::emit_changed(app, id);
    let (app, id) = (app.clone(), id.to_string());
    std::thread::Builder::new()
        .name(format!("summary-redo-{id}"))
        .spawn(move || {
            super::priority::follow_recording();
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&app, &store, &id)));
            let state = match result {
                Ok(Ok(())) => SummaryRedo::Done,
                Ok(Err(e)) => {
                    log::warn!("Meeting {id}: writing the summary again failed: {e:#}");
                    SummaryRedo::Failed
                }
                Err(_) => {
                    log::error!("Meeting {id}: writing the summary again panicked");
                    SummaryRedo::Failed
                }
            };
            let _ = store.update(&id, |r| r.summary_redo = Some(state));
            if state == SummaryRedo::Done {
                crate::local_index::sync_meeting(&app, &id);
            }
            super::emit_changed(&app, &id);
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn run(app: &AppHandle, store: &MeetingStore, id: &str) -> Result<()> {
    let started = std::time::Instant::now();
    let path = store.get(id).and_then(|r| r.note_path).context("No note")?;
    let md = std::fs::read_to_string(&path).with_context(|| format!("reading {path}"))?;
    let all = crate::settings::get_settings(app);
    // A meeting being processed goes first.
    let turn = super::process::processing_turn();
    let engine = super::process::engine_settings(&all);
    let _ = sokki_engine::llm::prepare(&engine.llm, &engine.user_name).join();
    let rewrite = sokki_engine::rewrite_summary(&md, &engine);
    drop(turn);
    super::process::count_summary(app, &all.meetings, rewrite.is_ok());
    let rewrite = rewrite?;

    // Into the note as it is now: a name or a word fixed meanwhile stays.
    let _naming = naming_lock();
    let record = store.get(id).context("Meeting not found")?;
    let path = record.note_path.context("No note")?;
    let path = Path::new(&path);
    let current =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let new = rewrite
        .apply(&current)
        .context("the note has no summary sections")?;
    let dir = store.audio_dir(id);
    std::fs::create_dir_all(&dir)?;
    let previous = Previous {
        note: current,
        model: record.summary_model,
    };
    std::fs::write(dir.join(PREVIOUS_FILE), serde_json::to_string(&previous)?)
        .context("keeping the summary from before")?;
    replace_file(path, &new)?;
    sokki_engine::speakers::mark_summary(&dir, &new);
    store.update(id, |r| {
        r.summary_model = Some(rewrite.summary_model.clone())
    })?;
    log::info!(
        "Meeting {id}: summary written again in {} ms",
        started.elapsed().as_millis()
    );
    Ok(())
}

/// "Vorherige zurück": the summary from before the rewrite.
pub fn restore(app: &AppHandle, id: &str) -> Result<(), String> {
    let store = app.state::<Arc<MeetingStore>>().inner().clone();
    restore_in(&store, id).map_err(|e| format!("{e:#}"))?;
    crate::local_index::sync_meeting(app, id);
    super::emit_changed(app, id);
    Ok(())
}

fn restore_in(store: &MeetingStore, id: &str) -> Result<()> {
    let _naming = naming_lock();
    let record = store.get(id).context("Meeting not found")?;
    let path = record.note_path.context("No note")?;
    let path = Path::new(&path);
    let dir = store.audio_dir(id);
    let kept = dir.join(PREVIOUS_FILE);
    let previous: Previous = serde_json::from_str(
        &std::fs::read_to_string(&kept).context("there is no summary from before")?,
    )?;
    let current =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let back = meeting_core::summary_names::restore_summary_sections(&current, &previous.note)
        .context("the note has no summary sections")?;
    let back = meeting_core::note::footer_from(&back, &previous.note);
    replace_file(path, &back)?;
    sokki_engine::speakers::mark_summary(&dir, &back);
    store.update(id, |r| {
        r.summary_model = previous.model.clone();
        r.summary_redo = None;
    })?;
    let _ = std::fs::remove_file(kept);
    Ok(())
}

/// Writes next to the note, then replaces it in one step.
fn replace_file(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension("md.tmp");
    std::fs::write(&tmp, text).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("replacing {}", path.display()))
}

/// Holds off a speaker naming while the note is rewritten (`voices.rs`,
/// macOS-only); elsewhere nothing names speakers.
#[cfg(meetings)]
fn naming_lock() -> std::sync::MutexGuard<'static, ()> {
    super::voices::naming_lock()
}
#[cfg(not(meetings))]
fn naming_lock() {}
