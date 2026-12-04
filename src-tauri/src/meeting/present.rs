//! People who were in a meeting but said nothing, added by hand (Robin,
//! 4 Dec 2026: "Da wurde eine Person spontan zum Meeting dazugeholt, war
//! nicht in den Mails. Sie hat auch quasi nichts gesagt"). They are not
//! speakers: the transcript, the voices and the summary stay as they are.
//! They go into the note's participants (search, tags, workflows) and,
//! with an address, into the notes mail like a named speaker
//! (`mail::speaker_addresses` reads [`MeetingRecord::people`]).

use super::store::{MeetingRecord, MeetingStatus, MeetingStore};
use anyhow::{bail, Context, Result};
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

fn store(app: &AppHandle) -> Arc<MeetingStore> {
    app.state::<Arc<MeetingStore>>().inner().clone()
}

/// Someone Sokki may suggest for meeting `id`: invited to it, but not in
/// it yet (neither a speaker nor added).
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct Invited {
    pub name: String,
    pub email: Option<String>,
}

/// The meeting's invitees who are neither a speaker nor added yet.
pub fn invited(app: &AppHandle, id: &str) -> Vec<Invited> {
    let store = store(app);
    let Some(r) = store.get(id) else {
        return Vec::new();
    };
    let people = r.people();
    let mut out: Vec<Invited> = Vec::new();
    for i in super::voices::invitees(&store, &r).unwrap_or_default() {
        if i.is_me {
            continue;
        }
        let Some(name) = i
            .name
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty())
        else {
            continue;
        };
        let name = super::voices::person_name(app, &name);
        if people.contains(&name) || out.iter().any(|o| o.name == name) {
            continue;
        }
        out.push(Invited {
            name,
            email: i.email,
        });
    }
    out
}

/// Adds `name` to meeting `id` as there without speaking, with `emails`
/// for the person when given (kept on their profile, as the speaker card
/// does). Someone who is in the meeting already stays as they are.
pub fn add(app: &AppHandle, id: &str, name: &str, emails: Vec<String>) -> Result<MeetingRecord> {
    let _naming = super::voices::naming_lock();
    let store = store(app);
    let r = store.get(id).context("Meeting not found")?;
    if !matches!(r.status, MeetingStatus::Done) {
        bail!("The meeting isn't done yet.");
    }
    let name = super::voices::person_name(app, name.trim());
    if name.is_empty() {
        bail!("The name is empty.");
    }
    if !emails.is_empty() {
        super::voices::set_emails(app, &name, emails)?;
    }
    if r.people().contains(&name) {
        return Ok(r);
    }
    let r = store.update(id, |r| r.present.push(name.clone()))?;
    edit_note(&store, &r, |md| {
        meeting_core::note::add_participant_in_markdown(md, &name)
    });
    log::info!("Meeting {id}: a person who didn't speak was added by hand");
    super::emit_changed(app, id);
    crate::local_index::refresh(app);
    Ok(r)
}

/// Takes `name`, added by hand, out of meeting `id` again.
pub fn remove(app: &AppHandle, id: &str, name: &str) -> Result<MeetingRecord> {
    let _naming = super::voices::naming_lock();
    let store = store(app);
    let r = store.get(id).context("Meeting not found")?;
    if !r.present.iter().any(|p| p == name) {
        bail!("{name} wasn't added to this meeting by hand.");
    }
    let r = store.update(id, |r| r.present.retain(|p| p != name))?;
    if !r.speakers.iter().any(|s| s == name) {
        edit_note(&store, &r, |md| {
            meeting_core::note::remove_participant_in_markdown(md, name)
        });
    }
    log::info!("Meeting {id}: a person added by hand was taken out");
    super::emit_changed(app, id);
    crate::local_index::refresh(app);
    Ok(r)
}

/// Writes everyone added by hand into the note again, after processing
/// wrote it anew (a reprocess renders the participants from the transcript).
pub fn write_into_note(store: &MeetingStore, r: &MeetingRecord) {
    if r.present.is_empty() {
        return;
    }
    edit_note(store, r, |md| {
        r.present.iter().fold(md.to_string(), |md, name| {
            meeting_core::note::add_participant_in_markdown(&md, name)
        })
    });
}

fn edit_note(store: &MeetingStore, r: &MeetingRecord, f: impl FnOnce(&str) -> String) {
    let Some(path) = r.note_path.as_deref().map(Path::new) else {
        return;
    };
    let Ok(md) = std::fs::read_to_string(path) else {
        log::warn!(
            "Meeting {}: note unreadable, participants not updated",
            r.id
        );
        return;
    };
    let new = f(&md);
    if new == md {
        return;
    }
    let dir = store.audio_dir(&r.id);
    if let Err(e) = sokki_engine::speakers::write_note_keeping_mark(&dir, path, &md, &new) {
        log::warn!("Meeting {}: writing the participants failed: {e}", r.id);
    }
}
