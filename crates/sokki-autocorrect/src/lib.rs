//! Sokki fixes typos as you type, in the apps where macOS doesn't (Chrome, Slack, Claude …).
//!
//! The phone keyboard fixes a word when the space after it is typed. On the Mac Sokki does
//! the same from outside the app, through Accessibility:
//!
//! 1. **No new keyboard hook.** Sokki's existing hook only counts key presses
//!    (`sokki_keys::key_downs`). When the count changes, a thread of Sokki's own reads the
//!    focused text field. The hook never waits for it, so typing can't stall, and the hook
//!    is gone within 250 ms of Accessibility being switched off (`src-tauri/src/accessibility.rs`).
//! 2. **Only a word just typed.** Every letter of the word and the character after it (space,
//!    . , ! ? ; :) must have come in key by key: each read shows the last one's text plus no
//!    more characters than keys were pressed, at the cursor. Pastes, dictation, autocomplete
//!    and other programs' changes are never touched.
//! 3. **Decide.** The phone's model ([`sokki_typos::Typos`]) on that word and the words
//!    before it in its sentence.
//! 4. **Replace safely.** Read the field again; only if the word is still there, unchanged,
//!    and no key was pressed since, select it and type the fix over it, then put the cursor
//!    back. Read once more and log whether the field now holds exactly what was meant.
//! 5. **Undo.** Backspace right after a fix (it deletes the space) brings the typed word back.
//!    Only when the user then ends that word as it is (a space, . , …) does Sokki keep it and
//!    never change it again. A Backspace into the word means the user is fixing their own typo:
//!    nothing is kept (Robin, 30 Nov 2026: "… now saved"; 22 of 22 undos came within a
//!    second of the fix, and 18 of the 22 words were no words).
//!
//! Never: password or protected fields, secure input, terminals, password managers, code
//! editors, Sokki itself, and Apple's own apps, where macOS autocorrect already works (two
//! correctors on one word would fight). Off until the user switches it on.
//! SPDX-License-Identifier: GPL-3.0-only

pub mod fixlog;
pub mod tail;
pub mod text;

#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(any(target_os = "macos", windows))]
pub mod runner;
#[cfg(windows)]
pub mod windows;

/// The focused field, the app in front and what to wake: Accessibility on the Mac, UI
/// Automation on Windows.
#[cfg(target_os = "macos")]
pub use mac as platform;
#[cfg(windows)]
pub use windows as platform;

use std::collections::HashSet;
use std::path::PathBuf;

pub use sokki_typos;
pub use text::{u16_len, Utf16};

/// A text field, as Accessibility shows it. Offsets and lengths are in UTF-16 code units,
/// as macOS counts them.
pub trait Field {
    /// The app's bundle id.
    fn app(&self) -> &str;
    /// The field's whole text.
    fn value(&self) -> Option<String>;
    /// The selection: (start, length). Length 0 is a cursor.
    fn selection(&self) -> Option<(usize, usize)>;
    /// Whether Sokki can select text and type over it in this field.
    fn replaceable(&self) -> bool;
    fn select(&self, start: usize, len: usize) -> bool;
    /// Types `text` over the selection.
    fn insert(&self, text: &str) -> bool;
    /// Moves the cursor `n` characters to the right, as the arrow key does. `false` when the
    /// field can't.
    fn step_right(&self, _n: usize) -> bool {
        false
    }
    /// Waits briefly until the field's text passes `ok` (apps may show a change a few ms late).
    fn settle(&self, ok: &dyn Fn(&str) -> bool) -> bool {
        self.settle_within(250, ok)
    }
    /// [`Field::settle`], waiting at most `ms`.
    fn settle_within(&self, ms: u64, ok: &dyn Fn(&str) -> bool) -> bool {
        let _ = ms;
        self.value().is_some_and(|v| ok(&v))
    }
    /// Keeps the user's keys from reaching the app until [`Field::release_keys`], so none
    /// lands while a word is swapped: the hook holds them and sends them on, in order.
    /// `None`: this field can't hold keys.
    fn hold_keys(&self) -> Option<Held> {
        None
    }
    /// Sends the held keys on to the app, in the order they were typed.
    fn release_keys(&self) {}
}

/// What [`Field::hold_keys`] knows when the hold starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    /// The key count: keys counted up to it went to the app, later ones are held.
    pub keys: u64,
    /// How long ago the last key went to the app, ms. A key that went just now may not show
    /// in the field yet (Chrome shows keys a few ms late).
    pub since_last_key_ms: u64,
}

/// Apps where Sokki never fixes: the system or the app already does (Apple's own apps,
/// Microsoft Office), a typo fix would break a command or code, or what is typed is a secret.
/// Bundle ids on the Mac, file names on Windows (compared without case).
pub const NEVER: &[&str] = &[
    // terminals
    "com.googlecode.iterm2",
    "dev.warp.Warp-Stable",
    "com.mitchellh.ghostty",
    "net.kovidgoyal.kitty",
    "org.alacritty",
    "com.github.wez.wezterm",
    // code editors
    "com.microsoft.VSCode",
    "com.microsoft.VSCodeInsiders",
    "com.todesktop.230313mzl4w4u92", // Cursor
    "dev.zed.Zed",
    "com.sublimetext.4",
    // password managers
    "com.1password.1password",
    "com.bitwarden.desktop",
    // Sokki
    "org.sokki.app",
    "org.sokki.test",
    // Windows, by file name: terminals, code editors, password managers, Sokki, and
    // Microsoft Office, which has an autocorrect of its own (as Apple's apps do on the Mac)
    "WindowsTerminal.exe",
    "OpenConsole.exe",
    "conhost.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "mintty.exe",
    "Code.exe",
    "Code - Insiders.exe",
    "Cursor.exe",
    "Zed.exe",
    "sublime_text.exe",
    "devenv.exe",
    "idea64.exe",
    "pycharm64.exe",
    "webstorm64.exe",
    "clion64.exe",
    "rider64.exe",
    "goland64.exe",
    "phpstorm64.exe",
    "rustrover64.exe",
    "datagrip64.exe",
    "1Password.exe",
    "Bitwarden.exe",
    "KeePass.exe",
    "KeePassXC.exe",
    "sokki.exe",
    "WINWORD.EXE",
    "OUTLOOK.EXE",
    "POWERPNT.EXE",
    "EXCEL.EXE",
    "ONENOTE.EXE",
];

