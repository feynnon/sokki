//! Typing into a simulated text field, key by key, as Sokki sees it through Accessibility.
//! Made-up sentences only.
use std::cell::{Cell, RefCell};
use std::path::Path;

use sokki_autocorrect::{u16_len, Autocorrect, Field, Outcome};

fn typos() -> sokki_typos::Typos {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    sokki_typos::Typos::load(
        &root.join("mobile/keyboard/src/main/assets/sokki"),
        &root.join("crates/sokki-typos/data"),
    )
    .unwrap()
}

/// A field like Chrome's: text, a selection, typing replaces the selection.
struct Fake {
    app: String,
    text: RefCell<String>,
    sel: Cell<(usize, usize)>,
    replaceable: bool,
    /// a key the user presses while Sokki swaps a word (between select and insert)
    race: RefCell<Option<char>>,
    keys: Cell<u64>,
    /// the app takes no keys right now: a typed fix never arrives
    deaf: bool,
    /// a key the user presses right after the fix was typed
    after_fix: RefCell<Option<char>>,
    /// a key that lands while Sokki reads the field: after it counted the keys, before it
    /// reads the text
    in_value_read: RefCell<Option<char>>,
    /// a key that lands after Sokki read the text, before it reads the cursor
    in_selection_read: RefCell<Option<char>>,
    /// a key already counted that the app shows only after the text read, before the cursor
    /// read
    shown_in_selection_read: RefCell<Option<char>>,
    /// the first cursor read after a key shows the cursor this many characters behind the text
    cursor_behind: Cell<usize>,
    /// a key came since the last cursor read
    fresh_key: Cell<bool>,
}

impl Fake {
    fn new(app: &str) -> Fake {
        Fake {
            app: app.into(),
            text: RefCell::new(String::new()),
            sel: Cell::new((0, 0)),
            replaceable: true,
            race: RefCell::new(None),
            keys: Cell::new(0),
            deaf: false,
            after_fix: RefCell::new(None),
            in_value_read: RefCell::new(None),
            in_selection_read: RefCell::new(None),
            shown_in_selection_read: RefCell::new(None),
            cursor_behind: Cell::new(0),
            fresh_key: Cell::new(false),
        }
    }

    fn put(&self, s: &str) {
        let (at, len) = self.sel.get();
        let t = self.text.borrow().clone();
        let units: Vec<u16> = t.encode_utf16().collect();
        let mut out: Vec<u16> = units[..at].to_vec();
        out.extend(s.encode_utf16());
        out.extend_from_slice(&units[at + len..]);
        *self.text.borrow_mut() = String::from_utf16(&out).unwrap();
        self.sel.set((at + u16_len(s), 0));
    }

    /// The user presses a key: the field changes, the hook counts it.
    fn key(&self, c: char) {
        self.keys.set(self.keys.get() + 1);
        self.fresh_key.set(true);
        if c == '\u{8}' {
            let (at, _) = self.sel.get();
            self.sel.set((at - 1, 1));
            self.put("");
        } else {
            self.put(&c.to_string());
        }
    }
}

impl Field for Fake {
    fn app(&self) -> &str {
        &self.app
    }
    fn value(&self) -> Option<String> {
        if let Some(c) = self.in_value_read.borrow_mut().take() {
            self.key(c);
        }
        Some(self.text.borrow().clone())
    }
    fn selection(&self) -> Option<(usize, usize)> {
        if let Some(c) = self.in_selection_read.borrow_mut().take() {
            self.key(c);
        }
        if let Some(c) = self.shown_in_selection_read.borrow_mut().take() {
            self.put(&c.to_string());
        }
        if self.fresh_key.replace(false) {
            let (at, len) = self.sel.get();
            return Some((at.saturating_sub(self.cursor_behind.get()), len));
        }
        Some(self.sel.get())
    }
    fn replaceable(&self) -> bool {
        self.replaceable
    }
    fn select(&self, start: usize, len: usize) -> bool {
        self.sel.set((start, len));
        if let Some(c) = self.race.borrow_mut().take() {
            self.key(c); // typed over the selected word
        }
        true
    }
    fn insert(&self, text: &str) -> bool {
        if !self.deaf {
            self.put(text);
        }
        if let Some(c) = self.after_fix.borrow_mut().take() {
            self.key(c);
        }
        true
    }
    fn step_right(&self, n: usize) -> bool {
        let (at, len) = self.sel.get();
        let end = sokki_autocorrect::u16_len(&self.text.borrow());
        self.sel.set(((at + len.max(n)).min(end), 0));
        true
    }
}

/// Types `s` key by key; Sokki looks after each key, as its thread does.
fn type_in(ac: &mut Autocorrect, f: &Fake, s: &str) -> Vec<Outcome> {
    let mut out = Vec::new();
    for c in s.chars() {
        f.key(c);
        let o = ac.on_key(f, &|| f.keys.get());
        // words left as typed are for the dictionary offer, tested on their own
        if o != Outcome::Nothing && !matches!(o, Outcome::Typed { .. }) {
            out.push(o);
        }
    }
    out
}

#[test]
fn fixes_a_typo_when_the_space_is_typed_and_keeps_the_cursor() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    let got = type_in(&mut ac, &f, "Ich habe das nihct gesehen");
    assert_eq!(
        got,
        vec![Outcome::Fixed {
            typed: "nihct".into(),
            fix: "nicht".into(),
            exact: true
        }]
    );
    assert_eq!(f.text.borrow().as_str(), "Ich habe das nicht gesehen");
    assert_eq!(f.sel.get(), (u16_len("Ich habe das nicht gesehen"), 0));
}

