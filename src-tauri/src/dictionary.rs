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
use crate::settings::{self, Abbreviation, AppSettings, EnglishSpelling, TypoFix};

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

/// Takes `word` out of the Wörterbuch (the pill's Undo), and off autocorrect's kept words,
/// so a word kept by undoing a fix is fixed again.
pub fn remove_word(app: &AppHandle, word: &str) {
    if let Some(f) = crate::autocorrect::kept_file(app) {
        match sokki_autocorrect::forget_kept(&f, word) {
            Ok(true) => log::info!("dictionary: a kept word taken off autocorrect's list"),
            Ok(false) => {}
            Err(e) => log::warn!("dictionary: can't change autocorrect's kept words: {e}"),
        }
    }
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

/// Autocorrect left `word` as typed. Checked on the dictionary's own thread, so the spell
/// checker's answers never hold up autocorrect's next key.
pub fn offer(app: &AppHandle, word: &str) {
    to_worker(app, Job::Typed(word.to_string()));
}

/// What the dictionary's thread looks at.
enum Job {
    /// a word autocorrect left as typed
    Typed(String),
    /// a word the user kept by undoing a fix
    Kept(String),
}

fn to_worker(app: &AppHandle, job: Job) {
    static WORKER: std::sync::OnceLock<Mutex<std::sync::mpsc::Sender<Job>>> =
        std::sync::OnceLock::new();
    let tx = WORKER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        let app = app.clone();
        let _ = std::thread::Builder::new()
            .name("dictionary-offer".into())
            .spawn(move || {
                for job in rx {
                    match job {
                        Job::Typed(w) => check_typed(&app, &w),
                        Job::Kept(w) => check_kept(&app, &w),
                    }
                }
            });
        Mutex::new(tx)
    });
    let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send(job);
}

/// Offers `word` on the pill if no dictionary of the user's languages knows it (British and
/// American English both count), it isn't in the Wörterbuch, it wasn't offered or declined
/// before, and this is the second time it is typed.
fn check_typed(app: &AppHandle, word: &str) {
    let s = settings::get_settings(app);
    if !s.autocorrect_add_words
        || !plain_word(word, 3)
        || shift_slip(word)
        || in_dictionary(&s, word)
    {
        return;
    }
    // "" asks for the user's own languages (no spoken languages set)
    #[cfg(target_os = "macos")]
    let lang = |l: &str| -> Vec<String> {
        if l.is_empty() {
            Vec::new()
        } else {
            vec![l.to_string()]
        }
    };
    #[cfg(target_os = "macos")]
    let known = |w: &str, l: &str| sokki_journal::mac::spell_known(w, &lang(l));
    #[cfg(not(target_os = "macos"))]
    let known = |_: &str, _: &str| false;
    #[cfg(target_os = "macos")]
    let guesses = |w: &str, l: &str| sokki_journal::mac::spell_guesses(w, &lang(l));
    #[cfg(not(target_os = "macos"))]
    let guesses = |_: &str, _: &str| Vec::<String>::new();
    let spoken: Vec<String> = if s.spoken_languages.is_empty() {
        vec![String::new()]
    } else {
        s.spoken_languages.clone()
    };

    // a word written the British and the American way: counted, never offered. The first
    // time both spellings were typed, the pill asks once which English to write (Robin,
    // 30.11.2026: "it should ask whether to set US or british english, and keep that").
    // only pairs Sokki can rewrite (no German word in them), so the answer always works
    if let Some((us, gb)) = english_pair(word, &spoken, &known, &guesses)
        .filter(|(us, gb)| english_pairs().contains(&(us.to_lowercase(), gb.to_lowercase())))
    {
        let other = if word.eq_ignore_ascii_case(&us) {
            &gb
        } else {
            &us
        };
        if let Some((mine, theirs)) = note_two_ways(app, word, other) {
            if s.english_spelling.is_none() {
                let counts = if word.eq_ignore_ascii_case(&us) {
                    (mine, theirs)
                } else {
                    (theirs, mine)
                };
                ask_english(app, &us, &gb, counts);
                return;
            }
        }
    }
    match spelling(word, &spoken, &known) {
        Spelling::Known => return,
        Spelling::Variant => {
            note_offer(app, "variant", Some(word), None);
            return;
        }
        Spelling::Unknown => {}
    }
    let key = word.to_lowercase();
    let near;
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
        let all: Vec<String> = spoken.iter().flat_map(|l| guesses(word, l)).collect();
        if let Some(g) = near_known(word, &all) {
            note_offer(app, "typo", Some(word), Some(g));
            return;
        }
        // one letter from a known word: maybe a typo, maybe a name (Sokki ~ Sokei); noted
        // with the offer to measure which, not yet shown
        near = one_letter_from(word, &all).map(str::to_string);
        if !second_sighting(app, word) {
            // only counted: a word seen once stays a hash
            note_offer(app, "first_seen", None, None);
            return;
        }
        o.insert(key);
    }
    // A known word one letter away: maybe a typo, maybe a name. The pill asks, with the
    // known word first (Robin, 30.11.2026: "known word: definitely … because I might be
    // uncertain in some cases").
    let shown = match &near {
        Some(known_word) => overlay::show_word_pill(
            app,
            WordPill {
                kind: "typo",
                word: word.to_string(),
                long: Some(known_word.clone()),
                ..Default::default()
            },
        ),
        None => overlay::show_word_pill(
            app,
            WordPill {
                kind: "offer",
                word: word.to_string(),
                long: abbreviation_guess(&s, word),
                ..Default::default()
            },
        ),
    };
    if shown {
        let (a, w, n) = (app.clone(), word.to_string(), near.clone());
        catch_w(move || match &n {
            Some(fix) => fixed_typo(&a, &w, fix),
            None => added(&a, &w),
        });
        let (a, w, typo) = (app.clone(), word.to_string(), near.is_some());
        catch_e(move || if typo { added(&a, &w) } else { edit(&a, &w) });
        log::info!("dictionary: offered a word");
        note_offer(app, "offered", Some(word), near.as_deref());
    }
}