/// Whether Sokki may fix words in this app.
pub fn allowed(app: &str, excluded: &[String]) -> bool {
    !app.is_empty()
        && !app.starts_with("com.apple.")
        && !app.starts_with("com.jetbrains.")
        && !NEVER.iter().any(|n| n.eq_ignore_ascii_case(app))
        && !excluded.iter().any(|x| x.eq_ignore_ascii_case(app))
}

/// What one look at the field did.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Nothing to do: no word just ended, or it needs no fix.
    Nothing,
    /// A fix was found but not made, and why.
    Skipped(&'static str),
    /// The typed word was replaced; `exact`: the field now holds exactly what was meant.
    Fixed {
        typed: String,
        fix: String,
        exact: bool,
    },
    /// Backspace right after a fix brought the typed word back, and the user ended it as it is
    /// (a space, . , …): it is kept from now on.
    Undone { typed: String, fix: String },
    /// Backspace right after a fix: the typed word is back, but not kept yet; that waits for
    /// what the user does next ([`Outcome::Undone`] or [`Outcome::Retyped`]).
    Reverted { typed: String, fix: String },
    /// The user changed the word Backspace brought back (deleted into it, typed a letter): they
    /// were fixing their own typo, not undoing Sokki's fix. Nothing is kept.
    Retyped { typed: String, fix: String },
    /// A short form of the user's was written out ("eig" -> "eigentlich").
    Expanded { short: String, long: String },
    /// Backspace right after an expansion: the short form is back, this once.
    Restored { short: String, long: String },
    /// A word typed key by key that Sokki leaves as it is (no fix for it). The host may judge
    /// it (typo or new word) when the Mac's spell checker doesn't know it. `context`: the
    /// field's paragraph up to and with the word (at most [`CONTEXT_CHARS`] characters), the
    /// sentence a judge needs.
    Typed { word: String, context: String },
    /// A word ended by "." or ":" went on with a letter, digit or "/" right after it: it is part
    /// of an address, a file name or a URL (peec.ai, notes.md, https://), never a word to fix or
    /// offer. `fix`: the fix made at the "." that was taken back, if any.
    Address { typed: String, fix: Option<String> },
    /// The model has a fix, but Sokki didn't see every letter of the word typed (a paste,
    /// dictation, or a read it missed), so it left the word. Recorded to find such losses.
    Missed {
        typed: String,
        fix: String,
        why: &'static str,
    },
}

/// How much of the paragraph before a typed word [`Outcome::Typed`] carries.
pub const CONTEXT_CHARS: usize = 400;

/// The paragraph of `text` up to `end` (UTF-16), its last [`CONTEXT_CHARS`] characters, cut at
/// a space.
fn context_before(text: &str, end: usize) -> String {
    let head = text::prefix_u16(text, end);
    let para = head.rsplit('\n').next().unwrap_or("");
    let n = para.chars().count();
    if n <= CONTEXT_CHARS {
        return para.trim_start().to_string();
    }
    let tail: String = para.chars().skip(n - CONTEXT_CHARS).collect();
    match tail.find(' ') {
        Some(i) => tail[i + 1..].to_string(),
        None => tail,
    }
}

struct Last {
    app: String,
    text: String,
    cursor: usize,
    /// key presses counted at this read
    keys: u64,
    /// keys counted by now that the text doesn't show yet (the app is behind)
    owed: u64,
    /// UTF-16 units typed in a row, key by key, ending at the cursor
    run: usize,
}

struct Done {
    app: String,
    /// where the fix starts, UTF-16
    start: usize,
    typed: String,
    fix: String,
    /// the field's text right after the fix
    text: String,
    /// the cursor right after the fix (after the word-ending character)
    cursor: usize,
    /// an abbreviation written out, not a typo fixed: undoing it keeps nothing
    expansion: bool,
}

/// A fix undone with Backspace: the typed word is back and waits to be ended as it is.
struct Reverted {
    app: String,
    typed: String,
    fix: String,
    /// the field's text with the word back
    text: String,
    /// the cursor right after the word
    cursor: usize,
}

/// A word ended by "." or ":", until the next character shows whether it was the word's end
/// or part of an address (Robin, 30 Nov 2026: "peec" in "peec.ai" was offered for the
/// dictionary).
struct Dotted {
    app: String,
    /// where the word starts, UTF-16
    start: usize,
    typed: String,
    /// the fix made at the ".", if any
    fix: Option<String>,
    /// the field's text right after the "." (after the fix, if one was made)
    text: String,
    /// the cursor right after the "."
    cursor: usize,
}

/// Characters that end a word but may sit inside an address, a file name or a URL.
const MAY_CONTINUE: &[char] = &['.', ':'];

/// Fixes typos as they are typed. One per reading thread.
pub struct Autocorrect {
    typos: sokki_typos::Typos,
    last: Option<Last>,
    done: Option<Done>,
    reverted: Option<Reverted>,
    dotted: Option<Dotted>,
    /// words the user undid a fix of: never changed again
    kept: HashSet<String>,
    /// the user's own words (Sokki's Vocabulary): never changed, and a typo one slip from one
    /// is fixed to it
    user_words: Vec<String>,
    /// the user's abbreviations, short form -> long form ([`Autocorrect::set_abbreviations`])
    abbreviations: Vec<(String, String)>,
    /// words the user types often that are theirs ([`Autocorrect::set_own_words`]): never changed
    own_words: Vec<String>,
    /// [`sokki_typos::Typos::own_word`] for every candidate seen: the hourly update checks only
    /// new ones (a year of journal gives ~6,000 candidates, 0.2 s to check, 3 Dec 2026)
    own_checked: std::collections::HashMap<String, bool>,
    kept_file: Option<PathBuf>,
    /// The last read showed the field as before although keys were pressed: the app hasn't
    /// updated what Accessibility sees yet (Chrome takes a few ms). Look again soon.
    stale: bool,
}

/// Characters that end a word. U+00A0: rich editors in browsers (Slack, Claude, Gmail) show a
/// space typed at the end of a line as a no-break space.
/// How many key presses the app may show late, carried from one read to the next.
const MAX_OWED: u64 = 2;

const WORD_END: &[char] = &[' ', '\u{a0}', '.', ',', '!', '?', ';', ':'];

