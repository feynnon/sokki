//! Sokki's typo fixer for the Mac: the phone keyboard's autocorrect (Typos.kt), word for word.
//!
//! It fixes typos and never swaps a real word: every word one slip from the typed one
//! competes with the typed word on log10 P(word | previous word) + log10 P(typed | word),
//! and the best one replaces it only when it holds 95 % of the probability. Words the
//! dictionaries know are never changed, only capitalised (German nouns). Measured on
//! Robin's own Mac-typed writing (47k words, 375 real typos): 75.5 % fixed, 0.5 % fixed
//! to a wrong word, 21 correct words changed.
//!
//! This is a port of `mobile/keyboard/tools/typo_model.py` with the switches the phone
//! runs; `tools/parity.py` checks the two give the same answer on every word. On the
//! phone the keyboard's dictionaries say whether the typed word is a word and how it is
//! spelled; here [`Lexicon`] stands in for them, built from the same word lists.
//! SPDX-License-Identifier: GPL-3.0-only

mod table;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use table::MAX_BUCKET;
pub use table::{Bloom, Table};

/// The start of a sentence, as a previous word.
pub const BOS: &str = "<s>";

const COMMON: f64 = 3.0; // zipf from which a word is known (never changed)
const MIN_LEN: usize = 3;
const OOV: f64 = -10.0; // log10 P of a typed non-word
const TAU: f64 = 0.95; // share the best word needs
const CAND_ZIPF: f64 = 2.0; // candidates are at least this common
/// How common a word of the user's Vocabulary (or `extra-de.txt`) counts as a fix one slip away.
/// Measured 26.11.2026 (docs/research/mac-autocorrect-2026-11.md): 2.0 fixes almost nothing (a
/// swap needs ~2.7 against an unknown word), 4.0 fixes 70 % of made-up slips with no wrong change
/// on any set, 5.0 changed the first of Robin's words.
const TARGET_ZIPF: f64 = 4.0;
const FIRST: f64 = -0.3; // slips on the first letter are 2-3 times rarer
const UMLAUT: f64 = -0.2; // log10 P of the plain vowel for an umlaut (a missed long-press)
const SWITCH: f64 = -1.0; // log10 P(an English-only word in a German sentence)
const EN_IN_GERMAN_GAP: f64 = 1.0;
/// How much more common (zipf; 1.0 = 10x) a swap's dictionary word must be than a word only the
/// frequency table knows, for that word to count as a web typo (`web_typo`). The umlaut twin's
/// gap. Measured on Robin's Mac journal (58,840 words, 30.11.2026): 1.0 changed no correct word,
/// 0 changed one; 2.0 fixed the same.
const WEB_TYPO_GAP: f64 = 1.0;
const COMPOUND_MIN: usize = 9;
/// `Rules::bold_nonword`: the share the best word needs, how common (zipf) it must be, and how
/// long the typed form. Measured 10.12.2026 (docs/research/autocorrect-baseline-2026-12.md).
const BOLD_TAU: f64 = 0.8;
const BOLD_ZIPF: f64 = 4.0;
const BOLD_MIN_LEN: usize = 4;
/// `Rules::near_common`: how common (zipf) the dictionary word one slip away must be, and how
/// much commoner than the typed form. Measured 3.12.2026 (docs/research/typo-rules-2026-12.md).
const NEAR_COMMON_ZIPF: f64 = 4.5;
/// `Rules::boundary`: how common (zipf) both words must be after a letter moves across the space,
/// and how much commoner the pair than the typed pair (sum of zipf). Measured 3.12.2026 on Robin's
/// typing against Claude's truth (docs/research/typing-truth-2026-12.md): 20 right, 0 right words
/// changed.
const BOUNDARY_ZIPF: f64 = 4.0;
const BOUNDARY_GAIN: f64 = 2.0;
/// `Rules::last_letter`: how common (zipf) the word one letter longer must be, how much commoner
/// than the typed form, and than the next such word.
const LAST_LETTER_ZIPF: f64 = 5.0;
const LAST_LETTER_GAIN: f64 = 2.0;
const LAST_LETTER_MARGIN: f64 = 1.0;
/// `Rules::irgend`: i + these is a colloquial "irgend-" form (iwas = irgendwas). On Robin's typing
/// the model made 21 of its 80 wrong letter changes on them (iwas -> was).
const IRGEND: [&str; 21] = [
    "was", "wie", "wo", "wann", "wer", "wen", "wem", "welche", "welcher", "welches", "welchen",
    "welchem", "wohin", "woher", "jemand", "eine", "einen", "einer", "einem", "ein", "wieso",
];
/// An own word (`Typos::own_word`) has no dictionary word at least this common one slip away.
const OWN_WORD_NEAR_ZIPF: f64 = 4.0;
const NEAR_COMMON_GAP: f64 = 1.5;
/// `Rules::double_letter`: how common (zipf) the dictionary word with the letter doubled must be,
/// and how much commoner than the typed form. Measured 22.12.2026
/// (docs/research/typing-truth-2026-12.md).
const DOUBLE_ZIPF: f64 = 4.5;
const DOUBLE_GAP: f64 = 1.5;
/// Shorter forms have too many words one letter away (küs).
const DOUBLE_MIN_LEN: usize = 4;
/// So common a word wins over an English stem with a German ending: kanst is kannst, not kan-st.
const DOUBLE_SURE: f64 = 5.5;
const OOV_PER_LETTER: f64 = 0.25;
/// `Rules::name_guard`: the longest typed form it protects. A longer word one slip from another is
/// that word, not a name that happens to look like it.
const NAME_LEN: usize = 6;
/// `Rules::rare_swap`: how rare (zipf) the typed form must be, how common the swapped word, how
/// much commoner than the typed form (3.0 = 1,000 times), and the share it needs. Measured
/// 28.12.2026 (docs/research/typing-truth-2026-12.md).
const SWAP_RARE: f64 = 3.0;
const SWAP_ZIPF: f64 = 4.0;
const SWAP_GAP: f64 = 3.0;
const SWAP_TAU: f64 = 0.7;
/// A typed form no dictionary has gets by with `SWAP_TAU` only if the swapped word is this common
/// (zipf) and this much more common: hwo is how, but uint is no unit and lto no lot.
const SWAP_SURE: f64 = 5.5;
const SWAP_SURE_GAP: f64 = 4.0;
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzäöü";
const QWERTZ: [&str; 3] = ["qwertzuiopü", "asdfghjklöä", "yxcvbnm"];
const DENGLISH_ENDINGS: [&str; 5] = ["en", "st", "et", "te", "ten"];
const GERMAN_PREFIXES: [&str; 25] = [
    "un", "ab", "an", "auf", "aus", "be", "ein", "ent", "er", "ge", "mit", "nach", "um", "ver",
    "vor", "weg", "zer", "zu", "rein", "raus", "rum", "ran", "runter", "hin", "her",
];
const GERMAN_ENDINGS: [&str; 18] = [
    "ere", "eres", "erem", "eren", "erer", "est", "end", "ens", "em", "es", "er", "en", "e", "st",
    "t", "te", "ten", "s",
];
/// British -ise endings and their US -ize forms.
const BRITISH: [(&str, &str); 10] = [
    ("isations", "izations"),
    ("isation", "ization"),
    ("ising", "izing"),
    ("isers", "izers"),
    ("ised", "ized"),
    ("ises", "izes"),
    ("iser", "izer"),
    ("ise", "ize"),
    ("ysed", "yzed"),
    ("yse", "yze"),
];
const PRONOUNS: [&str; 9] = ["ich", "du", "er", "sie", "es", "wir", "ihr", "man", "sich"];
const DETERMINERS: &str = "der die das den dem des ein eine einen einem einer eines kein keine keinen keinem keiner \
mein meine meinen meinem meiner dein deine deinen deinem deiner sein seine seinen seinem seiner ihre ihren \
ihrem ihrer unser unsere unseren unserem unserer euer eure euren eurem diese dieser dieses diesen diesem \
jede jeder jedes jeden jedem alle allen viele vielen mehr mehrere mehreren welche welcher welches welchen \
zum zur im am beim vom ins ans aufs für mit von zu bei nach aus über unter auf in an um durch ohne gegen \
pro per via vor hinter neben zwischen ne nen nem ner";

/// How much a word counts for the sentence's language when the phone's table has it as common in
/// both languages but only one dictionary has it (the, you, have: English only). The table counts
/// most common English words as German too, so an English sentence never leaned English and its
/// nouns took German capitals (Robin, 26.11.2026: "option" became "Option"). Measured on Robin's
/// typing (47,494 words): 108 capitals better, 16 worse at 0.25; at 1.0: 113 better, 31 worse.
/// Also used for `english-only.txt` (and, is, these), which the legacy German list took in
/// (Robin, 26.11.2026: "in these cases" became "in These cases"); higher weights there only lost
/// more German nouns (docs/research/mac-autocorrect-2026-11.md).
const DICT_LEAN: f64 = 0.25;

/// Off until Robin picks it (26.11.2026): compound repair leaves a part alone that is itself two
/// known words (gas|turbinen), instead of changing a correct compound by a letter
/// (a correct compound changed by a letter). On 10,000 edited German sentences, on top of the
/// Bloom filter cross-check in `compound_fix`: 385 wrong word changes -> 355. On Robin's 349
/// typos: 1 fewer fixed (landignpages), 1 fixed differently
/// (docs/research/mac-autocorrect-2026-11.md).
const COMPOUND_PART_CHECK: bool = false;

fn ln10(x: f64) -> f64 {
    x.log10()
}

struct Slips {
    near: f64,
    far: f64,
    missing: f64,
    missing_double: f64, // one of a double letter: wolen
    double: f64,
    extra_near: f64,
    extra_far: f64,
    swap: f64, // includes the 5x bonus: half of Robin's typos are two swapped letters
    matched: f64,
    backoff: f64,
    runner_up: f64,
}

fn slips() -> Slips {
    Slips {
        near: ln10(0.00308 / 4.2),
        far: ln10(0.00118 / 21.0),
        missing: ln10(0.00171),
        missing_double: ln10(0.00171) + ln10(5.0),
        double: ln10(0.00017),
        extra_near: ln10(0.00032 / 8.4),
        extra_far: ln10(0.00068 / 24.0),
        swap: ln10(0.00033) + ln10(5.0),
        matched: ln10(1.0 - 0.0075),
        backoff: ln10(0.4),
        runner_up: ln10(5.0),
    }
}

/// Lower case, ß -> ss, as wordfreq stores words.
pub fn fold(w: &str) -> String {
    w.to_lowercase().replace('ß', "ss")
}