#[test]
fn a_swap_the_web_spells_often_is_still_fixed() {
    // "nciht" is common in web text, so the frequency table took it for a word. 30 Nov 2026.
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.t3tools.t3code");
    type_in(&mut ac, &f, "Das geht nciht so");
    assert_eq!(f.text.borrow().as_str(), "Das geht nicht so");
}

#[test]
fn backspace_right_after_a_fix_brings_the_word_back_kept_once_ended() {
    let dir = std::env::temp_dir().join(format!("sokki-ac-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let kept = dir.join("kept.txt");
    let _ = std::fs::remove_file(&kept);
    let mut ac = Autocorrect::new(typos(), Some(kept.clone()));
    let f = Fake::new("com.tinyspeck.slackmacgap");
    type_in(&mut ac, &f, "I think the plan wroks ");
    assert_eq!(f.text.borrow().as_str(), "I think the plan works ");
    let got = type_in(&mut ac, &f, "\u{8}");
    assert_eq!(
        got,
        vec![Outcome::Reverted {
            typed: "wroks".into(),
            fix: "works".into()
        }]
    );
    assert_eq!(f.text.borrow().as_str(), "I think the plan wroks");
    assert!(!kept.exists(), "not kept before the word is ended");
    // ended as it is: kept from now on, also after a restart
    let got = type_in(&mut ac, &f, " ");
    assert_eq!(
        got,
        vec![Outcome::Undone {
            typed: "wroks".into(),
            fix: "works".into()
        }]
    );
    type_in(&mut ac, &f, "and wroks ");
    assert_eq!(
        f.text.borrow().as_str(),
        "I think the plan wroks and wroks "
    );
    assert_eq!(std::fs::read_to_string(&kept).unwrap().trim(), "wroks");
    let mut again = Autocorrect::new(typos(), Some(kept.clone()));
    let g = Fake::new("com.tinyspeck.slackmacgap");
    assert!(type_in(&mut again, &g, "it wroks ").is_empty());
    // the pill's Undo takes it off again: fixed from then on
    assert!(sokki_autocorrect::forget_kept(&kept, "wroks").unwrap());
    again.reload_kept();
    type_in(&mut again, &g, "and wroks ");
    assert_eq!(g.text.borrow().as_str(), "it wroks and works ");
}

/// Robin, 30 Nov 2026: "when I go back, delete characters, because there was a typo I saw, I
/// got a '… now saved'". He saw his own typo while typing and went back to fix it; the
/// first Backspace undid Sokki's fix. Deleting on into the word keeps nothing.
#[test]
fn backspacing_into_the_word_to_fix_ones_own_typo_keeps_nothing() {
    let dir = std::env::temp_dir().join(format!("sokki-ac-own-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let kept = dir.join("kept.txt");
    let _ = std::fs::remove_file(&kept);
    let mut ac = Autocorrect::new(typos(), Some(kept.clone()));
    let f = Fake::new("com.tinyspeck.slackmacgap");
    type_in(&mut ac, &f, "I think the plan wroks ");
    assert_eq!(f.text.borrow().as_str(), "I think the plan works ");
    // Backspace to the typo, retype the word, go on
    let got = type_in(&mut ac, &f, "\u{8}\u{8}\u{8}\u{8}\u{8}orks ");
    assert_eq!(
        got.first(),
        Some(&Outcome::Reverted {
            typed: "wroks".into(),
            fix: "works".into()
        })
    );
    assert_eq!(
        got.get(1),
        Some(&Outcome::Retyped {
            typed: "wroks".into(),
            fix: "works".into()
        }),
        "{got:?}"
    );
    assert!(
        !got.iter().any(|o| matches!(o, Outcome::Undone { .. })),
        "{got:?}"
    );
    assert_eq!(f.text.borrow().as_str(), "I think the plan works ");
    assert!(!kept.exists(), "nothing kept");
    // and the typo is still fixed next time
    type_in(&mut ac, &f, "and wroks ");
    assert_eq!(
        f.text.borrow().as_str(),
        "I think the plan works and works "
    );
}

/// A letter typed onto the word Backspace brought back changes it: not the word to keep.
#[test]
fn a_letter_typed_onto_the_word_brought_back_keeps_nothing() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.tinyspeck.slackmacgap");
    type_in(&mut ac, &f, "I think the plan wroks ");
    let got = type_in(&mut ac, &f, "\u{8}s");
    assert_eq!(
        got.last(),
        Some(&Outcome::Retyped {
            typed: "wroks".into(),
            fix: "works".into()
        })
    );
    type_in(&mut ac, &f, " and wroks ");
    assert!(
        f.text.borrow().ends_with("and works "),
        "{:?}",
        f.text.borrow()
    );
}

#[test]
fn never_touches_pastes_paths_or_fields_it_cant_replace() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    // a paste: many characters at once, then a space typed
    f.put("Ich habe das nihct");
    f.keys.set(f.keys.get() + 1);
    assert_eq!(ac.on_key(&f, &|| f.keys.get()), Outcome::Nothing);
    let got = type_in(&mut ac, &f, " see src/maion ");
    // the pasted word wasn't just typed (only listed); the path isn't a word
    assert_eq!(
        got,
        vec![Outcome::Missed {
            typed: "nihct".into(),
            fix: "nicht".into(),
            why: "word not seen typed (a paste, dictation)"
        }]
    );
    assert_eq!(
        f.text.borrow().as_str(),
        "Ich habe das nihct see src/maion "
    );
    let mut g = Fake::new("com.google.Chrome");
    g.replaceable = false;
    let got = type_in(&mut ac, &g, "Ich hbae ");
    assert_eq!(got, vec![Outcome::Skipped("field can't be replaced")]);
    assert_eq!(g.text.borrow().as_str(), "Ich hbae ");
}

#[test]
fn a_key_during_the_swap_is_noticed_and_logged() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Ich hbae");
    *f.race.borrow_mut() = Some('k');
    let got = type_in(&mut ac, &f, " ");
    // the user's key landed on the selected word: Sokki notices the count changed, types no
    // fix, and puts the word back with the key where the cursor was
    assert_eq!(got, vec![Outcome::Skipped("typing on, word put back")]);
    assert_eq!(f.text.borrow().as_str(), "Ich hbae k");
    assert_eq!(f.sel.get(), (u16_len("Ich hbae k"), 0));
}

#[test]
fn leaves_apple_apps_terminals_and_editors_alone() {
    for app in [
        "com.apple.mail",
        "com.apple.Terminal",
        "com.googlecode.iterm2",
        "com.microsoft.VSCode",
        "com.1password.1password",
    ] {
        assert!(!sokki_autocorrect::allowed(app, &[]), "{app}");
    }
    for app in [
        "com.google.Chrome",
        "com.tinyspeck.slackmacgap",
        "com.anthropic.claudefordesktop",
        "notion.id",
    ] {
        assert!(sokki_autocorrect::allowed(app, &[]), "{app}");
    }
    assert!(!sokki_autocorrect::allowed(
        "notion.id",
        &["Notion.id".into()]
    ));
}

#[test]
fn leaves_windows_terminals_editors_and_office_alone() {
    // Windows names apps by file name, in any case
    for app in [
        "WindowsTerminal.exe",
        "powershell.exe",
        "Code.exe",
        "winword.exe",
        "OUTLOOK.EXE",
        "KeePassXC.exe",
        "sokki.exe",
    ] {
        assert!(!sokki_autocorrect::allowed(app, &[]), "{app}");
    }
    for app in [
        "notepad.exe",
        "Notepad.exe",
        "msedge.exe",
        "chrome.exe",
        "slack.exe",
    ] {
        assert!(sokki_autocorrect::allowed(app, &[]), "{app}");
    }
}

#[test]
fn a_fix_that_never_arrives_leaves_the_word_and_no_selection() {
    let mut ac = Autocorrect::new(typos(), None);
    let mut f = Fake::new("com.google.Chrome");
    f.deaf = true;
    let got = type_in(&mut ac, &f, "Ich hbae ");
    assert_eq!(got, vec![Outcome::Skipped("the fix didn't arrive")]);
    // the next key goes after the space, not over the word
    f.deaf = false;
    type_in(&mut ac, &f, "es");
    assert_eq!(f.text.borrow().as_str(), "Ich hbae es");
}

#[test]
fn a_key_right_after_the_fix_lands_after_it() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Ich hbae");
    *f.after_fix.borrow_mut() = Some('e');
    let got = type_in(&mut ac, &f, " ");
    assert_eq!(
        got,
        vec![Outcome::Fixed {
            typed: "hbae".into(),
            fix: "habe".into(),
            exact: true
        }]
    );
    type_in(&mut ac, &f, "s ");
    assert_eq!(f.text.borrow().as_str(), "Ich habe es ");
    assert_eq!(f.sel.get(), (u16_len("Ich habe es "), 0));
}

