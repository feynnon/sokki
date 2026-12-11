//! Correcting a misheard word in a meeting: the person picks a word in the
//! summary or transcript and writes it right. Sokki replaces it in this
//! meeting's note (title, summary with tasks and decisions, transcript), on
//! request in older meetings, and puts it in the Wörterbuch with the heard
//! form ("Kolibri", heard as "Colibrie"), so future meetings and dictations
//! get it right after recognition (Parakeet takes no word list; measured in
//! `docs/research/fix-word-in-meeting-2026-11.md`). One step back with Undo.

use super::store::{MeetingRecord, MeetingStore};
use crate::settings::{self, HeardAs};
use meeting_core::fix_word::{self, Part};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

/// Where a word stands, for the correction card.
#[derive(Debug, Clone, Serialize, Type)]
pub struct WordPlaces {
    /// In this meeting: title (0 or 1), summary, transcript.
    pub title: u32,
    pub summary: u32,
    pub transcript: u32,
    /// Other meetings with the word, newest first.
    pub others: Vec<OtherMeeting>,
    /// The Mac's spell checker knows the word ("Kosten"): a common word,
    /// so the card changes only the clicked place unless asked.
    pub common_word: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct OtherMeeting {
    pub id: String,
    pub title: String,
    pub started_at: String,
    pub count: u32,
}

/// One occurrence: its part ("title", "summary", "transcript") and its
/// index among the word's occurrences in that part.
#[derive(Debug, Clone, Deserialize, Type)]
pub struct WordPlace {
    pub part: String,
    pub index: u32,
}

#[derive(Debug, Clone, Deserialize, Type)]
pub struct FixWord {
    pub id: String,
    pub from: String,
    pub to: String,
    /// Only this place; `None`: everywhere in this meeting.
    pub only: Option<WordPlace>,
    /// Other meetings to change too (every place there).
    pub also: Vec<String>,
    /// Put `to` in the Wörterbuch, heard as `from`.
    pub dictionary: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct FixedWord {
    /// Places changed, in all meetings.
    pub changed: u32,
    /// Meetings changed.
    pub meetings: u32,
    /// For [`undo`].
    pub undo: u32,
}

struct Undo {
    id: u32,
    notes: Vec<(PathBuf, String)>,
    titles: Vec<(String, Option<String>)>,
    word_added: Option<String>,
    heard_added: Option<String>,
}

static UNDO: Mutex<Vec<Undo>> = Mutex::new(Vec::new());
static NEXT_UNDO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

fn part(p: &str) -> Option<Part> {
    match p {
        "title" => Some(Part::Title),
        "summary" => Some(Part::Summary),
        "transcript" => Some(Part::Transcript),
        _ => None,
    }
}

fn read_note(r: &MeetingRecord) -> Option<(PathBuf, String)> {
    let p = PathBuf::from(r.note_path.as_deref()?);
    let md = std::fs::read_to_string(&p).ok()?;
    Some((p, md))
}

fn write_note(path: &PathBuf, md: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("md.tmp");
    std::fs::write(&tmp, md)?;
    std::fs::rename(&tmp, path)
}

fn common_word(app: &AppHandle, word: &str) -> bool {
    // Several words ("Off Dar") are common only if each one is.
    let langs = settings::get_settings(app).spoken_languages;
    word.split_whitespace().all(|w| spell_known(w, &langs))
}

/// Whether the system's spell checker knows `word` in any of `languages`
/// ("de", "en", …; empty: the user's own languages): NSSpellChecker on the
/// Mac, Windows' spell checker (the one its text boxes use) on Windows.
pub(crate) fn spell_known(word: &str, languages: &[String]) -> bool {
    #[cfg(target_os = "macos")]
    {
        sokki_journal::mac::spell_known(word, languages)
    }
    #[cfg(target_os = "windows")]
    {
        win_spell::known(word, languages)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (word, languages);
        false
    }
}

/// Windows' spell checker (`ISpellCheckerFactory`, Windows 8+). It knows
/// the languages Windows has a dictionary for; a language it lacks counts
/// as not knowing the word.
#[cfg(target_os = "windows")]
mod win_spell {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::S_OK;
    use windows::Win32::Globalization::{
        ISpellCheckerFactory, ISpellingError, SpellCheckerFactory,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };

