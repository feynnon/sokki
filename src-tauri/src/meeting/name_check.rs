//! Names the summary's model corrected (`meeting_core::name_check`): kept
//! on the meeting, learned for later meetings and dictation, and taken
//! back or made again from the line under the summary (design A3, Robin
//! 18.12.2026: "lantern → Lanternly · Rückgängig").
//!
//! Learning has two tiers. A heard form that is no word ("calendarly")
//! becomes an exact "heard as" fix (source `name_check`). A real word
//! ("lantern" for Lanternly) is never replaced blindly: it is kept as a
//! hint (source `name_hint`) that the summary's model reads as a confusion
//! to watch for, and decides by context. Taking a fix back forgets both.
//! What the person removed in the Wörterbuch (`vocabulary_rejected`) is
//! never learned again.

use serde::{Deserialize, Serialize};
use specta::Type;

/// One corrected name, as the meeting keeps it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
pub struct NameFixRecord {
    /// What the transcript said, e.g. "calendarly".
    pub heard: String,
    /// The name written now, e.g. "Calendly".
    pub name: String,
    /// "company", "product", "place", "public person" or "other".
    pub kind: String,
    /// The model looked it up on the web.
    pub searched: bool,
    /// Places changed in the transcript (0 for a real word: the transcript
    /// keeps it, only the summary has the name).
    pub transcript: u32,
    /// Applied: the name's places in the note's transcript that Sokki
    /// wrote. Undone: the heard form's places the undo put back (indices
    /// as `fix_word::fix_note` counts them).
    pub at: Vec<u32>,
    /// Taken back by the person.
    #[serde(default)]
    pub undone: bool,
    /// Undone: the heard form's places in the summary the undo put back.
    #[serde(default)]
    pub summary_at: Vec<u32>,
    /// Undone: the undo put the heard form back into the title.
    #[serde(default)]
    pub title_undone: bool,
    /// What Sokki learned from it: "exact", "hint" or "" (known already).
    #[serde(default)]
    pub learned: String,
    /// The name was added to the Wörterbuch by this fix.
    #[serde(default)]
    pub word_added: bool,
}

impl NameFixRecord {
    fn applied(&self) -> meeting_core::name_check::AppliedFix {
        meeting_core::name_check::AppliedFix {
            heard: self.heard.clone(),
            name: self.name.clone(),
            kind: self.kind.clone(),
            searched: self.searched,
            transcript: self.transcript,
            summary: 0,
            at: self.at.iter().map(|&i| i as usize).collect(),
            undone: self.undone,
            summary_at: self.summary_at.iter().map(|&i| i as usize).collect(),
            title_undone: self.title_undone,
        }
    }

    /// Takes the places and state from the core's fix after undo or redo.
    fn take(&mut self, f: &meeting_core::name_check::AppliedFix) {
        self.at = f.at.iter().map(|&i| i as u32).collect();
        self.summary_at = f.summary_at.iter().map(|&i| i as u32).collect();
        self.title_undone = f.title_undone;
        self.undone = f.undone;
    }
}

/// Whether a heard form is made of real words, so it may also be meant
/// as itself ("lantern"): then it is only a hint, never an exact fix.
pub fn is_real_word(heard: &str, known: impl Fn(&str) -> bool) -> bool {
    meeting_core::name_check::is_real_word(heard, &known)
}

/// The confusions a names check learned, heard form first, for the
/// summary's model to watch for (exact ones and hints alike). They never
/// change a meeting's transcript by themselves: only the model's own fixes
/// do, and those show under the summary.
pub fn watch_pairs(heard_as: &[crate::settings::HeardAs]) -> Vec<(String, String)> {
    heard_as
        .iter()
        .filter(|h| h.source == "name_check" || h.source == "name_hint")
        .map(|h| (h.heard.clone(), h.word.clone()))
        .collect()
}

/// The same fix in the meeting's record before it was processed again
/// (same heard form and name): its undo and Wörterbuch word carry over.
fn earlier<'a>(
    previous: &'a [NameFixRecord],
    heard: &str,
    name: &str,
) -> Option<&'a NameFixRecord> {
    previous.iter().find(|p| p.heard == heard && p.name == name)
}

/// Whether the person removed `word` in the Wörterbuch (kept lowercase).
fn rejected(rejected: &[String], word: &str) -> bool {
    let key = word.trim().to_lowercase();
    rejected.iter().any(|r| r.trim().to_lowercase() == key)
}