impl Autocorrect {
    /// `kept_file`: one word per line, the words the user kept by undoing a fix.
    pub fn new(mut typos: sokki_typos::Typos, kept_file: Option<PathBuf>) -> Autocorrect {
        let kept = read_kept(kept_file.as_deref());
        typos.lexicon.set_personal(kept.iter().cloned());
        Autocorrect {
            typos,
            last: None,
            done: None,
            reverted: None,
            dotted: None,
            kept,
            user_words: Vec::new(),
            abbreviations: Vec::new(),
            own_words: Vec::new(),
            own_checked: std::collections::HashMap::new(),
            kept_file,
            stale: false,
        }
    }

    /// The letter keys of the layout in use, row by row ([`sokki_typos::Typos::set_keyboard`]).
    pub fn set_keyboard(&mut self, rows: &[String; 3]) {
        self.typos.set_keyboard(rows);
    }

    /// The user's own words (Sokki's Vocabulary, its learned words). An entry of several words
    /// adds each of them. Returns how many words the model now has from the user.
    pub fn set_user_words(&mut self, words: &[String]) -> usize {
        let mut out: Vec<String> = Vec::new();
        for w in words.iter().flat_map(|w| w.split_whitespace()) {
            let w = w.trim_matches(|c: char| !c.is_alphanumeric());
            if w.chars().count() >= 2 && !out.iter().any(|x| x == w) {
                out.push(w.to_string());
            }
        }
        self.user_words = out;
        // they also fix a typo one slip away (Zenrtix -> Zentrix); kept words don't
        self.typos
            .lexicon
            .set_targets(self.user_words.iter().cloned());
        self.refresh_personal();
        self.user_words.len()
    }

    /// Words the user typed key by key often (the host counts them in the journal): those that
    /// are theirs ([`sokki_typos::Typos::own_word`]: no dictionary or common word, no common word
    /// one slip away) are never changed (json, gstack, a project name in lower case). Returns how
    /// many count.
    pub fn set_own_words(&mut self, candidates: &[String]) -> usize {
        let mut own = Vec::new();
        for w in candidates {
            let typos = &self.typos;
            if *self
                .own_checked
                .entry(w.clone())
                .or_insert_with(|| typos.own_word(w))
            {
                own.push(w.clone());
            }
        }
        self.own_words = own;
        self.refresh_personal();
        self.own_words.len()
    }

    /// The user's abbreviations (short form, long form): a short form typed key by key and
    /// ended like a word is written out. A short form in small letters also matches typed with
    /// a capital ("Eig" -> "Eigentlich") or in capitals ("EIG" -> "EIGENTLICH"); one with
    /// capitals of its own ("mMn") only as written.
    pub fn set_abbreviations(&mut self, list: &[(String, String)]) {
        self.abbreviations = list
            .iter()
            .map(|(s, l)| (s.trim().to_string(), l.trim().to_string()))
            .filter(|(s, l)| !s.is_empty() && !l.is_empty() && s != l)
            .collect();
    }

    /// The long form for a typed word, if it is one of the user's short forms.
    pub fn expansion(&self, word: &str) -> Option<String> {
        if let Some((_, l)) = self.abbreviations.iter().find(|(s, _)| s == word) {
            return Some(l.clone());
        }
        let lower = word.to_lowercase();
        let (_, long) = self
            .abbreviations
            .iter()
            .find(|(s, _)| *s == s.to_lowercase() && *s == lower)?;
        let mut c = word.chars();
        let first_up = c.next().is_some_and(char::is_uppercase);
        let all_up = first_up && word.chars().count() > 1 && c.all(char::is_uppercase);
        Some(if all_up {
            long.to_uppercase()
        } else if first_up {
            let mut l = long.chars();
            l.next()
                .map(|f| f.to_uppercase().chain(l).collect())
                .unwrap_or_default()
        } else {
            long.clone()
        })
    }

    /// Reads the kept words again: the host may take one out ([`forget_kept`], the pill's
    /// Undo). Cheap when nothing changed.
    pub fn reload_kept(&mut self) {
        let now = read_kept(self.kept_file.as_deref());
        if now != self.kept {
            self.kept = now;
            self.refresh_personal();
        }
    }

    fn refresh_personal(&mut self) {
        let words = self
            .kept
            .iter()
            .chain(&self.user_words)
            .chain(&self.own_words)
            .cloned();
        self.typos.lexicon.set_personal(words.collect::<Vec<_>>());
    }

    /// Forget the field: focus moved, or the switch went off.
    pub fn reset(&mut self) {
        self.last = None;
        self.done = None;
        self.reverted = None;
        self.dotted = None;
        self.stale = false;
    }

    /// Whether the last look came too early (the field didn't show the new keys yet), so the
    /// caller should look again shortly even without a new key.
    pub fn stale(&self) -> bool {
        self.stale
    }

