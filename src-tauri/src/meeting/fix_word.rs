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
    /// Other forms the recognition wrote for the same word in this meeting
    /// ("Lumera", "Lu Mora" next to "Lumara"), most frequent first.
    pub variants: Vec<Variant>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct Variant {
    pub word: String,
    /// One letter, spaces or accents off: ticked on the card. Otherwise
    /// shown for the person to tick.
    pub sure: bool,
    /// Places in this meeting (title, summary, transcript).
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct OtherMeeting {
    pub id: String,
    pub title: String,
    pub started_at: String,
    /// Places of the word itself.
    pub count: u32,
    /// Places of each heard form, in the order of [`WordPlaces::variants`]:
    /// the card adds only the ticked ones.
    pub variants: Vec<u32>,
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
    /// Put `to` in the Wörterbuch, heard as `from` (and as each variant).
    pub dictionary: bool,
    /// Other heard forms of the same word, written right too, in the same
    /// meetings. Ignored with `only`.
    #[serde(default)]
    pub variants: Vec<String>,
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
    heard_added: Vec<String>,
    /// Heard forms the person had removed before, which the fix let count
    /// again: Undo removes them again.
    rejected_dropped: Vec<String>,
    /// A dictation's texts before and after the fix.
    dictation: Option<DictationTexts>,
}

struct DictationTexts {
    id: i64,
    before: (String, Option<String>),
    after: (String, Option<String>),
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

/// Whether `word` is a word of the language, for the names check: the
/// system's spell checker, or Sokki's own German and English word lists
/// where it can't tell (no dictionary for a language, other systems).
pub(crate) fn is_word(word: &str, languages: &[String]) -> bool {
    use crate::audio_toolkit::text::Dictionary;
    spell_known(word, languages)
        || crate::word_lists::get().is_some_and(|d| !d.spellings(word).is_empty())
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

/// How many places a set of words has in a note.
fn count_all(md: &str, words: &[&str]) -> u32 {
    words
        .iter()
        .map(|w| {
            let (t, s, x) = fix_word::count_in_note(md, w);
            (t + s + x) as u32
        })
        .sum()
}

/// Lower case, accents off, letters and digits only: "Élodie" → "elodie",
/// "Lu Mora" → "lumora".
fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' => 'u',
            'ý' | 'ÿ' => 'y',
            'ß' | 'ś' | 'š' => 's',
            'ž' | 'ź' | 'ż' => 'z',
            'ř' => 'r',
            'ł' => 'l',
            other => other,
        })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// The sound a word starts with, roughly: "Colibrie" and "Kolibri" both
/// start with k. A misheard name keeps its first sound; "Mara" is no
/// mishearing of "Lumara".
fn first_sound(w: &str) -> Option<char> {
    let f = fold(w);
    let mut letters = f.chars().filter(|c| c.is_alphabetic());
    let c = letters.next()?;
    Some(match (c, letters.next()) {
        ('p', Some('h')) | ('v', _) => 'f',
        ('c' | 'q', _) => 'k',
        ('z', _) => 's',
        ('y', _) => 'i',
        (c, _) => c,
    })
}

/// `w` with a small first letter.
fn lower_first(w: &str) -> String {
    let mut c = w.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

/// How sure Sokki is that `cand` is another heard form of `word`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Likeness {
    /// Spelled the same but for spaces or accents, or one letter in a word
    /// of six or more ("Lumera", "Lu Mora" for "Lumara"): ticked on the
    /// card.
    Sure,
    /// Up to a third of the letters differ and it sounds alike ("Lumbar"):
    /// shown, not ticked.
    Maybe,
}

/// Thresholds measured on made-up pairs (16.12.2026, second review of
/// fix-word-in-place): one edit is a mishearing ("Lumera", "Colibri",
/// "Koli Brie"); two edits in six letters is often another word ("Lumbar",
/// "Lunar"), so the person decides; three ("Laura", "Lumen") is no form.
/// Short names one letter apart are often two people ("Jana", "Jona";
/// second review, 16.12.2026): below six letters one edit is only Maybe.
const MAYBE_EDITS: f64 = 0.34;
const SURE_MIN_LETTERS: f64 = 6.0;
const MIN_LENGTH_RATIO: f64 = 0.75;

pub(crate) fn likeness(cand: &str, word: &str) -> Option<Likeness> {
    let (a, b) = (fold(cand), fold(word));
    if a.is_empty() || b.is_empty() || first_sound(cand) != first_sound(word) {
        return None;
    }
    if a == b {
        // Only spaces, accents or case differ.
        return Some(Likeness::Sure);
    }
    // An ending on the right word is grammar, not a mishearing: "Lumaras"
    // is "Lumara"'s. A heard form that only lacks the word's end ("Colibri"
    // for "Colibrie") may be a real word of its own: shown, not ticked.
    if a.starts_with(&b) {
        return None;
    }
    let truncated = b.starts_with(&a);
    let (la, lb) = (a.chars().count() as f64, b.chars().count() as f64);
    if la.min(lb) / la.max(lb) < MIN_LENGTH_RATIO {
        return None;
    }
    if !sokki_journal::learn::sounds_alike(cand, word) {
        return None;
    }
    let edits = strsim::levenshtein(&a, &b) as f64;
    if edits <= 1.0 && !truncated && la.max(lb) >= SURE_MIN_LETTERS {
        Some(Likeness::Sure)
    } else if edits / la.max(lb) <= MAYBE_EDITS {
        Some(Likeness::Maybe)
    } else {
        None
    }
}

/// Other forms of `word` in `text`: one or two words close to it in sound
/// and spelling ([`likeness`]) that the spell checker doesn't know.
/// `known` is the spell checker; the person's own words and the meeting's
/// speakers never count.
pub(crate) fn variants_in(
    text: &str,
    word: &str,
    own_words: &[String],
    known: impl Fn(&str) -> bool,
) -> Vec<(String, Likeness)> {
    let key = |w: &str| w.to_lowercase();
    let capital = word.chars().next().is_some_and(char::is_uppercase);
    let parts: Vec<String> = word.split_whitespace().map(key).collect();
    let mut found: Vec<(String, Likeness)> = Vec::new();
    for line in text.lines() {
        // Tokens with where they stand: two make one form only across plain
        // spaces ("Lu Mora", not "Lu, Mora").
        let mut spans: Vec<(usize, usize)> = Vec::new();
        let mut start = None;
        for (i, c) in line
            .char_indices()
            .chain(std::iter::once((line.len(), ' ')))
        {
            let inside = c.is_alphanumeric() || c == '\'';
            match (inside, start) {
                (true, None) => start = Some(i),
                (false, Some(a)) => {
                    // Quote marks around a word aren't part of it ('Lumera').
                    let t = line[a..i].trim_matches('\'');
                    if !t.is_empty() {
                        let a = a + line[a..i].find(t).unwrap_or(0);
                        spans.push((a, a + t.len()));
                    }
                    start = None;
                }
                _ => {}
            }
        }
        for n in 1..=2 {
            for sp in spans.windows(n) {
                if n == 2 && !line[sp[0].1..sp[1].0].chars().all(char::is_whitespace) {
                    continue;
                }
                let win: Vec<&str> = sp.iter().map(|&(a, b)| &line[a..b]).collect();
                let cand = win.join(" ");
                let k = key(&cand);
                if k == key(word)
                    || win.iter().any(|t| parts.contains(&key(t)))
                    || (capital && !cand.chars().next().is_some_and(char::is_uppercase))
                    || win.iter().any(|t| t.chars().any(|c| c.is_ascii_digit()))
                    // Each spelling once ("LUMERA" and "Lumera" are two:
                    // a fix replaces as written).
                    || found.iter().any(|(f, _)| *f == cand)
                    // A word in small letters matches its capital at a
                    // sentence start already ("kolibri", "Kolibri").
                    || (!capital
                        && found.iter().any(|(f, _)| lower_first(f) == lower_first(&cand)))
                    // "Lumera's": the token is more than the form, and
                    // replacing it would eat the ending.
                    || cand.contains('\'')
                    || own_words.iter().any(|o| key(o) == k)
                {
                    continue;
                }
                let Some(like) = likeness(&cand, word) else {
                    continue;
                };
                if win.iter().all(|t| known(t)) {
                    continue;
                }
                found.push((cand, like));
            }
        }
    }
    found
}

pub fn places(app: &AppHandle, id: &str, word: &str) -> Result<WordPlaces, String> {
    let store = app.state::<Arc<MeetingStore>>();
    let record = store.get(id).ok_or("Meeting not found")?;
    let note = read_note(&record).map(|(_, md)| md);
    let (title, summary, transcript) = note
        .as_deref()
        .map(|md| fix_word::count_in_note(md, word))
        .unwrap_or_default();
    let common = common_word(app, word);
    let mut variants: Vec<Variant> = Vec::new();
    if let (Some(md), false) = (note.as_deref(), common) {
        let s = settings::get_settings(app);
        let mut own = s.custom_words.clone();
        own.extend(s.vocabulary_learned.iter().cloned());
        own.extend(record.speakers.iter().cloned());
        let langs = s.spoken_languages.clone();
        // Only the parts the card changes: never the person's own notes.
        let text: String = md
            .split_inclusive('\n')
            .zip(fix_word::line_parts(md))
            .filter(|(_, p)| p.is_some())
            .map(|(l, _)| l)
            .collect();
        variants = variants_in(&text, word, &own, |w| spell_known(w, &langs))
            .into_iter()
            .map(|(v, like)| Variant {
                count: count_all(md, &[v.as_str()]),
                sure: like == Likeness::Sure,
                word: v,
            })
            .filter(|v| v.count > 0)
            .collect();
        variants.sort_by_key(|v| (std::cmp::Reverse(v.sure), std::cmp::Reverse(v.count)));
        variants.truncate(5);
    }
    let mut others: Vec<OtherMeeting> = store
        .list()
        .into_iter()
        .filter(|r| r.id != id && !r.sample)
        .filter_map(|r| {
            let (_, md) = read_note(&r)?;
            let count = count_all(&md, &[word]);
            let forms: Vec<u32> = variants
                .iter()
                .map(|v| count_all(&md, &[v.word.as_str()]))
                .collect();
            (count + forms.iter().sum::<u32>() > 0).then(|| OtherMeeting {
                id: r.id.clone(),
                title: r.title.clone().unwrap_or_default(),
                started_at: r.started_at.clone(),
                count,
                variants: forms,
            })
        })
        .collect();
    others.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    Ok(WordPlaces {
        title: title as u32,
        summary: summary as u32,
        transcript: transcript as u32,
        others,
        common_word: common,
        variants,
    })
}

/// The Wörterbuch learns `to`, heard as each of `heard`. Returns what it
/// added, for Undo: the word, and the heard forms that are new.
fn learn(app: &AppHandle, heard: &[&str], to: &str) -> (Option<String>, Vec<String>, Vec<String>) {
    let word_added = crate::dictionary::add_word(app, to).then(|| to.to_string());
    let mut s = settings::get_settings(app);
    let key = |w: &str| w.to_lowercase();
    let mut heard_added = Vec::new();
    let mut rejected_dropped = Vec::new();
    for from in heard {
        // A hand fix outranks a name check's hint for the same form.
        s.vocabulary_heard_as
            .retain(|h| !(h.source == "name_hint" && key(&h.heard) == key(from)));
        if key(from) == key(to)
            || s.vocabulary_heard_as
                .iter()
                .any(|h| key(&h.heard) == key(from))
        {
            continue;
        }
        s.vocabulary_heard_as.push(HeardAs {
            heard: from.to_string(),
            word: to.to_string(),
            source: "correction".into(),
            meeting: None,
        });
        // A heard form the person once removed counts again: they just
        // fixed it by hand.
        let before = s.vocabulary_rejected.len();
        s.vocabulary_rejected.retain(|w| *w != key(from));
        if s.vocabulary_rejected.len() < before {
            rejected_dropped.push(key(from));
        }
        heard_added.push(from.to_string());
    }
    if !heard_added.is_empty() {
        settings::write_settings(app, s);
    }
    (word_added, heard_added, rejected_dropped)
}

/// The forms a fix replaces: the clicked word (unless it is right already)
/// and, fixing everywhere, the ticked heard forms. A form that stands in
/// `to` as a whole word is left out: replacing it after the clicked word
/// would rewrite the new text again ("Lumara Labs Labs").
fn heard_forms(from: &str, to: &str, variants: &[String], only: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if from != to {
        out.push(from.to_string());
    }
    if only {
        return out;
    }
    for v in variants.iter().map(|v| v.trim()) {
        if v.is_empty() || v == from || v == to || fix_word::count(to, v) > 0 {
            continue;
        }
        if !out.iter().any(|o| o == v) {
            out.push(v.to_string());
        }
    }
    out
}

/// A dictation's texts after a fix: (raw, cleaned, places changed), or
/// `None` when the shown text no longer has the word. The shown text (the
/// cleaned one when there is one) decides what counts and where `only`
/// points; fixing everywhere, the raw text follows. One place changes
/// only the shown text: the raw one may say it elsewhere or not at all.
fn dictation_texts(
    raw: &str,
    cleaned: Option<&str>,
    from: &str,
    to: &str,
    only: Option<usize>,
    froms: &[&str],
) -> Option<(String, Option<String>, usize)> {
    let fix_text = |text: &str| -> (String, usize) {
        match only {
            Some(i) => fix_word::replace_nth(text, from, to, i),
            None => froms.iter().fold((text.to_string(), 0), |(t, n), f| {
                let (next, k) = fix_word::replace(&t, f, to);
                (next, n + k)
            }),
        }
    };
    match cleaned.filter(|t| !t.trim().is_empty()) {
        Some(shown) => {
            let (new, n) = fix_text(shown);
            let raw = if only.is_none() {
                fix_text(raw).0
            } else {
                raw.to_string()
            };
            (n > 0).then_some((raw, Some(new), n))
        }
        None => {
            let (new, n) = fix_text(raw);
            (n > 0).then_some((new, cleaned.map(str::to_string), n))
        }
    }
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
        heard_added: Vec::new(),
        rejected_dropped: Vec::new(),
        dictation: None,
    };
    let forms = heard_forms(from, &to, &req.variants, only.is_some());
    let froms: Vec<&str> = forms.iter().map(String::as_str).collect();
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
            let mut new = md.clone();
            for f in &froms {
                let (next, k) = fix_word::fix_note(&new, f, &to, only);
                new = next;
                n += k;
            }
            if n > 0 {
                write_note(&path, &new).map_err(|e| format!("Saving the note failed: {e}"))?;
                undo.notes.push((path, md));
            }
        }
        let title_too = only.is_none_or(|(p, _)| p == Part::Title);
        if let Some(title) = record.title.as_deref().filter(|_| title_too) {
            let mut new = title.to_string();
            let mut k = 0;
            for f in &froms {
                let (next, j) = fix_word::replace(&new, f, &to);
                new = next;
                k += j;
            }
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
        (undo.word_added, undo.heard_added, undo.rejected_dropped) = learn(app, &froms, &to);
    }
    for id in &ids {
        super::emit_changed(app, id);
    }
    crate::local_index::refresh(app);
    // Counts only: the words are the person's.
    log::info!(
        "fix word: {changed} places in {} meetings, {} heard forms, dictionary {}, {:?}",
        ids.len(),
        froms.len(),
        req.dictionary,
        t0.elapsed()
    );
    let result = FixedWord {
        changed,
        meetings: ids.len() as u32,
        undo: undo.id,
    };
    keep_undo(undo);
    Ok(result)
}

