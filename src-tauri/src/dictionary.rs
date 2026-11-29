//! One dictionary for the Mac: a word added once is never underlined and never "corrected"
//! again (Robin, 26.11.2026: "Die Mac autocorrect unterringelt mir ja Wörter. Ich würde die
//! gerne direkt hinzufügen können ins dict").
//!
//! - The dictionary is the Wörterbuch (`meetings.glossary`). Dictation, summaries and
//!   autocorrect already read it (`AppSettings::all_vocabulary`).
//! - Its words are also taught to the Mac's spell checker, so no app underlines them
//!   ([`sync`]). Only words Sokki taught are ever taken back: they are listed in
//!   `spelling_taught_words.txt` in the app data folder. Learned words (`vocabulary_learned`)
//!   are not taught: their precision isn't proven yet (`docs/research/word-learning-2026-11.md`).
//! - After a word typed key by key that the spell checker doesn't know and autocorrect leaves,
//!   a pill offers to add it (click, or ⌃⌥W while it shows), once per word, and only the
//!   second time it is typed: a typo is rarely typed the same way twice (Robin, 29.11.2026:
//!   "einige eindeutige typos dabei … ab dem Moment wo es ein 2. mal getippt wurde"). Words
//!   seen once are kept only as hashes (`dictionary_seen_words.txt`). A fix undone with
//!   Backspace adds the typed word right away, with an Undo on the pill.
//!
//! All of it only with `autocorrect_add_words` on (off by default; Robin tries it first,
//! 27.11.2026). Test mode never touches the real Mac's dictionary: it only lists the words.
//! Sokki's log never holds the words.
//! SPDX-License-Identifier: GPL-3.0-only

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use crate::overlay::{self, WordPill};
use crate::settings::{self, Abbreviation, AppSettings};

/// ⌃⌥W adds the offered word while its pill shows.
const W_KEY: u16 = 13;
/// ⌃⌥E opens it in the Wörterbuch to correct it first (Robin, 29.11.2026: "can we make it
/// such, that I can correct it before adding?"; picked version 4, "am klarsten").
const E_KEY: u16 = 14;

/// Words offered on the pill since Sokki started: each only once.
static OFFERED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// How many first sightings `dictionary_seen_words.txt` keeps; the oldest go first.
const SEEN_MAX: usize = 5000;

fn taught_file(app: &AppHandle) -> Option<PathBuf> {
    Some(
        app.path()
            .app_data_dir()
            .ok()?
            .join("spelling_taught_words.txt"),
    )
}

fn declined_file(app: &AppHandle) -> Option<PathBuf> {
    Some(
        app.path()
            .app_data_dir()
            .ok()?
            .join("dictionary_declined_words.txt"),
    )
}

fn seen_file(app: &AppHandle) -> Option<PathBuf> {
    Some(
        app.path()
            .app_data_dir()
            .ok()?
            .join("dictionary_seen_words.txt"),
    )
}

/// A stable hash of a word (FNV-1a, lower case), so words seen once never sit on disk.
fn word_hash(word: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in word.to_lowercase().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Whether `word` was seen before; a first sighting is noted (and returns false), a second
/// one is taken off the list (and returns true).
fn seen_before(seen: &mut Vec<String>, word: &str) -> bool {
    let h = word_hash(word);
    if let Some(i) = seen.iter().position(|s| *s == h) {
        seen.remove(i);
        return true;
    }
    seen.push(h);
    if seen.len() > SEEN_MAX {
        let extra = seen.len() - SEEN_MAX;
        seen.drain(..extra);
    }
    false
}

fn second_sighting(app: &AppHandle, word: &str) -> bool {
    let p = seen_file(app);
    let mut seen: Vec<String> = p
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default();
    let again = seen_before(&mut seen, word);
    if let Some(p) = p {
        let body: String = seen.iter().map(|h| format!("{h}\n")).collect();
        let _ = std::fs::write(p, body);
    }
    again
}

/// The suggestions and what became of them, to improve the filter (Robin, 29.11.2026: "Wir
/// tracken hoffentlich welche Wörter vorgeschlagen wurden"). One JSON line each, in the app
/// data folder only: it holds typed words, so it never goes into Sokki's log, a report or the
/// repo. A word offered with no "added" or "declined" after it faded unanswered.
fn note_offer(app: &AppHandle, event: &str, word: Option<&str>, near: Option<&str>) {
    let Ok(dir) = app.path().app_data_dir() else {
        return;
    };
    let line = serde_json::json!({
        "t": chrono::Local::now().to_rfc3339(),
        "event": event,
        "word": word,
        "near": near,
    });
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("dictionary_offers.jsonl"))
    {
        let _ = writeln!(f, "{line}");
    }
}