/// ⌃⌥W does `f` while the pill shows. The pill may stay longer under the mouse; it ends
/// the catch when it fades.
fn catch_w(f: impl Fn() + Send + Sync + 'static) {
    sokki_keys::catch_key(
        W_KEY,
        sokki_keys::hold::CONTROL | sokki_keys::hold::OPTION,
        Duration::from_secs(600),
        f,
    );
}

/// ⌃⌥E does `f` while the pill shows.
fn catch_e(f: impl Fn() + Send + Sync + 'static) {
    sokki_keys::catch_key(
        E_KEY,
        sokki_keys::hold::CONTROL | sokki_keys::hold::OPTION,
        Duration::from_secs(600),
        f,
    );
}

/// The pill asking which English to write: American first, the spelling typed more often
/// blue (and on ⌃⌥W), the other on ⌃⌥E.
fn ask_english(app: &AppHandle, us: &str, gb: &str, (us_n, gb_n): (u32, u32)) {
    let prefer = if gb_n > us_n { "british" } else { "american" };
    let shown = overlay::show_word_pill(
        app,
        WordPill {
            kind: "english",
            word: us.to_string(),
            long: Some(gb.to_string()),
            prefer: Some(prefer),
        },
    );
    if shown {
        let (blue, other) = if prefer == "british" {
            (EnglishSpelling::British, EnglishSpelling::American)
        } else {
            (EnglishSpelling::American, EnglishSpelling::British)
        };
        let (a, u, g) = (app.clone(), us.to_string(), gb.to_string());
        catch_w(move || set_english(&a, Some(blue), &u, &g));
        let (a, u, g) = (app.clone(), us.to_string(), gb.to_string());
        catch_e(move || set_english(&a, Some(other), &u, &g));
        log::info!("dictionary: asked which English to write");
        note_offer(app, "english_asked", Some(us), Some(gb));
    }
}