fn keep_undo(undo: Undo) {
    let mut u = UNDO.lock().unwrap_or_else(|e| e.into_inner());
    u.push(undo);
    let len = u.len();
    if len > 20 {
        u.drain(..len - 20);
    }
}

/// A dictation whose word is fixed: its id, the word, the right spelling.
#[derive(Debug, Clone, Deserialize, Type)]
pub struct FixDictationWord {
    pub id: i64,
    pub from: String,
    pub to: String,
    /// Only this occurrence in the text the dictation shows; `None`: all.
    pub only: Option<u32>,
    #[serde(default)]
    pub variants: Vec<String>,
    /// Put `to` in the Wörterbuch, heard as `from` (and each variant).
    pub dictionary: bool,
}

fn history(app: &AppHandle) -> Arc<crate::managers::history::HistoryManager> {
    app.state::<Arc<crate::managers::history::HistoryManager>>()
        .inner()
        .clone()
}

/// The text a dictation shows: the cleaned text, else the transcript.
fn shown(e: &crate::managers::history::HistoryEntry) -> &str {
    match e.post_processed_text.as_deref() {
        Some(t) if !t.trim().is_empty() => t,
        _ => &e.transcription_text,
    }
}

/// Where a word stands in one dictation, in the shape the card reads
/// (`transcript` counts the dictation's text).
pub fn dictation_places(app: &AppHandle, id: i64, word: &str) -> Result<WordPlaces, String> {
    let entry = tauri::async_runtime::block_on(history(app).get_entry_by_id(id))
        .map_err(|e| e.to_string())?
        .ok_or("Dictation not found")?;
    let text = shown(&entry).to_string();
    let common = common_word(app, word);
    let mut variants = Vec::new();
    if !common {
        let s = settings::get_settings(app);
        let mut own = s.custom_words.clone();
        own.extend(s.vocabulary_learned.iter().cloned());
        let langs = s.spoken_languages.clone();
        variants = variants_in(&text, word, &own, |w| spell_known(w, &langs))
            .into_iter()
            .map(|(v, like)| Variant {
                count: fix_word::count(&text, &v) as u32,
                sure: like == Likeness::Sure,
                word: v,
            })
            .filter(|v| v.count > 0)
            .collect();
        variants.sort_by_key(|v| (std::cmp::Reverse(v.sure), std::cmp::Reverse(v.count)));
        variants.truncate(5);
    }
    Ok(WordPlaces {
        title: 0,
        summary: 0,
        transcript: fix_word::count(&text, word) as u32,
        others: Vec::new(),
        common_word: common,
        variants,
    })
}