/// Whether `word` is `known` with only a slip: two neighbouring letters swapped ("nihct",
/// "wroks"), or only the case, if `known` is written normally (no capital inside). Measured on
/// 29.11.2026 with the Mac's guesses (`docs/research/autocorrect-add-word-2026-11.md`): any one
/// wrong, missing or extra letter also matched most new words (Tauri, Sokki, Gemma), a swap
/// or the case matched 15 of 16 typos and 1 of 24 new words.
fn slip_of(word: &str, known: &str) -> bool {
    let a: Vec<char> = word.to_lowercase().chars().collect();
    let b: Vec<char> = known.to_lowercase().chars().collect();
    if a == b {
        return word != known && !known.chars().skip(1).any(char::is_uppercase);
    }
    if a.len() != b.len() {
        return false;
    }
    let diff: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
    diff.len() == 2
        && diff[1] == diff[0] + 1
        && a[diff[0]] == b[diff[1]]
        && a[diff[1]] == b[diff[0]]
}

/// A known word `word` is a slip of: then it is a typo, not a new word.
fn near_known<'a>(word: &str, guesses: &'a [String]) -> Option<&'a str> {
    guesses
        .iter()
        .find(|g| !g.contains(' ') && slip_of(word, g))
        .map(String::as_str)
}

/// "LEsbar": two capitals, then small letters, is a slip on Shift, not a word.
fn shift_slip(w: &str) -> bool {
    let c: Vec<char> = w.chars().collect();
    c.len() >= 3
        && c[0].is_uppercase()
        && c[1].is_uppercase()
        && c[2..].iter().any(|c| c.is_lowercase())
}