/// Adds a learned pair to `list` unless the heard form is there already or
/// the person removed it (`rejected`). Returns what was learned: "exact",
/// "hint" or "".
fn learn_pair(
    list: &mut Vec<crate::settings::HeardAs>,
    rejected_words: &[String],
    heard: &str,
    name: &str,
    real_word: bool,
    meeting: &str,
) -> String {
    let key = heard.to_lowercase();
    if key == name.to_lowercase()
        || rejected(rejected_words, heard)
        // A word removed in the Wörterbuch doesn't come back as a pair.
        || rejected(rejected_words, name)
        || list.iter().any(|h| h.heard.to_lowercase() == key)
    {
        return String::new();
    }
    let source = if real_word { "name_hint" } else { "name_check" };
    list.push(crate::settings::HeardAs {
        heard: heard.to_string(),
        word: name.to_string(),
        source: source.into(),
        meeting: (!meeting.is_empty()).then(|| meeting.to_string()),
    });
    if real_word { "hint" } else { "exact" }.to_string()
}

/// `now` (the list as stored this moment) with what this call changed
/// between `before` and `after`: pairs it added go in, pairs it removed go,
/// everything else someone changed meanwhile stays.
fn merge_heard_as(
    now: &[crate::settings::HeardAs],
    before: &[crate::settings::HeardAs],
    after: &[crate::settings::HeardAs],
) -> Vec<crate::settings::HeardAs> {
    let mut out: Vec<crate::settings::HeardAs> = now
        .iter()
        .filter(|h| !(before.contains(h) && !after.contains(h)))
        .cloned()
        .collect();
    for h in after {
        if !before.contains(h) && !out.contains(h) {
            out.push(h.clone());
        }
    }
    out
}

/// Removes what a fix taught.
/// Taking a fix back in any meeting forgets the pair a names check
/// learned for it, also when an earlier meeting taught it.
fn forget_pair(list: &mut Vec<crate::settings::HeardAs>, fix: &NameFixRecord) {
    let key = fix.heard.to_lowercase();
    list.retain(|h| {
        !(h.heard.to_lowercase() == key
            && h.word == fix.name
            && (h.source == "name_check" || h.source == "name_hint"))
    });
}

#[cfg(meetings)]
pub use host::*;

#[cfg(meetings)]
mod host {
    use super::*;
    use crate::meeting::store::MeetingStore;
    use crate::settings;
    use std::sync::{Arc, Mutex};
    use tauri::{AppHandle, Manager};

    /// One undo or redo at a time: each reads and writes the note, the
    /// record and the settings whole.
    static BUSY: Mutex<()> = Mutex::new(());

    /// After a meeting is processed: keeps the fixes and learns them.
    pub fn learn(
        app: &AppHandle,
        title: &str,
        fixes: &[meeting_core::name_check::AppliedFix],
        previous: &[NameFixRecord],
    ) -> (Vec<NameFixRecord>, Vec<u32>) {
        if fixes.is_empty() {
            return (Vec::new(), Vec::new());
        }
        // Fixes the person took back before this reprocessing: taken back
        // again once the record is saved (`set_undone`), never learned.
        let mut again = Vec::new();
        let _busy = BUSY.lock().unwrap_or_else(|p| p.into_inner());
        let mut s = settings::get_settings(app);
        let before = s.vocabulary_heard_as.clone();
        let langs = s.spoken_languages.clone();
        let refused = s.vocabulary_rejected.clone();
        let mut out = Vec::new();
        for (i, f) in fixes.iter().enumerate() {
            let was = earlier(previous, &f.heard, &f.name);
            if was.is_some_and(|w| w.undone) {
                again.push(i as u32);
            }
            let real = is_real_word(&f.heard, |w| crate::meeting::fix_word::is_word(w, &langs));
            let learned = if was.is_some_and(|w| w.undone) {
                String::new()
            } else {
                learn_pair(
                    &mut s.vocabulary_heard_as,
                    &refused,
                    &f.heard,
                    &f.name,
                    real,
                    title,
                )
            };
            out.push(NameFixRecord {
                heard: f.heard.clone(),
                name: f.name.clone(),
                kind: f.kind.clone(),
                searched: f.searched,
                transcript: f.transcript,
                at: f.at.iter().map(|&i| i as u32).collect(),
                undone: false,
                summary_at: Vec::new(),
                title_undone: false,
                learned,
                word_added: was.is_some_and(|w| w.word_added),
            });
        }
        // The heard-as list on a fresh read: other changes meanwhile stay.
        let learned = s.vocabulary_heard_as;
        let mut now = settings::get_settings(app);
        now.vocabulary_heard_as = merge_heard_as(&now.vocabulary_heard_as, &before, &learned);
        settings::write_settings(app, now);
        for (i, r) in out.iter_mut().enumerate() {
            // A word the person removed stays removed; a taken-back fix
            // adds none.
            if !rejected(&refused, &r.name) && !again.contains(&(i as u32)) {
                r.word_added |= crate::dictionary::add_word(app, &r.name);
            }
        }
        log::info!(
            "names check: {} names corrected ({} searched), {} learned",
            out.len(),
            out.iter().filter(|r| r.searched).count(),
            out.iter().filter(|r| !r.learned.is_empty()).count()
        );
        (out, again)
    }