/// Sets how Sokki writes English (None: ask again), and shows what that means with the
/// pair the pill asked about ("organise → organize from now on"), with Undo.
fn set_english(app: &AppHandle, to: Option<EnglishSpelling>, us: &str, gb: &str) {
    sokki_keys::stop_catching();
    let mut s = settings::get_settings(app);
    s.english_spelling = to;
    settings::write_settings(app, s);
    log::info!("dictionary: English spelling set to {to:?}");
    note_offer(
        app,
        "english",
        None,
        Some(match to {
            Some(EnglishSpelling::American) => "american",
            Some(EnglishSpelling::British) => "british",
            Some(EnglishSpelling::Both) => "both",
            None => "ask",
        }),
    );
    match to {
        Some(EnglishSpelling::American) | Some(EnglishSpelling::British) => {
            let british = to == Some(EnglishSpelling::British);
            overlay::show_word_pill(
                app,
                WordPill {
                    kind: "english_set",
                    word: if british { us } else { gb }.to_string(),
                    long: Some(if british { gb } else { us }.to_string()),
                    prefer: Some(if british { "british" } else { "american" }),
                },
            );
        }
        _ => overlay::dismiss_overlay_notice(app),
    }
}

/// The pill's American / British button. `choice` "american", "british" or "both"; `us` and
/// `gb` the pair it showed.
#[tauri::command]
#[specta::specta]
pub fn dictionary_set_english(
    app: AppHandle,
    choice: Option<EnglishSpelling>,
    us: String,
    gb: String,
) -> Result<(), String> {
    set_english(&app, choice, &us, &gb);
    Ok(())
}

/// The Wörterbuch page's "English spelling" switch (no pill).
#[tauri::command]
#[specta::specta]
pub fn change_english_spelling_setting(
    app: AppHandle,
    value: Option<EnglishSpelling>,
) -> Result<(), String> {
    let mut s = settings::get_settings(&app);
    s.english_spelling = value;
    settings::write_settings(&app, s);
    Ok(())
}

/// The pill's known word: Sokki fixes `typed` to `fix` from now on, with Undo.
fn fixed_typo(app: &AppHandle, typed: &str, fix: &str) {
    sokki_keys::stop_catching();
    note_offer(app, "fix", Some(typed), Some(fix));
    add_typo_fix(app, typed, fix);
    overlay::show_word_pill(
        app,
        WordPill {
            kind: "typofix",
            word: typed.to_string(),
            long: Some(fix.to_string()),
            ..Default::default()
        },
    );
}

/// Sokki writes `typed` as `fix` from now on (the pill, the Wörterbuch page).
fn add_typo_fix(app: &AppHandle, typed: &str, fix: &str) {
    let (typed, fix) = (typed.trim(), fix.trim());
    if typed.is_empty() || fix.is_empty() || typed == fix {
        return;
    }
    let mut s = settings::get_settings(app);
    s.typo_fixes
        .retain(|t| !t.typed.eq_ignore_ascii_case(typed));
    s.typo_fixes.push(TypoFix {
        typed: typed.to_lowercase(),
        fix: fix.to_string(),
    });
    s.typo_fixes.sort_by_key(|t| t.typed.clone());
    settings::write_settings(app, s);
    log::info!("dictionary: a typo fixed from now on");
}

/// The pill's known word (click): fix this typo from now on.
#[tauri::command]
#[specta::specta]
pub fn dictionary_fix_typo(app: AppHandle, typed: String, fix: String) -> Result<(), String> {
    fixed_typo(&app, &typed, &fix);
    Ok(())
}

/// The Wörterbuch page's "Fix from now on" on a repeated typo.
#[tauri::command]
#[specta::specta]
pub fn dictionary_add_typo_fix(app: AppHandle, typed: String, fix: String) -> Result<(), String> {
    add_typo_fix(&app, &typed, &fix);
    Ok(())
}

/// Undo on the pill, or ✕ on the Wörterbuch page: `typed` is left as typed again.
#[tauri::command]
#[specta::specta]
pub fn dictionary_remove_typo_fix(app: AppHandle, typed: String) -> Result<(), String> {
    sokki_keys::stop_catching();
    let mut s = settings::get_settings(&app);
    s.typo_fixes
        .retain(|t| !t.typed.eq_ignore_ascii_case(&typed));
    settings::write_settings(&app, s);
    overlay::dismiss_overlay_notice(&app);
    Ok(())
}