    /// Look at the focused field after a key press. `keys`: reads the key-press count
    /// (`sokki_keys::key_downs`); a change between the read and the swap means the user typed
    /// on, and the swap is left out.
    pub fn on_key(&mut self, field: &dyn Field, keys: &dyn Fn() -> u64) -> Outcome {
        let keys_at_read = keys();
        let (Some(text), Some((cursor, sel))) = (field.value(), field.selection()) else {
            self.reset();
            return Outcome::Nothing;
        };
        let app = field.app().to_string();
        // Keys were pressed, but the field looks exactly as at the last read: the app hasn't
        // caught up yet. Keep everything as it was and look again, or the typed run is lost.
        // The same when a key landed while Sokki read the field (Electron apps take a few ms
        // per read): the text may hold a character the key count doesn't, or the cursor one
        // the text doesn't. Such a read lost the typed run of a word (T3 Code, 26 Nov 2026).
        self.stale = keys() != keys_at_read
            // the cursor read came after the app took a key the text read didn't show yet
            // (text and cursor are two reads): a cursor past the end of the text (the fast
            // typing simulation, 5-10 ms behind: 4 in 10 typos lost their start, 27 Nov 2026)
            || cursor + sel > u16_len(&text)
            || matches!(&self.last, Some(p) if p.app == app && p.text == text
            && p.cursor == cursor && keys_at_read != p.keys);
        if self.stale {
            return Outcome::Nothing;
        }
        // How much of the text before the cursor was typed key by key: it grows when the field
        // holds the last read's text plus no more characters than keys were pressed, at the
        // cursor. A paste (one key, many characters), dictation (no keys) or a move resets it.
        let prev = self.last.take().filter(|p| p.app == app);
        // the text changed since the last look in this field (not a move, not a new field)
        let changed = prev.as_ref().is_some_and(|p| !same_text(&p.text, &text));
        // an edit at the cursor that added no more characters than keys were pressed (typing,
        // Backspace, both between two looks, a word deleted with one key): where it starts.
        // Keys the last read counted but the app didn't show yet count here too, and one
        // character more than keys once a key was pressed: the key count misses about 1 key in
        // 40 in every app (the journal, 27 Nov 2026), so one key often brought two characters.
        let (pressed, owed_before) = prev
            .as_ref()
            .map_or((0, 0), |p| (keys_at_read.saturating_sub(p.keys), p.owed));
        let counted = pressed + owed_before;
        let allowed = counted + u64::from(pressed > 0);
        let mut edit = prev
            .as_ref()
            .and_then(|p| edit_at_cursor(&p.text, p.cursor, &text, cursor))
            .filter(|&(_, added)| added as u64 <= allowed);
        // The text shows the new keys but the cursor hasn't moved past them yet: T3 Code (a rich
        // editor in Electron) shows the selection a few ms after the text. Such a read broke the
        // typed run: 234 words whose fix Sokki knew were left (5–10 Dec 2026, chacne -> Chance),
        // and the simulation fixed 305 of 1,440 typos. When all that changed is characters added
        // exactly at the last read's cursor, the cursor is after them, wherever it shows.
        // A space typed at the end counts too: the edit check lets whitespace at the end come and
        // go, so it "fits" with fewer characters added than the text grew by (a letter and the
        // space between two looks), and the cursor before the space.
        let shown = cursor;
        let mut cursor = cursor;
        if pressed + owed_before > 0 && sel == 0 {
            let late = prev.as_ref().and_then(|p| {
                let grown = u16_len(&text).saturating_sub(u16_len(&p.text));
                if !edit.is_none_or(|(_, added)| added < grown) {
                    return None;
                }
                let mut k = inserted_exactly_at(&p.text, p.cursor, &text)?;
                // more than was typed, and the text now ends in a line break: the empty last line
                // the editor adds (Claude's composer). The cursor is before it.
                if k as u64 > counted
                    && p.cursor + k == u16_len(&text)
                    && at_line_break(&text, p.cursor + k - 1)
                {
                    k -= 1;
                }
                // a letter and more after it: only as many as keys were pressed, or an empty last
                // line the editor adds (Claude's composer) would end the word
                let typed = edit.is_none_or(|(_, added)| added == 0) || k as u64 <= counted;
                (typed
                    && k as u64 <= allowed
                    && cursor < p.cursor + k
                    && cursor + CURSOR_LATE >= p.cursor)
                    .then_some((p.cursor, k))
            });
            if let Some((at, k)) = late {
                log::debug!("autocorrect: the cursor shows {} late", at + k - cursor);
                cursor = at + k;
                edit = Some((at, k));
            }
        }
        // The last read's cursor was behind too (a paste, a click, a read that went wrong): the
        // new characters stand a little after it, and as long as the cursor shows late no later
        // read fits either, so whole messages went without a fix (27 Dec 2026). Where they were
        // added says where the cursor is; the typed run starts with them.
        let mut restarted = None;
        if edit.is_none() && pressed + owed_before > 0 && sel == 0 {
            if let Some((at, k)) = prev.as_ref().and_then(|p| {
                let (at, k) = inserted_somewhere(&p.text, &text)?;
                (k as u64 <= counted
                    && at > p.cursor
                    && at <= p.cursor + CURSOR_LATE
                    && cursor >= p.cursor
                    && cursor < at + k)
                    .then_some((at, k))
            }) {
                log::debug!(
                    "autocorrect: the cursor was behind, now {}",
                    at + k - cursor
                );
                cursor = at + k;
                restarted = Some(k);
            }
        }
        let edit_from = edit.map(|(from, _)| from);
        // keys still to show up, at most a few (a key that typed nothing must not open the
        // door to a paste later)
        let owed = edit
            .map(|(_, added)| added)
            .or(restarted)
            .map_or(0, |added| {
                (pressed + owed_before)
                    .saturating_sub(added as u64)
                    .min(MAX_OWED)
            });
        let run = match (&prev, edit_from) {
            // the first character in an empty field (a new message, a sent one cleared): first,
            // as the old text may begin with the same letter. Without this the first word of a
            // message was never fixed.
            _ if cursor == 1 && u16_len(&text) == 1 => 1,
            _ if restarted.is_some() => restarted.unwrap_or(0),
            // the run keeps its start, or starts where the edit did if that was before it
            (Some(p), Some(from)) => cursor - from.min(p.cursor - p.run),
            // a run starts with one typed character: the last read's text plus that character
            // just before the cursor (after a click elsewhere in the text, or a key the last
            // read missed)
            (Some(p), None)
                if cursor > 0
                    && keys_at_read > p.keys
                    && same_text(&text::remove_u16(&text, cursor - 1, 1), &p.text) =>
            {
                1
            }
            _ => 0,
        };
        // A typed run broke although keys were pressed: say how, in numbers only (no text), to
        // find the cases autocorrect still loses (the Claude app, 26 Nov 2026).
        if let (Some(p), None, None) = (&prev, edit_from, restarted) {
            if keys_at_read > p.keys && p.run > 1 && changed {
                let (a, b): (Vec<u16>, Vec<u16>) = (
                    p.text.encode_utf16().collect(),
                    text.encode_utf16().collect(),
                );
                let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
                let end = a
                    .iter()
                    .rev()
                    .zip(b.iter().rev())
                    .take(a.len().min(b.len()) - start)
                    .take_while(|(x, y)| x == y)
                    .count();
                log::debug!(
                    "autocorrect: typed run of {} lost: length {} -> {}, cursor {} -> {}, keys +{}, \
                     same start {start}, same end {end}, selection {sel}",
                    p.run,
                    a.len(),
                    b.len(),
                    p.cursor,
                    shown,
                    keys_at_read - p.keys
                );
            }
        }
        self.last = Some(Last {
            app: app.clone(),
            text: text.clone(),
            cursor,
            keys: keys_at_read,
            owed,
            run,
        });
        // after Backspace brought a typed word back: kept only once ended as it is
        if let Some(r) = self.reverted.take() {
            let same_field = r.app == app;
            if same_field && sel == 0 && same_text(&text, &r.text) && cursor == r.cursor {
                // nothing happened yet (a modifier key, a read before the app caught up)
                self.reverted = Some(r);
                return Outcome::Nothing;
            }
            let ended = same_field
                && sel == 0
                && cursor == r.cursor + 1
                && Utf16::new(&text)
                    .char_before(cursor)
                    .is_some_and(|c| WORD_END.contains(&c))
                && same_text(&text::remove_u16(&text, r.cursor, 1), &r.text);
            if ended {
                self.keep(&r.typed);
                return Outcome::Undone {
                    typed: r.typed,
                    fix: r.fix,
                };
            }
            if same_field && !same_text(&text, &r.text) {
                return Outcome::Retyped {
                    typed: r.typed,
                    fix: r.fix,
                };
            }
        }
        if let Some(d) = self.dotted.take() {
            if d.app == app && sel == 0 && same_text(&text, &d.text) && cursor == d.cursor {
                self.dotted = Some(d); // nothing happened yet
                return Outcome::Nothing;
            }
            let next = Utf16::new(&text).char_before(cursor);
            let went_on = d.app == app
                && sel == 0
                && cursor == d.cursor + 1
                && next.is_some_and(|c| c.is_alphanumeric() || c == '/')
                && same_text(&text::remove_u16(&text, d.cursor, 1), &d.text);
            if went_on {
                let Some(fix) = d.fix else {
                    return Outcome::Address {
                        typed: d.typed,
                        fix: None,
                    };
                };
                // put the typed word back: the field holds the fix, the dot and one more
                // character
                if !field.replaceable() {
                    return Outcome::Skipped("field can't be replaced");
                }
                let o = self.replace(
                    field,
                    &text,
                    d.start,
                    &fix,
                    &d.typed,
                    cursor,
                    keys,
                    keys_at_read,
                );
                self.done = None;
                return match o {
                    Outcome::Fixed { .. } => Outcome::Address {
                        typed: d.typed,
                        fix: Some(fix),
                    },
                    o => o,
                };
            }
            // the dot deleted again: nothing decided yet (a fix stays undoable with Backspace)
            let deleted = d.app == app
                && d.cursor > 0
                && cursor + 1 == d.cursor
                && same_text(&text, &text::remove_u16(&d.text, d.cursor - 1, 1));
            // anything else (a space, a line break, the message sent): it was the word's end
            if d.fix.is_none() && !deleted {
                // an English word in German form (tracken, shippen) is a word: nothing to learn
                if self.typos.english_word(&d.typed) {
                    return Outcome::Nothing;
                }
                return Outcome::Typed {
                    context: context_before(&d.text, d.start + text::u16_len(&d.typed)),
                    word: d.typed,
                };
            }
        }
        if sel != 0 {
            return Outcome::Nothing;
        }
        // Backspace right after a fix: bring the typed word back
        if let Some(d) = self.done.take() {
            if d.app == app
                && d.cursor > 0
                && cursor == d.cursor - 1
                && text == text::remove_u16(&d.text, d.cursor - 1, 1)
            {
                return self.undo(field, d, &text, keys, keys_at_read);
            }
        }
        // nothing typed: only worth a look (for the list of misses) when the text changed
        if cursor == 0 || (run == 0 && !changed) {
            return Outcome::Nothing;
        }
        let u = Utf16::new(&text);
        let Some(end) = u.char_before(cursor) else {
            return Outcome::Nothing;
        };
        if !WORD_END.contains(&end) {
            return Outcome::Nothing;
        }
        let Some((start, word, prevs)) = text::word_before(&u, cursor - 1) else {
            return Outcome::Nothing;
        };
        // the user's abbreviation: written out, before any typo fix
        if let Some(long) = self.expansion(&word) {
            if run < cursor - start {
                // pasted or dictated: left as it is
                return Outcome::Nothing;
            }
            if !field.replaceable() {
                return Outcome::Skipped("field can't be replaced");
            }
            return match self.replace(
                field,
                &text,
                start,
                &word,
                &long,
                cursor,
                keys,
                keys_at_read,
            ) {
                Outcome::Fixed { typed, fix, .. } => {
                    if let Some(d) = self.done.as_mut() {
                        d.expansion = true;
                    }
                    Outcome::Expanded {
                        short: typed,
                        long: fix,
                    }
                }
                o => o,
            };
        }
        if self.kept.contains(&sokki_typos::fold(&word)) {
            return Outcome::Nothing;
        }
        let prev_refs: Vec<&str> = prevs.iter().map(|s| s.as_str()).collect();
        // every letter of the word and the character after it were typed
        let typed_whole = run >= cursor - start;
        let fix = self.typos.correction(&word, &prev_refs, None);
        // a letter slipped across the space before this word ("wi rhaben" -> "wir haben"): both
        // words were typed key by key, with exactly one space between them
        if typed_whole && start > 0 && u.char_before(start) == Some(' ') {
            if let Some((pstart, pword, _)) = text::word_before(&u, start - 1) {
                let both_typed = run >= cursor - pstart;
                let kept = self.kept.contains(&sokki_typos::fold(&pword))
                    || self.kept.contains(&sokki_typos::fold(&word));
                if both_typed && !kept {
                    let alone = fix.as_deref().filter(|f| *f != word);
                    if let Some((a, b)) = self.typos.boundary_slip(&pword, &word, alone) {
                        if !field.replaceable() {
                            return Outcome::Skipped("field can't be replaced");
                        }
                        let typed = format!("{pword} {word}");
                        let fixed = format!("{a} {b}");
                        return self.replace(
                            field,
                            &text,
                            pstart,
                            &typed,
                            &fixed,
                            cursor,
                            keys,
                            keys_at_read,
                        );
                    }
                }
            }
        }
        // the model also answers with the typed word itself (heißt -> heißt: about half of its
        // answers on edited German text); retyping it would only touch the field
        let may_continue = MAY_CONTINUE.contains(&end);
        let Some(fix) = fix.filter(|f| *f != word) else {
            if typed_whole && may_continue {
                // offered only once the next character shows it isn't part of an address
                self.dotted = Some(Dotted {
                    app,
                    start,
                    typed: word,
                    fix: None,
                    text: text.clone(),
                    cursor,
                });
                return Outcome::Nothing;
            }
            // an English word in German form (tracken, shippen) is a word: nothing to learn
            return if typed_whole && !self.typos.english_word(&word) {
                Outcome::Typed {
                    context: context_before(&text, start + text::u16_len(&word)),
                    word,
                }
            } else {
                Outcome::Nothing
            };
        };
        // every letter of the word and the character after it were typed; else leave it, and
        // say so in the fix list
        if run < cursor - start {
            return Outcome::Missed {
                typed: word,
                fix,
                // the run holds the character after the word
                why: if run == 0 {
                    // a change that doesn't fit the keys pressed or the cursor
                    "edit not seen typed (a paste, dictation, or a read that didn't fit)"
                } else if run == 1 {
                    "word not seen typed (a paste, dictation)"
                } else {
                    "start of the word not seen typed"
                },
            };
        }
        if !field.replaceable() {
            return Outcome::Skipped("field can't be replaced");
        }
        // Fixed at once, also at a "." (a message often ends with one and is sent with Enter,
        // so waiting would lose the fix), and taken back if an address goes on after it
        let o = self.replace(field, &text, start, &word, &fix, cursor, keys, keys_at_read);
        if may_continue {
            if let (Outcome::Fixed { exact: true, .. }, Some(d)) = (&o, &self.done) {
                self.dotted = Some(Dotted {
                    app: d.app.clone(),
                    start,
                    typed: word,
                    fix: Some(fix),
                    text: d.text.clone(),
                    cursor: d.cursor,
                });
            }
        }
        o
    }