fn read_set(p: Option<PathBuf>) -> BTreeSet<String> {
    p.and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| {
            s.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn write_set(p: Option<PathBuf>, words: &BTreeSet<String>) {
    let Some(p) = p else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let body: String = words.iter().map(|w| format!("{w}\n")).collect();
    if let Err(e) = std::fs::write(&p, body) {
        log::warn!("dictionary: can't save {}: {e}", p.display());
    }
}

/// The single words of the Wörterbuch the spell checker should know ("Kelvaro Mendtz" is
/// two). Only words of letters (and inner hyphens or apostrophes), two letters or more.
fn spelling_words(s: &AppSettings) -> BTreeSet<String> {
    if !s.autocorrect_add_words {
        return BTreeSet::new();
    }
    // abbreviations' short forms too: never underlined
    s.meetings
        .glossary
        .iter()
        .chain(s.abbreviations.iter().map(|a| &a.short))
        .flat_map(|e| e.split_whitespace())
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| plain_word(w, 2))
        .map(str::to_string)
        .collect()
}

/// A word of letters (inner - or ' allowed), at least `min` characters, with no digits.
fn plain_word(w: &str, min: usize) -> bool {
    w.chars().count() >= min
        && w.chars().next().is_some_and(char::is_alphabetic)
        && w.chars().last().is_some_and(char::is_alphabetic)
        && w.chars()
            .all(|c| c.is_alphabetic() || c == '-' || c == '\'')
}

/// What to teach and what to take back: `want` is the Wörterbuch now, `taught` what Sokki
/// taught before. Words the user taught macOS by hand are never in `taught`, so never taken.
fn plan(want: &BTreeSet<String>, taught: &BTreeSet<String>) -> (Vec<String>, Vec<String>) {
    (
        want.difference(taught).cloned().collect(),
        taught.difference(want).cloned().collect(),
    )
}

/// Teaches the Mac's spell checker what the Wörterbuch holds and takes back what was removed
/// (also everything, once the switch is off).
fn sync(app: &AppHandle) {
    let s = settings::get_settings(app);
    let want = spelling_words(&s);
    let taught = read_set(taught_file(app));
    let (learn, unlearn) = plan(&want, &taught);
    if learn.is_empty() && unlearn.is_empty() {
        return;
    }
    if crate::test_mic::active() {
        log::info!(
            "Test mode: the Mac's dictionary stays as it is ({} words to teach, {} to take back)",
            learn.len(),
            unlearn.len()
        );
    } else {
        #[cfg(target_os = "macos")]
        {
            for w in &learn {
                sokki_journal::mac::spell_teach(w, true);
            }
            for w in &unlearn {
                sokki_journal::mac::spell_teach(w, false);
            }
        }
        log::info!(
            "dictionary: taught the Mac's spell checker {} words, took back {}",
            learn.len(),
            unlearn.len()
        );
    }
    write_set(taught_file(app), &want);
}

/// Keeps the Mac's spell checker in step with the Wörterbuch, however it changes (the
/// Wörterbuch page, the pill, `sokki config`).
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("dictionary".into())
        .spawn(move || loop {
            sync(&app);
            std::thread::sleep(Duration::from_secs(2));
        });
}

fn in_dictionary(s: &AppSettings, word: &str) -> bool {
    s.abbreviations
        .iter()
        .any(|a| a.short.to_lowercase() == word.to_lowercase())
        || s.all_vocabulary()
            .iter()
            .flat_map(|e| e.split_whitespace().map(str::to_string).collect::<Vec<_>>())
            .any(|w| w.eq_ignore_ascii_case(word) || w.to_lowercase() == word.to_lowercase())
}

/// Adds `word` to the Wörterbuch (and takes it off the list of words never to learn).
/// Returns false when it was there already.
pub fn add_word(app: &AppHandle, word: &str) -> bool {
    let word = word.trim();
    let mut s = settings::get_settings(app);
    if word.is_empty() || in_dictionary(&s, word) {
        return false;
    }
    s.meetings.glossary.push(word.to_string());
    s.meetings.glossary.sort_by_key(|w| w.to_lowercase());
    s.vocabulary_rejected
        .retain(|w| !w.eq_ignore_ascii_case(word));
    settings::write_settings(app, s);
    log::info!("dictionary: a word added");
    let app = app.clone();
    std::thread::spawn(move || sync(&app));
    true
}

/// Takes `word` out of the Wörterbuch (the pill's Undo).
pub fn remove_word(app: &AppHandle, word: &str) {
    let mut s = settings::get_settings(app);
    let before = s.meetings.glossary.len();
    s.meetings.glossary.retain(|w| w != word);
    if s.meetings.glossary.len() != before {
        settings::write_settings(app, s);
        log::info!("dictionary: a word taken out again");
        let app = app.clone();
        std::thread::spawn(move || sync(&app));
    }
}