/// The American -> British pairs Sokki rewrites with (`scripts/english-spellings/build.sh`:
/// only pairs the Mac knows on exactly one side and German knows in neither form).
fn english_pairs() -> &'static [(String, String)] {
    static PAIRS: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    PAIRS.get_or_init(|| {
        include_str!("../data/english_spellings.tsv")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once('\t'))
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    })
}

/// What autocorrect writes out besides the abbreviations: the user's typo fixes, and the
/// other English spelling ("organise" -> "organize" with American set). Same rules as an
/// abbreviation: typed key by key, a capital kept, Backspace right after keeps the typed word.
pub fn rewrites(s: &AppSettings) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = s
        .typo_fixes
        .iter()
        .map(|t| (t.typed.clone(), t.fix.clone()))
        .collect();
    match s.english_spelling {
        Some(EnglishSpelling::American) => out.extend(
            english_pairs()
                .iter()
                .map(|(us, gb)| (gb.clone(), us.clone())),
        ),
        Some(EnglishSpelling::British) => out.extend(english_pairs().iter().cloned()),
        _ => {}
    }
    // a word in the Wörterbuch stays as the user wrote it there
    let mine: HashSet<String> = s
        .all_vocabulary()
        .iter()
        .flat_map(|e| {
            e.split_whitespace()
                .map(str::to_lowercase)
                .collect::<Vec<_>>()
        })
        .collect();
    out.retain(|(from, _)| !mine.contains(&from.to_lowercase()));
    out
}

/// A typo the user keeps typing, for the Wörterbuch page.
#[derive(serde::Serialize, specta::Type, Debug, Clone, PartialEq)]
pub struct RepeatedTypo {
    pub typed: String,
    pub fix: String,
    /// how often it was typed (from the offers log)
    pub count: u32,
    /// Sokki fixes it already (`typo_fixes`)
    pub fixed: bool,
}

/// Typos typed twice or more that Sokki noticed (two swapped letters; only the case doesn't
/// count), and the user's typo fixes, most frequent first.
fn repeated_typos(log: &str, fixes: &[TypoFix]) -> Vec<RepeatedTypo> {
    let mut n: std::collections::BTreeMap<(String, String), u32> = Default::default();
    for line in log.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if !matches!(v["event"].as_str(), Some("typo") | Some("fix")) {
            continue;
        }
        let (Some(w), Some(near)) = (v["word"].as_str(), v["near"].as_str()) else {
            continue;
        };
        if w.to_lowercase() == near.to_lowercase() {
            continue;
        }
        *n.entry((w.to_lowercase(), near.to_string())).or_insert(0) += 1;
    }
    let mut out: Vec<RepeatedTypo> = fixes
        .iter()
        .map(|f| RepeatedTypo {
            typed: f.typed.clone(),
            fix: f.fix.clone(),
            count: n
                .iter()
                .filter(|((t, _), _)| t.eq_ignore_ascii_case(&f.typed))
                .map(|(_, c)| *c)
                .sum(),
            fixed: true,
        })
        .collect();
    for ((typed, fix), count) in n {
        if count >= 2 && !out.iter().any(|r| r.typed.eq_ignore_ascii_case(&typed)) {
            out.push(RepeatedTypo {
                typed,
                fix,
                count,
                fixed: false,
            });
        }
    }
    out.sort_by(|a, b| b.count.cmp(&a.count).then(a.typed.cmp(&b.typed)));
    out
}

/// The Wörterbuch page's "Typos you repeat".
#[tauri::command]
#[specta::specta]
pub fn dictionary_repeated_typos(app: AppHandle) -> Vec<RepeatedTypo> {
    let log = app
        .path()
        .app_data_dir()
        .ok()
        .and_then(|d| std::fs::read_to_string(d.join("dictionary_offers.jsonl")).ok())
        .unwrap_or_default();
    repeated_typos(&log, &settings::get_settings(&app).typo_fixes)
}