    #[allow(clippy::too_many_arguments)]
    fn replace(
        &mut self,
        field: &dyn Field,
        text: &str,
        start: usize,
        typed: &str,
        fix: &str,
        cursor: usize,
        keys: &dyn Fn() -> u64,
        keys_at_read: u64,
    ) -> Outcome {
        let len = u16_len(typed);
        // Hold the user's keys while the word is swapped, so none lands in the middle of it
        // (Robin, 27 Nov 2026: a letter typed during a fix ended up after the wrong word).
        if let Some(held) = field.hold_keys() {
            let out = self.replace_holding(field, text, start, typed, fix, cursor, held);
            field.release_keys();
            return out;
        }
        // read again: still the same text and cursor, and no key since
        if field.value().as_deref() != Some(text) || field.selection() != Some((cursor, 0)) {
            return Outcome::Skipped("field changed");
        }
        if keys() != keys_at_read {
            return Outcome::Skipped("typing on");
        }
        // Select the word with the character that ended it and type both: the cursor then
        // ends up after that character by itself, so a quick next key lands in the right place.
        let sel_len = cursor - start;
        let ending: Vec<u16> = text
            .encode_utf16()
            .skip(start + len)
            .take(sel_len - len)
            .collect::<Vec<u16>>();
        let ending = String::from_utf16_lossy(&ending);
        let selected = format!("{typed}{ending}");
        // At the end of a line that isn't the last, select only the word: a web editor takes a
        // selection that ends right before a line break as running into the next line, and the
        // typed fix took the break with it (Robin, 29 Nov 2026: "new lines darunter gekillt").
        let line_end = at_line_break(text, cursor);
        if line_end && !field.step_right(0) {
            return Outcome::Skipped("at a line's end, can't move the cursor");
        }
        if !field.select(start, if line_end { len } else { sel_len }) {
            return Outcome::Skipped("can't select");
        }
        if keys() != keys_at_read {
            // A key came while the word was selected. The app may type it over the word:
            // then put the word back, and the key where the cursor was.
            field.select(cursor, 0);
            let repaired = repair(field, text, start, sel_len, &selected, cursor);
            self.reset();
            return Outcome::Skipped(if repaired {
                "typing on, word put back"
            } else {
                "typing on"
            });
        }
        let typed_fix = if line_end {
            fix.to_string()
        } else {
            format!("{fix}{ending}")
        };
        if !field.insert(&typed_fix) || (line_end && !field.step_right(sel_len - len)) {
            field.select(cursor, 0);
            return Outcome::Skipped("can't type the fix");
        }
        let after = cursor + u16_len(fix) - len;
        let expected = text::replace_u16(text, start, len, fix);
        // the fix is in: everything up to the cursor as expected, the rest as before (keys the
        // user typed right after the space may already follow the fix)
        let (head, tail) = (
            text::prefix_u16(&expected, after),
            text::suffix_from_u16(text, cursor),
        );
        let (nh, nt) = (head.chars().count(), tail.chars().count());
        let exact = field.settle(&|v| {
            let n = v.chars().count();
            n >= nh + nt
                && same_text(&v.chars().take(nh).collect::<String>(), &head)
                && same_text(&v.chars().skip(n - nt).collect::<String>(), &tail)
        });
        if !exact {
            // The typed fix never arrived (the app wasn't taking keys). Never leave the word
            // selected, and if a key replaced it meanwhile, put the word back.
            field.select(cursor, 0);
            let left = field.value().as_deref() == Some(text) || {
                repair(field, text, start, sel_len, &selected, cursor)
            };
            self.reset();
            return Outcome::Skipped(if left {
                "the fix didn't arrive"
            } else {
                "the fix didn't arrive, field changed"
            });
        }
        self.last = Some(Last {
            app: field.app().to_string(),
            text: field.value().unwrap_or_else(|| expected.clone()),
            cursor: field.selection().map(|s| s.0).unwrap_or(after),
            keys: keys(),
            owed: 0,
            run: 0,
        });
        self.done = exact.then(|| Done {
            app: field.app().to_string(),
            start,
            typed: typed.to_string(),
            fix: fix.to_string(),
            text: expected,
            cursor: after,
            expansion: false,
        });
        Outcome::Fixed {
            typed: typed.to_string(),
            fix: fix.to_string(),
            exact,
        }
    }