/// A rich editor in a browser (Slack, Claude, Gmail): a space at the end is a no-break space
/// until the next character comes.
#[test]
fn fixes_in_a_rich_editor_with_no_break_spaces() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.tinyspeck.slackmacgap");
    let mut got = Vec::new();
    for c in "Ich habe das nihct gesehen ".chars() {
        // the space before the cursor turns plain when the next character comes
        let t = f.text.borrow().replace('\u{a0}', " ");
        *f.text.borrow_mut() = t;
        f.key(if c == ' ' { '\u{a0}' } else { c });
        let o = ac.on_key(&f, &|| f.keys.get());
        if o != Outcome::Nothing && !matches!(o, Outcome::Typed { .. }) {
            got.push(o);
        }
    }
    assert_eq!(
        got,
        vec![Outcome::Fixed {
            typed: "nihct".into(),
            fix: "nicht".into(),
            exact: true
        }]
    );
    assert!(f.text.borrow().starts_with("Ich habe das nicht"));
}

#[test]
fn a_word_the_model_gives_back_unchanged_is_left_alone() {
    // the model answers "weiß" with "weiß": Sokki must not select and retype it
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    let got = type_in(&mut ac, &f, "Das weiß ich schon ");
    assert_eq!(got, vec![]);
    assert_eq!(f.text.borrow().as_str(), "Das weiß ich schon ");
}

#[test]
fn a_typo_as_the_first_word_of_an_empty_field_is_fixed() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.anthropic.claudefordesktop");
    let got = type_in(&mut ac, &f, "nihct ");
    assert_eq!(
        got,
        vec![Outcome::Fixed {
            typed: "nihct".into(),
            fix: "nicht".into(),
            exact: true
        }]
    );
    // the message is sent: Enter, the field empties, the next one starts
    type_in(&mut ac, &f, "\n");
    *f.text.borrow_mut() = String::new();
    f.sel.set((0, 0));
    let got = type_in(&mut ac, &f, "nihct ");
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(f.text.borrow().as_str(), "nicht ");
}