    /// The tags to try for a language: as given ("de", "de-AT"), then with
    /// its usual region ("de-DE"; "en-US" and "en-GB" for English).
    fn tags(lang: &str) -> Vec<String> {
        let mut out = vec![lang.to_string()];
        if !lang.contains('-') {
            if lang == "en" {
                out.extend(["en-US".to_string(), "en-GB".to_string()]);
            } else {
                out.push(format!("{lang}-{}", lang.to_uppercase()));
            }
        }
        out
    }

    pub fn known(word: &str, languages: &[String]) -> bool {
        let languages: Vec<String> = if languages.is_empty() {
            crate::system_languages::system_languages().to_vec()
        } else {
            languages.to_vec()
        };
        // SAFETY: COM is set up for this thread first; a thread already set
        // up another way answers RPC_E_CHANGED_MODE and COM works there too.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(factory) = CoCreateInstance::<_, ISpellCheckerFactory>(
                &SpellCheckerFactory,
                None,
                CLSCTX_INPROC_SERVER,
            ) else {
                return false;
            };
            let text = HSTRING::from(word);
            for tag in languages.iter().flat_map(|l| tags(l)) {
                let tag = HSTRING::from(tag.as_str());
                if !factory.IsSupported(&tag).is_ok_and(|b| b.as_bool()) {
                    continue;
                }
                let Ok(checker) = factory.CreateSpellChecker(&tag) else {
                    continue;
                };
                let Ok(errors) = checker.Check(&text) else {
                    continue;
                };
                let mut first: Option<ISpellingError> = None;
                if errors.Next(&mut first) == S_OK && first.is_some() {
                    continue;
                }
                return true;
            }
            false
        }
    }
}

pub fn places(app: &AppHandle, id: &str, word: &str) -> Result<WordPlaces, String> {
    let store = app.state::<Arc<MeetingStore>>();
    let record = store.get(id).ok_or("Meeting not found")?;
    let (title, summary, transcript) = read_note(&record)
        .map(|(_, md)| fix_word::count_in_note(&md, word))
        .unwrap_or_default();
    let mut others: Vec<OtherMeeting> = store
        .list()
        .into_iter()
        .filter(|r| r.id != id && !r.sample)
        .filter_map(|r| {
            let (_, md) = read_note(&r)?;
            let (t, s, x) = fix_word::count_in_note(&md, word);
            let count = (t + s + x) as u32;
            (count > 0).then(|| OtherMeeting {
                id: r.id.clone(),
                title: r.title.clone().unwrap_or_default(),
                started_at: r.started_at.clone(),
                count,
            })
        })
        .collect();
    others.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    Ok(WordPlaces {
        title: title as u32,
        summary: summary as u32,
        transcript: transcript as u32,
        others,
        common_word: common_word(app, word),
    })
}

/// The Wörterbuch learns `to`, heard as `from`. Returns what it added, for
/// Undo: (the word, the heard form).
fn learn(app: &AppHandle, from: &str, to: &str) -> (Option<String>, Option<String>) {
    let word_added = crate::dictionary::add_word(app, to).then(|| to.to_string());
    let mut s = settings::get_settings(app);
    let key = |w: &str| w.to_lowercase();
    let mut heard_added = None;
    if key(from) != key(to)
        && !s
            .vocabulary_heard_as
            .iter()
            .any(|h| key(&h.heard) == key(from))
    {
        s.vocabulary_heard_as.push(HeardAs {
            heard: from.to_string(),
            word: to.to_string(),
            source: "correction".into(),
        });
        // A heard form the person once removed counts again: they just
        // fixed it by hand.
        s.vocabulary_rejected.retain(|w| *w != key(from));
        settings::write_settings(app, s);
        heard_added = Some(from.to_string());
    }
    (word_added, heard_added)
}