    /// The swap while the hook holds the user's keys. Keys that went to the app just before
    /// the hold may still be on their way: wait until they must show, read the field again,
    /// and go on only if all that changed since `text` is characters typed at the cursor.
    /// Then select the word and everything typed after it, and type the fix and that text
    /// again: nothing the user types lands in between, and the cursor ends where it was.
    #[allow(clippy::too_many_arguments)]
    fn replace_holding(
        &mut self,
        field: &dyn Field,
        text: &str,
        start: usize,
        typed: &str,
        fix: &str,
        cursor: usize,
        held: Held,
    ) -> Outcome {
        let len = u16_len(typed);
        let Some((now, coming)) = calm_field(field, text, cursor, held) else {
            self.stale = true;
            return Outcome::Skipped("field changed");
        };
        let end = cursor + coming;
        // what the user typed after the word: the character that ended it, maybe more
        let after_word = String::from_utf16_lossy(
            &now.encode_utf16()
                .skip(start + len)
                .take(end - start - len)
                .collect::<Vec<u16>>(),
        );
        // at the end of a line that isn't the last: only the word, then the cursor over what
        // follows it (see `replace`)
        let line_end = at_line_break(&now, end);
        if line_end && !field.step_right(0) {
            return Outcome::Skipped("at a line's end, can't move the cursor");
        }
        if !field.select(start, if line_end { len } else { end - start }) {
            leave_cursor(field, end);
            return Outcome::Skipped("can't select");
        }
        let typed_fix = if line_end {
            fix.to_string()
        } else {
            format!("{fix}{after_word}")
        };
        if !field.insert(&typed_fix) {
            leave_cursor(field, end);
            return Outcome::Skipped("can't type the fix");
        }
        if line_end && !field.step_right(u16_len(&after_word)) {
            return Outcome::Skipped("can't move the cursor after the fix");
        }
        let expected = text::replace_u16(&now, start, len, fix);
        let after = end + u16_len(fix) - len;
        if !field.settle(&|v| same_text(v, &expected)) {
            // the typed fix never arrived (the app wasn't taking keys): never leave the word
            // selected when the keys go on
            let left = field.value().is_some_and(|v| same_text(&v, &now));
            leave_cursor(field, if left { end } else { after });
            self.reset();
            return Outcome::Skipped(if left {
                "the fix didn't arrive"
            } else {
                "the fix didn't arrive, field changed"
            });
        }
        let typed_after = u16_len(&after_word);
        self.last = Some(Last {
            app: field.app().to_string(),
            text: field.value().unwrap_or_else(|| expected.clone()),
            cursor: after,
            // the held keys come next, as typed
            keys: held.keys,
            owed: 0,
            run: typed_after,
        });
        // Backspace right after the fix brings the word back; not once the user typed on
        self.done = (end == cursor).then(|| Done {
            app: field.app().to_string(),
            start,
            typed: typed.to_string(),
            fix: fix.to_string(),
            text: expected,
            cursor: after,
            expansion: false,
        });
        Outcome::Fixed {
            typed: typed.to_string(),
            fix: fix.to_string(),
            exact: true,
        }
    }