#[test]
fn a_word_typed_after_a_click_into_the_text_is_fixed() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Ich das gesehen");
    // a click puts the cursor after "Ich " (no key, no read)
    f.sel.set((4, 0));
    let got = type_in(&mut ac, &f, "hbae ");
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(f.text.borrow().as_str(), "Ich habe das gesehen");
}

#[test]
fn a_word_corrected_with_backspace_while_typing_is_still_fixed() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.anthropic.claudefordesktop");
    let got = type_in(&mut ac, &f, "Das ist nihx\u{8}ct ");
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(f.text.borrow().as_str(), "Das ist nicht ");
}

#[test]
fn a_backspace_and_a_letter_between_two_looks_keep_the_word_typed() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.anthropic.claudefordesktop");
    type_in(&mut ac, &f, "Das ist nihx");
    // fast typing: Backspace and the next letter land before Sokki looks again
    f.key('\u{8}');
    f.key('c');
    assert_eq!(ac.on_key(&f, &|| f.keys.get()), Outcome::Nothing);
    let got = type_in(&mut ac, &f, "t ");
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(f.text.borrow().as_str(), "Das ist nicht ");
}

/// Types `before`, then the first letter of `rest` with `race` set to the next one, then the
/// rest: a fast key landing while Sokki reads the field.
fn type_with_race(
    ac: &mut Autocorrect,
    f: &Fake,
    before: &str,
    rest: &str,
    race: &RefCell<Option<char>>,
) -> Vec<Outcome> {
    let mut out = type_in(ac, f, before);
    let mut cs = rest.chars();
    let (a, b) = (cs.next().unwrap(), cs.next().unwrap());
    f.key(a);
    *race.borrow_mut() = Some(b);
    let o = ac.on_key(f, &|| f.keys.get());
    if o != Outcome::Nothing {
        out.push(o);
    }
    out.extend(type_in(ac, f, cs.as_str()));
    out
}

#[test]
fn a_key_landing_while_the_text_is_read_keeps_the_word_typed() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.t3tools.t3code");
    let got = type_with_race(
        &mut ac,
        &f,
        "Ich habe das n",
        "ihct gesehen",
        &f.in_value_read,
    );
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(f.text.borrow().as_str(), "Ich habe das nicht gesehen");
}

#[test]
fn a_key_landing_between_text_and_cursor_reads_keeps_the_word_typed() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.t3tools.t3code");
    let got = type_with_race(
        &mut ac,
        &f,
        "Ich habe das n",
        "ihct gesehen",
        &f.in_selection_read,
    );
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(f.text.borrow().as_str(), "Ich habe das nicht gesehen");
}

#[test]
fn the_users_own_words_are_loaded_word_by_word() {
    let mut ac = Autocorrect::new(typos(), None);
    let n = ac.set_user_words(&[
        "Meta Ads".into(),
        "Velorama".into(),
        "Velorama".into(),
        "X".into(),
    ]);
    assert_eq!(n, 3); // Meta, Ads, Velorama
}

#[test]
fn a_typo_of_the_users_own_word_is_fixed_to_it() {
    let mut ac = Autocorrect::new(typos(), None);
    ac.set_keyboard(&["qwertyuiop".into(), "asdfghjkl".into(), "zxcvbnm".into()]);
    ac.set_user_words(&["Velorama".into()]);
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Morgen bin ich bei Veloarma ");
    assert_eq!(f.text.borrow().as_str(), "Morgen bin ich bei Velorama ");
}

#[test]
fn a_word_that_changed_without_a_key_is_listed_as_missed() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.anthropic.claudefordesktop");
    type_in(&mut ac, &f, "Das ist ");
    // dictation puts text in without a key
    f.put("nihct ");
    let got = ac.on_key(&f, &|| f.keys.get());
    assert!(matches!(got, Outcome::Missed { .. }), "{got:?}");
    // looking again without a change lists nothing more
    assert_eq!(ac.on_key(&f, &|| f.keys.get()), Outcome::Nothing);
    assert_eq!(f.text.borrow().as_str(), "Das ist nihct ");
}

#[test]
fn a_line_break_the_app_adds_after_the_cursor_keeps_the_word_typed() {
    // rich editors (Claude's composer) may show or drop an empty last line while one types
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.anthropic.claudefordesktop");
    type_in(&mut ac, &f, "Das ist ni");
    let at = f.sel.get();
    f.text.borrow_mut().push('\n');
    f.sel.set(at);
    let got = type_in(&mut ac, &f, "hct ");
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(f.text.borrow().as_str(), "Das ist nicht \n");
}

#[test]
fn an_app_that_shows_a_key_only_with_the_next_keeps_the_word_typed() {
    // T3 Code: a read counts two keys but shows one; the next read shows two characters for
    // one key
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.t3tools.t3code");
    type_in(&mut ac, &f, "Ich habe das ni");
    f.key('h');
    f.keys.set(f.keys.get() + 1); // 'c' counted, not shown yet
    assert_eq!(ac.on_key(&f, &|| f.keys.get()), Outcome::Nothing);
    f.put("c");
    let got = type_in(&mut ac, &f, "t gesehen");
    assert_eq!(
        got,
        vec![Outcome::Fixed {
            typed: "nihct".into(),
            fix: "nicht".into(),
            exact: true
        }]
    );
    assert_eq!(f.text.borrow().as_str(), "Ich habe das nicht gesehen");
}