/// Autocorrect left `word` as typed: offer it on the pill if the spell checker doesn't know
/// it, it isn't in the dictionary, it wasn't offered or declined before, and this is the
/// second time it is typed.
pub fn offer(app: &AppHandle, word: &str) {
    let s = settings::get_settings(app);
    if !s.autocorrect_add_words
        || !plain_word(word, 3)
        || shift_slip(word)
        || in_dictionary(&s, word)
    {
        return;
    }
    let key = word.to_lowercase();
    {
        let mut o = OFFERED.lock().unwrap_or_else(|e| e.into_inner());
        let o = o.get_or_insert_with(HashSet::new);
        if o.contains(&key) {
            return;
        }
        if read_set(declined_file(app)).contains(&key) {
            o.insert(key);
            return;
        }
        #[cfg(target_os = "macos")]
        if sokki_journal::mac::spell_known(word, &s.spoken_languages) {
            return;
        }
        #[cfg(target_os = "macos")]
        {
            let guesses = sokki_journal::mac::spell_guesses(word, &s.spoken_languages);
            if let Some(g) = near_known(word, &guesses) {
                note_offer(app, "typo", Some(word), Some(g));
                return;
            }
        }
        if !second_sighting(app, word) {
            // only counted: a word seen once stays a hash
            note_offer(app, "first_seen", None, None);
            return;
        }
        o.insert(key);
    }
    let shown = overlay::show_word_pill(
        app,
        WordPill {
            kind: "offer",
            word: word.to_string(),
            long: abbreviation_guess(&s, word),
        },
    );
    if shown {
        let (a, w) = (app.clone(), word.to_string());
        sokki_keys::catch_key(
            W_KEY,
            sokki_keys::hold::CONTROL | sokki_keys::hold::OPTION,
            // the pill may stay longer under the mouse; it ends the catch when it fades
            Duration::from_secs(600),
            move || added(&a, &w),
        );
        let (a, w) = (app.clone(), word.to_string());
        sokki_keys::catch_key(
            E_KEY,
            sokki_keys::hold::CONTROL | sokki_keys::hold::OPTION,
            Duration::from_secs(600),
            move || edit(&a, &w),
        );
        log::info!("dictionary: offered a word");
        note_offer(app, "offered", Some(word), None);
    }
}

/// Common German short forms people type in chats and mail: the first guess for the long form,
/// and the suggestions on the Wörterbuch page (Robin, 29.11.2026: "wsl -> wahrscheinlich, eig
/// -> eigentlich").
pub const STARTER_ABBREVIATIONS: &[(&str, &str)] = &[
    ("eig", "eigentlich"),
    ("wsl", "wahrscheinlich"),
    ("vllt", "vielleicht"),
    ("evtl", "eventuell"),
    ("bzgl", "bezüglich"),
    ("ggf", "gegebenenfalls"),
    ("bspw", "beispielsweise"),
    ("insb", "insbesondere"),
    ("grds", "grundsätzlich"),
    ("iwie", "irgendwie"),
    ("iwann", "irgendwann"),
    ("mMn", "meiner Meinung nach"),
];

/// The long form Sokki suggests for a short word of 2 to 5 small letters: a common German
/// short form, else the Mac's spell checker's first completion of it that is a longer word.
fn abbreviation_guess(s: &AppSettings, short: &str) -> Option<String> {
    let n = short.chars().count();
    if !(2..=5).contains(&n) || !short.chars().all(|c| c.is_lowercase()) {
        return None;
    }
    if let Some((_, l)) = STARTER_ABBREVIATIONS.iter().find(|(k, _)| *k == short) {
        return Some(l.to_string());
    }
    #[cfg(target_os = "macos")]
    {
        sokki_journal::mac::spell_completions(short, &s.spoken_languages)
            .into_iter()
            .find(|c| {
                c.chars().count() >= n + 3
                    && c.to_lowercase().starts_with(short)
                    && c.chars().all(char::is_alphabetic)
            })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = s;
        None
    }
}

/// Sets `short` to be written out as `long`, and takes `short` out of the Wörterbuch (it is
/// an abbreviation now, not a word).
fn set_abbreviation(app: &AppHandle, short: &str, long: &str) {
    let (short, long) = (short.trim(), long.trim());
    if short.is_empty() || long.is_empty() {
        return;
    }
    let mut s = settings::get_settings(app);
    s.abbreviations.retain(|a| a.short != short);
    s.abbreviations.push(Abbreviation {
        short: short.to_string(),
        long: long.to_string(),
    });
    s.abbreviations.sort_by_key(|a| a.short.to_lowercase());
    s.meetings.glossary.retain(|w| w != short);
    settings::write_settings(app, s);
    log::info!("dictionary: an abbreviation set");
    let app = app.clone();
    std::thread::spawn(move || sync(&app));
}