    fn undo(
        &mut self,
        field: &dyn Field,
        d: Done,
        text: &str,
        keys: &dyn Fn() -> u64,
        keys_at_read: u64,
    ) -> Outcome {
        let flen = u16_len(&d.fix);
        // hold the user's keys, as for a fix; a key already on its way leaves the fix alone
        let held = field.hold_keys();
        let calm = match held {
            Some(h) => calm_field(field, text, d.cursor - 1, h).is_some_and(|(_, k)| k == 0),
            None => keys() == keys_at_read,
        };
        if !calm || !field.select(d.start, flen) || !field.insert(&d.typed) {
            leave_cursor(field, d.cursor - 1);
            field.release_keys();
            return Outcome::Skipped("can't undo");
        }
        let after = d.start + u16_len(&d.typed);
        let restored = text::replace_u16(text, d.start, flen, &d.typed);
        // typing over the selection already leaves the cursor after the word
        field.settle(&|v| v == restored);
        let now = field.value().unwrap_or(restored);
        field.release_keys();
        self.last = Some(Last {
            app: d.app.clone(),
            text: now,
            cursor: after,
            keys: held.map_or_else(keys, |h| h.keys),
            owed: 0,
            run: 0,
        });
        if d.expansion {
            // the short form this once; it is written out again next time
            return Outcome::Restored {
                short: d.typed,
                long: d.fix,
            };
        }
        // kept only once the user ends the word as it is: a Backspace often comes because the
        // user saw their own typo while typing and goes on deleting into it
        self.reverted = Some(Reverted {
            app: d.app.clone(),
            typed: d.typed.clone(),
            fix: d.fix.clone(),
            text: self
                .last
                .as_ref()
                .map(|l| l.text.clone())
                .unwrap_or_default(),
            cursor: after,
        });
        Outcome::Reverted {
            typed: d.typed,
            fix: d.fix,
        }
    }

    fn keep(&mut self, word: &str) {
        let w = sokki_typos::fold(word);
        if !self.kept.insert(w.clone()) {
            return;
        }
        self.refresh_personal();
        if let Some(p) = &self.kept_file {
            use std::io::Write;
            let saved = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(p)
                .and_then(|mut f| writeln!(f, "{w}"));
            if let Err(e) = saved {
                log::warn!("autocorrect: can't save a kept word: {e}");
            }
        }
    }
}