#[test]
fn a_key_that_typed_nothing_does_not_let_a_paste_pass_as_typed() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Ich habe das ");
    // two keys that typed nothing (arrows at the end), then a paste of a word
    f.keys.set(f.keys.get() + 2);
    assert_eq!(ac.on_key(&f, &|| f.keys.get()), Outcome::Nothing);
    f.put("nihct");
    f.keys.set(f.keys.get() + 1);
    ac.on_key(&f, &|| f.keys.get());
    let got = type_in(&mut ac, &f, " ");
    assert!(
        got.iter().all(|o| !matches!(o, Outcome::Fixed { .. })),
        "{got:?}"
    );
}

#[test]
fn a_word_deleted_with_one_key_keeps_the_text_before_it_typed() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Ich habe das nihctfalsch");
    // one key deletes "falsch" (Option-Backspace after selecting it, or an editor's own
    // word delete)
    let n = u16_len(&f.text.borrow());
    f.sel.set((n - 6, 6));
    f.put("");
    f.keys.set(f.keys.get() + 1);
    ac.on_key(&f, &|| f.keys.get());
    let got = type_in(&mut ac, &f, " gesehen");
    assert_eq!(
        got,
        vec![Outcome::Fixed {
            typed: "nihct".into(),
            fix: "nicht".into(),
            exact: true
        }]
    );
}

#[test]
fn an_accent_typed_with_a_dead_key_keeps_the_word_typed() {
    // a dead key shows its accent, the next key replaces it with the accented letter
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Ich habe das nih");
    f.key('´');
    ac.on_key(&f, &|| f.keys.get());
    let n = u16_len(&f.text.borrow());
    f.sel.set((n - 1, 1));
    f.key('e'); // replaces the accent: one key, one deleted, one added
    ac.on_key(&f, &|| f.keys.get());
    // the run survived the swap: the field still counts the whole word as typed
    f.sel.set((n - 1, 1));
    f.put("c");
    f.keys.set(f.keys.get() + 1);
    ac.on_key(&f, &|| f.keys.get());
    let got = type_in(&mut ac, &f, "t gesehen");
    assert_eq!(
        got,
        vec![Outcome::Fixed {
            typed: "nihct".into(),
            fix: "nicht".into(),
            exact: true
        }]
    );
}

#[test]
fn a_key_the_count_missed_keeps_the_word_typed() {
    // the hook's count misses a key now and then: one counted key brings two characters
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("net.whatsapp.WhatsApp");
    type_in(&mut ac, &f, "Ich habe das ni");
    f.put("h"); // typed, not counted
    let got = type_in(&mut ac, &f, "ct gesehen");
    assert_eq!(
        got,
        vec![Outcome::Fixed {
            typed: "nihct".into(),
            fix: "nicht".into(),
            exact: true
        }]
    );
}

#[test]
fn a_short_paste_with_one_key_still_is_no_typing() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Ich habe das ");
    f.put("nih"); // three characters, one key (a paste)
    f.keys.set(f.keys.get() + 1);
    ac.on_key(&f, &|| f.keys.get());
    let got = type_in(&mut ac, &f, "ct ");
    assert!(
        got.iter().all(|o| !matches!(o, Outcome::Fixed { .. })),
        "{got:?}"
    );
}

#[test]
fn a_key_the_app_shows_between_text_and_cursor_reads_keeps_the_word_typed() {
    // counted at once, shown by the app a few ms later: after the text read, before the cursor
    // read, so the cursor stands past the end of the text read
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Ich habe das ");
    f.keys.set(f.keys.get() + 1);
    *f.shown_in_selection_read.borrow_mut() = Some('n');
    ac.on_key(&f, &|| f.keys.get());
    assert!(ac.stale());
    // the next look (the thread looks again 15 ms later) sees text and cursor agree
    ac.on_key(&f, &|| f.keys.get());
    let got = type_in(&mut ac, &f, "ihct gesehen");
    assert_eq!(
        got,
        vec![Outcome::Fixed {
            typed: "nihct".into(),
            fix: "nicht".into(),
            exact: true
        }]
    );
}

#[test]
fn a_word_typed_key_by_key_with_no_fix_is_reported_for_the_dictionary_offer() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    let mut typed = Vec::new();
    for c in "Ruf Quorbitzel an ".chars() {
        f.key(c);
        if let Outcome::Typed { word, .. } = ac.on_key(&f, &|| f.keys.get()) {
            typed.push(word);
        }
    }
    assert_eq!(typed, vec!["Ruf", "Quorbitzel", "an"]);
    // a pasted word is never offered
    let g = Fake::new("com.google.Chrome");
    g.put("Quorbitzel");
    g.keys.set(g.keys.get() + 1);
    ac.reset();
    ac.on_key(&g, &|| g.keys.get());
    g.key(' ');
    assert_eq!(ac.on_key(&g, &|| g.keys.get()), Outcome::Nothing);
}