pub fn fix_dictation(app: &AppHandle, req: FixDictationWord) -> Result<FixedWord, String> {
    let from = req.from.trim();
    let to = req.to.split_whitespace().collect::<Vec<_>>().join(" ");
    if from.is_empty() || to.is_empty() {
        return Err("The word is empty.".into());
    }
    let t0 = std::time::Instant::now();
    let h = history(app);
    let entry = tauri::async_runtime::block_on(h.get_entry_by_id(req.id))
        .map_err(|e| e.to_string())?
        .ok_or("Dictation not found")?;
    let forms = heard_forms(from, &to, &req.variants, req.only.is_some());
    let froms: Vec<&str> = forms.iter().map(String::as_str).collect();
    let (text, cleaned, changed) = dictation_texts(
        &entry.transcription_text,
        entry.post_processed_text.as_deref(),
        from,
        &to,
        req.only.map(|i| i as usize),
        &froms,
    )
    .ok_or("The word is no longer in this dictation.")?;
    let was = (
        entry.transcription_text.as_str(),
        entry.post_processed_text.as_deref(),
    );
    h.set_texts(req.id, was, text.clone(), cleaned.clone())
        .map_err(|e| format!("Saving the dictation failed: {e}"))?;
    crate::local_index::refresh(app);
    let mut undo = Undo {
        id: NEXT_UNDO.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        notes: Vec::new(),
        titles: Vec::new(),
        word_added: None,
        heard_added: Vec::new(),
        rejected_dropped: Vec::new(),
        dictation: Some(DictationTexts {
            id: req.id,
            before: (
                entry.transcription_text.clone(),
                entry.post_processed_text.clone(),
            ),
            after: (text, cleaned),
        }),
    };
    if req.dictionary {
        (undo.word_added, undo.heard_added, undo.rejected_dropped) = learn(app, &froms, &to);
    }
    // Counts only: the words are the person's.
    log::info!(
        "fix word in a dictation: {changed} places, {} heard forms, dictionary {}, {} ms",
        froms.len(),
        req.dictionary,
        t0.elapsed().as_millis()
    );
    let result = FixedWord {
        changed: changed as u32,
        meetings: 0,
        undo: undo.id,
    };
    keep_undo(undo);
    Ok(result)
}