/// The pill's "Sichern": `short` is written out as `long` from now on.
#[tauri::command]
#[specta::specta]
pub fn dictionary_make_abbreviation(
    app: AppHandle,
    short: String,
    long: String,
) -> Result<(), String> {
    sokki_keys::stop_catching();
    set_abbreviation(&app, &short, &long);
    note_offer(&app, "abbreviation", Some(&short), Some(&long));
    overlay::show_word_pill(
        &app,
        WordPill {
            kind: "abbrev",
            word: short,
            long: Some(long),
        },
    );
    Ok(())
}

/// The pill's Undo after "Sichern": no abbreviation.
#[tauri::command]
#[specta::specta]
pub fn dictionary_remove_abbreviation(app: AppHandle, short: String) -> Result<(), String> {
    let mut s = settings::get_settings(&app);
    s.abbreviations.retain(|a| a.short != short);
    settings::write_settings(&app, s);
    overlay::dismiss_overlay_notice(&app);
    let app2 = app.clone();
    std::thread::spawn(move || sync(&app2));
    Ok(())
}

/// The Wörterbuch page's list of abbreviations, saved whole. Short forms leave the word list.
#[tauri::command]
#[specta::specta]
pub fn dictionary_set_abbreviations(app: AppHandle, list: Vec<Abbreviation>) -> Result<(), String> {
    let mut s = settings::get_settings(&app);
    let mut list: Vec<Abbreviation> = list
        .into_iter()
        .map(|a| Abbreviation {
            short: a.short.trim().to_string(),
            long: a.long.trim().to_string(),
        })
        .filter(|a| !a.short.is_empty() && !a.long.is_empty() && !a.short.contains(' '))
        .collect();
    list.dedup_by(|a, b| a.short == b.short);
    list.sort_by_key(|a| a.short.to_lowercase());
    s.meetings
        .glossary
        .retain(|w| !list.iter().any(|a| &a.short == w));
    s.abbreviations = list;
    settings::write_settings(&app, s);
    let app2 = app.clone();
    std::thread::spawn(move || sync(&app2));
    Ok(())
}

/// Sokki's guess for the long form of `short` (the Wörterbuch page, a word made an
/// abbreviation).
#[tauri::command]
#[specta::specta]
pub fn dictionary_abbreviation_guess(app: AppHandle, short: String) -> Option<String> {
    abbreviation_guess(&settings::get_settings(&app), &short)
}

/// The common short forms the Wörterbuch page suggests.
#[tauri::command]
#[specta::specta]
pub fn dictionary_abbreviation_suggestions() -> Vec<Abbreviation> {
    STARTER_ABBREVIATIONS
        .iter()
        .map(|(s, l)| Abbreviation {
            short: s.to_string(),
            long: l.to_string(),
        })
        .collect()
}