/// The word judge (src-tauri word_judge.rs) needs the sentence a word stood in, not the word
/// alone: the paragraph up to the word comes with it. Made-up text.
#[test]
fn a_typed_word_comes_with_its_paragraph() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    f.put("Erste Zeile\n");
    f.keys.set(f.keys.get() + 1);
    ac.on_key(&f, &|| f.keys.get());
    let mut got = None;
    for c in "Ruf Quorbitzel an ".chars() {
        f.key(c);
        if let Outcome::Typed { word, context } = ac.on_key(&f, &|| f.keys.get()) {
            if word == "Quorbitzel" {
                got = Some(context);
            }
        }
    }
    assert_eq!(got.as_deref(), Some("Ruf Quorbitzel"));
}

/// Robin, 29.11.2026: "eig automatisch zu eigentlich". Made-up sentences.
fn with_abbreviations() -> Autocorrect {
    let mut ac = Autocorrect::new(typos(), None);
    ac.set_abbreviations(&[
        ("eig".into(), "eigentlich".into()),
        ("wsl".into(), "wahrscheinlich".into()),
        ("mMn".into(), "meiner Meinung nach".into()),
    ]);
    ac
}

#[test]
fn an_abbreviation_is_written_out_after_a_space_or_a_comma() {
    let mut ac = with_abbreviations();
    let f = Fake::new("com.google.Chrome");
    let got = type_in(&mut ac, &f, "Ich hab das eig schon, wsl, gesehen");
    assert_eq!(
        f.text.borrow().as_str(),
        "Ich hab das eigentlich schon, wahrscheinlich, gesehen"
    );
    assert_eq!(
        got[0],
        Outcome::Expanded {
            short: "eig".into(),
            long: "eigentlich".into()
        }
    );
}

#[test]
fn an_abbreviation_takes_the_typed_capitals() {
    let mut ac = with_abbreviations();
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Eig ja. EIG ja. mMn ja. MMN ja ");
    assert_eq!(
        f.text.borrow().as_str(),
        "Eigentlich ja. EIGENTLICH ja. meiner Meinung nach ja. MMN ja "
    );
}

#[test]
fn backspace_after_an_abbreviation_brings_the_short_form_back_only_this_once() {
    let mut ac = with_abbreviations();
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Das ist eig ");
    let got = type_in(&mut ac, &f, "\u{8}");
    assert_eq!(f.text.borrow().as_str(), "Das ist eig");
    assert!(
        matches!(got.last(), Some(Outcome::Restored { .. })),
        "{got:?}"
    );
    type_in(&mut ac, &f, " gut und eig ");
    assert_eq!(f.text.borrow().as_str(), "Das ist eig gut und eigentlich ");
}

#[test]
fn a_word_that_only_starts_like_an_abbreviation_stays() {
    let mut ac = with_abbreviations();
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "Das eigene Haus ");
    assert_eq!(f.text.borrow().as_str(), "Das eigene Haus ");
}

/// Robin, 30.11.2026: a typo fixed from now on and one English spelling are written out
/// like an abbreviation (the host adds them to the list, `dictionary::rewrites`).
#[test]
fn a_typo_fix_and_the_other_english_spelling_are_rewritten_like_abbreviations() {
    let mut ac = Autocorrect::new(typos(), None);
    ac.set_abbreviations(&[
        ("definately".into(), "definitely".into()),
        ("optimise".into(), "optimize".into()),
    ]);
    let f = Fake::new("com.google.Chrome");
    type_in(&mut ac, &f, "I will definately optimise it. Optimise ");
    assert_eq!(
        f.text.borrow().as_str(),
        "I will definitely optimize it. Optimize "
    );
    // Backspace right after keeps the typed spelling, this once
    let got = type_in(&mut ac, &f, "optimise \u{8}");
    assert!(
        matches!(got.last(), Some(Outcome::Restored { .. })),
        "{got:?}"
    );
    assert!(f.text.borrow().ends_with("Optimize optimise"));
}

/// Types `s` key by key and returns every outcome, the words left as typed included.
fn type_all(ac: &mut Autocorrect, f: &Fake, s: &str) -> Vec<Outcome> {
    let mut out = Vec::new();
    for c in s.chars() {
        f.key(c);
        let o = ac.on_key(f, &|| f.keys.get());
        if o != Outcome::Nothing {
            out.push(o);
        }
    }
    out
}

/// No fix and no dictionary offer for any of `words`; a fix taken back right away (at a dot an
/// address went on after) counts as none.
fn untouched(got: &[Outcome], words: &[&str]) {
    let taken_back = |w: &str| {
        got.iter()
            .any(|o| matches!(o, Outcome::Address { typed, fix: Some(_) } if typed == w))
    };
    for o in got {
        let w = match o {
            Outcome::Fixed { typed, .. } if taken_back(typed) => continue,
            Outcome::Typed { word, .. } => word,
            Outcome::Fixed { typed, .. } | Outcome::Missed { typed, .. } => typed,
            _ => continue,
        };
        assert!(!words.contains(&w.as_str()), "{w} was acted on: {got:?}");
    }
}

// Robin, 30 Nov 2026: "peec" in "peec.ai" was offered for the dictionary. "It's a company
// though, and a URL I guess - this shouldn't happen, URLS are too common for that."
#[test]
fn a_domain_is_neither_fixed_nor_offered() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.tinyspeck.slackmacgap");
    let got = type_all(&mut ac, &f, "Kennst du peec.ai schon ");
    untouched(&got, &["peec", "ai"]);
    assert_eq!(f.text.borrow().as_str(), "Kennst du peec.ai schon ");
    let got = type_all(&mut ac, &f, "Schau auf example.com.");
    untouched(&got, &["example", "com"]);
}