/// Takes a fix back. `Ok(true)`: a dictation changed since the fix kept
/// its text, only the rule was taken back (the card says so).
pub fn undo(app: &AppHandle, id: u32) -> Result<bool, String> {
    let entry = {
        let mut u = UNDO.lock().unwrap_or_else(|e| e.into_inner());
        let i = u.iter().position(|e| e.id == id).ok_or("Nothing to undo")?;
        u.remove(i)
    };
    // The dictation first: if restoring it fails, nothing else is undone
    // and Undo stays to try again. A dictation deleted or changed since the
    // fix (transcribed again, another word fixed) keeps its new text; the
    // rules are still taken back, and Undo says the text stayed.
    let mut text_stayed = false;
    if let Some(d) = &entry.dictation {
        let history = history(app);
        let now = tauri::async_runtime::block_on(history.get_entry_by_id(d.id))
            .ok()
            .flatten();
        let unchanged = now.as_ref().is_some_and(|e| {
            e.transcription_text == d.after.0 && e.post_processed_text == d.after.1
        });
        if !unchanged {
            text_stayed = true;
        } else if let Err(e) = history.set_texts(
            d.id,
            (d.after.0.as_str(), d.after.1.as_deref()),
            d.before.0.clone(),
            d.before.1.clone(),
        ) {
            keep_undo(entry);
            return Err(format!("Restoring the dictation failed: {e}"));
        }
    }
    if let Some(e) = entry
        .notes
        .iter()
        .find_map(|(path, md)| write_note(path, md).err())
    {
        // Undo stays to try again; restoring a note twice is harmless.
        keep_undo(entry);
        return Err(format!("Restoring the note failed: {e}"));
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
    if !entry.heard_added.is_empty() || !entry.rejected_dropped.is_empty() {
        let mut s = settings::get_settings(app);
        for w in &entry.rejected_dropped {
            if !s.vocabulary_rejected.contains(w) {
                s.vocabulary_rejected.push(w.clone());
            }
        }
        s.vocabulary_heard_as.retain(|x| {
            !entry
                .heard_added
                .iter()
                .any(|h| x.heard.to_lowercase() == h.to_lowercase())
        });
        settings::write_settings(app, s);
    }
    for id in &ids {
        super::emit_changed(app, id);
    }
    crate::local_index::refresh(app);
    log::info!(
        "fix word: undone ({} notes, dictation text stayed: {text_stayed})",
        entry.notes.len()
    );
    Ok(text_stayed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(w: &str) -> bool {
        [
            "den",
            "kickoff",
            "macht",
            "die",
            "hat",
            "mitgegründet",
            "dann",
            "schaue",
            "ich",
            "mir",
            "vorher",
            "noch",
            "mal",
            "an",
            "mach",
            "das",
            "eine",
            "gute",
            "seite",
            "zum",
            "produkt",
            "gut",
            "lena",
            "mara",
            "lu",
            "und",
            "sagt",
        ]
        .contains(&w.to_lowercase().as_str())
    }

    const TEXT: &str = "Den Kickoff macht Lena, die hat Lumara mitgegründet.\n\
        Gut, dann schaue ich mir Lumera vorher noch mal an.\n\
        Mach das. Lu Mora hat eine gute Seite zum Produkt. Mara 12 Lumara-Kickoff";

    fn words(v: &[(String, Likeness)]) -> Vec<&str> {
        v.iter().map(|(w, _)| w.as_str()).collect()
    }

    #[test]
    fn finds_the_other_heard_forms() {
        let v = variants_in(TEXT, "Lumara", &[], known);
        assert_eq!(words(&v), ["Lumera", "Lu Mora"]);
        assert!(v.iter().all(|(_, l)| *l == Likeness::Sure));
    }

    #[test]
    fn one_letter_spaces_or_accents_are_sure() {
        for (heard, word) in [
            ("Lumera", "Lumara"),
            ("Lu Mora", "Lumara"),
            ("Koli Brie", "Colibrie"),
            ("Kolvoran", "Colvoran"),
            ("Élodie", "Elodie"),
            ("Lumarta", "Lumara"),
        ] {
            assert_eq!(
                likeness(heard, word),
                Some(Likeness::Sure),
                "{heard} for {word}"
            );
        }
    }

    #[test]
    fn close_other_words_are_shown_but_not_ticked() {
        // Real words or other names the spell checker may not know: the
        // person decides (second review, 16.12.2026).
        for (heard, word) in [
            ("Lumbar", "Lumara"),
            ("Colibri", "Colibrie"),
            // Short names one letter apart may be two people.
            ("Jana", "Jona"),
            ("Lina", "Lena"),
            ("Kolbi", "Kolby"),
            ("Lunar", "Lumara"),
            ("Feldberg", "Feldwerk"),
            ("Kworbit", "Quorbit"),
        ] {
            assert_eq!(
                likeness(heard, word),
                Some(Likeness::Maybe),
                "{heard} for {word}"
            );
        }
    }

    #[test]
    fn unrelated_words_are_no_heard_form() {
        for (heard, word) in [
            ("Mara", "Lumara"),
            ("Laura", "Lumara"),
            ("Lumen", "Lumara"),
            ("Lucas", "Lumara"),
            ("Lima", "Lumara"),
            ("Kalender", "Kolibrie"),
            ("Montag", "Quorbit"),
            ("Jonas", "Lumara"),
            // An ending is grammar: "Lumaras Produkt" stays.
            ("Lumaras", "Lumara"),
            ("Kolibris", "Kolibri"),
        ] {
            assert_eq!(likeness(heard, word), None, "{heard} for {word}");
        }
    }

    #[test]
    fn names_and_own_words_are_no_heard_forms() {
        assert!(!words(&variants_in(TEXT, "Lumara", &[], |_| false)).contains(&"Mara"));
        let own = vec!["Lumera".to_string()];
        assert_eq!(
            words(&variants_in(TEXT, "Lumara", &own, known)),
            ["Lu Mora"]
        );
    }

    #[test]
    fn a_small_word_has_no_capital_twin() {
        let v = variants_in("Ein kolibra fliegt.\nKolibra auch.", "kolibri", &[], |_| {
            false
        });
        assert_eq!(words(&v), ["kolibra"]);
    }

    #[test]
    fn quote_marks_are_not_part_of_a_form() {
        let v = variants_in("Der Name 'Lumera' stimmt nicht.", "Lumara", &[], |_| false);
        assert_eq!(words(&v), ["Lumera"]);
    }

    #[test]
    fn each_spelling_once_and_no_possessives() {
        let v = variants_in(
            "LUMERA sagt es.\nLumera kommt.\nDas ist Lumera's Produkt.",
            "Lumara",
            &[],
            |_| false,
        );
        assert_eq!(words(&v), ["LUMERA", "Lumera"]);
    }

    #[test]
    fn two_words_make_a_form_only_across_spaces() {
        let v = variants_in("Bei Lu, Mora hat.\nLu-Mora kam.", "Lumara", &[], |_| false);
        assert!(words(&v).is_empty(), "{v:?}");
        let v = variants_in("Dann Lu Mora.", "Lumara", &[], |_| false);
        assert_eq!(words(&v), ["Lu Mora"]);
    }

    #[test]
    fn a_form_inside_the_new_word_is_not_replaced_again() {
        let v = vec!["Lumara".to_string(), "Lumera".to_string(), " ".to_string()];
        assert_eq!(
            heard_forms("Lu Mora", "Lumara Labs", &v, false),
            ["Lu Mora", "Lumera"]
        );
        // Right already: only the heard forms.
        assert_eq!(heard_forms("Lumara", "Lumara", &v, false), ["Lumera"]);
        // One place: no heard forms.
        assert_eq!(heard_forms("Lumera", "Lumara", &v, true), ["Lumera"]);
    }

    #[test]
    fn a_dictation_fix_follows_the_shown_text() {
        let raw = "lumera kommt, sagt Lumera";
        let cleaned = Some("Lumera kommt. Lumera sagt es.");
        // One place counts in the cleaned text; the raw one stays.
        let (r, c, n) =
            dictation_texts(raw, cleaned, "Lumera", "Lumara", Some(1), &["Lumera"]).unwrap();
        assert_eq!(
            (r.as_str(), c.as_deref(), n),
            (raw, Some("Lumera kommt. Lumara sagt es."), 1)
        );
        // Everywhere: both texts.
        let (r, c, n) =
            dictation_texts(raw, cleaned, "Lumera", "Lumara", None, &["Lumera"]).unwrap();
        assert_eq!(r, "lumera kommt, sagt Lumara");
        assert_eq!(
            (c.as_deref(), n),
            (Some("Lumara kommt. Lumara sagt es."), 2)
        );
        // No cleanup: the raw text is the shown one.
        let (r, c, _) = dictation_texts(
            "Lumera kam",
            Some("  "),
            "Lumera",
            "Lumara",
            Some(0),
            &["Lumera"],
        )
        .unwrap();
        assert_eq!((r.as_str(), c.as_deref()), ("Lumara kam", Some("  ")));
        // Gone since: nothing to fix.
        assert!(
            dictation_texts("Lumara kam", None, "Lumera", "Lumara", None, &["Lumera"]).is_none()
        );
    }

    #[test]
    fn a_small_word_finds_only_small_forms() {
        assert!(variants_in("die Kosten und kosten", "kosten", &[], |_| false).is_empty());
    }

    #[test]
    fn accents_do_not_hide_the_first_sound() {
        assert_eq!(first_sound("Élodie"), first_sound("Elodie"));
        assert_eq!(first_sound("Çelik"), first_sound("Kelik"));
    }
}