    /// Takes the fixes at `which` back (all of them: None) or makes them
    /// again (`undo` false). Rewrites the note, the title and the learned
    /// pairs.
    pub fn set_undone(
        app: &AppHandle,
        id: &str,
        which: Option<u32>,
        undo: bool,
    ) -> Result<Vec<NameFixRecord>, String> {
        let _busy = BUSY.lock().unwrap_or_else(|p| p.into_inner());
        // A speaker naming or summary redo rewrites the same note.
        let _naming = crate::meeting::voices::naming_lock();
        let t0 = std::time::Instant::now();
        let store = app.state::<Arc<MeetingStore>>();
        let record = store.get(id).ok_or("No such meeting")?;
        if which.is_some_and(|w| w as usize >= record.name_fixes.len()) {
            return Err("No such fix".into());
        }
        let path = std::path::PathBuf::from(record.note_path.as_deref().ok_or("No note")?);
        let mut md = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mut fixes = record.name_fixes.clone();
        let mut title = record.title.clone();
        let mut s = settings::get_settings(app);
        let before = s.vocabulary_heard_as.clone();
        let langs = s.spoken_languages.clone();
        let refused = s.vocabulary_rejected.clone();
        let meeting = record.title.clone().unwrap_or_default();
        let mut changed = Vec::new();
        for (i, f) in fixes.iter_mut().enumerate() {
            if which.is_some_and(|w| w as usize != i) || f.undone == undo {
                continue;
            }
            if undo {
                let (new, core) = meeting_core::name_check::undo_keeping_title(
                    &md,
                    &f.applied(),
                    record.title_by_hand,
                );
                md = new;
                title = title.map(|t| meeting_core::name_check::title_after(&t, &core, true));
                f.take(&core);
                forget_pair(&mut s.vocabulary_heard_as, f);
            } else {
                let before = f.applied();
                let (new, core) = meeting_core::name_check::redo(&md, &before);
                md = new;
                title = title.map(|t| meeting_core::name_check::title_after(&t, &before, false));
                f.take(&core);
                let real = is_real_word(&f.heard, |w| crate::meeting::fix_word::is_word(w, &langs));
                f.learned = learn_pair(
                    &mut s.vocabulary_heard_as,
                    &refused,
                    &f.heard,
                    &f.name,
                    real,
                    &meeting,
                );
            }
            changed.push(i);
        }
        if changed.is_empty() {
            return Ok(fixes);
        }
        let tmp = path.with_extension("md.tmp");
        std::fs::write(&tmp, &md).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        let changed_list = s.vocabulary_heard_as;
        let mut now = settings::get_settings(app);
        now.vocabulary_heard_as = merge_heard_as(&now.vocabulary_heard_as, &before, &changed_list);
        settings::write_settings(app, now);
        for &i in &changed {
            let f = &fixes[i];
            if f.word_added {
                if undo {
                    // Other meetings that still have this fix keep the word.
                    let used = store.list().iter().any(|r| {
                        r.id != id && r.name_fixes.iter().any(|o| o.name == f.name && !o.undone)
                    });
                    if !used {
                        crate::dictionary::remove_word(app, &f.name);
                    }
                } else if !rejected(&refused, &f.name) {
                    crate::dictionary::add_word(app, &f.name);
                }
            }
        }
        let saved = fixes.clone();
        let original = record.title.clone();
        let _ = store.update(id, |r| {
            r.name_fixes = saved;
            // Only when the fix touched the title and nobody renamed the
            // meeting meanwhile.
            if title != original && r.title == original {
                r.title = title;
            }
        });
        crate::meeting::emit_changed(app, id);
        crate::local_index::refresh(app);
        log::info!(
            "names check: {} {} fix(es) in {} ms",
            if undo { "took back" } else { "made again" },
            changed.len(),
            t0.elapsed().as_millis()
        );
        Ok(fixes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::HeardAs;

    fn known(w: &str) -> bool {
        ["lantern", "lemon", "motion"].contains(&w.to_lowercase().as_str())
    }

    #[test]
    fn real_words_are_hints_and_made_up_forms_exact() {
        assert!(is_real_word("lantern", known));
        assert!(!is_real_word("calendarly", known));
        // One made-up word makes the whole form a non-word.
        assert!(!is_real_word("bright lane", known));
        assert!(!is_real_word("", known));
    }

    #[test]
    fn learning_puts_hints_only_on_the_watch_list() {
        let mut list: Vec<HeardAs> = Vec::new();
        assert_eq!(
            learn_pair(&mut list, &[], "lantern", "Lanternly", true, "Call"),
            "hint"
        );
        assert_eq!(
            learn_pair(&mut list, &[], "calendarly", "Calendly", false, "Call"),
            "exact"
        );
        // Known already: nothing new.
        assert_eq!(
            learn_pair(&mut list, &[], "Calendarly", "Calendly", false, "Call"),
            ""
        );
        // A dictation correction stays with dictation.
        list.push(HeardAs {
            heard: "fassel".into(),
            word: "Vercel".into(),
            source: "correction".into(),
            meeting: None,
        });
        assert_eq!(watch_pairs(&list).len(), 2);
        assert_eq!(list[0].meeting.as_deref(), Some("Call"));
    }

    #[test]
    fn taking_back_forgets_only_what_the_fix_taught() {
        let mut list = vec![HeardAs {
            heard: "fassel".into(),
            word: "Vercel".into(),
            source: "correction".into(),
            meeting: None,
        }];
        learn_pair(&mut list, &[], "lantern", "Lanternly", true, "");
        let fix = NameFixRecord {
            heard: "lantern".into(),
            name: "Lanternly".into(),
            kind: "company".into(),
            searched: true,
            transcript: 1,
            at: vec![0],
            undone: false,
            summary_at: Vec::new(),
            title_undone: false,
            learned: String::new(),
            word_added: false,
        };
        // Learned in an earlier meeting (nothing new here): still forgotten.
        forget_pair(&mut list, &fix);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].heard, "fassel");
    }