fn upper_first(w: &str) -> String {
    let mut c = w.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

fn lower_first(w: &str) -> String {
    let mut c = w.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

fn first_upper(w: &str) -> bool {
    w.chars().next().is_some_and(|c| c.is_uppercase())
}

/// A capital in mid-sentence. Without the word before it (`last` None) the sentence may start here.
fn may_be_name(typed: &str, last: Option<&str>) -> bool {
    first_upper(typed) && last.is_some_and(|l| l != BOS)
}

fn first_lower(w: &str) -> bool {
    w.chars().next().is_some_and(|c| c.is_lowercase())
}

/// Python's str.islower(): some cased letter, none upper case.
fn is_lower(w: &str) -> bool {
    w.chars().any(|c| c.is_lowercase()) && !w.chars().any(|c| c.is_uppercase())
}

fn as_typed(typed: &str, w: &str) -> String {
    if first_upper(typed) {
        upper_first(w)
    } else {
        w.to_string()
    }
}

fn base(c: char) -> Option<char> {
    match c {
        'ä' => Some('a'),
        'ö' => Some('o'),
        'ü' => Some('u'),
        _ => None,
    }
}

fn umlaut_of(c: char) -> char {
    match c {
        'a' => 'ä',
        'o' => 'ö',
        _ => 'ü',
    }
}

/// Where each letter key sits: row, and column with each row shifted half a key.
#[derive(Clone)]
struct Keyboard {
    pos: HashMap<char, (i32, f64)>,
    /// The layout is QWERTZ: y and z count as neighbours too (the QWERTY habit).
    qwertz: bool,
}

impl Keyboard {
    fn new<S: AsRef<str>>(rows: &[S]) -> Keyboard {
        let mut pos = HashMap::new();
        for (r, row) in rows.iter().enumerate() {
            for (i, c) in row.as_ref().chars().enumerate() {
                if c.is_alphabetic() {
                    pos.entry(c)
                        .or_insert((r as i32, i as f64 + 0.5 * r as f64));
                }
            }
        }
        let qwertz =
            pos.get(&'z').is_some_and(|p| p.0 == 0) && pos.get(&'y').is_some_and(|p| p.0 == 2);
        Keyboard { pos, qwertz }
    }

    fn neighbours(&self, a: char, b: char) -> bool {
        if self.qwertz && ((a == 'y' && b == 'z') || (a == 'z' && b == 'y')) {
            return true; // QWERTY habit on QWERTZ
        }
        match (self.pos.get(&a), self.pos.get(&b)) {
            (Some((r1, c1)), Some((r2, c2))) => (r1 - r2).abs() <= 1 && (c1 - c2).abs() <= 1.0,
            _ => false,
        }
    }
}

/// Every string one slip from folded `t`: a letter extra, missing, changed, or two swapped. Sorted.
pub fn one_slip(t: &str) -> Vec<String> {
    let c: Vec<char> = t.chars().collect();
    let s = |a: &[char]| a.iter().collect::<String>();
    let mut out = HashSet::new();
    for i in 0..=c.len() {
        for ch in LETTERS.chars() {
            let mut w = c.clone();
            w.insert(i, ch);
            out.insert(s(&w));
        }
    }
    for i in 0..c.len() {
        let mut w = c.clone();
        w.remove(i);
        out.insert(s(&w));
        if i + 1 < c.len() {
            let mut w = c.clone();
            w.swap(i, i + 1);
            out.insert(s(&w));
        }
        for ch in LETTERS.chars() {
            let mut w = c.clone();
            w[i] = ch;
            out.insert(s(&w));
        }
    }
    out.remove(t);
    let mut v: Vec<String> = out.into_iter().collect();
    v.sort();
    v
}

/// Python's `str[a:b]` on chars.
fn sub(c: &[char], a: usize, b: usize) -> String {
    c[a.min(c.len())..b.min(c.len())].iter().collect()
}

fn chars(w: &str) -> Vec<char> {
    w.chars().collect()
}

/// iwas, iwie, Iwo, iwelche: "irgend" written as "i".
fn irgend_form(typed: &str) -> bool {
    let t = fold(typed);
    t.strip_prefix('i').is_some_and(|r| IRGEND.contains(&r))
}

fn strip_end<'a>(w: &'a str, end: &str) -> &'a str {
    &w[..w.len() - end.len()]
}

/// What stands in for the phone keyboard's dictionaries: which language knows a word as
/// typed, and how the dictionary spells it.
#[derive(Default)]
pub struct Lexicon {
    /// "folded\tspelling\tlanguage" lines, sorted by (folded, spelling, language): one buffer,
    /// so 366k words take ~10 MB instead of a map's ~120 MB
    buf: String,
    /// where each line starts in `buf`
    lines: Vec<u32>,
    /// words the user typed before (the keyboard's history), exact
    personal: HashSet<String>,
    personal_by_fold: HashMap<String, Vec<String>>,
    /// folded words that replace a typed word one slip away as if common (`TARGET_ZIPF`), whatever
    /// the frequency table says: the user's Vocabulary (`set_targets`) and `extra-de.txt`
    targets: HashSet<String>,
    extra_de: HashSet<String>,
    /// lower-case English words the legacy German list took in (and, is, these): only for the
    /// sentence's language (`english-only.txt`, see tools/gen_lexicon.py)
    english_only: HashSet<String>,
}

impl Lexicon {
    /// Word lists, one word per line, as spelled by the dictionary.
    pub fn from_lists(de: &str, en: &str) -> Lexicon {
        let mut all: Vec<(String, &str, char)> = Vec::new();
        for (text, lang) in [(de, 'd'), (en, 'e')] {
            for w in text.lines().filter(|l| !l.is_empty() && !l.contains('\t')) {
                all.push((fold(w), w, lang));
            }
        }
        all.sort();
        all.dedup();
        let mut buf = String::with_capacity(all.iter().map(|x| x.0.len() + x.1.len() + 4).sum());
        let mut lines = Vec::with_capacity(all.len());
        for (f, w, l) in all {
            lines.push(buf.len() as u32);
            buf.push_str(&f);
            buf.push('\t');
            buf.push_str(w);
            buf.push('\t');
            buf.push(l);
            buf.push('\n');
        }
        Lexicon {
            buf,
            lines,
            ..Default::default()
        }
    }

    fn line(&self, i: usize) -> (&str, &str, &'static str) {
        let start = self.lines[i] as usize;
        let rest = &self.buf[start..];
        let end = rest.find('\n').unwrap_or(rest.len());
        let mut parts = rest[..end].splitn(3, '\t');
        let f = parts.next().unwrap_or("");
        let w = parts.next().unwrap_or("");
        let l = if parts.next() == Some("d") {
            "de"
        } else {
            "en"
        };
        (f, w, l)
    }

    /// The dictionary spellings of a folded word with their language, sorted.
    fn forms(&self, folded: &str) -> Vec<(String, &'static str)> {
        let first = self.lines.partition_point(|&s| {
            let rest = &self.buf[s as usize..];
            &rest[..rest.find('\t').unwrap_or(0)] < folded
        });
        let mut out = Vec::new();
        for i in first..self.lines.len() {
            let (f, w, l) = self.line(i);
            if f != folded {
                break;
            }
            out.push((w.to_string(), l));
        }
        out
    }

    /// Every spelling the dictionaries have for a word, in any case ("Montag" for "montag"):
    /// none means it isn't a word they know.
    pub fn spellings(&self, word: &str) -> Vec<String> {
        self.forms(&fold(word))
            .into_iter()
            .map(|(w, _)| w)
            .collect()
    }

    /// Folded words with the same first letter and at most `d` letters more or fewer.
    fn near_words(&self, folded: &str, d: usize) -> Vec<String> {
        let first: String = folded.chars().take(1).collect();
        let n = folded.chars().count();
        let lo = self
            .lines
            .partition_point(|&s| &self.buf[s as usize..] < first.as_str());
        let mut out: Vec<String> = Vec::new();
        for i in lo..self.lines.len() {
            let (f, _, _) = self.line(i);
            if !f.starts_with(first.as_str()) {
                break;
            }
            let m = f.chars().count();
            if m + d >= n && m <= n + d && out.last().is_none_or(|l| l != f) {
                out.push(f.to_string());
            }
        }
        out
    }

    /// Every word that goes on from these folded letters: folded, spelling.
    fn starting_with<'a>(&'a self, folded: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
        let first = self
            .lines
            .partition_point(|&s| &self.buf[s as usize..] < folded);
        (first..self.lines.len())
            .map(|i| self.line(i))
            .take_while(move |(f, _, _)| f.starts_with(folded))
            .map(|(f, w, _)| (f, w))
    }

    pub fn load(dir: &Path) -> std::io::Result<Lexicon> {
        let mut de = std::fs::read_to_string(dir.join("lexicon-de.txt"))?;
        // words the phone's German dictionary lacks (`extra-de.txt`, by hand)
        let extra = std::fs::read_to_string(dir.join("extra-de.txt")).unwrap_or_default();
        de.push('\n');
        de.push_str(&extra);
        let en = std::fs::read_to_string(dir.join("lexicon-en.txt"))?;
        let mut lex = Lexicon::from_lists(&de, &en);
        lex.extra_de = extra
            .lines()
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .map(fold)
            .collect();
        if let Ok(eo) = std::fs::read_to_string(dir.join("english-only.txt")) {
            lex.english_only = eo.lines().map(str::to_string).collect();
        }
        Ok(lex)
    }

    /// The user's own words (typed before): they are never changed.
    pub fn set_personal<I: IntoIterator<Item = String>>(&mut self, words: I) {
        self.personal = words.into_iter().collect();
        self.personal_by_fold.clear();
        for w in &self.personal {
            self.personal_by_fold
                .entry(fold(w))
                .or_default()
                .push(w.clone());
        }
        for v in self.personal_by_fold.values_mut() {
            v.sort();
        }
    }

    /// The user's own words that fix a typo one slip away (Sokki's Vocabulary: Zenrtix ->
    /// Zentrix). Not the words kept by undoing a fix: some of those are typos themselves.
    pub fn set_targets<I: IntoIterator<Item = String>>(&mut self, words: I) {
        self.targets = words.into_iter().map(|w| fold(&w)).collect();
    }

    /// A folded word that replaces a typed one as if common, whatever the frequency table says.
    fn target(&self, folded: &str) -> bool {
        self.targets.contains(folded) || self.extra_de.contains(folded)
    }

    /// The languages whose dictionaries know the typed word as is ("user": the history).
    fn langs(&self, typed: &str) -> HashSet<&'static str> {
        let low = lower_first(typed);
        let up = first_upper(typed);
        let mut out = HashSet::new();
        for (f, lang) in self.forms(&fold(typed)) {
            if f == typed || (up && f == low) {
                out.insert(lang);
            }
        }
        if self.personal.contains(typed) || (up && self.personal.contains(&low)) {
            out.insert("user");
        }
        if out.is_empty() && self.british(&fold(typed)) {
            out.insert("en");
        }
        out
    }

    /// A British -ise spelling of a word the US list spells -ize (optimise, organised,
    /// prioritising). The English list is the US one; with QWERTY keys s and z are neighbours, so
    /// the -ise form read as a typo of the -ize one (Robin's typing: 6 words).
    fn british(&self, t: &str) -> bool {
        for (gb, us) in BRITISH {
            if let Some(stem) = t.strip_suffix(gb) {
                if stem.chars().count() >= 3
                    && self
                        .forms(&format!("{stem}{us}"))
                        .iter()
                        .any(|(_, l)| *l == "en")
                {
                    return true;
                }
            }
        }
        false
    }
}