/// The text replacements set in macOS (System Settings › Keyboard › Text Replacements) whose
/// shortcut is one word: Sokki only reads them, never changes them.
#[tauri::command]
#[specta::specta]
pub fn macos_text_replacements() -> Vec<Abbreviation> {
    let Some(home) = std::env::var_os("HOME") else {
        return Vec::new();
    };
    let db = std::path::Path::new(&home).join("Library/KeyboardServices/TextReplacements.db");
    let Ok(c) = rusqlite::Connection::open_with_flags(
        &db,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return Vec::new();
    };
    let Ok(mut q) = c.prepare(
        "SELECT ZSHORTCUT, ZPHRASE FROM ZTEXTREPLACEMENTENTRY \
         WHERE IFNULL(ZWASDELETED, 0) = 0 AND ZSHORTCUT IS NOT NULL AND ZPHRASE IS NOT NULL",
    ) else {
        return Vec::new();
    };
    let rows = q.query_map([], |r| {
        Ok(Abbreviation {
            short: r.get::<_, String>(0)?,
            long: r.get::<_, String>(1)?,
        })
    });
    rows.map(|r| {
        r.flatten()
            .filter(|a| {
                !a.short.is_empty()
                    && a.short.chars().all(char::is_alphanumeric)
                    && !a.long.trim().is_empty()
                    && !a.long.contains('\n')
            })
            .collect()
    })
    .unwrap_or_default()
}

/// The offered word was added (click or ⌃⌥W): show it as added, with Undo.
fn added(app: &AppHandle, word: &str) {
    sokki_keys::stop_catching();
    note_offer(app, "added", Some(word), None);
    add_word(app, word);
    overlay::show_word_pill(
        app,
        WordPill {
            kind: "added",
            word: word.to_string(),
            long: None,
        },
    );
}

/// A fix was undone with Backspace: the typed word goes to the Wörterbuch at once.
pub fn kept(app: &AppHandle, word: &str) {
    let s = settings::get_settings(app);
    if !s.autocorrect_add_words || !plain_word(word, 2) {
        return;
    }
    if add_word(app, word) {
        overlay::show_word_pill(
            app,
            WordPill {
                kind: "kept",
                word: word.to_string(),
                long: None,
            },
        );
    }
}

/// The pill's button: add the offered word.
#[tauri::command]
#[specta::specta]
pub fn dictionary_add_word(app: AppHandle, word: String) -> Result<(), String> {
    added(&app, &word);
    Ok(())
}

/// Opens the Wörterbuch with `word` in its field, selected, to correct and add it there.
fn edit(app: &AppHandle, word: &str) {
    sokki_keys::stop_catching();
    note_offer(app, "edit", Some(word), None);
    overlay::dismiss_overlay_notice(app);
    let (a, w) = (app.clone(), word.to_string());
    let _ = app.run_on_main_thread(move || {
        crate::show_main_window(&a);
        let _ = a.emit_to("main", "vocabulary-edit", w);
    });
}

/// The pill's "Bearbeiten …": correct the word in the Wörterbuch before adding it.
#[tauri::command]
#[specta::specta]
pub fn dictionary_edit_word(app: AppHandle, word: String) -> Result<(), String> {
    edit(&app, &word);
    Ok(())
}

/// The pill's Undo: take the word out again.
#[tauri::command]
#[specta::specta]
pub fn dictionary_remove_word(app: AppHandle, word: String) -> Result<(), String> {
    sokki_keys::stop_catching();
    remove_word(&app, &word);
    overlay::dismiss_overlay_notice(&app);
    Ok(())
}