/// Other spellings of a language the user speaks, each a dictionary of its own on the Mac.
/// The Mac's "en" is American English, so British spellings ("artefact", "optimising") counted
/// as unknown and were offered as new words (Robin, 30.11.2026). Only British English:
/// measured on 30.11.2026 (`docs/research/spelling-variants-2026-11.md`), the Australian, New
/// Zealand and Singapore lists also know common typos ("teh", "seperate", "occured").
const SPELLING_VARIANTS: &[(&str, &str)] = &[("en", "en_GB")];

/// What a typed word is, for the dictionary pill.
#[derive(Debug, PartialEq)]
enum Spelling {
    /// in the dictionary of a language the user speaks
    Known,
    /// only in another spelling of one ("artefact": British, where "en" is American)
    Variant,
    /// in none: a new word or a typo
    Unknown,
}

/// The dictionaries to check `word` in: the user's languages, then their other spellings.
/// `known(word, language)` asks the spell checker.
fn spelling(word: &str, spoken: &[String], known: &dyn Fn(&str, &str) -> bool) -> Spelling {
    if spoken.iter().any(|l| known(word, l)) {
        return Spelling::Known;
    }
    let variants = SPELLING_VARIANTS
        .iter()
        .filter(|(base, _)| spoken.iter().any(|l| l == base))
        .map(|(_, v)| *v);
    for v in variants {
        if known(word, v) {
            return Spelling::Variant;
        }
    }
    Spelling::Unknown
}

/// For an English word that only one of American or British English knows: the pair,
/// American first ("organize", "organise"). The other spelling is the other dictionary's
/// first guess at most two letters away.
fn english_pair(
    word: &str,
    spoken: &[String],
    known: &dyn Fn(&str, &str) -> bool,
    guesses: &dyn Fn(&str, &str) -> Vec<String>,
) -> Option<(String, String)> {
    let (us, gb) = ("en", "en_GB");
    if !spoken.iter().any(|l| l == us) {
        return None;
    }
    let (form, other) = match (known(word, us), known(word, gb)) {
        (true, false) => (us, gb),
        (false, true) => (gb, us),
        _ => return None,
    };
    // a word of another language the user speaks ("color" is German too) isn't a variant
    if spoken.iter().any(|l| l != us && known(word, l)) {
        return None;
    }
    guesses(word, other)
        .into_iter()
        .find(|g| {
            !g.contains(' ')
                && g.to_lowercase() != word.to_lowercase()
                && edit_distance(&g.to_lowercase(), &word.to_lowercase()) <= 2
                && known(g, other)
                && !known(g, form)
        })
        .map(|g| {
            if form == us {
                (word.to_string(), g)
            } else {
                (g, word.to_string())
            }
        })
}

/// Letters to add, drop or change to turn `a` into `b` (Levenshtein).
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut prev = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let cur = row[j];
            row[j] = (prev + usize::from(a[i - 1] != b[j - 1]))
                .min(row[j] + 1)
                .min(row[j - 1] + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// A known word one letter away from `word` (added, dropped or changed, any case). Measured
/// on 29.11.2026 it matches typos and new names alike (16 of 24 new words), so it only goes
/// with the offer into the log, to count how often an offer with one is declined.
fn one_letter_from<'a>(word: &str, guesses: &'a [String]) -> Option<&'a str> {
    let w = word.to_lowercase();
    guesses
        .iter()
        .find(|g| !g.contains(' ') && edit_distance(&g.to_lowercase(), &w) == 1)
        .map(String::as_str)
}

fn two_ways_file(app: &AppHandle) -> Option<PathBuf> {
    Some(
        app.path()
            .app_data_dir()
            .ok()?
            .join("dictionary_two_ways.json"),
    )
}

/// How often each spelling of a word written two ways was typed:
/// `{"organise|organize": {"organise": 5, "organize": 3}}`, keys in small letters.
type TwoWays = std::collections::BTreeMap<String, std::collections::BTreeMap<String, u32>>;

/// Counts `word` (British or American) against its `other` spelling. Returns true the
/// first time both spellings have been typed. In the app data folder only, like the offers.
fn count_two_ways(t: &mut TwoWays, word: &str, other: &str) -> bool {
    let (w, o) = (word.to_lowercase(), other.to_lowercase());
    let key = if w < o {
        format!("{w}|{o}")
    } else {
        format!("{o}|{w}")
    };
    let e = t.entry(key).or_default();
    let had_both = e.get(&o).copied().unwrap_or(0) > 0 && e.get(&w).copied().unwrap_or(0) > 0;
    *e.entry(w).or_insert(0) += 1;
    !had_both && e.get(&o).copied().unwrap_or(0) > 0
}

