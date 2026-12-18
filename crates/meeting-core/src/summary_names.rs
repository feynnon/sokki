//! A speaker named again after the summary was written: the summary follows.
//!
//! Robin, 3 Dec 2026: a speaker was taken for colleague A; he named the
//! speaker B, and the transcript said B but the summary still said A.
//! Renaming changes the transcript, the participants and the task owners
//! (`**A**:`) at once ([`crate::note::rename_speaker_in_markdown`]); this
//! module brings the summary's prose along, in three steps:
//!
//! 1. **Replace** ([`Plan::Replace`]): A is only this speaker. A stands in
//!    the summary for no one else: no other speaker shares a name with A,
//!    nobody says A's name in the transcript, and A isn't merged into
//!    someone who spoke already. Then every A becomes B, word by word
//!    ("Annas" → "Bernds", "Anna's" → "Bernd's").
//! 2. **Model pass** ([`Plan::Model`]): otherwise the summary model reads the
//!    summary, the mapping and the speaker's lines and names the right
//!    person. Its answer may change names and a few small words only
//!    ([`check_answer`]); anything else is refused.
//! 3. **Regenerate**: a refused answer makes a new summary from the
//!    (renamed) transcript, but only when the person hasn't edited the
//!    summary ([`fingerprint`]). Edited, or no model: step 1 regardless,
//!    since the person said who the speaker is.
//!
//! Only the summary part of the note changes (headings, prose, decisions,
//! tasks; [`crate::fix_word::line_parts`]): never the title, the person's
//! own notes or the transcript.

use crate::fix_word::{line_parts, Part};
use crate::{MeetingSummary, Transcript};

/// One speaker named again in one meeting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rename {
    pub from: String,
    pub to: String,
    /// `to` spoke in the meeting already: two speakers became one.
    pub merge: bool,
}

/// What to do with the summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// The summary doesn't name `from`.
    Nothing,
    /// Replace every `from` by `to`.
    Replace,
    /// Ask the model; the reason, for the log.
    Model(&'static str),
    /// Two speakers became one and the name is clear: replace, then let the
    /// model write a name that now stands twice once ("Bernd und Bernd
    /// prüfen" → "Bernd prüft").
    Tidy,
}

/// How the summary was brought along, for the log and the research note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Nothing,
    Replaced,
    ModelPass,
    Regenerated,
    /// The model failed or was refused, and the summary was edited by hand
    /// (or a new one failed): replaced word by word.
    ReplacedAfterModel,
}

impl How {
    pub fn as_str(self) -> &'static str {
        match self {
            How::Nothing => "nothing",
            How::Replaced => "replaced",
            How::ModelPass => "model pass",
            How::Regenerated => "regenerated",
            How::ReplacedAfterModel => "replaced after model",
        }
    }
}

/// The new summary.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// The summary's lines, as many as before.
    Lines(String),
    /// A new summary for the summary sections.
    Sections(MeetingSummary),
}

/// [`update`]'s result.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub how: How,
    /// The summary text the change was made from ([`summary_text`]). The
    /// caller applies the change only when the note still has it.
    pub based_on: String,
    pub change: Option<Change>,
    /// Why the model's answer was refused or failed, for the log.
    pub model_error: Option<String>,
}

// ------------------------------------------------------------ the summary

/// Indices (in `md.split_inclusive('\n')`) of the summary's lines.
fn summary_indices(md: &str) -> Vec<usize> {
    line_parts(md)
        .into_iter()
        .enumerate()
        .filter(|(_, p)| *p == Some(Part::Summary))
        .map(|(i, _)| i)
        .collect()
}