#[test]
fn an_email_address_is_neither_fixed_nor_offered() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.tinyspeck.slackmacgap");
    let got = type_all(&mut ac, &f, "mail an lea@beispiel.de ");
    untouched(&got, &["lea", "beispiel", "de"]);
    let got = type_all(&mut ac, &f, "und an lea.marx@beispiel.de ");
    untouched(&got, &["lea", "marx", "beispiel", "de"]);
    assert!(f.text.borrow().ends_with("und an lea.marx@beispiel.de "));
}

#[test]
fn a_file_name_is_neither_fixed_nor_offered() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.tinyspeck.slackmacgap");
    let got = type_all(&mut ac, &f, "die Datei notes.md und https://beispiel.de ");
    untouched(&got, &["notes", "md", "https", "beispiel"]);
}

#[test]
fn a_fix_at_a_dot_is_taken_back_when_an_address_goes_on() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.tinyspeck.slackmacgap");
    let got = type_all(&mut ac, &f, "Schau auf wroks.com ");
    assert_eq!(f.text.borrow().as_str(), "Schau auf wroks.com ");
    assert!(
        got.contains(&Outcome::Address {
            typed: "wroks".into(),
            fix: Some("works".into())
        }),
        "{got:?}"
    );
}

#[test]
fn a_typo_before_a_sentence_end_is_still_fixed_and_offers_wait_for_the_space() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.tinyspeck.slackmacgap");
    type_all(&mut ac, &f, "Das ist nihct. Dann ");
    assert_eq!(f.text.borrow().as_str(), "Das ist nicht. Dann ");
    // the message ends with the dot and is sent: still fixed at the dot
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.tinyspeck.slackmacgap");
    type_all(&mut ac, &f, "Das ist nihct.");
    assert_eq!(f.text.borrow().as_str(), "Das ist nicht.");
    // a word left as typed is offered once the space shows it ended
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.tinyspeck.slackmacgap");
    let got = type_all(&mut ac, &f, "Das ist Zentrix. Dann");
    assert!(
        got.contains(&Outcome::Typed {
            word: "Zentrix".into(),
            context: "Das ist Zentrix".into()
        }),
        "{got:?}"
    );
}