/// The pill's X: never offer this word again.
#[tauri::command]
#[specta::specta]
pub fn dictionary_decline_word(app: AppHandle, word: String) -> Result<(), String> {
    sokki_keys::stop_catching();
    let mut d = read_set(declined_file(&app));
    d.insert(word.to_lowercase());
    write_set(declined_file(&app), &d);
    // and never learned from dictations either (the Wörterbuch's "never learn" list)
    let mut s = settings::get_settings(&app);
    if !s
        .vocabulary_rejected
        .iter()
        .any(|w| w.eq_ignore_ascii_case(&word))
    {
        s.vocabulary_rejected.push(word.clone());
        settings::write_settings(&app, s);
    }
    log::info!("dictionary: a word declined");
    note_offer(&app, "declined", Some(&word), None);
    overlay::dismiss_overlay_notice(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(words: &[&str]) -> BTreeSet<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn teaches_new_words_and_takes_back_only_its_own() {
        let (learn, unlearn) = plan(
            &set(&["Quorbit", "Tarnisio"]),
            &set(&["Tarnisio", "Zentrix"]),
        );
        assert_eq!(learn, vec!["Quorbit"]);
        assert_eq!(unlearn, vec!["Zentrix"]);
    }

    #[test]
    fn only_glossary_words_of_letters_with_the_switch_on() {
        let mut s = crate::settings::get_default_settings();
        s.meetings.glossary = vec![
            "Kelvaro Mendtz".into(),
            "R2D2".into(),
            "O'Brannwick".into(),
            "x".into(),
        ];
        s.vocabulary_learned = vec!["Nuvexa".into()];
        assert!(spelling_words(&s).is_empty(), "off: nothing taught");
        s.autocorrect_add_words = true;
        assert_eq!(
            spelling_words(&s),
            set(&["Kelvaro", "Mendtz", "O'Brannwick"])
        );
    }

    #[test]
    fn offers_a_word_only_the_second_time_it_is_typed() {
        let mut seen = Vec::new();
        assert!(!seen_before(&mut seen, "Quorbit"), "first time: not yet");
        assert!(!seen_before(&mut seen, "Tarnisio"));
        assert!(seen_before(&mut seen, "quorbit"), "second time, any case");
        assert!(
            !seen.contains(&word_hash("Quorbit")),
            "taken off once offered"
        );
        assert!(
            seen.iter().all(|h| !h.contains("Tarnisio")),
            "only hashes kept"
        );
        for i in 0..SEEN_MAX + 10 {
            seen_before(&mut seen, &format!("w{i}"));
        }
        assert_eq!(seen.len(), SEEN_MAX);
        assert!(!seen_before(&mut seen, "Tarnisio"), "the oldest went first");
    }

    #[test]
    fn a_word_one_slip_from_a_known_one_is_a_typo() {
        let g = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(near_known("nihct", &g(&["nicht"])), Some("nicht"), "swap");
        assert_eq!(
            near_known("wahrscheinlihc", &g(&["wahrscheinlich"])),
            Some("wahrscheinlich")
        );
        assert_eq!(
            near_known("LEsbar", &g(&["lesbar"])),
            Some("lesbar"),
            "case"
        );
        assert_eq!(
            near_known("Sokki", &g(&["Sokei"])),
            None,
            "one letter: a name"
        );
        assert_eq!(
            near_known("Gemma", &g(&["Emma"])),
            None,
            "one missing: a name"
        );
        assert_eq!(near_known("Onboarding", &g(&["onbOarding"])), None);
        assert_eq!(near_known("Kelvaro", &g(&[])), None, "no guess: a new word");
    }

    #[test]
    fn a_slip_on_shift_is_no_word() {
        assert!(shift_slip("LEsbar"));
        assert!(!shift_slip("Lesbar"));
        assert!(!shift_slip("NASA"));
        assert!(!shift_slip("iPhone"));
    }

    #[test]
    fn abbreviation_short_forms_are_in_the_dictionary_and_taught() {
        let mut s = crate::settings::get_default_settings();
        s.abbreviations = vec![Abbreviation {
            short: "eig".into(),
            long: "eigentlich".into(),
        }];
        assert!(in_dictionary(&s, "Eig"), "never offered as a new word");
        s.autocorrect_add_words = true;
        assert!(spelling_words(&s).contains("eig"), "never underlined");
        assert_eq!(
            abbreviation_guess(&s, "wsl").as_deref(),
            Some("wahrscheinlich")
        );
        assert_eq!(abbreviation_guess(&s, "Wsl"), None, "only small letters");
        assert_eq!(
            abbreviation_guess(&s, "eigentlich"),
            None,
            "not a short word"
        );
    }

    #[test]
    fn offers_plain_words_only() {
        assert!(plain_word("Quorbit", 3));
        assert!(!plain_word("ab", 3));
        assert!(!plain_word("v2", 2));
        assert!(!plain_word("-ab-", 2));
    }
}