fn read_kept(file: Option<&std::path::Path>) -> HashSet<String> {
    file.and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| {
            s.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Takes `word` off the kept words in `file`, so Sokki fixes it again (the pill's Undo on a
/// word kept by undoing a fix). The autocorrect thread picks it up within seconds
/// ([`Autocorrect::reload_kept`]). Returns whether it was there.
pub fn forget_kept(file: &std::path::Path, word: &str) -> std::io::Result<bool> {
    let w = sokki_typos::fold(word);
    let Ok(s) = std::fs::read_to_string(file) else {
        return Ok(false);
    };
    let lines: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).collect();
    let rest: Vec<&str> = lines.iter().copied().filter(|l| l.trim() != w).collect();
    if rest.len() == lines.len() {
        return Ok(false);
    }
    let mut out = rest.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    std::fs::write(file, out)?;
    Ok(true)
}

/// After a key landed on the selected word: if the field shows the word replaced by what was
/// typed, put the word back and the typed characters at the cursor, where they were meant.
/// Equal, counting a no-break space as a space: rich editors in browsers show a space at the
/// end of a line as U+00A0 and turn it into a plain space once the next character comes.
/// The edit that turned `old` (cursor `old_cursor`) into `new` (cursor `cursor`), if it happened
/// at the cursor: the text after the cursor is unchanged. Returns where the edit starts and how
/// many characters it added (UTF-16 units, as the cursor). Deleting adds nothing untyped.
fn edit_at_cursor(
    old: &str,
    old_cursor: usize,
    new: &str,
    cursor: usize,
) -> Option<(usize, usize)> {
    let a: Vec<u16> = old.encode_utf16().collect();
    let b: Vec<u16> = new.encode_utf16().collect();
    if old_cursor > a.len() || cursor > b.len() {
        return None;
    }
    let same = |x: u16, y: u16| x == y || (is_space(x) && is_space(y));
    // Whitespace at the very end may come and go without a key: rich editors (Claude's
    // composer) show an empty last line or a trailing space while one types.
    let trim =
        |s: &[u16]| -> usize { s.len() - s.iter().rev().take_while(|&&u| is_space(u)).count() };
    let (ta, tb) = (&a[old_cursor..], &b[cursor..]);
    let (ta, tb) = (&ta[..trim(ta)], &tb[..trim(tb)]);
    if ta.len() != tb.len() || !ta.iter().zip(tb).all(|(&x, &y)| same(x, y)) {
        return None;
    }
    let from = a[..old_cursor]
        .iter()
        .zip(&b[..cursor])
        .take_while(|(&x, &y)| same(x, y))
        .count();
    Some((from, cursor - from))
}

/// How many characters the cursor may show behind the text (`Autocorrect::on_key`).
const CURSOR_LATE: usize = 8;

/// How long after a key went to the app the field surely shows it. Chrome shows a key a few
/// ms late (`docs/research/autocorrect-typing-race-2026-11.md`).
const KEY_SHOWS_MS: u64 = 40;

/// With the keys held: waits until the last key that went to the app shows, then reads the
/// field. Returns its text and how many UTF-16 units were typed at `cursor` since `text`, if
/// that is all that changed and the cursor is after them.
fn calm_field(field: &dyn Field, text: &str, cursor: usize, held: Held) -> Option<(String, usize)> {
    let wait = KEY_SHOWS_MS.saturating_sub(held.since_last_key_ms);
    if wait > 0 {
        field.settle_within(wait, &|_| false);
    }
    let (now, sel) = (field.value()?, field.selection()?);
    let k = inserted_at(text, cursor, &now)?;
    (sel == (cursor + k, 0)).then_some((now, k))
}

/// How many UTF-16 units `new` has inserted at `at` of `old`, if that is the only change
/// (a no-break space counts as a space).
fn inserted_at(old: &str, at: usize, new: &str) -> Option<usize> {
    let a: Vec<u16> = old.encode_utf16().collect();
    let b: Vec<u16> = new.encode_utf16().collect();
    if at > a.len() || b.len() < a.len() {
        return None;
    }
    let same = |x: &u16, y: &u16| x == y || (is_space(*x) && is_space(*y));
    let k = b.len() - a.len();
    let ok = a[..at].iter().zip(&b[..at]).all(|(x, y)| same(x, y))
        && a[at..].iter().zip(&b[at + k..]).all(|(x, y)| same(x, y));
    ok.then_some(k)
}

/// [`inserted_at`] with only a no-break space taken for a space (web editors swap the two at a
/// line's end), not a line break: how many characters `new` has more than `old`, all at `at`.
fn inserted_exactly_at(old: &str, at: usize, new: &str) -> Option<usize> {
    let a: Vec<u16> = old.encode_utf16().collect();
    let b: Vec<u16> = new.encode_utf16().collect();
    if at > a.len() || b.len() <= a.len() {
        return None;
    }
    let space = |u: u16| u == 0x20 || u == 0xa0;
    let same = |x: &u16, y: &u16| x == y || (space(*x) && space(*y));
    let k = b.len() - a.len();
    let ok = a[..at].iter().zip(&b[..at]).all(|(x, y)| same(x, y))
        && a[at..].iter().zip(&b[at + k..]).all(|(x, y)| same(x, y));
    ok.then_some(k)
}

/// Where `new` has characters `old` doesn't, and how many, if that is the only change and there
/// is only one such place (a letter typed next to the same letter leaves two).
fn inserted_somewhere(old: &str, new: &str) -> Option<(usize, usize)> {
    let a: Vec<u16> = old.encode_utf16().collect();
    let b: Vec<u16> = new.encode_utf16().collect();
    if b.len() <= a.len() {
        return None;
    }
    let space = |u: u16| u == 0x20 || u == 0xa0;
    let same = |x: &u16, y: &u16| x == y || (space(*x) && space(*y));
    let at = a.iter().zip(&b).take_while(|(x, y)| same(x, y)).count();
    let end = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(x, y)| same(x, y))
        .count();
    (at + end == a.len()).then_some((at, b.len() - a.len()))
}

/// Puts the cursor at `at` with nothing selected, before held keys go on, so none of them
/// types over a selected word.
fn leave_cursor(field: &dyn Field, at: usize) {
    if field.selection().is_some_and(|(_, l)| l > 0) {
        field.select(at, 0);
    }
}

/// Whether a line break follows `at` (UTF-16): a line that isn't the last.
fn at_line_break(text: &str, at: usize) -> bool {
    text.encode_utf16()
        .nth(at)
        .is_some_and(|u| matches!(u, 0x0a | 0x0d | 0x2028 | 0x2029))
}

fn is_space(u: u16) -> bool {
    char::from_u32(u as u32).is_some_and(char::is_whitespace)
}

fn same_text(a: &str, b: &str) -> bool {
    a.chars().count() == b.chars().count()
        && a.chars()
            .zip(b.chars())
            .all(|(x, y)| x == y || (x.is_whitespace() && y.is_whitespace()))
}

fn repair(
    field: &dyn Field,
    text: &str,
    start: usize,
    len: usize,
    typed: &str,
    cursor: usize,
) -> bool {
    let Some(v) = field.value() else {
        return false;
    };
    let t: Vec<u16> = text.encode_utf16().collect();
    let got: Vec<u16> = v.encode_utf16().collect();
    let (pre, post) = (&t[..start], &t[start + len..]);
    if got == t
        || got.len() < pre.len() + post.len()
        || !got.starts_with(pre)
        || !got.ends_with(post)
    {
        return false;
    }
    let s = &got[pre.len()..got.len() - post.len()];
    if s.is_empty() || s.len() > 8 {
        return false;
    }
    let keys_typed = String::from_utf16_lossy(s);
    let mut want = t[..cursor].to_vec();
    want.extend_from_slice(s);
    want.extend_from_slice(&t[cursor..]);
    let want = String::from_utf16_lossy(&want);
    // each step waits until the app shows the one before, so no key lands in the wrong place
    let ok = field.select(start, s.len())
        && field.insert(typed)
        && field.settle(&|v| v == text)
        && field.select(cursor, 0)
        && field.insert(&keys_typed);
    let exact = ok && field.settle(&|v| v == want);
    log::warn!(
        "autocorrect: a key landed on the word being fixed in {}; put back: {}",
        field.app(),
        ok && exact
    );
    ok && exact
}