/// Rules found in Robin's typing on 3.12.2026 (docs/research/typo-rules-2026-12.md). On by
/// default; the measurement switches them off to compare with the model before them.
#[derive(Debug, Clone, Copy)]
pub struct Rules {
    /// Shift held one letter too long: LErnbar -> Lernbar, lEute -> Leute.
    pub shift_slip: bool,
    /// An English stem with a German ending also when the stem's spelling changes: shipp-en,
    /// merg-en (merge), gemerged, tagg-e, an-ping-en.
    pub denglish: bool,
    /// A built word (or web form) one slip from a much commoner dictionary word is a typo of it:
    /// erwratet, ncihts, tempalte, machem ([`Typos::near_common`]).
    pub near_common: bool,
    /// A letter that slipped across a space ("wi rhaben" -> "wir haben"),
    /// [`Typos::boundary_slip`].
    pub boundary: bool,
    /// German "irgend" short forms (iwas, iwie, iwo, iwelche) are words, never changed.
    pub irgend: bool,
    /// A non-word ending in ä, ö or ü that is one letter short of a very common word: fü -> für
    /// ([`Typos::last_letter`]). The commonest single slip left (weekly review 22.12.2026).
    pub last_letter: bool,
    /// [`Typos::boundary_slip`] takes a letter only from a word that isn't one: "abou the"
    /// stays, not "about he" (weekly review 9.12.2026).
    pub boundary_giver: bool,
    /// A fix one slip away takes the spelling of the sentence's language when both
    /// dictionaries have the word: chacne -> "chance" in English, "Chance" in German
    /// (10.12.2026, docs/research/autocorrect-baseline-2026-12.md).
    pub sentence_spelling: bool,
    /// A non-word the web never writes takes the best common word one slip away with a smaller
    /// share (`BOLD_TAU`): shok -> shock (10.12.2026).
    pub bold_nonword: bool,
    /// One letter of a double left out (wolen, solte, bischen) is a likelier slip than any other
    /// missing letter, and a form no dictionary has that is a common word with one letter doubled
    /// is a typo of it, also when the web or a German ending makes it look like a word
    /// ([`Typos::double_letter`]; weekly review 22.12.2026). Not for a word with a capital in
    /// mid-sentence: it may be a name, so German nouns there (Komunikation) gain nothing from it.
    pub double_letter: bool,
    /// A rare form that is a much commoner word with two neighbouring letters swapped is a typo of
    /// it, also when a dictionary of the other language or German word building has it (doer ->
    /// oder, weider -> wieder, anziegen -> anzeigen; [`Typos::rare_swap`]; weekly review
    /// 28.12.2026).
    pub rare_swap: bool,
    /// A word with a capital in mid-sentence is a noun or a name, so it only ever becomes a word
    /// that has a capital there too: a short surname one slip from a verb or an adjective stays
    /// (`NAME_LEN`, [`Typos::takes_capital`]; weekly review 28.12.2026).
    pub name_guard: bool,
    /// A word only the English dictionary has gets no German noun capital: "the call" and "der
    /// call" stay as typed. A word the German dictionary has too (Team, Meeting) keeps its capital.
    /// On since 29.12.2026: the maintainer types such words in lower case himself.
    pub english_lower: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            shift_slip: true,
            denglish: true,
            near_common: true,
            boundary: true,
            irgend: true,
            // on since 22.12.2026, only after an umlaut (docs/research/typing-truth-2026-12.md)
            last_letter: true,
            boundary_giver: true,
            sentence_spelling: true,
            bold_nonword: true,
            double_letter: true,
            rare_swap: true,
            name_guard: true,
            english_lower: true,
        }
    }
}

/// Separable German verb prefixes that go before an English verb (an-pingen, rein-starten).
const SEPARABLE: [&str; 16] = [
    "an", "ab", "auf", "aus", "ein", "rein", "raus", "rum", "durch", "weg", "zurück", "mit",
    "hoch", "rüber", "drauf", "um",
];

/// The model: word table, pair table and the dictionaries.
pub struct Typos {
    table: Table,
    pairs: Bloom,
    pub lexicon: Lexicon,
    pub rules: Rules,
    s: Slips,
    determiners: HashSet<&'static str>,
    keys: Keyboard,
}

/// One fix in a text: the typed word at char offset `start`, and what replaces it.
#[derive(Debug, Clone, PartialEq)]
pub struct Fix {
    pub start: usize,
    pub typed: String,
    pub fix: String,
}

impl Typos {
    pub fn new(
        words_bin: Vec<u8>,
        bigrams_bin: Vec<u8>,
        lexicon: Lexicon,
    ) -> Result<Typos, String> {
        Ok(Typos {
            table: Table(Bloom::load(words_bin)?),
            pairs: Bloom::load(bigrams_bin)?,
            lexicon,
            rules: Rules::default(),
            s: slips(),
            determiners: DETERMINERS.split(' ').collect(),
            keys: Keyboard::new(&QWERTZ),
        })
    }

    /// The letter keys of the keyboard in use, row by row from the top (the Mac's layout);
    /// which keys are neighbours decides how likely a slip is. The phone's QWERTZ until set.
    pub fn set_keyboard<S: AsRef<str>>(&mut self, rows: &[S]) {
        self.keys = Keyboard::new(rows);
    }

    /// words.bin and bigrams.bin from `tables`, the word lists from `lexicon`.
    pub fn load(tables: &Path, lexicon: &Path) -> Result<Typos, String> {
        let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
        let lex = Lexicon::load(lexicon).map_err(|e| format!("{}: {e}", lexicon.display()))?;
        Typos::new(
            read(&tables.join("words.bin"))?,
            read(&tables.join("bigrams.bin"))?,
            lex,
        )
    }

    /// Every fix the keyboard would make in `text`, word by word as typed: each word with the
    /// words before it in its sentence (a sentence ends at . ! ? : ; or a line break).
    pub fn fixes(&self, text: &str) -> Vec<Fix> {
        let mut out = Vec::new();
        let mut words: Vec<(usize, String)> = Vec::new();
        let mut cur = String::new();
        let mut start = 0;
        // a word with an apostrophe (wasn't, geht's) is left out, as the keyboard sees it whole
        let flush = |words: &mut Vec<(usize, String)>, cur: &mut String, start: usize| {
            let w = std::mem::take(cur);
            if !w.is_empty() && !w.contains('\'') {
                words.push((start, w));
            }
        };
        let mut sentence: Vec<Vec<(usize, String)>> = Vec::new();
        for (i, ch) in text.chars().enumerate() {
            if ch.is_alphabetic() || ch == '\'' && !cur.is_empty() {
                if cur.is_empty() {
                    start = i;
                }
                cur.push(ch);
            } else {
                flush(&mut words, &mut cur, start);
                if ".!?\n:;".contains(ch) {
                    sentence.push(std::mem::take(&mut words));
                }
            }
        }
        flush(&mut words, &mut cur, start);
        sentence.push(words);
        for ws in sentence {
            let names: Vec<&str> = ws.iter().map(|(_, w)| w.as_str()).collect();
            for (i, (at, w)) in ws.iter().enumerate() {
                // a letter slipped across the single space before this word
                if i > 0 {
                    let (pat, pw) = &ws[i - 1];
                    let between: String = text
                        .chars()
                        .skip(pat + pw.chars().count())
                        .take(at - pat - pw.chars().count())
                        .collect();
                    if between == " " {
                        let mut prevs: Vec<&str> = vec![BOS];
                        prevs.extend_from_slice(&names[..i]);
                        let prevs = &prevs[prevs.len().saturating_sub(3)..];
                        let alone = self.correction(w, prevs, None);
                        if let Some((a, b)) = self.boundary_slip(pw, w, alone.as_deref()) {
                            if out.last().is_some_and(|f: &Fix| f.start == *pat) {
                                out.pop();
                            }
                            out.push(Fix {
                                start: *pat,
                                typed: format!("{pw} {w}"),
                                fix: format!("{a} {b}"),
                            });
                            continue;
                        }
                    }
                }
                let mut prevs: Vec<&str> = vec![BOS];
                prevs.extend_from_slice(&names[..i]);
                let prevs = &prevs[prevs.len().saturating_sub(3)..];
                // the model also answers with the typed word itself (weiß -> weiß); the app drops
                // those, so they are no fix here either
                if let Some(fix) = self.correction(w, prevs, None).filter(|f| f != w) {
                    out.push(Fix {
                        start: *at,
                        typed: w.clone(),
                        fix,
                    });
                }
            }
        }
        out
    }

    /// The word that replaces `typed` when it is committed, or None to leave it. `prevs`: the
    /// sentence's words before it, nearest last, [`BOS`] where the sentence starts. `next`:
    /// the word after, if known.
    pub fn correction(&self, typed: &str, prevs: &[&str], next: Option<&str>) -> Option<String> {
        let fix = self.correction_inner(typed, prevs, next);
        if fix.is_none() && self.rules.last_letter && !may_be_name(typed, prevs.last().copied()) {
            return self.last_letter(typed);
        }
        fix
    }