/// The note's summary part, line by line (headings, prose, decisions,
/// tasks), without line ends.
pub fn summary_text(md: &str) -> String {
    let lines: Vec<&str> = md.split_inclusive('\n').collect();
    summary_indices(md)
        .into_iter()
        .map(|i| lines[i].trim_end_matches(['\n', '\r']))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `md` with its summary lines set to `text`'s lines. `None` when the
/// number of lines differs.
pub fn set_summary_text(md: &str, text: &str) -> Option<String> {
    let idx = summary_indices(md);
    let new: Vec<&str> = text.split('\n').collect();
    if new.len() != idx.len() {
        return None;
    }
    let mut out = String::with_capacity(md.len() + 64);
    let mut k = 0;
    for (i, line) in md.split_inclusive('\n').enumerate() {
        if idx.get(k) == Some(&i) {
            let bare = line.trim_end_matches(['\n', '\r']);
            out.push_str(new[k]);
            out.push_str(&line[bare.len()..]);
            k += 1;
        } else {
            out.push_str(line);
        }
    }
    Some(out)
}

/// A short mark of the summary as Sokki wrote it (FNV-1a over its text,
/// blank lines and trailing spaces ignored). Kept next to the meeting's
/// audio; a note whose summary no longer has the mark was edited by hand.
pub fn fingerprint(md: &str) -> String {
    let text = summary_text(md);
    let mut h: u64 = 0xcbf29ce484222325;
    for line in text.lines().map(str::trim_end).filter(|l| !l.is_empty()) {
        for b in line.bytes().chain(std::iter::once(b'\n')) {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    format!("{h:016x}")
}

/// The summary's sections (summary, decisions, tasks) replaced by
/// `summary`'s, where the first of them stood; everything else stays.
/// `None` when the note has none of these sections.
pub fn replace_summary_sections(md: &str, summary: &MeetingSummary) -> Option<String> {
    let (rendered, labels) = crate::note::render_summary_like(md, summary)?;
    splice_sections(md, &rendered, &labels)
}

/// `md` with the summary sections it had in `previous` (an earlier state of
/// the same note); everything else stays as it is in `md`. For "Vorherige
/// zurück". `None` when either has none.
pub fn restore_summary_sections(md: &str, previous: &str) -> Option<String> {
    let (_, labels) = crate::note::render_summary_like(md, &MeetingSummary::default())?;
    let old: String = previous
        .split_inclusive('\n')
        .zip(section_lines(previous, &labels))
        .filter_map(|(line, ours)| ours.then_some(line))
        .collect();
    if old.is_empty() {
        return None;
    }
    splice_sections(md, &old, &labels)
}

/// For each line of `md.split_inclusive('\n')`: whether it belongs to one of
/// the summary sections called `labels`.
fn section_lines(md: &str, labels: &[&str]) -> Vec<bool> {
    let parts = line_parts(md);
    let is_ours = |l: &str| {
        let h = l.trim_end();
        labels.iter().any(|x| h == format!("## {x}"))
    };
    let mut inside = false;
    md.split_inclusive('\n')
        .enumerate()
        .map(|(i, line)| {
            let summary_line = parts[i] == Some(Part::Summary);
            if summary_line && line.starts_with("## ") {
                inside = is_ours(line);
            } else if (!summary_line && parts[i].is_some())
                || (!summary_line && line.starts_with("## "))
            {
                // The transcript or the person's own notes: ours end here.
                inside = false;
            }
            inside
        })
        .collect()
}

/// `md` with `rendered` where its summary sections stood.
fn splice_sections(md: &str, rendered: &str, labels: &[&str]) -> Option<String> {
    let mut out = String::with_capacity(md.len() + rendered.len());
    let mut placed = false;
    for (line, ours) in md.split_inclusive('\n').zip(section_lines(md, labels)) {
        if !ours {
            out.push_str(line);
        } else if !placed {
            placed = true;
            out.push_str(rendered);
        }
    }
    placed.then_some(out)
}

// ----------------------------------------------------------------- names

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
}

/// German genitive of a name: "Annas", "Klaus'".
fn genitive(name: &str) -> String {
    if name.ends_with(['s', 'ß', 'x', 'z', 'S', 'X', 'Z']) {
        format!("{name}'")
    } else {
        format!("{name}s")
    }
}

/// What to replace by what: the whole name, and for full names the first
/// and the last name alone ("Anna Berg" → "Bernd Kurz": "Anna" → "Bernd",
/// "Berg" → "Kurz"). A one-word `to` takes the place of every form.
pub fn name_forms(from: &str, to: &str) -> Vec<(String, String)> {
    let f: Vec<&str> = from.split_whitespace().collect();
    let t: Vec<&str> = to.split_whitespace().collect();
    let mut out = vec![(f.join(" "), t.join(" "))];
    if f.len() >= 2 {
        let first_to = if t.len() >= 2 {
            t[0].to_string()
        } else {
            t.join(" ")
        };
        out.push((f[0].to_string(), first_to));
        if t.len() >= 2 {
            out.push((f[f.len() - 1].to_string(), t[t.len() - 1].to_string()));
        }
    }
    out.retain(|(a, b)| a.chars().count() >= 2 && a != b);
    out.sort_by_key(|f| std::cmp::Reverse(f.0.len()));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

/// Each place a form of `from` stands as a whole word in `text` (or with a
/// German genitive "s"): (start, end, replacement).
fn name_matches(text: &str, forms: &[(String, String)]) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    let mut prev: Option<char> = None;
    while i < text.len() {
        let c = text[i..].chars().next().expect("in bounds");
        if prev.is_none_or(|p| !is_word_char(p)) {
            for (from, to) in forms {
                if !text[i..].starts_with(from.as_str()) {
                    continue;
                }
                let end = i + from.len();
                let mut rest = text[end..].chars();
                let after = rest.next();
                if after.is_none_or(|a| !is_word_char(a)) {
                    out.push((i, end, to.clone()));
                } else if after == Some('s') && rest.next().is_none_or(|a| !is_word_char(a)) {
                    out.push((i, end + 1, genitive(to)));
                } else {
                    continue;
                }
                break;
            }
        }
        if let Some(&(_, end, _)) = out.last().filter(|m| m.0 == i) {
            prev = text[..end].chars().next_back();
            i = end;
            continue;
        }
        prev = Some(c);
        i += c.len_utf8();
    }
    out
}

/// `text` with every whole-word form of `from` replaced by `to`'s
/// ([`name_forms`]), genitives included. Names inside other words stay
/// ("Annabelle", "Bernhardt").
pub fn replace_names(text: &str, from: &str, to: &str) -> String {
    let forms = name_forms(from, to);
    let mut out = String::with_capacity(text.len() + 16);
    let mut last = 0;
    for (a, b, t) in name_matches(text, &forms) {
        out.push_str(&text[last..a]);
        out.push_str(&t);
        last = b;
    }
    out.push_str(&text[last..]);
    out
}

/// Whether a form of `name` (whole, first or last name) stands in `text`.
fn names_in(text: &str, name: &str) -> bool {
    let forms: Vec<(String, String)> = name_forms(name, "\u{1}")
        .into_iter()
        .chain(std::iter::once((name.to_string(), String::new())))
        .collect();
    !name_matches(text, &forms).is_empty()
}

fn words(name: &str) -> Vec<String> {
    name.split_whitespace().map(|w| w.to_lowercase()).collect()
}

/// Whether `name` is a speaker placeholder ("Speaker 2", "Sprecher 3").
fn placeholder(name: &str) -> bool {
    let mut w = name.split_whitespace();
    matches!(
        (w.next(), w.next(), w.next()),
        (Some("Speaker" | "Sprecher" | "Sprecherin"), Some(n), None) if n.parse::<u32>().is_ok()
    )
}

/// What to do with `summary` (as [`summary_text`] gives it) after
/// `rename`, from the note's transcript (already renamed).
pub fn plan(rename: &Rename, summary: &str, transcript: &Transcript) -> Plan {
    // Placeholders are replaced with the transcript, word by word.
    if placeholder(&rename.from) || rename.from.trim() == rename.to.trim() {
        return Plan::Nothing;
    }
    if !names_in(summary, &rename.from) {
        return Plan::Nothing;
    }
    let from_words = words(&rename.from);
    let shares = transcript
        .speakers()
        .iter()
        .filter(|s| s.as_str() != rename.to && s.as_str() != rename.from)
        .any(|s| words(s).iter().any(|w| from_words.contains(w)));
    if shares {
        return Plan::Model("another speaker shares the name");
    }
    if transcript
        .segments
        .iter()
        .any(|s| names_in(&s.text, &rename.from))
    {
        return Plan::Model("the name is said in the meeting");
    }
    if rename.merge {
        return Plan::Tidy;
    }
    Plan::Replace
}

/// Whether a line of `text` names `name` twice or more.
fn doubled(text: &str, name: &str) -> bool {
    let forms = name_forms(name, "\u{1}");
    text.lines().any(|l| name_matches(l, &forms).len() >= 2)
}

/// The model's system prompt and message for writing a name that a merge
/// left twice in a line once.
pub fn tidy_prompt(name: &str, summary: &str) -> (String, String) {
    let system = "You tidy meeting notes. Two speakers turned out to be one person, so a \
line can now name that person twice for one thing (\"Bernd und Bernd prüfen die Kosten\"). \
There, write the name once and fix only the grammar of that phrase (\"Bernd prüft die \
Kosten\"). Change nothing else: same number of lines, same order, same language, same \
Markdown, same headings, same <!-- --> comments, same wording, no other names. Reply with \
the notes only."
        .to_string();
    let user = format!(
        "The person: {}\n\nThe notes ({} lines):\n<notes>\n{summary}\n</notes>",
        name.trim(),
        summary.split('\n').count()
    );
    (system, user)
}

/// Asks the model for `old` changed as `check` allows, a second time when
/// the first answer is refused (told why). The new text, or why not.
fn ask_checked(
    ask: &mut impl FnMut(&str, &str) -> anyhow::Result<String>,
    system: &str,
    user: &str,
    old: &str,
    check: &Rename,
    errors: &mut Vec<String>,
) -> Option<String> {
    let mut user = user.to_string();
    for _ in 0..2 {
        match ask(system, &user) {
            Ok(answer) => match check_answer(old, &answer, check) {
                Ok(text) => return Some(text),
                Err(e) => {
                    user.push_str(&format!(
                        "\n\nYour last answer was refused ({e}). Change only what the task \
asks for."
                    ));
                    errors.push(format!("answer refused: {e}"));
                }
            },
            Err(e) => {
                errors.push(format!("model failed: {e:#}"));
                return None;
            }
        }
    }
    None
}

// -------------------------------------------------------------- the model

/// Lines of the transcript for the model: some of what the speaker said,
/// and every line that says `from`'s name.
fn context_lines(rename: &Rename, transcript: &Transcript) -> (Vec<String>, Vec<String>) {
    let line = |s: &crate::Segment| {
        let text: String = s.text.chars().take(300).collect();
        let t = s.start_s as u64;
        format!("[{:02}:{:02}] {}: {}", t / 60, t % 60, s.speaker, text)
    };
    let mut said: Vec<&crate::Segment> = transcript
        .segments
        .iter()
        .filter(|s| s.speaker == rename.to)
        .collect();
    // The longest say the most; shown in the order they were said.
    said.sort_by_key(|s| std::cmp::Reverse(s.text.len()));
    said.truncate(12);
    said.sort_by(|a, b| a.start_s.total_cmp(&b.start_s));
    let mentions = transcript
        .segments
        .iter()
        .filter(|s| names_in(&s.text, &rename.from))
        .take(12)
        .map(line)
        .collect();
    (said.into_iter().map(line).collect(), mentions)
}

/// The model's system prompt and message for `rename` over `summary`.
pub fn prompt(rename: &Rename, summary: &str, transcript: &Transcript) -> (String, String) {
    let system = "You correct names in meeting notes. A speaker was identified wrongly. \
Edit only names: where the notes mean this speaker, write the new name. Where the old name \
means someone else (a person the meeting talks about), keep it. Never bring in any other \
person: every other name stays exactly where it is. If the new person now appears twice for \
the same thing (\"Tom und Bernd prüfen\" with Tom now Bernd), write it once and fix only \
the grammar of that phrase (\"Bernd prüft\"). Keep every line: same number of lines, same \
order, same language, same Markdown, same headings, same <!-- --> comments, same wording \
otherwise. Reply with the notes only."
        .to_string();
    let (said, mentions) = context_lines(rename, transcript);
    let others: Vec<String> = transcript
        .speakers()
        .into_iter()
        .filter(|s| *s != rename.to)
        .collect();
    let mut user = format!(
        "Old name: {}\nNew name: {}\n",
        rename.from.trim(),
        rename.to.trim()
    );
    if rename.merge {
        user.push_str(&format!(
            "{} also spoke in this meeting already: both speakers are one person.\n",
            rename.to.trim()
        ));
    }
    if !others.is_empty() {
        user.push_str(&format!("Other speakers: {}\n", others.join(", ")));
    }
    if !said.is_empty() {
        user.push_str(&format!(
            "\nSome of what {} said:\n{}\n",
            rename.to.trim(),
            said.join("\n")
        ));
    }
    if !mentions.is_empty() {
        user.push_str(&format!(
            "\nLines that say the old name:\n{}\n",
            mentions.join("\n")
        ));
    }
    user.push_str(&format!(
        "\nThe notes ({} lines):\n<notes>\n{summary}\n</notes>",
        summary.split('\n').count()
    ));
    (system, user)
}

/// Small words a name change may bring along: "und", pronouns, a verb
/// that agrees ("A und B haben" → "B hat", "Anna … ihre" → "Bernd … seine").
const GRAMMAR: &[&str] = &[
    "und",
    "sowie",
    "mit",
    "hat",
    "haben",
    "ist",
    "sind",
    "war",
    "waren",
    "wird",
    "werden",
    "will",
    "wollen",
    "soll",
    "sollen",
    "kann",
    "können",
    "er",
    "sie",
    "ihr",
    "ihre",
    "ihren",
    "ihrem",
    "ihrer",
    "ihres",
    "sein",
    "seine",
    "seinen",
    "seinem",
    "seiner",
    "seines",
    "ihm",
    "ihn",
    "beide",
    "beiden",
    "gemeinsam",
    "and",
    "with",
    "has",
    "have",
    "is",
    "are",
    "was",
    "were",
    "he",
    "she",
    "they",
    "him",
    "her",
    "them",
    "his",
    "hers",
    "their",
    "both",
    "together",
    "s",
];

fn tokens(line: &str) -> Vec<String> {
    line.split(|c: char| !is_word_char(c))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// The markup a line starts with ("- [ ] **", "## ", "- ").
fn markup(line: &str) -> &str {
    let end = line.find(|c: char| is_word_char(c)).unwrap_or(line.len());
    &line[..end]
}

fn comments(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(a) = rest.find("<!--") {
        let Some(b) = rest[a..].find("-->") else {
            break;
        };
        out.push(&rest[a..a + b + 3]);
        rest = &rest[a + b + 3..];
    }
    out
}

/// Two forms of one word: "prüfen" and "prüft", "agree" and "agrees".
fn same_stem(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let common = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let shorter = a.chars().count().min(b.chars().count());
    common >= 4 && common + 2 >= shorter
}

/// The model's answer, when it only changed names (and the few small words
/// a name change brings along, [`GRAMMAR`]): the new summary text. Else
/// why it was refused.
pub fn check_answer(old: &str, answer: &str, rename: &Rename) -> Result<String, String> {
    let mut answer = answer.trim_matches('\n').trim_end();
    if let Some(inner) = answer
        .trim()
        .strip_prefix("<notes>")
        .and_then(|a| a.strip_suffix("</notes>"))
    {
        answer = inner.trim_matches('\n');
    }
    let old_lines: Vec<&str> = old.split('\n').collect();
    // Blank lines at the ends of the summary: the model may drop them.
    let lead = old_lines.iter().take_while(|l| l.trim().is_empty()).count();
    let trail = old_lines[lead..]
        .iter()
        .rev()
        .take_while(|l| l.trim().is_empty())
        .count();
    let core = &old_lines[lead..old_lines.len() - trail];
    let new_lines: Vec<&str> = answer.split('\n').collect();
    if new_lines.len() != core.len() {
        return Err(format!(
            "{} lines instead of {}",
            new_lines.len(),
            core.len()
        ));
    }
    let name_words = |n: &str| -> Vec<String> {
        n.split_whitespace()
            .flat_map(|w| [w.to_string(), format!("{w}s")])
            .collect()
    };
    let mut may_add: Vec<String> = name_words(&rename.to);
    may_add.extend(GRAMMAR.iter().map(|w| w.to_string()));
    let mut may_drop = may_add.clone();
    may_drop.extend(name_words(&rename.from));
    let low = |v: &[String]| v.iter().map(|w| w.to_lowercase()).collect::<Vec<_>>();
    let (may_add, may_drop) = (low(&may_add), low(&may_drop));
    for (i, (o, n)) in core.iter().zip(&new_lines).enumerate() {
        let n = n.trim_end();
        if o.trim_end() == n {
            continue;
        }
        if o.starts_with('#') || n.starts_with('#') {
            return Err(format!("line {}: a heading changed", i + 1));
        }
        if markup(o) != markup(n) || comments(o) != comments(n) {
            return Err(format!("line {}: the Markdown changed", i + 1));
        }
        let (ot, nt) = (tokens(o), tokens(n));
        let mut left: Vec<String> = ot.clone();
        let mut added = Vec::new();
        for w in &nt {
            match left.iter().position(|x| x == w) {
                Some(p) => {
                    left.remove(p);
                }
                None => added.push(w.clone()),
            }
        }
        // A verb that now agrees with one person ("prüfen" → "prüft"):
        // an added word and a dropped one with the same stem pair up.
        let mut unpaired_drop = left.clone();
        let mut unpaired_add = Vec::new();
        for w in &added {
            if may_add.contains(&w.to_lowercase()) {
                continue;
            }
            match unpaired_drop.iter().position(|d| same_stem(d, w)) {
                Some(p) => {
                    unpaired_drop.remove(p);
                }
                None => unpaired_add.push(w.clone()),
            }
        }
        if let Some(w) = unpaired_add.first() {
            return Err(format!("line {}: new word \"{w}\"", i + 1));
        }
        if let Some(w) = unpaired_drop
            .iter()
            .find(|w| !may_drop.contains(&w.to_lowercase()))
        {
            return Err(format!("line {}: dropped word \"{w}\"", i + 1));
        }
        if added.len() + left.len() > (ot.len() / 3).max(6) {
            return Err(format!("line {}: too much rewritten", i + 1));
        }
    }
    let mut out: Vec<&str> = old_lines[..lead].to_vec();
    out.extend(new_lines.iter().map(|l| l.trim_end()));
    out.extend(&old_lines[old_lines.len() - trail..]);
    Ok(out.join("\n"))
}

// ------------------------------------------------------------- the steps

/// Brings the summary of note `md` (already renamed by
/// [`crate::note::rename_speaker_in_markdown`]) along with `rename`.
/// `ask(system, user)` asks the summary model; `regenerate` makes a new
/// summary from the transcript. `hand_edited`: the summary isn't as Sokki
/// wrote it, so it is never regenerated.
pub fn update(
    md: &str,
    rename: &Rename,
    hand_edited: bool,
    mut ask: impl FnMut(&str, &str) -> anyhow::Result<String>,
    regenerate: impl FnOnce(&Transcript) -> anyhow::Result<MeetingSummary>,
) -> Outcome {
    let summary = summary_text(md);
    let transcript = crate::note::transcript_from_note(md);
    let replaced = || Change::Lines(replace_names(&summary, &rename.from, &rename.to));
    let outcome = |how, change, model_error| Outcome {
        how,
        based_on: summary.clone(),
        change,
        model_error,
    };
    let mut errors: Vec<String> = Vec::new();
    let joined = |errors: &[String]| (!errors.is_empty()).then(|| errors.join("; "));
    match plan(rename, &summary, &transcript) {
        Plan::Nothing => outcome(How::Nothing, None, None),
        Plan::Replace => outcome(How::Replaced, Some(replaced()), None),
        Plan::Tidy => {
            let pre = replace_names(&summary, &rename.from, &rename.to);
            if !doubled(&pre, &rename.to) {
                return outcome(How::Replaced, Some(Change::Lines(pre)), None);
            }
            let (system, user) = tidy_prompt(&rename.to, &pre);
            let same = Rename {
                from: rename.to.clone(),
                to: rename.to.clone(),
                merge: true,
            };
            if let Some(text) = ask_checked(&mut ask, &system, &user, &pre, &same, &mut errors) {
                return outcome(How::ModelPass, Some(Change::Lines(text)), joined(&errors));
            }
            let (how, change) = after_model(hand_edited, &transcript, regenerate, pre, &mut errors);
            outcome(how, Some(change), joined(&errors))
        }
        Plan::Model(_) => {
            let (system, user) = prompt(rename, &summary, &transcript);
            if let Some(text) = ask_checked(&mut ask, &system, &user, &summary, rename, &mut errors)
            {
                return outcome(How::ModelPass, Some(Change::Lines(text)), joined(&errors));
            }
            let fallback = replace_names(&summary, &rename.from, &rename.to);
            let (how, change) =
                after_model(hand_edited, &transcript, regenerate, fallback, &mut errors);
            outcome(how, Some(change), joined(&errors))
        }
    }
}

/// What the model couldn't do: a new summary when nobody edited it, else
/// `fallback` (the names replaced).
fn after_model(
    hand_edited: bool,
    transcript: &Transcript,
    regenerate: impl FnOnce(&Transcript) -> anyhow::Result<MeetingSummary>,
    fallback: String,
    errors: &mut Vec<String>,
) -> (How, Change) {
    if !hand_edited {
        match regenerate(transcript) {
            Ok(s) => return (How::Regenerated, Change::Sections(s)),
            Err(e) => errors.push(format!("new summary failed: {e:#}")),
        }
    }
    (How::ReplacedAfterModel, Change::Lines(fallback))
}

/// `md` with `change` applied, when its summary is still `based_on`.
pub fn apply(md: &str, based_on: &str, change: &Change) -> Option<String> {
    if summary_text(md) != based_on {
        return None;
    }
    match change {
        Change::Lines(text) => set_summary_text(md, text),
        Change::Sections(s) => replace_summary_sections(md, s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ActionItem, Segment, TrackKind};

    #[test]
    fn the_previous_summary_comes_back_and_nothing_else() {
        let new = MeetingSummary {
            tldr: "Neu.".into(),
            summary: "- Neuer Punkt.".into(),
            ..Default::default()
        };
        let rewritten = replace_summary_sections(NOTE, &new).unwrap();
        assert!(rewritten.contains("Neuer Punkt"));
        assert!(!rewritten.contains("## Aufgaben"));
        assert!(rewritten.contains("## Meine Notizen\n\n- Anna fragen"));
        // An edit elsewhere meanwhile stays.
        let edited = rewritten.replace("- Anna fragen", "- Anna anrufen");
        let back = restore_summary_sections(&edited, NOTE).unwrap();
        assert_eq!(back, NOTE.replace("- Anna fragen", "- Anna anrufen"));
    }

    fn rn(from: &str, to: &str) -> Rename {
        Rename {
            from: from.into(),
            to: to.into(),
            merge: false,
        }
    }

    fn seg(t: f64, who: &str, text: &str) -> Segment {
        Segment {
            start_s: t,
            end_s: t,
            track: TrackKind::Mic,
            speaker: who.into(),
            text: text.into(),
        }
    }

    const NOTE: &str = "---\ntype: meeting\nparticipants:\n  - Ich\n  - Bernd Kurz\n---\n\n\
# Planung mit Anna Berg\n\n## Zusammenfassung\n\n- Anna Berg stellt die Zahlen vor. Annas \
Plan überzeugt.\n- Annabelle aus dem Einkauf ist nicht betroffen.\n\n## Aufgaben\n\n\
- [ ] **Bernd Kurz**: Anna schickt den Bericht <!-- t=01:10 -->\n\n## Meine Notizen\n\n\
- Anna fragen\n\n## Transkript\n\n**[00:00] Ich:** Hallo.\n\n**[00:03] Bernd Kurz:** \
Ich habe die Zahlen dabei.\n\nVon KI zusammengefasst. Lokal, kostenlos, Open Source. \
Diktier-App und Meeting-Notetaker: sokki.org\n";

    #[test]
    fn whole_words_and_genitives_only() {
        assert_eq!(
            replace_names(
                "Anna, Annas Plan, Anna's plan, Annabelle, Hanna.",
                "Anna",
                "Bernd"
            ),
            "Bernd, Bernds Plan, Bernd's plan, Annabelle, Hanna."
        );
        assert_eq!(replace_names("Annas Idee", "Anna", "Klaus"), "Klaus' Idee");
        assert_eq!(
            replace_names("Ben und Benjamin", "Ben", "Tom"),
            "Tom und Benjamin"
        );
        assert_eq!(replace_names("(Anna)", "Anna", "Bernd"), "(Bernd)");
    }

    #[test]
    fn full_first_and_last_names() {
        assert_eq!(
            replace_names(
                "Anna Berg stellt vor. Anna fragt. Frau Berg nickt. Bergmann nicht.",
                "Anna Berg",
                "Bernd Kurz"
            ),
            "Bernd Kurz stellt vor. Bernd fragt. Frau Kurz nickt. Bergmann nicht."
        );
        // A one-word new name stands for every form.
        assert_eq!(
            replace_names("Anna Berg and Anna agree.", "Anna Berg", "Tom"),
            "Tom and Tom agree."
        );
        // Umlauts are letters, not word ends.
        assert_eq!(
            replace_names("Jörg und Jörgen", "Jörg", "Uwe"),
            "Uwe und Jörgen"
        );
    }

    #[test]
    fn the_summary_part_only() {
        let s = summary_text(NOTE);
        assert!(s.contains("Annas Plan"));
        assert!(!s.contains("Planung mit"), "title stays out");
        assert!(!s.contains("Anna fragen"), "own notes stay out");
        assert!(!s.contains("Zahlen dabei"), "transcript stays out");
        let out = set_summary_text(NOTE, &replace_names(&s, "Anna Berg", "Bernd Kurz")).unwrap();
        assert!(out.contains("- Bernd Kurz stellt die Zahlen vor. Bernds Plan überzeugt."));
        assert!(out.contains("Bernd schickt den Bericht <!-- t=01:10 -->"));
        assert!(out.contains("# Planung mit Anna Berg"));
        assert!(out.contains("- Anna fragen"));
        assert!(out.contains("Annabelle"));
        assert!(set_summary_text(NOTE, "one line").is_none());
    }

    #[test]
    fn plan_replaces_only_unambiguous_names() {
        let t = Transcript {
            segments: vec![seg(0.0, "Ich", "Hallo."), seg(3.0, "Bernd Kurz", "Zahlen.")],
        };
        let s = summary_text(NOTE);
        assert_eq!(plan(&rn("Anna Berg", "Bernd Kurz"), &s, &t), Plan::Replace);
        assert_eq!(plan(&rn("Speaker 2", "Bernd Kurz"), &s, &t), Plan::Nothing);
        assert_eq!(plan(&rn("Tom", "Bernd Kurz"), &s, &t), Plan::Nothing);
        let merged = Rename {
            merge: true,
            ..rn("Anna Berg", "Bernd Kurz")
        };
        assert_eq!(plan(&merged, &s, &t), Plan::Tidy);
        // Another Anna speaks.
        let t2 = Transcript {
            segments: vec![
                seg(0.0, "Anna Lind", "Hallo."),
                seg(3.0, "Bernd Kurz", "Zahlen."),
            ],
        };
        assert!(matches!(
            plan(&rn("Anna Berg", "Bernd Kurz"), &s, &t2),
            Plan::Model(_)
        ));
        // Someone talks about Anna.
        let t3 = Transcript {
            segments: vec![
                seg(0.0, "Ich", "Hat Anna das gesehen?"),
                seg(3.0, "Bernd Kurz", "Nein."),
            ],
        };
        assert!(matches!(
            plan(&rn("Anna Berg", "Bernd Kurz"), &s, &t3),
            Plan::Model(_)
        ));
        // English, possessive.
        let en = "## Summary\n\n- Sam's budget was approved.";
        let t4 = Transcript {
            segments: vec![seg(0.0, "Lee", "Approved.")],
        };
        assert_eq!(plan(&rn("Sam", "Lee"), en, &t4), Plan::Replace);
        assert_eq!(
            replace_names(en, "Sam", "Lee"),
            "## Summary\n\n- Lee's budget was approved."
        );
    }

    #[test]
    fn model_answers_may_change_names_only() {
        let old = "## Zusammenfassung\n\n- Anna und Bernd haben die Zahlen geprüft.\n- Anna will Tom fragen.\n";
        let merge = Rename {
            from: "Anna".into(),
            to: "Bernd".into(),
            merge: true,
        };
        let good =
            "## Zusammenfassung\n\n- Bernd hat die Zahlen geprüft.\n- Bernd will Tom fragen.";
        let out = check_answer(old, good, &merge).unwrap();
        assert_eq!(out, format!("{good}\n"));
        let fenced = format!("<notes>\n{good}\n</notes>");
        assert!(check_answer(old, &fenced, &merge).is_ok());
        // A new fact.
        let bad = "## Zusammenfassung\n\n- Bernd hat die Zahlen gestern geprüft.\n- Bernd will Tom fragen.";
        assert!(check_answer(old, bad, &merge)
            .unwrap_err()
            .contains("gestern"));
        // A dropped fact.
        let bad = "## Zusammenfassung\n\n- Bernd hat die Zahlen geprüft.\n- Bernd will fragen.";
        assert!(check_answer(old, bad, &merge).unwrap_err().contains("Tom"));
        // A line lost.
        let bad = "## Zusammenfassung\n\n- Bernd hat die Zahlen geprüft.";
        assert!(check_answer(old, bad, &merge).is_err());
        // A heading changed.
        let bad = "## Summary\n\n- Bernd hat die Zahlen geprüft.\n- Bernd will Tom fragen.";
        assert!(check_answer(old, bad, &merge).is_err());
        // A verb follows the one person.
        let old2 = "- Tom und Bernd prüfen die Kosten.";
        let new2 = "- Bernd prüft die Kosten.";
        let m2 = Rename {
            from: "Tom".into(),
            to: "Bernd".into(),
            merge: true,
        };
        assert_eq!(check_answer(old2, new2, &m2).unwrap(), new2);
        assert!(check_answer(old2, "- Bernd prüft die Kosten nicht.", &m2).is_err());
        assert!(check_answer(old2, "- Bernd zahlt die Kosten.", &m2).is_err());
        // Pronouns follow the person.
        let old = "- Anna stellt ihre Zahlen vor.";
        let new = "- Bernd stellt seine Zahlen vor.";
        assert_eq!(check_answer(old, new, &rn("Anna", "Bernd")).unwrap(), new);
        // A task's time mark stays.
        let old = "- [ ] **Bernd**: Anna schickt den Bericht <!-- t=01:10 -->";
        let bad = "- [ ] **Bernd**: Bernd schickt den Bericht";
        assert!(check_answer(old, bad, &rn("Anna", "Bernd")).is_err());
    }

    fn summary_of(text: &str) -> MeetingSummary {
        MeetingSummary {
            title: "T".into(),
            summary: text.into(),
            decisions: vec![],
            action_items: vec![ActionItem {
                owner: Some("Bernd Kurz".into()),
                text: "Bericht schicken".into(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn steps() {
        let r = rn("Anna Berg", "Bernd Kurz");
        let never = |_: &str, _: &str| -> anyhow::Result<String> { panic!("no model needed") };
        let no_new =
            |_: &Transcript| -> anyhow::Result<MeetingSummary> { panic!("no new summary") };
        let o = update(NOTE, &r, false, never, no_new);
        assert_eq!(o.how, How::Replaced);
        let out = apply(NOTE, &o.based_on, o.change.as_ref().unwrap()).unwrap();
        assert!(out.contains("Bernds Plan"));

        // The model's refused answer: a new summary, unless edited by hand.
        let merged = Rename {
            merge: true,
            ..r.clone()
        };
        let rambles = |_: &str, _: &str| Ok("Something else entirely.".to_string());
        let fresh = |t: &Transcript| {
            assert!(t.speakers().contains(&"Bernd Kurz".to_string()));
            Ok(summary_of("- Bernd Kurz stellt die Zahlen vor."))
        };
        let o = update(NOTE, &merged, false, rambles, fresh);
        assert_eq!(o.how, How::Regenerated);
        let out = apply(NOTE, &o.based_on, o.change.as_ref().unwrap()).unwrap();
        assert!(out.contains("## Zusammenfassung\n\n- Bernd Kurz stellt die Zahlen vor.\n\n## Aufgaben\n\n- [ ] **Bernd Kurz**: Bericht schicken\n\n## Meine Notizen"), "{out}");
        assert!(!out.contains("Annabelle"));
        assert!(out.contains("- Anna fragen"), "own notes stay");
        assert!(out.contains("# Planung mit Anna Berg"), "title stays");
        assert!(out.contains("**[00:03] Bernd Kurz:** Ich habe"));

        let o = update(NOTE, &merged, true, rambles, no_new);
        assert_eq!(o.how, How::ReplacedAfterModel);
        // Refused once, right the second time (told why).
        let mut tries = 0;
        let second = |_: &str, user: &str| {
            tries += 1;
            if tries == 1 {
                return Ok("Something else entirely.".to_string());
            }
            assert!(user.contains("Your last answer was refused"));
            Ok(replace_names(
                &summary_text(NOTE),
                "Anna Berg",
                "Bernd Kurz",
            ))
        };
        let o = update(NOTE, &merged, true, second, no_new);
        assert_eq!(o.how, How::ModelPass);
        assert!(o.model_error.unwrap().contains("refused"));
        let failing = |_: &str, _: &str| -> anyhow::Result<String> { anyhow::bail!("offline") };
        let o = update(NOTE, &merged, true, failing, no_new);
        assert_eq!(o.how, How::ReplacedAfterModel);
        assert!(o.model_error.unwrap().contains("offline"));

        // A summary changed meanwhile: nothing is written.
        let edited = NOTE.replace("überzeugt", "überzeugt alle");
        assert!(apply(&edited, &o.based_on, o.change.as_ref().unwrap()).is_none());
    }

    #[test]
    fn a_merge_replaces_then_tidies_doubles() {
        let md = "# T\n\n## Zusammenfassung\n\n- Tom Feld und Bernd Kurz prüfen die Kosten.\n- Das Budget von Tom Feld bleibt.\n\n## Transkript\n\n**[00:01] Bernd Kurz:** Kosten.\n";
        let merged = Rename {
            from: "Tom Feld".into(),
            to: "Bernd Kurz".into(),
            merge: true,
        };
        let no_new =
            |_: &Transcript| -> anyhow::Result<MeetingSummary> { panic!("no new summary") };
        let mut asked = String::new();
        let tidy = |_: &str, user: &str| {
            asked = user.to_string();
            Ok(summary_text(md)
                .replace("Tom Feld und Bernd Kurz prüfen", "Bernd Kurz prüft")
                .replace("Tom Feld", "Bernd Kurz"))
        };
        let o = update(md, &merged, true, tidy, no_new);
        assert_eq!(o.how, How::ModelPass);
        assert!(
            asked.contains("Bernd Kurz und Bernd Kurz prüfen"),
            "the model gets the replaced text: {asked}"
        );
        assert!(!asked.contains("Tom"));
        let out = apply(md, &o.based_on, o.change.as_ref().unwrap()).unwrap();
        assert!(
            out.contains("- Bernd Kurz prüft die Kosten.\n- Das Budget von Bernd Kurz bleibt."),
            "{out}"
        );
        // The model may not bring the old name back.
        let back = |_: &str, _: &str| Ok(summary_text(md));
        let o = update(md, &merged, true, back, no_new);
        assert_eq!(o.how, How::ReplacedAfterModel);
        let out = apply(md, &o.based_on, o.change.as_ref().unwrap()).unwrap();
        assert!(out.contains("Bernd Kurz und Bernd Kurz prüfen"));
        // Nothing doubled: no model at all.
        let never = |_: &str, _: &str| -> anyhow::Result<String> { panic!("no model needed") };
        let single = md.replace("Tom Feld und Bernd Kurz prüfen", "Tom Feld prüft");
        let o = update(&single, &merged, true, never, no_new);
        assert_eq!(o.how, How::Replaced);
    }

    #[test]
    fn fingerprint_sees_edits_of_the_summary_only() {
        let f = fingerprint(NOTE);
        assert_eq!(f, fingerprint(&NOTE.replace("Planung mit", "Treffen mit")));
        assert_eq!(f, fingerprint(&NOTE.replace("Zahlen dabei", "Zahlen da")));
        assert_eq!(
            f,
            fingerprint(&NOTE.replace("- Anna fragen", "- Anna anrufen"))
        );
        assert_ne!(
            f,
            fingerprint(&NOTE.replace("überzeugt", "überzeugt nicht"))
        );
    }
}