pub fn fix(app: &AppHandle, req: FixWord) -> Result<FixedWord, String> {
    let from = req.from.trim();
    let to = req.to.split_whitespace().collect::<Vec<_>>().join(" ");
    if from.is_empty() || to.is_empty() {
        return Err("The word is empty.".into());
    }
    let t0 = std::time::Instant::now();
    let store = app.state::<Arc<MeetingStore>>();
    let only = match &req.only {
        Some(p) => Some((part(&p.part).ok_or("Unknown part")?, p.index as usize)),
        None => None,
    };
    let mut undo = Undo {
        id: NEXT_UNDO.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        notes: Vec::new(),
        titles: Vec::new(),
        word_added: None,
        heard_added: None,
    };
    let mut changed = 0u32;
    let mut ids: Vec<String> = Vec::new();
    let targets = std::iter::once((req.id.clone(), only)).chain(
        req.also
            .iter()
            .filter(|a| **a != req.id)
            .map(|a| (a.clone(), None)),
    );
    for (mid, only) in targets {
        let Some(record) = store.get(&mid) else {
            continue;
        };
        let mut n = 0;
        if let Some((path, md)) = read_note(&record) {
            let (new, k) = fix_word::fix_note(&md, from, &to, only);
            if k > 0 {
                write_note(&path, &new).map_err(|e| format!("Saving the note failed: {e}"))?;
                undo.notes.push((path, md));
                n += k;
            }
        }
        let title_too = only.is_none_or(|(p, _)| p == Part::Title);
        if let Some(title) = record.title.as_deref().filter(|_| title_too) {
            let (new, k) = fix_word::replace(title, from, &to);
            if k > 0 {
                store
                    .update(&mid, |r| r.title = Some(new))
                    .map_err(|e| e.to_string())?;
                undo.titles.push((mid.clone(), record.title.clone()));
                // The note's heading counted it already.
                if n == 0 {
                    n += 1;
                }
            }
        }
        if n > 0 {
            changed += n as u32;
            ids.push(mid);
        }
    }
    if req.dictionary {
        (undo.word_added, undo.heard_added) = learn(app, from, &to);
    }
    for id in &ids {
        super::emit_changed(app, id);
    }
    crate::local_index::refresh(app);
    // Counts only: the words are the person's.
    log::info!(
        "fix word: {changed} places in {} meetings, dictionary {}, {:?}",
        ids.len(),
        req.dictionary,
        t0.elapsed()
    );
    let result = FixedWord {
        changed,
        meetings: ids.len() as u32,
        undo: undo.id,
    };
    let mut u = UNDO.lock().unwrap_or_else(|e| e.into_inner());
    u.push(undo);
    let len = u.len();
    if len > 20 {
        u.drain(..len - 20);
    }
    Ok(result)
}

pub fn undo(app: &AppHandle, id: u32) -> Result<(), String> {
    let entry = {
        let mut u = UNDO.lock().unwrap_or_else(|e| e.into_inner());
        let i = u.iter().position(|e| e.id == id).ok_or("Nothing to undo")?;
        u.remove(i)
    };
    for (path, md) in &entry.notes {
        write_note(path, md).map_err(|e| format!("Restoring the note failed: {e}"))?;
    }
    let store = app.state::<Arc<MeetingStore>>();
    let mut ids: Vec<String> = Vec::new();
    for (mid, title) in entry.titles {
        let _ = store.update(&mid, |r| r.title = title);
        ids.push(mid);
    }
    for r in store.list() {
        if entry
            .notes
            .iter()
            .any(|(p, _)| r.note_path.as_deref() == p.to_str())
            && !ids.contains(&r.id)
        {
            ids.push(r.id);
        }
    }
    if let Some(w) = &entry.word_added {
        crate::dictionary::remove_word(app, w);
    }
    if let Some(h) = &entry.heard_added {
        let mut s = settings::get_settings(app);
        s.vocabulary_heard_as
            .retain(|x| !x.heard.eq_ignore_ascii_case(h));
        settings::write_settings(app, s);
    }
    for id in &ids {
        super::emit_changed(app, id);
    }
    crate::local_index::refresh(app);
    log::info!("fix word: undone ({} notes)", entry.notes.len());
    Ok(())
}