#[test]
fn a_letter_slipped_across_the_space_is_moved_back() {
    let mut ac = Autocorrect::new(typos(), None);
    let f = Fake::new("com.google.Chrome");
    let got = type_in(&mut ac, &f, "Ich glaube wi rhaben das ");
    assert_eq!(
        got,
        vec![Outcome::Fixed {
            typed: "wi rhaben".into(),
            fix: "wir haben".into(),
            exact: true
        }]
    );
    assert_eq!(f.text.borrow().as_str(), "Ich glaube wir haben das ");
    // two real words stay, and so do "irgend" short forms
    let f = Fake::new("com.google.Chrome");
    let got = type_in(&mut ac, &f, "Kannst du iwas an den Rand schreiben ");
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn own_words_typed_often_are_never_changed() {
    let mut ac = Autocorrect::new(typos(), None);
    // a made-up tool name next to a habitual typo of a common word: only the first is one's own
    assert_eq!(ac.set_own_words(&["zorbix".into(), "cih".into()]), 1);
    let f = Fake::new("com.google.Chrome");
    let got = type_in(&mut ac, &f, "Das macht zorbix gut ");
    assert!(got.is_empty(), "{got:?}");
}

/// How long the app's own-word count takes on a big journal (`src-tauri` `typed_often` +
/// `set_own_words`): SOKKI_BENCH_JOURNAL=<typing_log folder> cargo test --release -- --ignored
#[test]
#[ignore]
fn own_words_on_a_big_journal() {
    let Ok(dir) = std::env::var("SOKKI_BENCH_JOURNAL") else {
        return;
    };
    let t = std::time::Instant::now();
    let since = sokki_journal::now_ms().saturating_sub(60 * 24 * 3600 * 1000);
    let entries = sokki_journal::store::read_since(Path::new(&dir), since);
    let mut counts: std::collections::HashMap<String, usize> = Default::default();
    for e in &entries {
        if let Some(words) = sokki_journal::learn::typed_words(e) {
            for w in words {
                *counts.entry(w.to_string()).or_default() += 1;
            }
        }
    }
    let often: Vec<String> = counts
        .into_iter()
        .filter(|(_, n)| *n >= 3)
        .map(|(w, _)| w)
        .collect();
    let read = t.elapsed();
    let mut ac = Autocorrect::new(typos(), None);
    let t2 = std::time::Instant::now();
    let own = ac.set_own_words(&often);
    let first = t2.elapsed();
    let t3 = std::time::Instant::now();
    ac.set_own_words(&often);
    eprintln!(
        "again (hourly, nothing new): {:?}; first: {first:?}",
        t3.elapsed()
    );
    eprintln!(
        "{} entries (60 days): read and counted in {:?}; {} candidates, {own} own words in {:?}",
        entries.len(),
        read,
        often.len(),
        t2.elapsed()
    );
}

/// T3 Code shows the cursor one character behind the text at the first look after a key. When a
/// letter and the space after it came between two looks, the text grew by two and the cursor by
/// one, and Sokki took the cursor before the space for the real one: from then on no read fitted,
/// and no word was fixed until the cursor caught up (Robin's Mac, 27 Dec 2026: 25 known fixes left
/// and 2 made in an hour).
#[test]
fn two_keys_between_looks_with_the_cursor_behind_keep_the_word_typed() {
    let f = Fake::new("com.t3tools.t3code");
    let mut ac = Autocorrect::new(typos(), None);
    f.cursor_behind.set(1);
    assert!(type_in(&mut ac, &f, "das ging").is_empty());
    f.key('t'); // no look between these two
    assert!(type_in(&mut ac, &f, " ").is_empty());
    let got = type_in(&mut ac, &f, "nihct mehr ");
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(matches!(&got[0], Outcome::Fixed { typed, .. } if typed == "nihct"));
    assert_eq!(*f.text.borrow(), "das gingt nicht mehr ");
}

/// However the read went wrong, the next typed word is seen as typed again while the cursor
/// still shows late: here the user pasted a text, and the first read after it was late.
#[test]
fn a_lost_run_starts_again_while_the_cursor_still_shows_behind() {
    let f = Fake::new("com.t3tools.t3code");
    let mut ac = Autocorrect::new(typos(), None);
    f.cursor_behind.set(1);
    // a paste: nothing typed yet, and its cursor is read one behind
    f.put("ein Text ausm Netz");
    f.fresh_key.set(true);
    ac.on_key(&f, &|| f.keys.get());
    let got = type_in(&mut ac, &f, " und nihct mehr ");
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(matches!(&got[0], Outcome::Fixed { typed, .. } if typed == "nihct"));
}

/// The same with a paste in one key: text that came at once is never taken for typed.
#[test]
fn a_paste_with_the_cursor_behind_is_no_typing() {
    let f = Fake::new("com.t3tools.t3code");
    let mut ac = Autocorrect::new(typos(), None);
    f.cursor_behind.set(1);
    type_in(&mut ac, &f, "hier ");
    f.keys.set(f.keys.get() + 1);
    f.put("steht nihct ");
    f.fresh_key.set(true);
    let o = ac.on_key(&f, &|| f.keys.get());
    assert!(!matches!(o, Outcome::Fixed { .. }), "{o:?}");
    let got = type_in(&mut ac, &f, "viel ");
    assert!(
        !got.iter().any(|o| matches!(o, Outcome::Fixed { .. })),
        "{got:?}"
    );
    assert_eq!(*f.text.borrow(), "hier steht nihct viel ");
}

/// An empty last line the editor adds with a typed letter (Claude's composer) doesn't end the word.
#[test]
fn a_line_the_editor_adds_with_a_letter_does_not_end_the_word() {
    let f = Fake::new("com.anthropic.claudefordesktop");
    let mut ac = Autocorrect::new(typos(), None);
    type_in(&mut ac, &f, "das nih");
    f.key('c');
    let end = f.sel.get();
    f.put("\n");
    f.sel.set(end);
    let o = ac.on_key(&f, &|| f.keys.get());
    assert_eq!(o, Outcome::Nothing);
    let got = type_in(&mut ac, &f, "t ");
    assert!(
        !got.iter().any(|o| matches!(o, Outcome::Missed { .. })),
        "{got:?}"
    );
}

/// The same line while the cursor still shows before the letter: the cursor is after the letter,
/// not after the line the editor added.
#[test]
fn a_line_the_editor_adds_while_the_cursor_shows_behind_does_not_end_the_word() {
    let f = Fake::new("com.anthropic.claudefordesktop");
    let mut ac = Autocorrect::new(typos(), None);
    type_in(&mut ac, &f, "das nih");
    f.cursor_behind.set(1);
    f.key('c');
    let end = f.sel.get();
    f.put("\n");
    f.sel.set(end);
    assert_eq!(ac.on_key(&f, &|| f.keys.get()), Outcome::Nothing);
    f.cursor_behind.set(0);
    let got = type_in(&mut ac, &f, "t ");
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(matches!(&got[0], Outcome::Fixed { typed, .. } if typed == "nihct"));
    assert_eq!(*f.text.borrow(), "das nicht \n");
}

/// The space that ends the word and the editor's empty line in one look, the cursor before both.
#[test]
fn a_space_and_a_line_the_editor_adds_end_the_word_at_the_space() {
    let f = Fake::new("com.anthropic.claudefordesktop");
    let mut ac = Autocorrect::new(typos(), None);
    type_in(&mut ac, &f, "das nihct");
    f.cursor_behind.set(1);
    f.key(' ');
    let end = f.sel.get();
    f.put("\n");
    f.sel.set(end);
    let o = ac.on_key(&f, &|| f.keys.get());
    assert!(
        matches!(&o, Outcome::Fixed { typed, .. } if typed == "nihct"),
        "{o:?}"
    );
    assert_eq!(*f.text.borrow(), "das nicht \n");
}

/// After such a restart, keys the app doesn't show yet may still come at the next look.
#[test]
fn a_restarted_run_waits_for_keys_the_app_does_not_show_yet() {
    let f = Fake::new("com.t3tools.t3code");
    let mut ac = Autocorrect::new(typos(), None);
    f.cursor_behind.set(1);
    f.put("ein Text ausm Netz ");
    f.fresh_key.set(true);
    ac.on_key(&f, &|| f.keys.get());
    f.key('n'); // shown; the two after it are counted, but not shown yet
    f.keys.set(f.keys.get() + 2);
    ac.on_key(&f, &|| f.keys.get());
    f.put("ih"); // now they are, with the next key
    f.key('c');
    ac.on_key(&f, &|| f.keys.get());
    let got = type_in(&mut ac, &f, "t ");
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(matches!(&got[0], Outcome::Fixed { typed, .. } if typed == "nihct"));
}