/// Counts `word` against `other`; the first time both were typed, returns how often each
/// was: (`word`'s count, `other`'s).
fn note_two_ways(app: &AppHandle, word: &str, other: &str) -> Option<(u32, u32)> {
    let p = two_ways_file(app);
    let mut t: TwoWays = p
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let both = count_two_ways(&mut t, word, other);
    if let Some(p) = p {
        if let Ok(body) = serde_json::to_string(&t) {
            let _ = std::fs::write(p, body);
        }
    }
    if !both {
        return None;
    }
    log::info!("dictionary: a word typed in both British and American spelling");
    note_offer(app, "two_ways", Some(word), Some(other));
    let (w, o) = (word.to_lowercase(), other.to_lowercase());
    let key = if w < o {
        format!("{w}|{o}")
    } else {
        format!("{o}|{w}")
    };
    let e = t.get(&key)?;
    Some((
        e.get(&w).copied().unwrap_or(0),
        e.get(&o).copied().unwrap_or(0),
    ))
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
            ..Default::default()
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
            ..Default::default()
        },
    );
}

/// A fix was undone with Backspace and the word ended as it is. Checked on the dictionary's
/// own thread, as the spell checker may take a moment.
pub fn kept(app: &AppHandle, word: &str) {
    to_worker(app, Job::Kept(word.to_string()));
}

/// What to do with a word the user kept by undoing a fix, from the spell checker's answers:
/// a known word needs no saving, one a letter from a known word may be a typo and is asked
/// about, anything else is saved.
#[derive(Debug, PartialEq)]
enum KeptWord {
    Known,
    Ask,
    Save,
}

fn kept_word(word: &str, spelling: Spelling, guesses: &[String]) -> KeptWord {
    if spelling != Spelling::Unknown {
        return KeptWord::Known;
    }
    // Robin, 30.11.2026: "… now saved" — a typo of his own went to the Wörterbuch. Of 22
    // fixes undone with Backspace, 18 were no words, each a letter from the fix.
    if near_known(word, guesses).is_some() || one_letter_from(word, guesses).is_some() {
        return KeptWord::Ask;
    }
    KeptWord::Save
}

fn check_kept(app: &AppHandle, word: &str) {
    let s = settings::get_settings(app);
    if !s.autocorrect_add_words || !plain_word(word, 2) || in_dictionary(&s, word) {
        return;
    }
    let spoken: Vec<String> = if s.spoken_languages.is_empty() {
        vec![String::new()]
    } else {
        s.spoken_languages.clone()
    };
    let what = kept_word(
        word,
        spelling(word, &spoken, &spell_known),
        &spoken
            .iter()
            .flat_map(|l| spell_guesses(word, l))
            .collect::<Vec<_>>(),
    );
    match what {
        KeptWord::Known => note_offer(app, "kept_known", None, None),
        KeptWord::Ask => {
            note_offer(app, "kept_asked", Some(word), None);
            let shown = overlay::show_word_pill(
                app,
                WordPill {
                    kind: "offer",
                    word: word.to_string(),
                    long: None,
                    ..Default::default()
                },
            );
            if shown {
                let (a, w) = (app.clone(), word.to_string());
                catch_w(move || added(&a, &w));
                let (a, w) = (app.clone(), word.to_string());
                catch_e(move || edit(&a, &w));
            }
        }
        KeptWord::Save => {
            note_offer(app, "kept_saved", Some(word), None);
            if add_word(app, word) {
                overlay::show_word_pill(
                    app,
                    WordPill {
                        kind: "kept",
                        word: word.to_string(),
                        long: None,
                        ..Default::default()
                    },
                );
            }
        }
    }
}

/// Whether the spell checker knows `w` in language `l` ("": the user's own languages).
fn spell_known(w: &str, l: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        sokki_journal::mac::spell_known(w, &spell_langs(l))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (w, l);
        false
    }
}