    fn correction_inner(&self, typed: &str, prevs: &[&str], next: Option<&str>) -> Option<String> {
        if self.rules.irgend && irgend_form(typed) {
            return None;
        }
        if self.rules.shift_slip {
            if let Some(form) = self.shift_slip(typed) {
                let fixed = self
                    .correction(&form, prevs, next)
                    .unwrap_or_else(|| form.clone());
                return self.is_word(&fixed).then_some(fixed);
            }
        }
        let tc: Vec<char> = typed.chars().collect();
        if tc.len() < MIN_LEN
            || !tc.iter().all(|c| c.is_alphabetic())
            || tc[1..].iter().any(|c| c.is_uppercase())
        {
            return None;
        }
        let table = &self.table;
        let t = fold(typed);
        let mut valid = self.lexicon.langs(typed);
        let last = prevs.last().copied();
        let at_start = |l: Option<&str>| l.is_none() || l == Some(BOS);
        // a capital in mid-sentence may be a name (Frau Kanst is not "Kannst", Frau Hamer not
        // "Hammer"): the double-letter rule leaves it alone
        let name = may_be_name(typed, last);
        let slip_set: HashSet<String> = one_slip(&t).into_iter().collect();
        // the keyboard's suggestions: the dictionary spelling of the typed word and of every word
        // one slip away, and the user's own words one slip away; first with this folded form
        let spelled = |x: &str| -> Option<String> {
            if x == t {
                self.lexicon.forms(x).first().map(|f| f.0.clone())
            } else if slip_set.contains(x) {
                self.lexicon
                    .forms(x)
                    .first()
                    .map(|f| f.0.clone())
                    .or_else(|| {
                        self.lexicon
                            .personal_by_fold
                            .get(x)
                            .and_then(|v| v.first().cloned())
                    })
            } else {
                None
            }
        };
        let own = self.lexicon.forms(&t);
        let t0 = tc[0];
        // The same word spelled as the dictionary has it: a capital (montag -> Montag) or ß. A
        // capital only from German (allen stays, not "Allen" from an English name list).
        let mut cap: Option<(String, &'static str)> = own
            .iter()
            .find(|(c, lang)| {
                let cf = c.chars().next();
                c != typed
                    && !c.chars().skip(1).any(|x| x.is_uppercase())
                    && (*lang == "de" || cf == Some(t0))
                    && (cf == Some(t0)
                        || (t0.is_lowercase() && cf.is_some_and(|x| x.is_uppercase())))
            })
            .map(|(c, l)| (c.clone(), *l));
        // a capitalised word gets the dictionary's spelling too: Heisst -> Heißt
        if cap.is_none() && t0.is_uppercase() {
            cap = own
                .iter()
                .find(|(c, lang)| first_lower(c) && upper_first(c) != typed && *lang == "de")
                .map(|(c, l)| (upper_first(c), *l));
        }
        // ae/oe/ue for ä/ö/ü (DIN 5007) when the typed word is neither German nor English
        if valid.iter().all(|v| *v == "user") {
            let c = chars(&t);
            let mut spots = Vec::new();
            let mut i = 0;
            while i + 1 < c.len() {
                if matches!(c[i], 'a' | 'o' | 'u') && c[i + 1] == 'e' {
                    spots.push(i);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            // ue may be a swapped eu, the most common slip: huete may be heute
            if !spots.is_empty()
                && !spots.iter().any(|&i| {
                    table.common_in(
                        'd',
                        &format!("{}e{}{}", sub(&c, 0, i), c[i], sub(&c, i + 2, c.len())),
                    )
                })
            {
                let use_ = &spots[..spots.len().min(4)];
                let mut best: Option<(f64, String)> = None;
                for mask in 1u32..(1 << use_.len()) {
                    let mut w = c.clone();
                    for k in (0..use_.len()).rev() {
                        if mask >> k & 1 == 1 {
                            let i = use_[k];
                            let u = umlaut_of(w[i]);
                            w.splice(i..i + 2, [u]);
                        }
                    }
                    let w: String = w.into_iter().collect();
                    let score = if table.common_in('d', &w) {
                        Some(table.zipf(&w))
                    } else if !table.common_in('e', &w) && self.known(&w) {
                        Some(0.0)
                    } else {
                        None
                    };
                    if let Some(sc) = score {
                        if best.as_ref().is_none_or(|b| sc > b.0) {
                            best = Some((sc, w));
                        }
                    }
                }
                if let Some((_, b)) = best {
                    return Some(as_typed(typed, &spelled(&b).unwrap_or(b.clone())));
                }
            }
        }
        // ss right after ei/au/eu/äu/ie is ß when the German dictionary spells it so
        if t.contains("ss") && (is_lower(typed) || at_start(last)) {
            if let Some((c, _)) = own.iter().find(|(c, lang)| {
                *lang == "de" && c.contains('ß') && {
                    let l = c.to_lowercase();
                    ["eiß", "aiß", "auß", "euß", "äuß", "ieß"]
                        .iter()
                        .any(|d| l.contains(d))
                }
            }) {
                return Some(as_typed(typed, c));
            }
        }
        if valid.len() == 1
            && valid.contains("user")
            && is_lower(typed)
            && cap
                .as_ref()
                .is_some_and(|(c, l)| first_upper(c) && *l == "de")
        {
            valid.clear(); // the history learned a noun typed in lower case
        }
        let cap_word = cap.as_ref().map(|c| c.0.clone());
        // "an" right before a vowel is the English article: German puts one in between ("an der
        // Option"). Robin, 26.11.2026: "pick an option" became "pick an Option".
        let english_an = last.is_some_and(|l| fold(l) == "an")
            && t.starts_with(['a', 'e', 'i', 'o', 'u'])
            && table.common_in('e', &t);
        let sentence = || self.sentence_lang(prevs, next);
        // a surname, not the adjective or verb one slip away (`Rules::name_guard`)
        let guarded = |w: &str| {
            self.rules.name_guard
                && name
                && t.chars().count() <= NAME_LEN
                && !self.takes_capital(w, sentence())
        };
        let truecase = || -> Option<String> {
            if let Some(l) = last {
                if is_lower(typed)
                    && l != BOS
                    && ["zum", "beim", "vom"].contains(&fold(l).as_str())
                    && self.infinitive(&t)
                {
                    return Some(upper_first(typed));
                }
            }
            let l = last?;
            if !(is_lower(typed) && l != BOS && table.noun(&t)) {
                return None;
            }
            let fl = fold(l);
            if PRONOUNS.contains(&fl.as_str()) || sentence() != "de" {
                return None;
            }
            if english_an || (self.rules.english_lower && self.english_only(&own)) {
                return None;
            }
            if table.common_in('e', &t)
                && (!(self.determiners.contains(fl.as_str()) || self.adjective(l))
                    || self.lean(next) == Some('e'))
            {
                return None;
            }
            if self.umlaut_twin(&t, table.zipf(&t)) {
                return None;
            }
            Some(match &cap_word {
                Some(c) if first_upper(c) => c.clone(),
                _ => upper_first(typed),
            })
        };
        if self.rules.rare_swap && !name {
            if let Some(word) = self.rare_swap(&t, &valid, &slip_set, last, &|| {
                self.sentence_lean(prevs, next)
            }) {
                let spelling = if self.rules.sentence_spelling {
                    self.spelling(typed, &word, sentence())
                } else {
                    spelled(&word).unwrap_or(word)
                };
                return Some(as_typed(typed, &spelling));
            }
        }
        // A word only English (or the history) has, whose umlaut twin is 100x more common German,
        // is that twin in a German sentence: fur -> für
        if !valid.is_empty()
            && valid.iter().all(|v| *v == "en" || *v == "user")
            && sentence() == "de"
            && self.lean(Some(typed)) != Some('d')
        {
            if let Some(twin) = self.umlaut_form(&t) {
                if table.zipf(&twin) >= table.zipf(&t) + 2.0 && !guarded(&twin) {
                    return Some(as_typed(typed, &spelled(&twin).unwrap_or(twin.clone())));
                }
            }
        }
        // In a German sentence an English-only word one slip from a German word competes with it
        if valid.len() == 1
            && valid.contains("en")
            && self.lean(Some(typed)) == Some('e')
            && !at_start(last)
            && sentence() == "de"
        {
            let p0 = fold(last.unwrap());
            let zt = table.zipf(&t);
            let mut scored = vec![(
                self.lm(&t, zt, Some(&p0)) + t.chars().count() as f64 * self.s.matched + SWITCH,
                t.clone(),
            )];
            for c in &slip_set_sorted(&slip_set) {
                if table.common_in('d', c)
                    && !table.common_in('e', c)
                    && table.zipf(c) >= zt + EN_IN_GERMAN_GAP
                {
                    scored.push((
                        self.lm(c, table.zipf(c), Some(&p0)) + self.channel(&t, c, name),
                        c.clone(),
                    ));
                }
            }
            let (top, word) = best_of(&scored);
            if word != t
                && !guarded(&word)
                && 1.0 / scored.iter().map(|(s, _)| 10f64.powf(s - top)).sum::<f64>() >= TAU
            {
                return Some(as_typed(typed, &spelled(&word).unwrap_or(word.clone())));
            }
        }
        if !valid.is_empty() {
            // Words the keyboard knows are never changed, only capitalised.
            if let Some(tc) = truecase() {
                return Some(tc);
            }
            if let Some((c, _)) = &cap {
                if valid.len() == 1
                    && valid.contains("en")
                    && !c.starts_with(t0)
                    && sentence() == "de"
                    && !at_start(last)
                    && self.determiners.contains(fold(last.unwrap()).as_str())
                    && !english_an
                    && self.lean(next) != Some('e')
                {
                    return Some(c.clone());
                }
            }
            return None;
        }
        let zt = table.zipf(&t);
        // the only words that may replace a form that passes for a word but for `double_letter`
        let mut only: Option<Vec<String>> = None;
        if cap.is_none()
            && self.known(typed)
            && !self.web_typo(&t, zt)
            && !(self.rules.near_common && self.near_common(&t, zt, &slip_set))
        {
            let doubled = if self.rules.double_letter && !name {
                self.double_letter(&t, zt)
            } else {
                Vec::new()
            };
            if doubled.is_empty() {
                return truecase();
            }
            only = Some(doubled);
        }
        let p: Option<String> = last.map(|l| if l == BOS { BOS.to_string() } else { fold(l) });
        let tn = t.chars().count();
        let oov = OOV - OOV_PER_LETTER * (tn.saturating_sub(4)) as f64;
        let lit = if zt == 0.0 || cap.is_none() {
            oov
        } else {
            self.lm(&t, zt, p.as_deref())
        };
        let mut scored = vec![(lit + tn as f64 * self.s.matched, t.clone())];
        // A capital in mid-sentence: a name or a noun; its first letter stays (Qwen is not "wen").
        let keep_first = t0.is_uppercase() && p.as_deref() != Some(BOS);
        let tf = t.chars().next().unwrap();
        // a non-word missing two or more umlauts: Geschaftsfuhrer -> Geschäftsführer
        if let Some(u) = self.umlaut_form(&t) {
            if t.chars().zip(u.chars()).filter(|(a, b)| a != b).count() >= 2 && table.candidate(&u)
            {
                scored.push((
                    self.lm(&u, table.zipf(&u), p.as_deref()) + self.channel(&t, &u, name),
                    u,
                ));
            }
        }
        for c in slip_set_sorted(&slip_set) {
            let cf = c.chars().next().unwrap();
            if keep_first && base(cf).unwrap_or(cf) != tf {
                continue;
            }
            let mut zc = if table.candidate(&c) {
                table.zipf(&c)
            } else {
                0.0
            };
            // the user's own words and the hand-added German ones compete as a word of TARGET_ZIPF
            if self.lexicon.target(&c) {
                zc = zc.max(TARGET_ZIPF);
            } else if zc >= COMMON && self.web_typo(&c, zc) {
                continue; // ncith is nicht, not the web's nciht
            }
            if zc >= CAND_ZIPF {
                let s = self.lm(&c, zc, p.as_deref()) + self.channel(&t, &c, name);
                scored.push((s, c));
            }
        }
        // No word one slip away: the dictionary's common words two slips away compete
        // (funtkionirt -> funktioniert). Robin's Mac typing, 26.11.2026: long words with a swap and a
        // second slip were left as typed.
        let mut two_slips = HashSet::new();
        if scored.len() == 1 {
            let bag = letter_bag(&t);
            for c in self.lexicon.near_words(&t, 2) {
                if bag_distance(&bag, &c) > 2 {
                    continue; // more than two slips apart
                }
                let cf = c.chars().next().unwrap();
                if (keep_first && base(cf).unwrap_or(cf) != tf)
                    || !table.candidate(&c)
                    || slip_set.contains(&c)
                {
                    continue;
                }
                let zc = table.zipf(&c);
                if zc >= COMMON {
                    let s = self.lm(&c, zc, p.as_deref()) + self.channel(&t, &c, name);
                    two_slips.insert(c.clone());
                    scored.push((s, c));
                }
            }
        }
        let (top, word) = best_of(&scored);
        let total: f64 = scored.iter().map(|(s, _)| 10f64.powf(s - top)).sum();
        // A form the web never writes (zipf 0) that no rule builds is a typo for sure; the best
        // word one slip away may then win with a smaller share, if it is common
        // (`Rules::bold_nonword`, 10.12.2026, docs/research/autocorrect-baseline-2026-12.md).
        let tau = if self.rules.bold_nonword
            && zt == 0.0
            && cap.is_none()
            && tn >= BOLD_MIN_LEN
            && !self.known(typed)
            && !two_slips.contains(&word)
            && table.zipf(&word) >= BOLD_ZIPF
        {
            BOLD_TAU
        } else {
            TAU
        };
        let sure = 1.0 / total >= tau;
        if only.is_some_and(|o| !sure || !o.contains(&word)) {
            return truecase(); // a word after all, as without the rule
        }
        if word != t && sure {
            if guarded(&word) {
                return truecase();
            }
            let spelling = if two_slips.contains(&word) || self.rules.sentence_spelling {
                self.spelling(typed, &word, sentence())
            } else {
                spelled(&word).unwrap_or(word.clone())
            };
            return Some(as_typed(typed, &spelling));
        }
        if word == t && zt == 0.0 && tn >= COMPOUND_MIN && sentence() != "en" {
            if let Some(fix) = self.compound_fix(&t, name) {
                return Some(as_typed(typed, &fix));
            }
        }
        if let Some(tc) = truecase() {
            return Some(tc);
        }
        let c = cap_word?;
        if !c.starts_with(t0)
            && (sentence() == "en"
                || (!at_start(last) && PRONOUNS.contains(&fold(last.unwrap()).as_str())))
        {
            return None;
        }
        Some(c)
    }

    /// How the dictionaries spell the folded `word` that replaces `typed`, in the language of the
    /// sentence: million in English, Million in German. With `Rules::sentence_spelling` a word
    /// typed in lower case takes a lower-case form when there is one: English lists names too
    /// (Chance, More), and "omore" became "More" (10.12.2026).
    fn spelling(&self, typed: &str, word: &str, lang: &str) -> String {
        let forms = self.lexicon.forms(word);
        let of_lang: Vec<&(String, &str)> = forms.iter().filter(|f| f.1 == lang).collect();
        let pool: Vec<&(String, &str)> = if of_lang.is_empty() {
            forms.iter().collect()
        } else {
            of_lang
        };
        pool.iter()
            .find(|f| self.rules.sentence_spelling && is_lower(typed) && is_lower(&f.0))
            .or(pool.first())
            .map(|f| f.0.clone())
            // the user's own word no dictionary has, as they spell it: zenrtix -> Zentrix
            .or_else(|| {
                let own = self.lexicon.personal_by_fold.get(word)?;
                own.first().cloned()
            })
            .unwrap_or_else(|| word.to_string())
    }

    /// `Rules::rare_swap`: the much commoner word that folded `t` is with two neighbouring letters
    /// swapped, or None. A swap is the likeliest slip, so the usual 95 % is not asked for
    /// (`SWAP_TAU`). Never for the user's own words, for a word the dictionary of the sentence's
    /// language has ("a doer" in an English sentence stays, and where the language isn't clear), nor for an English verb in German
    /// form. A form no dictionary has may be an abbreviation or an identifier: it needs the usual
    /// 95 % unless the swapped word is among the commonest (`SWAP_SURE`, `SWAP_SURE_GAP`).
    fn rare_swap(
        &self,
        t: &str,
        valid: &HashSet<&'static str>,
        slips: &HashSet<String>,
        last: Option<&str>,
        lean: &dyn Fn() -> f64,
    ) -> Option<String> {
        let table = &self.table;
        let zt = table.zipf(t);
        if zt >= SWAP_RARE {
            return None; // nearly every word: nothing else is looked up on the key path
        }
        let forms = self.lexicon.forms(t);
        if valid.contains("user")
            // in any case (a German noun typed in lower case is that noun), and when nothing says
            // yet which language the sentence is in ("Doer ...")
            || (!forms.is_empty() && {
                let lean = lean();
                let lang = if lean < 0.0 { "en" } else { "de" };
                lean == 0.0 || forms.iter().any(|(_, l)| *l == lang)
            })
            || (valid.is_empty() && self.english_form(t))
            || self.lexicon.target(t)
            || self.lexicon.personal_by_fold.contains_key(t)
        {
            return None;
        }
        let c = chars(t);
        let swaps: Vec<String> = (1..c.len())
            .filter(|&i| c[i - 1] != c[i])
            .map(|i| {
                let mut w = c.clone();
                w.swap(i - 1, i);
                w.into_iter().collect::<String>()
            })
            .filter(|w| {
                let z = table.zipf(w);
                z >= SWAP_ZIPF && z >= zt + SWAP_GAP && !self.lexicon.forms(w).is_empty()
            })
            .collect();
        if swaps.is_empty() {
            return None;
        }
        let p = last.map(|l| if l == BOS { BOS.to_string() } else { fold(l) });
        // the typed form scores as the word it may be (doer), or as a non-word (dne)
        let typed = if valid.is_empty() && !self.known(t) {
            OOV - OOV_PER_LETTER * c.len().saturating_sub(4) as f64
        } else {
            self.lm(t, zt, p.as_deref())
        };
        let mut scored = vec![(typed + c.len() as f64 * self.s.matched, t.to_string())];
        for w in slip_set_sorted(slips) {
            let mut z = if table.candidate(&w) {
                table.zipf(&w)
            } else {
                0.0
            };
            // as in `correction`: the user's own words compete too
            if self.lexicon.target(&w) {
                z = z.max(TARGET_ZIPF);
            } else if z >= COMMON && self.web_typo(&w, z) {
                continue;
            }
            if z >= CAND_ZIPF {
                scored.push((self.lm(&w, z, p.as_deref()) + self.channel(t, &w, false), w));
            }
        }
        let (top, word) = best_of(&scored);
        let share = 1.0 / scored.iter().map(|(s, _)| 10f64.powf(s - top)).sum::<f64>();
        if !swaps.contains(&word) {
            return None;
        }
        // no dictionary has the form: it may be an abbreviation or an identifier (uint, odg)
        let z = table.zipf(&word);
        let tau = if forms.is_empty() && (z < SWAP_SURE || z < zt + SWAP_SURE_GAP) {
            TAU
        } else {
            SWAP_TAU
        };
        (share >= tau).then_some(word)
    }

    /// A folded word German spells with a capital (a noun), or the user does (their own word). In an
    /// English sentence also one English only has with a capital (Monday), never a word that is a
    /// name besides: English lists More and Will, and "Mork" is no "More".
    fn takes_capital(&self, word: &str, lang: &str) -> bool {
        let own = self.lexicon.personal_by_fold.get(word);
        let forms = self.lexicon.forms(word);
        self.table.noun(word)
            || own.is_some_and(|v| v.iter().any(|w| first_upper(w)))
            || forms.iter().any(|(w, l)| *l == "de" && first_upper(w))
            || (lang == "en" && !forms.is_empty() && forms.iter().all(|(w, _)| first_upper(w)))
    }

    /// Only the English dictionary has the word (its `forms`), as no name: lead, thread, there.
    fn english_only(&self, forms: &[(String, &'static str)]) -> bool {
        !forms.is_empty() && forms.iter().all(|(w, l)| *l == "en" && first_lower(w))
    }

    /// The words that compete with a typed word in `correction`'s main loop, for measurements
    /// only (a language model rescoring them: docs/research/word-judge-distill-2026-12.md). Each:
    /// the word as the dictionary spells it, log10 P(typed | word) (the slip model) and
    /// log10 P(word | previous word) (the pair model). The typed word comes first, with the slip
    /// score of typing it right and the pair score `correction` gives it. Same gates and pool as
    /// that loop: empty where `correction` never gets there (a word the dictionaries or the
    /// history know as typed, too short, mixed case, an irgend- form, a Shift slip, or a word
    /// German builds that no double-letter rule doubts); for such a doubted word only the doubled
    /// forms compete. Else the umlaut form when two or more umlauts are missing, the words one
    /// slip away that are common enough (or the user's own), web typos left out, and only when
    /// none of these: common words two slips away. No fix across a space and none of
    /// `correction`'s rules before the loop (ae for ä, ss for ß, `Rules::rare_swap`): those keep
    /// the model's answer. `Rules::name_guard` isn't applied to the pool.
    pub fn candidates(&self, typed: &str, prevs: &[&str]) -> Vec<(String, f64, f64)> {
        let tc: Vec<char> = typed.chars().collect();
        // the words `correction` never rescores: too short, not letters, mixed case (iPhone),
        // a colloquial irgend- form, a Shift slip (fixed by its own rule)
        if tc.len() < MIN_LEN
            || !tc.iter().all(|c| c.is_alphabetic())
            || tc[1..].iter().any(|c| c.is_uppercase())
            || (self.rules.irgend && irgend_form(typed))
            || (self.rules.shift_slip && self.shift_slip(typed).is_some())
        {
            return Vec::new();
        }
        let table = &self.table;
        let t = fold(typed);
        let zt = table.zipf(&t);
        let last = prevs.last().copied();
        let name = may_be_name(typed, last);
        let t0 = tc[0];
        // `correction`'s gates: the dictionary's own spelling of the word (`cap` there) ...
        let own = self.lexicon.forms(&t);
        let cap: Option<(String, &'static str)> = own
            .iter()
            .find(|(c, lang)| {
                let cf = c.chars().next();
                c != typed
                    && !c.chars().skip(1).any(|x| x.is_uppercase())
                    && (*lang == "de" || cf == Some(t0))
                    && (cf == Some(t0)
                        || (t0.is_lowercase() && cf.is_some_and(|x| x.is_uppercase())))
            })
            .map(|(c, l)| (c.clone(), *l))
            .or_else(|| {
                if !t0.is_uppercase() {
                    return None;
                }
                own.iter()
                    .find(|(c, lang)| first_lower(c) && upper_first(c) != typed && *lang == "de")
                    .map(|(c, l)| (upper_first(c), *l))
            });
        // ... a word a dictionary or the history knows as typed is never changed (a noun the
        // history learned in lower case is) ...
        let valid = self.lexicon.langs(typed);
        let lower_noun = valid.len() == 1
            && valid.contains("user")
            && is_lower(typed)
            && cap
                .as_ref()
                .is_some_and(|(c, l)| first_upper(c) && *l == "de");
        if !valid.is_empty() && !lower_noun {
            return Vec::new();
        }
        let slip_set: HashSet<String> = one_slip(&t).into_iter().collect();
        // ... and a word German builds only competes with its doubled forms, if a rule doubts it
        let mut only: Option<Vec<String>> = None;
        if cap.is_none()
            && self.known(typed)
            && !self.web_typo(&t, zt)
            && !(self.rules.near_common && self.near_common(&t, zt, &slip_set))
        {
            let doubled = if self.rules.double_letter && !name {
                self.double_letter(&t, zt)
            } else {
                Vec::new()
            };
            if doubled.is_empty() {
                return Vec::new();
            }
            only = Some(doubled);
        }
        let p: Option<String> = last.map(|l| if l == BOS { BOS.to_string() } else { fold(l) });
        let keep_first = t0.is_uppercase() && p.as_deref() != Some(BOS);
        let tf = t.chars().next().unwrap_or(' ');
        let spell = |c: &str| {
            self.lexicon
                .forms(c)
                .first()
                .map(|f| f.0.clone())
                .or_else(|| {
                    self.lexicon
                        .personal_by_fold
                        .get(c)
                        .and_then(|v| v.first().cloned())
                })
                .unwrap_or_else(|| c.to_string())
        };
        let tn = t.chars().count();
        // the typed word's pair score as `correction` gives it: a non-word's OOV score unless
        // the web knows it and a dictionary has another spelling of it
        let oov = OOV - OOV_PER_LETTER * (tn.saturating_sub(4)) as f64;
        let lit = if zt == 0.0 || cap.is_none() {
            oov
        } else {
            self.lm(&t, zt, p.as_deref())
        };
        let mut out = vec![(typed.to_string(), tn as f64 * self.s.matched, lit)];
        // a non-word missing two or more umlauts: Geschaftsfuhrer -> Geschäftsführer
        if let Some(u) = self.umlaut_form(&t) {
            if t.chars().zip(u.chars()).filter(|(a, b)| a != b).count() >= 2 && table.candidate(&u)
            {
                let s = self.lm(&u, table.zipf(&u), p.as_deref());
                out.push((as_typed(typed, &spell(&u)), self.channel(&t, &u, name), s));
            }
        }
        for c in slip_set_sorted(&slip_set) {
            let cf = c.chars().next().unwrap_or(' ');
            if c == t || keep_first && base(cf).unwrap_or(cf) != tf {
                continue;
            }
            let mut zc = if table.candidate(&c) {
                table.zipf(&c)
            } else {
                0.0
            };
            if self.lexicon.target(&c) {
                zc = zc.max(TARGET_ZIPF);
            } else if zc >= COMMON && self.web_typo(&c, zc) {
                continue; // ncith is nicht, not the web's nciht (as in `correction`)
            }
            if zc >= CAND_ZIPF {
                let s = self.lm(&c, zc, p.as_deref());
                out.push((as_typed(typed, &spell(&c)), self.channel(&t, &c, name), s));
            }
        }
        if out.len() == 1 {
            let bag = letter_bag(&t);
            for c in self.lexicon.near_words(&t, 2) {
                let cf = c.chars().next().unwrap_or(' ');
                if bag_distance(&bag, &c) > 2
                    || (keep_first && base(cf).unwrap_or(cf) != tf)
                    || !table.candidate(&c)
                    || slip_set.contains(&c)
                {
                    continue;
                }
                let zc = table.zipf(&c);
                if zc >= COMMON {
                    let s = self.lm(&c, zc, p.as_deref());
                    out.push((as_typed(typed, &spell(&c)), self.channel(&t, &c, name), s));
                }
            }
        }
        if let Some(o) = only {
            // `correction` keeps the word unless one of these wins
            let o: HashSet<String> = o.into_iter().collect();
            let mut k = 0;
            out.retain(|(w, _, _)| {
                k += 1;
                k == 1 || o.contains(&fold(w))
            });
        }
        out
    }

    /// log10 P(w | prev): the pair's bucket middle, else 0.4 x P(w); P(w) from zipf `zw`.
    fn lm(&self, w: &str, zw: f64, prev: Option<&str>) -> f64 {
        match prev {
            Some(p) if !p.is_empty() => {
                for b in (1..=MAX_BUCKET).rev() {
                    if self.pairs.contains(&format!("{b}:{p} {w}")) {
                        return b as f64 / 2.0 - 8.0 + 0.25;
                    }
                }
                self.s.backoff + zw - 9.0
            }
            _ => zw - 9.0,
        }
    }

    /// log10 P(typed | word), both folded: the likeliest slips (weighted Damerau-Levenshtein).
    /// `name`: typed like a name, so a letter missing from a double is no likelier than another.
    fn channel(&self, typed: &str, word: &str, name: bool) -> f64 {
        let w: Vec<char> = word.chars().collect();
        let ty: Vec<char> = typed.chars().collect();
        let (n, m) = (w.len(), ty.len());
        let neg = -1e9;
        let mut d = vec![vec![neg; m + 1]; n + 1];
        // the letters of the word that are one of exactly two in a row
        let run = |i: usize| {
            w[..i].iter().rev().take_while(|c| **c == w[i]).count()
                + w[i..].iter().take_while(|c| **c == w[i]).count()
        };
        let pair: Vec<bool> = (0..n).map(|i| run(i) == 2).collect();
        d[0][0] = 0.0;
        let s = &self.s;
        for i in 0..=n {
            for j in 0..=m {
                if i == 0 && j == 0 {
                    continue;
                }
                let first = if i <= 1 { FIRST } else { 0.0 };
                let mut best = neg;
                if i > 0 && j > 0 {
                    best = if w[i - 1] == ty[j - 1] {
                        d[i - 1][j - 1] + s.matched
                    } else if base(w[i - 1]) == Some(ty[j - 1]) {
                        d[i - 1][j - 1] + UMLAUT
                    } else {
                        d[i - 1][j - 1]
                            + if self.keys.neighbours(ty[j - 1], w[i - 1]) {
                                s.near
                            } else {
                                s.far
                            }
                            + first
                    };
                }
                if i > 0 {
                    let of_double =
                        self.rules.double_letter && !name && m >= DOUBLE_MIN_LEN && pair[i - 1];
                    let missing = if of_double {
                        s.missing_double
                    } else {
                        s.missing
                    };
                    best = best.max(d[i - 1][j] + missing + first);
                }
                if j > 0 {
                    let ch = ty[j - 1];
                    let around = &w[i.saturating_sub(1)..(i + 1).min(n)];
                    let kind = if around.contains(&ch) {
                        s.double
                    } else if around.iter().any(|&c| self.keys.neighbours(ch, c)) {
                        s.extra_near
                    } else {
                        s.extra_far
                    };
                    best = best.max(d[i][j - 1] + kind + if i == 0 { FIRST } else { 0.0 });
                }
                if i > 1 && j > 1 && w[i - 1] == ty[j - 2] && w[i - 2] == ty[j - 1] {
                    best = best.max(d[i - 2][j - 2] + s.swap + if i == 2 { FIRST } else { 0.0 });
                }
                d[i][j] = best;
            }
        }
        d[n][m]
    }

    /// 'd' / 'e' for a word only common in German / English, else None.
    fn lean(&self, w: Option<&str>) -> Option<char> {
        let w = w?;
        if w.is_empty() || w == BOS {
            return None;
        }
        let t = fold(w);
        let (d, e) = (self.table.common_in('d', &t), self.table.common_in('e', &t));
        if d && !e {
            Some('d')
        } else if e && !d {
            Some('e')
        } else {
            None
        }
    }

    /// "de" or "en" for the sentence so far: the last three words count 1, 1/2, 1/4, the next
    /// word 1/2. German wins ties: it is the user's first language.
    fn sentence_lang(&self, prevs: &[&str], next: Option<&str>) -> &'static str {
        if self.sentence_lean(prevs, next) < 0.0 {
            "en"
        } else {
            "de"
        }
    }

    /// The count behind [`Typos::sentence_lang`]: above 0 German, below 0 English, 0 not known.
    fn sentence_lean(&self, prevs: &[&str], next: Option<&str>) -> f64 {
        let mut score = 0.0;
        let mut weight = 1.0;
        let sign = |l: Option<char>| match l {
            Some('d') => 1.0,
            Some('e') => -1.0,
            _ => 0.0,
        };
        for w in prevs[prevs.len().saturating_sub(3)..].iter().rev() {
            let l = self.lean(Some(w));
            let s = if l.is_some() {
                sign(l)
            } else if *w != BOS
                && self.table.common_in('d', &fold(w))
                && self.table.common_in('e', &fold(w))
            {
                // common in both tables: only one dictionary has it (see DICT_LEAN)
                let langs = self.lexicon.langs(w);
                match (langs.contains("de"), langs.contains("en")) {
                    (true, false) => DICT_LEAN,
                    (false, true) => -DICT_LEAN,
                    _ if self.lexicon.english_only.contains(&w.to_lowercase()) => -DICT_LEAN,
                    _ => 0.0,
                }
            } else {
                0.0
            };
            score += weight * s;
            weight /= 2.0;
        }
        score + 0.5 * sign(self.lean(next))
    }

    fn umlaut_variants(&self, t: &str) -> Vec<String> {
        let c = chars(t);
        let spots: Vec<usize> = c
            .iter()
            .enumerate()
            .filter(|(_, x)| matches!(x, 'a' | 'o' | 'u'))
            .map(|(i, _)| i)
            .take(4)
            .collect();
        let mut out = Vec::new();
        for mask in 1u32..(1 << spots.len()) {
            let mut w = c.clone();
            for (k, &i) in spots.iter().enumerate() {
                if mask >> k & 1 == 1 {
                    w[i] = umlaut_of(w[i]);
                }
            }
            out.push(w.into_iter().collect());
        }
        out
    }

    /// A form of folded `t` with ä/ö/ü for a/o/u that is at least 10x more common (konnen).
    fn umlaut_twin(&self, t: &str, z: f64) -> bool {
        self.umlaut_variants(t)
            .iter()
            .any(|w| self.table.zipf(w) >= z + 1.0)
    }

    /// The common German word that is folded `t` with ä/ö/ü for a/o/u (fur -> für).
    fn umlaut_form(&self, t: &str) -> Option<String> {
        let mut best: Option<String> = None;
        for w in self.umlaut_variants(t) {
            if self.table.common_in('d', &w)
                && best
                    .as_ref()
                    .is_none_or(|b| self.table.zipf(&w) > self.table.zipf(b))
            {
                best = Some(w);
            }
        }
        best
    }

    /// A typo web text makes so often that the frequency table counts it as common (nciht,
    /// teh: zipf 3.25), so `known` took it for a word: no dictionary has it, and swapping two
    /// neighbouring letters gives a dictionary word at least `WEB_TYPO_GAP` more common.
    /// Robin's Mac, 30.11.2026: "nciht" was never fixed. `t`: folded, `z`: its zipf.
    fn web_typo(&self, t: &str, z: f64) -> bool {
        if z < COMMON || !self.lexicon.forms(t).is_empty() || self.lexicon.target(t) {
            return false;
        }
        let c = chars(t);
        (1..c.len()).any(|i| {
            if c[i - 1] == c[i] {
                return false;
            }
            let mut s = c.clone();
            s.swap(i - 1, i);
            let s: String = s.into_iter().collect();
            !self.lexicon.forms(&s).is_empty() && self.table.zipf(&s) >= z + WEB_TYPO_GAP
        })
    }

    /// A form no dictionary has that is a much commoner dictionary word with one letter doubled:
    /// bischen, solte, kanst. The web writes some of them and German endings build others,
    /// so `known` took them for words. English verbs in German form stay (shipen is no "Shippen").
    /// The result: every such word, folded.
    fn double_letter(&self, t: &str, z: f64) -> Vec<String> {
        let c = chars(t);
        let n = c.len();
        if n < DOUBLE_MIN_LEN
            || !self.lexicon.forms(t).is_empty()
            || self.lexicon.target(t)
            || self.lexicon.personal_by_fold.contains_key(t)
        {
            return Vec::new();
        }
        let least = if self.english_form(t) {
            DOUBLE_SURE
        } else {
            DOUBLE_ZIPF
        };
        (0..n)
            // never three in a row: a stretched word (seeehr) is not one letter short of another
            .filter(|&i| (i == 0 || c[i - 1] != c[i]) && (i + 1 == n || c[i + 1] != c[i]))
            .map(|i| format!("{}{}", sub(&c, 0, i + 1), sub(&c, i, n)))
            .filter(|w| {
                let zw = self.table.zipf(w);
                zw >= least && zw >= z + DOUBLE_GAP && !self.lexicon.forms(w).is_empty()
            })
            .collect()
    }

    /// The word as meant when Shift was held one letter too long (LErnbar, UNterschrift) or hit
    /// on the second letter (lEute): the first letter's case kept, the rest lower case. None for
    /// anything else, and for abbreviations in the plural (VCs, IDs: one lower-case letter) and
    /// words the dictionaries spell that way (iPhone, eBay).
    fn shift_slip(&self, typed: &str) -> Option<String> {
        let c = chars(typed);
        if c.len() < 4 || !c.iter().all(|x| x.is_alphabetic()) {
            return None;
        }
        let tail_lower = c[2..].iter().all(|x| x.is_lowercase());
        let two_caps = c[0].is_uppercase() && c[1].is_uppercase();
        let second = c[0].is_lowercase() && c[1].is_uppercase();
        if !tail_lower
            || !(two_caps || second)
            || self.lexicon.spellings(typed).iter().any(|s| s == typed)
        {
            return None;
        }
        let rest: String = c[1..].iter().collect::<String>().to_lowercase();
        Some(format!("{}{rest}", c[0]))
    }

    /// A letter that slipped across the space between two typed words: the last letter of
    /// `prev` belongs to `word` ("wi rhaben") or the first of `word` to `prev` ("wannw ir"). Some
    /// with both words as meant when both are common and the pair much commoner than as typed;
    /// never when both typed words are words, for acronyms, or the user's own words. `fixed`:
    /// what the model makes of `word` alone, if anything: the pair must beat that too ("an dne"
    /// is "an den", not "and ne").
    pub fn boundary_slip(
        &self,
        prev: &str,
        word: &str,
        fixed: Option<&str>,
    ) -> Option<(String, String)> {
        if !self.rules.boundary {
            return None;
        }
        let plain = |w: &str| {
            w.chars().count() >= 2
                && w.chars().all(|c| c.is_alphabetic())
                && w.chars().filter(|c| c.is_uppercase()).count() < 2
                && !self.lexicon.personal.contains(w)
        };
        if !plain(prev) || !plain(word) || (self.is_word(prev) && self.is_word(word)) {
            return None;
        }
        // the word that gives the letter away must not be a word itself ("abou the")
        let gives = |w: &str| !(self.rules.boundary_giver && self.is_word(w));
        let z = |w: &str| self.table.zipf(&fold(w));
        let typed = z(prev) + z(fixed.unwrap_or(word)).max(z(word));
        let (p, w) = (chars(prev), chars(word));
        let options = [
            (sub(&p, 0, p.len() - 1), format!("{}{word}", p[p.len() - 1])),
            (format!("{prev}{}", w[0]), sub(&w, 1, w.len())),
        ];
        let givers = [prev, word];
        options.into_iter().zip(givers).find_map(|((a, b), g)| {
            (gives(g)
                && a.chars().count() >= 2
                && b.chars().count() >= 2
                && z(&a) >= BOUNDARY_ZIPF
                && z(&b) >= BOUNDARY_ZIPF
                && z(&a) + z(&b) > typed + BOUNDARY_GAIN)
                .then_some((a, b))
        })
    }

    /// `Rules::last_letter`: a non-word that ends in ä, ö or ü (hardly any German word does, so
    /// the last letter is missing) and is one letter short of a very common word, much commoner
    /// than it and than any other such word: fü -> für. For any ending the rule also took short
    /// forms and names the writer means (nich, seh, kla, Muc). A form the web writes often or
    /// German builds from parts is a word here on purpose ([`Typos::is_word`]), and so are the
    /// user's own words, in any case (kü, Kü).
    pub fn last_letter(&self, typed: &str) -> Option<String> {
        let c = chars(typed);
        if c.len() < 2
            || !c.iter().all(|x| x.is_alphabetic())
            || c[1..].iter().any(|x| x.is_uppercase())
            || !typed.to_lowercase().ends_with(['ä', 'ö', 'ü'])
            || self.is_word(typed)
            || self.lexicon.personal_by_fold.contains_key(&fold(typed))
            || self.lexicon.target(&fold(typed))
        {
            return None;
        }
        let t = fold(typed);
        let zt = self.table.zipf(&t);
        let mut found: Vec<(f64, String)> = LETTERS
            .chars()
            .map(|l| format!("{t}{l}"))
            .filter(|w| !self.lexicon.forms(w).is_empty())
            .map(|w| (self.table.zipf(&w), w))
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (z, w) = found.first()?;
        let next = found.get(1).map_or(0.0, |n| n.0);
        (*z >= LAST_LETTER_ZIPF && *z >= zt + LAST_LETTER_GAIN && *z >= next + LAST_LETTER_MARGIN)
            .then(|| {
                let spelled = self.lexicon.forms(w).first().map(|f| f.0.clone());
                as_typed(typed, &spelled.unwrap_or(w.clone()))
            })
    }

    /// A word the user typed often (the host counts) that is theirs: no dictionary has it, it
    /// is no common web word, and no common word is one slip away (so not a habitual typo like
    /// "cih"). Such words are never changed ([`Lexicon::set_personal`]). On Robin's typing (3+
    /// times): 818 right words kept, 24 typos kept, mostly names in lower case.
    pub fn own_word(&self, w: &str) -> bool {
        let t = fold(w);
        t.chars().count() >= 3
            && t.chars().all(|c| c.is_alphabetic())
            && !self.is_word(w)
            && self.table.zipf(&t) < COMMON
            && !one_slip(&t).iter().any(|c| {
                self.table.zipf(c) >= OWN_WORD_NEAR_ZIPF && !self.lexicon.forms(c).is_empty()
            })
    }

    /// A word the dictionaries know (in any case), or one German builds from common ones
    /// ([`Typos::known`]): no new word to learn and no typo.
    pub fn is_word(&self, w: &str) -> bool {
        !self.lexicon.spellings(w).is_empty() || self.known(w)
    }

    /// The most common words that go on from the letters typed so far, at most
    /// `max`: for a keyboard that offers words. `prev`: the word before it.
    /// Nothing for a single letter.
    pub fn completions(&self, typed: &str, prev: Option<&str>, max: usize) -> Vec<String> {
        let folded = fold(typed);
        if folded.chars().count() < 2 {
            return Vec::new();
        }
        let mut found: Vec<(f64, &str, &str)> = self
            .lexicon
            .starting_with(&folded)
            .filter(|(f, _)| *f != folded)
            .map(|(f, w)| {
                // The table takes some rare long words for very common ones
                // (Beinfreiheit); really common words are short.
                let long = f.chars().count() > 10;
                let z = self.table.zipf(f);
                (if long { z.min(4.75) } else { z }, f, w)
            })
            .filter(|(z, _, _)| *z >= COMMON)
            .collect();
        // On a tie the shorter word.
        found.sort_by(|a, b| {
            b.0.total_cmp(&a.0)
                .then(a.1.len().cmp(&b.1.len()))
                .then(a.1.cmp(b.1))
                // "morgen" and "Morgen": the capital only for a noun.
                .then_with(|| {
                    let (x, y) = (a.2.cmp(b.2), self.table.noun(a.1));
                    if y {
                        x
                    } else {
                        x.reverse()
                    }
                })
        });
        found.dedup_by(|b, a| a.1 == b.1);
        // What fits the word before, among the most common ones.
        found.truncate(60);
        let prev = prev.map(|p| if p == BOS { p.to_string() } else { fold(p) });
        found.sort_by_cached_key(|(z, f, _)| {
            // At most 30 times as likely: the pair table says yes to a rare
            // word by accident now and then ("guten Modernisierung").
            let alone = z - 9.0;
            let score = self.lm(f, *z, prev.as_deref()).min(alone + 1.5);
            (score * -1000.0) as i64
        });
        found
            .into_iter()
            .take(max)
            .map(|(_, _, w)| w.to_string())
            .collect()
    }

    /// How common a word is on the web (zipf; 0 = not in the table), for measurements.
    pub fn zipf(&self, w: &str) -> f64 {
        self.table.zipf(&fold(w))
    }

    /// An English word in a German form (tracken, shippen, gemerged, anpingen) that no dictionary
    /// lists: a word, so nothing to judge or learn. Off with `Rules::denglish`.
    pub fn english_word(&self, w: &str) -> bool {
        self.rules.denglish && self.lexicon.spellings(w).is_empty() && self.english_form(&fold(w))
    }

    /// Common, or a word German builds from common ones.
    fn known(&self, w: &str) -> bool {
        let t = fold(w);
        let z = self.table.zipf(&t);
        if self.umlaut_twin(&t, z) {
            return false; // konnen, uberlegt: web forms of umlaut words
        }
        if z >= COMMON {
            return true;
        }
        self.built_word(&t) || self.verb_stem(&t) || self.inflected(&t)
    }

    /// A German compound of two common words, or an English stem with a German ending.
    fn built_word(&self, w: &str) -> bool {
        let tb = &self.table;
        let c = chars(w);
        let n = c.len();
        if self.english_form(w) {
            return true;
        }
        for i in 3..n.saturating_sub(2) {
            let (a, b) = (sub(&c, 0, i), sub(&c, i, n));
            let (la, lb) = (i, n - i);
            if la.min(lb) < 4 && la.max(lb) < 5 {
                continue;
            }
            if tb.common_in('d', &b)
                && (tb.common_in('d', &a)
                    || (a.ends_with('s') && tb.common_in('d', &sub(&c, 0, i - 1))))
            {
                return true;
            }
        }
        false
    }

    /// An English stem with a German ending (track-en, ge-track-t), with the 3.12.2026 forms when
    /// `Rules::denglish` is on ([`Typos::english_verb`]).
    fn english_form(&self, w: &str) -> bool {
        let tb = &self.table;
        let c = chars(w);
        let n = c.len();
        for suf in DENGLISH_ENDINGS {
            if w.ends_with(suf)
                && n - suf.chars().count() >= 3
                && tb.common_in('e', strip_end(w, suf))
            {
                return true;
            }
        }
        if w.starts_with("ge") {
            let rest = sub(&c, 2, n);
            if tb.common_in('e', &rest)
                || (w.ends_with('t') && n >= 3 && tb.common_in('e', &sub(&c, 2, n - 1)))
            {
                return true;
            }
        }
        self.rules.denglish && self.english_verb(w)
    }

    /// A word the model builds from parts (and the web doesn't write), one slip from a dictionary word at
    /// least `NEAR_COMMON_ZIPF` common and `NEAR_COMMON_GAP` commoner than it: a typo of that
    /// word (erwratet, ncihts, machem), not a word. English verbs in German form stay words
    /// (mergen is not morgen).
    fn near_common(&self, t: &str, zt: f64, slips: &HashSet<String>) -> bool {
        // only forms the web doesn't write (zipf 0): habs, aufm, nen are colloquial words, setz and
        // erstell imperatives, wenns and sobalds a word with its "es"
        if zt > 0.0
            || !self.lexicon.forms(t).is_empty()
            || self.lexicon.target(t)
            || self.english_form(t)
            || self.verb_stem(t)
            || t.strip_suffix('s')
                .is_some_and(|r| self.table.common_in('d', r))
        {
            return false;
        }
        slips.iter().any(|c| {
            let zc = self.table.zipf(c);
            zc >= NEAR_COMMON_ZIPF
                && zc >= zt + NEAR_COMMON_GAP
                && !self.lexicon.forms(c).is_empty()
        })
    }

    /// An English verb in a German form, where its spelling changes: shipp-en, merg-en (merge),
    /// ge-merg-ed, tagg-e, dropp-t, spawn-e, and the same after a separable prefix (an-ping-en).
    fn english_verb(&self, w: &str) -> bool {
        let tb = &self.table;
        let stem_ok = |s: &str| -> bool {
            let c = chars(s);
            let n = c.len();
            if n < 3 || tb.common_in('d', s) {
                return false;
            }
            tb.common_in('e', s)
                || tb.common_in('e', &format!("{s}e"))
                || (n >= 4
                    && c[n - 1] == c[n - 2]
                    && !"aeiou".contains(c[n - 1])
                    && tb.common_in('e', &sub(&c, 0, n - 1)))
        };
        let form = |w: &str| -> bool {
            for end in ["en", "e", "st", "t", "et", "te", "ten"] {
                if let Some(s) = w.strip_suffix(end) {
                    if stem_ok(s) {
                        return true;
                    }
                }
            }
            if let Some(r) = w.strip_prefix("ge") {
                for end in ["t", "ed", "d"] {
                    if let Some(s) = r.strip_suffix(end) {
                        if stem_ok(s) {
                            return true;
                        }
                    }
                }
            }
            false
        };
        let c = chars(w);
        if tb.common_in('d', w) || c.windows(3).any(|x| x[0] == x[1] && x[1] == x[2]) {
            return false; // bittte is bitte, not bit-t-te
        }
        if form(w) {
            return true;
        }
        SEPARABLE.iter().any(|p| {
            w.strip_prefix(p)
                .is_some_and(|r| r.chars().count() >= 5 && form(r))
        })
    }

    /// A German verb form without its ending: rechne(n), sammle (sammeln), informier(en/t), machs.
    fn verb_stem(&self, t: &str) -> bool {
        let tb = &self.table;
        let stems = [
            Some(t.to_string()),
            t.strip_suffix('s').map(|s| s.to_string()),
        ];
        for stem in stems.into_iter().flatten() {
            let c = chars(&stem);
            if c.len() < 3 {
                continue;
            }
            if stem.ends_with('e') && tb.common_in('d', &format!("{stem}n")) {
                return true;
            }
            if (stem.ends_with("le") || stem.ends_with("re"))
                && tb.common_in(
                    'd',
                    &format!("{}e{}n", sub(&c, 0, c.len() - 2), c[c.len() - 2]),
                )
            {
                return true;
            }
            if tb.common_in('d', &format!("{stem}en")) && tb.common_in('d', &format!("{stem}t")) {
                return true;
            }
        }
        false
    }

    /// A German word built from a common one by inflection or a prefix (fokussier-st, un-qualifiziert).
    fn inflected(&self, t: &str) -> bool {
        let tb = &self.table;
        let common = |w: &str| {
            w.chars().count() >= 4
                && (tb.common_in('d', w)
                    || tb.common_in('d', &format!("{w}en"))
                    || tb.common_in('d', &format!("{w}n"))
                    || (tb.zipf(w) >= 2.5 && !tb.common_in('e', w)))
        };
        let tn = t.chars().count();
        let mut stems = vec![t.to_string()];
        for pre in GERMAN_PREFIXES {
            if t.starts_with(pre) && tn - pre.chars().count() >= 4 {
                let rest = &t[pre.len()..];
                stems.push(if rest.starts_with("zu") && rest.chars().count() >= 6 {
                    rest[2..].to_string()
                } else {
                    rest.to_string()
                });
                stems.push(rest.to_string());
            }
        }
        for w in &stems {
            if w != t && common(w) {
                return true;
            }
            for end in GERMAN_ENDINGS {
                if !w.ends_with(end) {
                    continue;
                }
                let stem = strip_end(w, end);
                // German never ends a stem in t with -t/-te/-ten: arbeit-et, not arbeitt
                // (Robin, 26.11.2026: "Justt" counted as just + t and was left)
                if stem.ends_with('t') && end.starts_with('t') {
                    continue;
                }
                if common(stem) {
                    return true;
                }
            }
        }
        false
    }

    /// The German compound one slip from folded `t` (bchhaltungs|thema), or None when none or two compete.
    /// Two words the table knows, with a linking s if any (gas|turbinen, arbeit|s|zeit): a
    /// compound part that is a compound itself, not a typo.
    fn two_words(&self, w: &str) -> bool {
        let tb = &self.table;
        let c = chars(w);
        let n = c.len();
        let word = |x: &str, short: bool| {
            let x = if x.chars().count() >= 5 {
                x.strip_suffix('s').filter(|y| tb.candidate(y)).unwrap_or(x)
            } else {
                x
            };
            if short {
                tb.common_in('d', x) || tb.common_in('e', x)
            } else {
                tb.candidate(x)
            }
        };
        (3..n.saturating_sub(2)).any(|i| {
            let (a, b) = (sub(&c, 0, i), sub(&c, i, n));
            // a 3-letter part only when both are common words (gas|turbinen, not bch|haltungs)
            let short = i < 4 || n - i < 4;
            word(&a, short) && word(&b, short)
        })
    }

    fn compound_fix(&self, t: &str, name: bool) -> Option<String> {
        let tb = &self.table;
        let common = |w: &str, left: bool| {
            let n = w.chars().count();
            n >= 4
                && (tb.common_in('d', w)
                    || (left && w.ends_with('s') && n >= 5 && tb.common_in('d', strip_end(w, "s"))))
        };
        let c = chars(t);
        let n = c.len();
        let mut found: Vec<(String, f64)> = Vec::new();
        for i in 4..n.saturating_sub(3) {
            let (a, b) = (sub(&c, 0, i), sub(&c, i, n));
            for (fixed, typed_part, left) in [(&b, &a, true), (&a, &b, false)] {
                if !common(fixed, !left)
                    || tb.candidate(typed_part)
                    || (COMPOUND_PART_CHECK && self.two_words(typed_part))
                {
                    continue;
                }
                for cand in one_slip(typed_part) {
                    if cand.chars().count() >= 4
                        && common(&cand, left)
                        // the table is a Bloom filter: among the hundreds of variants of a long
                        // part, one false "common" is likely (urbinenantriebe -> uabinenantriebe).
                        // Its frequency is a second, independent lookup; a real word has one.
                        && (tb.zipf(&cand) > 0.0
                            || (left && tb.zipf(cand.strip_suffix('s').unwrap_or(&cand)) > 0.0))
                    {
                        let w = if left {
                            format!("{cand}{b}")
                        } else {
                            format!("{a}{cand}")
                        };
                        let z = if tb.common_in('d', &cand) {
                            tb.zipf(&cand)
                        } else {
                            tb.zipf(cand.strip_suffix('s').unwrap_or(&cand))
                        };
                        let s = self.channel(typed_part, &cand, name) + z;
                        match found.iter_mut().find(|(k, _)| *k == w) {
                            Some(e) => e.1 = e.1.max(s),
                            None => found.push((w, s.max(-99.0))),
                        }
                    }
                }
            }
        }
        if found.is_empty() {
            return None;
        }
        // stable, like Python's sorted(): ties keep the order found
        found.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap_or(std::cmp::Ordering::Equal));
        if found.len() > 1 && found[0].1 - found[1].1 < self.s.runner_up {
            return None;
        }
        Some(found.swap_remove(0).0)
    }

    /// An inflected German adjective before a noun: klein-es, neu-er, sinnvoll-en.
    fn adjective(&self, w: &str) -> bool {
        let tb = &self.table;
        let a = fold(w);
        if self.lean(Some(&a)) != Some('d') || tb.noun(&a) || self.infinitive(&a) {
            return false;
        }
        if a.ends_with("te") || a.ends_with("ten") {
            if let Some(i) = a.rfind("te") {
                if self.infinitive(&format!("{}en", &a[..i])) {
                    return false;
                }
            }
        }
        for end in ["em", "en", "er", "es", "e"] {
            if a.ends_with(end) {
                let stem = strip_end(&a, end);
                return stem.chars().count() >= 3
                    && tb.common_in('d', stem)
                    && !tb.noun(stem)
                    && !tb.common_in('d', &format!("{stem}t"))
                    && !tb.common_in('d', &format!("{stem}et"));
            }
        }
        false
    }

    /// A German infinitive whose stem conjugates (auswählen: auswählt); not "ersten".
    fn infinitive(&self, t: &str) -> bool {
        let tb = &self.table;
        if !tb.common_in('d', t) {
            return false;
        }
        for (end, stem_end) in [("ern", "ert"), ("eln", "elt"), ("en", "t")] {
            if t.ends_with(end) && tb.common_in('d', &format!("{}{stem_end}", strip_end(t, end))) {
                return true;
            }
        }
        false
    }
}

/// How often each letter occurs (a-z, ä ö ü ß; anything else shares one slot).
fn letter_bag(w: &str) -> [i16; 31] {
    let mut b = [0i16; 31];
    for c in w.chars() {
        b[slot(c)] += 1;
    }
    b
}

fn slot(c: char) -> usize {
    match c {
        'a'..='z' => c as usize - 'a' as usize,
        'ä' => 26,
        'ö' => 27,
        'ü' => 28,
        'ß' => 29,
        _ => 30,
    }
}

/// A lower bound on the slips between two words: the letters one has more of than the other.
fn bag_distance(bag: &[i16; 31], w: &str) -> i16 {
    let mut d = *bag;
    for c in w.chars() {
        d[slot(c)] -= 1;
    }
    let (more, fewer) = d.iter().fold(
        (0, 0),
        |(m, f), &x| if x > 0 { (m + x, f) } else { (m, f - x) },
    );
    more.max(fewer)
}

fn slip_set_sorted(s: &HashSet<String>) -> Vec<String> {
    let mut v: Vec<String> = s.iter().cloned().collect();
    v.sort();
    v
}

/// Python's max() over (score, word): the higher score, on a tie the larger word.
fn best_of(scored: &[(f64, String)]) -> (f64, String) {
    let mut best = &scored[0];
    for x in &scored[1..] {
        if x.0 > best.0 || (x.0 == best.0 && x.1 > best.1) {
            best = x;
        }
    }
    (best.0, best.1.clone())
}