    /// Review 18.12.: what the person removed in the Wörterbuch came back
    /// with the next names check.
    #[test]
    fn a_heard_form_the_person_removed_is_never_learned_again() {
        let mut list: Vec<HeardAs> = Vec::new();
        let refused = vec!["calendarly".to_string()];
        assert_eq!(
            learn_pair(&mut list, &refused, "Calendarly", "Calendly", false, "Call"),
            ""
        );
        assert!(list.is_empty());
        assert!(rejected(&refused, " Calendarly"));
        // The Wörterbuch keeps a declined word as written.
        assert!(rejected(&["Calendly".to_string()], "calendly"));
    }

    /// Review 18.12. (RM): a word removed in the Wörterbuch doesn't come
    /// back as a heard-as pair.
    #[test]
    fn a_removed_name_is_not_learned_as_a_pair() {
        let mut list = Vec::new();
        let refused = vec!["calendly".to_string()];
        let got = learn_pair(&mut list, &refused, "Calendarly", "Calendly", false, "Call");
        assert_eq!(got, "");
        assert!(list.is_empty());
    }

    /// Review 18.12. (RM): reprocessing finds the earlier fix, taken back
    /// or not, with its Wörterbuch word.
    #[test]
    fn reprocessing_finds_the_earlier_fix() {
        let prev = NameFixRecord {
            heard: "Calendarly".into(),
            name: "Calendly".into(),
            undone: true,
            word_added: true,
            ..Default::default()
        };
        let list = [prev];
        let got = earlier(&list, "Calendarly", "Calendly").expect("found");
        assert!(got.undone && got.word_added);
        assert!(earlier(&list, "Calendarly", "Calendlyx").is_none());
    }
}