/// The spell checker's guesses for `w` in language `l`.
fn spell_guesses(w: &str, l: &str) -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        sokki_journal::mac::spell_guesses(w, &spell_langs(l))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (w, l);
        Vec::new()
    }
}

#[cfg(target_os = "macos")]
fn spell_langs(l: &str) -> Vec<String> {
    if l.is_empty() {
        Vec::new()
    } else {
        vec![l.to_string()]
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
    fn a_kept_word_a_letter_from_a_known_one_is_asked_about_not_saved() {
        let g = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // made-up words; the guesses stand in for the Mac's spell checker
        assert_eq!(
            kept_word("wrod", Spelling::Unknown, &g(&["word"])),
            KeptWord::Ask,
            "a letter short"
        );
        assert_eq!(
            kept_word("wroks", Spelling::Unknown, &g(&["works"])),
            KeptWord::Ask,
            "two letters swapped"
        );
        assert_eq!(
            kept_word("Quorbit", Spelling::Unknown, &g(&[])),
            KeptWord::Save,
            "a new word"
        );
        assert_eq!(
            kept_word("hat", Spelling::Known, &g(&["hast"])),
            KeptWord::Known,
            "a word already: nothing to save"
        );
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

    /// A made-up spell checker: American, British and German word lists.
    fn mac(word: &str, lang: &str) -> bool {
        let us = ["organize", "color", "definitely", "artifact"];
        let gb = ["organise", "colour", "definitely", "artefact"];
        let de = ["color", "Haus"];
        let w = word.to_lowercase();
        match lang {
            "en" => us.contains(&w.as_str()),
            "en_GB" => gb.contains(&w.as_str()),
            "de" => de.iter().any(|d| d.to_lowercase() == w),
            _ => false,
        }
    }

    fn spoken(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_british_spelling_is_a_variant_not_a_new_word() {
        let en_de = spoken(&["en", "de"]);
        assert_eq!(spelling("artefact", &en_de, &mac), Spelling::Variant);
        assert_eq!(spelling("Organise", &en_de, &mac), Spelling::Variant);
        assert_eq!(spelling("organize", &en_de, &mac), Spelling::Known);
        assert_eq!(spelling("Haus", &en_de, &mac), Spelling::Known);
        assert_eq!(spelling("Quorbit", &en_de, &mac), Spelling::Unknown);
        assert_eq!(spelling("definately", &en_de, &mac), Spelling::Unknown);
        // British only counts for someone who speaks English
        assert_eq!(
            spelling("artefact", &spoken(&["de"]), &mac),
            Spelling::Unknown
        );
    }

    #[test]
    fn a_word_in_one_english_finds_its_other_spelling() {
        let en_de = spoken(&["en", "de"]);
        let guesses = |w: &str, l: &str| -> Vec<String> {
            match (w, l) {
                ("organise", "en") => vec!["organize".into(), "organism".into()],
                ("organize", "en_GB") => vec!["organise".into()],
                ("artefact", "en") => vec!["artifact".into()],
                ("colour", "en") => vec!["color".into()],
                _ => vec![],
            }
        };
        let pair = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!(
            english_pair("organise", &en_de, &mac, &guesses),
            pair("organize", "organise")
        );
        assert_eq!(
            english_pair("organize", &en_de, &mac, &guesses),
            pair("organize", "organise")
        );
        assert_eq!(
            english_pair("artefact", &en_de, &mac, &guesses),
            pair("artifact", "artefact")
        );
        // "color" is also German: not counted as American
        assert_eq!(english_pair("color", &en_de, &mac, &guesses), None);
        // in both: no variant
        assert_eq!(english_pair("definitely", &en_de, &mac, &guesses), None);
        assert_eq!(
            english_pair("organise", &spoken(&["de"]), &mac, &guesses),
            None
        );
    }

    #[test]
    fn both_spellings_typed_shows_once() {
        let mut t = TwoWays::new();
        assert!(!count_two_ways(&mut t, "organise", "organize"));
        assert!(!count_two_ways(&mut t, "Organise", "organize"));
        assert!(count_two_ways(&mut t, "organize", "organise"), "now both");
        assert!(!count_two_ways(&mut t, "organize", "organise"), "only once");
        assert!(!count_two_ways(&mut t, "organise", "organize"));
        let e = &t["organise|organize"];
        assert_eq!((e["organise"], e["organize"]), (3, 2));
    }

    #[test]
    fn letters_apart() {
        assert_eq!(edit_distance("artefact", "artifact"), 1);
        assert_eq!(edit_distance("colour", "color"), 1);
        assert_eq!(edit_distance("optimising", "optimizing"), 1);
        assert_eq!(edit_distance("abc", "abc"), 0);
        assert_eq!(edit_distance("", "ab"), 2);
        let g = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            one_letter_from("definately", &g(&["definitely"])),
            Some("definitely")
        );
        assert_eq!(one_letter_from("Quorbit", &g(&["Orbit", "Quorum"])), None);
    }

    #[test]
    fn english_pairs_are_one_spelling_each_way() {
        let p = english_pairs();
        assert!(p.len() > 1000, "the list loaded: {}", p.len());
        let has = |us: &str, gb: &str| p.iter().any(|(a, b)| a == us && b == gb);
        assert!(has("optimize", "optimise"));
        assert!(has("optimizing", "optimising"));
        assert!(has("artifact", "artefact"));
        // German words are never rewritten, also with a capital: "Organisation", "Analyse",
        // "Liter", "color"
        for w in [
            "organization",
            "organisation",
            "analyse",
            "liter",
            "color",
            "humor",
        ] {
            assert!(!p.iter().any(|(a, b)| a == w || b == w), "{w}");
        }
        assert!(p
            .iter()
            .all(|(a, b)| a != b && !a.is_empty() && !b.is_empty()));
    }

    #[test]
    fn rewrites_follow_the_english_setting_and_typo_fixes() {
        let mut s = crate::settings::get_default_settings();
        assert!(rewrites(&s).is_empty(), "nothing set: nothing rewritten");
        s.english_spelling = Some(EnglishSpelling::American);
        let r = rewrites(&s);
        assert!(r.contains(&("optimise".into(), "optimize".into())));
        assert!(!r.contains(&("optimize".into(), "optimise".into())));
        s.english_spelling = Some(EnglishSpelling::British);
        assert!(rewrites(&s).contains(&("optimize".into(), "optimise".into())));
        s.english_spelling = Some(EnglishSpelling::Both);
        s.typo_fixes = vec![TypoFix {
            typed: "definately".into(),
            fix: "definitely".into(),
        }];
        assert_eq!(
            rewrites(&s),
            vec![("definately".to_string(), "definitely".to_string())]
        );
        // a word in the Wörterbuch is never rewritten
        s.english_spelling = Some(EnglishSpelling::American);
        s.meetings.glossary = vec!["Optimise".into()];
        assert!(!rewrites(&s).iter().any(|(from, _)| from == "optimise"));
    }

    #[test]
    fn repeated_typos_count_two_or_more_and_skip_the_case() {
        let line = |e: &str, w: &str, n: &str| {
            format!(r#"{{"t":"x","event":"{e}","word":"{w}","near":"{n}"}}"#)
        };
        let log = [
            line("typo", "wrod", "word"),
            line("typo", "wrod", "word"),
            line("typo", "Wrod", "word"),
            line("typo", "nihct", "nicht"),
            line("typo", "haus", "Haus"),
            line("typo", "haus", "Haus"),
            line("offered", "Quorbit", "Orbit"),
            "not json".into(),
        ]
        .join("\n");
        let fixes = vec![TypoFix {
            typed: "definately".into(),
            fix: "definitely".into(),
        }];
        let r = repeated_typos(&log, &fixes);
        assert_eq!(r.len(), 2, "{r:?}");
        assert_eq!(
            (
                r[0].typed.as_str(),
                r[0].fix.as_str(),
                r[0].count,
                r[0].fixed
            ),
            ("wrod", "word", 3, false)
        );
        assert_eq!(
            (r[1].typed.as_str(), r[1].count, r[1].fixed),
            ("definately", 0, true)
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
