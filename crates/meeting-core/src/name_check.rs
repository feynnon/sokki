//! Names checked while the summary is written (Robin, 18 Dec 2026): speech
//! recognition mishears names of companies, products, places and public
//! figures; the summary's own model finds them, looks up the ones it isn't
//! sure of on the web (Claude Code, Codex), writes them right in the notes
//! and lists each fix. Sokki then fixes the transcript too, shows the fixes
//! under the summary with undo, and learns the confusion.
//!
//! One request: the rule goes into the summary's prompt and `name_fixes`
//! into its schema, so it costs seconds, not a second summary (measured:
//! `docs/research/summary-name-check-2026-12.md`). People from the meeting
//! are never searched and never "fixed".

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::fix_word;
use crate::Transcript;

/// What the summary's request gets for the names check.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NameCheck {
    /// The model may search the web (a CLI that can allow search alone).
    pub web: bool,
    /// Names never searched and never changed: speakers, the person who
    /// recorded, attendees.
    pub people: Vec<String>,
    /// Confusions learned in earlier meetings ("Motion" was "Motionly"),
    /// heard form first: the model watches for them.
    pub watch: Vec<(String, String)>,
}

/// One fix the model reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NameFix {
    /// The text as it stands in the transcript.
    pub heard: String,
    /// The right spelling.
    pub name: String,
    /// company, product, place, public_person, other.
    #[serde(default)]
    pub kind: String,
    /// The model used web search for it.
    #[serde(default)]
    pub searched: bool,
    /// Certain, or confirmed by the search.
    #[serde(default)]
    pub sure: bool,
}

/// A fix Sokki made in the meeting: what the app shows and undoes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppliedFix {
    pub heard: String,
    pub name: String,
    pub kind: String,
    pub searched: bool,
    /// Places changed in the transcript.
    pub transcript: u32,
    /// Places the name stands in the summary.
    pub summary: u32,
    /// Indices, among the name's occurrences in the note's transcript
    /// (as [`fix_word::fix_note`] counts them), of those Sokki changed:
    /// undo puts back only these, not places where the name was right.
    /// While applied: indices of the name among its occurrences in the
    /// note's transcript that Sokki wrote. While undone: indices of the
    /// heard form there that the undo put back (redo turns exactly these).
    pub at: Vec<usize>,
    /// Taken back by the person.
    #[serde(default)]
    pub undone: bool,
    /// While undone: indices of the heard form in the summary that the
    /// undo put back.
    #[serde(default)]
    pub summary_at: Vec<usize>,
    /// While undone: the undo put the heard form back into the title.
    #[serde(default)]
    pub title_undone: bool,
}

/// What may go into a web search, for every check that searches names.
pub(crate) const QUERY_RULE: &str = "one query per name, made of the name as heard plus at most one of these words: company, software, app, startup, place. Nothing else goes into a query: no topic, no other word from the";

/// The rule added to the summary's prompt.
pub fn rule(check: &NameCheck) -> String {
    let people = if check.people.is_empty() {
        String::new()
    } else {
        format!(" ({})", check.people.join(", "))
    };
    let lookup = if check.web {
        format!(
            " A name in the dictionary (if the prompt has one), or one you know for certain, needs no search. Every other one you must look up with web search before you write the notes: {QUERY_RULE} meeting. Search only for companies, products, software, organisations, places and public figures. Never search for the people in this meeting{people} or for anyone who sounds like a private person."
        )
    } else {
        format!(" Never change the names of the people in this meeting{people} or of anyone who sounds like a private person.")
    };
    let watch = if check.watch.is_empty() {
        String::new()
    } else {
        format!(
            "\n- Earlier meetings had these confusions; where the transcript means the name, write it right: {}.",
            check
                .watch
                .iter()
                .map(|(h, n)| format!("\"{h}\" was \"{n}\""))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    format!(
        "- Names check. Speech recognition often mishears names of companies, products, software, organisations, places and public figures. Go through every such name in the transcript and find its correct spelling.{lookup}{watch}\n- Write a corrected spelling in the notes only where you are sure of it (then list it with \"sure\": true); otherwise keep the name as the transcript has it. List each correction in \"name_fixes\": \"heard\" is the text exactly as it stands in the transcript, \"name\" the correct spelling, \"kind\" one of company, product, place, public_person, other, \"searched\" whether you used web search for it, \"sure\" true only when you know it for certain or the search confirmed it. Leave out people's names from the meeting and names that were already right. [] if nothing was misheard.\n"
    )
}

/// `schema` with a required `name_fixes` list.
pub fn with_fixes(mut schema: Value) -> Value {
    schema["properties"]["name_fixes"] = json!({
        "type": "array",
        "items": {
            "type": "object",
            "properties": {
                "heard": { "type": "string" },
                "name": { "type": "string" },
                "kind": { "type": "string", "enum": ["company", "product", "place", "public_person", "other"] },
                "searched": { "type": "boolean" },
                "sure": { "type": "boolean" }
            },
            "required": ["heard", "name", "kind", "searched", "sure"],
            "additionalProperties": false
        }
    });
    if let Some(r) = schema["required"].as_array_mut() {
        r.push(json!("name_fixes"));
    }
    schema
}

/// The fixes in a summary reply; none when it has no list.
pub fn parse(reply: &str) -> Vec<NameFix> {
    let Some(obj) = crate::summary::extract_object(reply) else {
        return Vec::new();
    };
    serde_json::from_str::<Value>(&crate::summary::remove_trailing_commas(&obj))
        .ok()
        .and_then(|v| v.get("name_fixes").and_then(Value::as_array).cloned())
        // One malformed item drops only itself.
        .map(|a| {
            a.into_iter()
                .filter_map(|v| serde_json::from_value(v).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// The fixes Sokki takes: sure, a real change, not a person from the
/// meeting, one per heard form.
pub fn usable(fixes: &[NameFix], people: &[String]) -> Vec<NameFix> {
    // Any word shared with a person's name counts: "Mara Lens" holds the
    // speaker "Mara".
    let person = |s: &str| {
        let s = s.trim().to_lowercase();
        people.iter().any(|p| {
            let p = p.trim().to_lowercase();
            !p.is_empty()
                && p.split_whitespace()
                    .any(|w| s.split_whitespace().any(|x| x == w))
        })
    };
    let mut out: Vec<NameFix> = Vec::new();
    for f in fixes {
        let heard = f.heard.trim();
        let name = f.name.trim();
        if !f.sure
            || heard.is_empty()
            || name.is_empty()
            || heard == name
            || person(heard)
            || person(name)
            // A heard form inside the right name ("Kolibri" → "Kolibri AG")
            // would double the name where it was right already.
            || fix_word::count(name, heard) > 0
            || out.iter().any(|o| {
                o.heard == heard
                    // One fix per name: two would move each other's places.
                    || o.name == name
                    || fix_word::count(&o.name, heard) > 0
                    || fix_word::count(name, &o.heard) > 0
                    // One name inside another ("Celonis", "Celonis Cloud"):
                    // undoing one would move the other's places.
                    || fix_word::count(name, &o.name) > 0
                    || fix_word::count(&o.name, name) > 0
                    || fix_word::count(heard, &o.name) > 0
                    // Overlapping heard forms ("Brite", "Brite Lane").
                    || fix_word::count(heard, &o.heard) > 0
                    || fix_word::count(&o.heard, heard) > 0
                    || fix_word::count(&o.heard, name) > 0
            })
        {
            continue;
        }
        out.push(NameFix {
            heard: heard.to_string(),
            name: name.to_string(),
            ..f.clone()
        });
    }
    out
}

/// Whether `heard` is made of words of the language (`is_word` asks the
/// system's dictionary): then it may also be meant as itself ("lantern"),
/// so it is never replaced blindly.
pub fn is_real_word(heard: &str, is_word: &dyn Fn(&str) -> bool) -> bool {
    let words: Vec<&str> = heard.split_whitespace().collect();
    !words.is_empty() && words.iter().all(|w| is_word(w))
}

/// Marks a fix's new places while all fixes are applied, so each fix's
/// places can be counted in the final text.
/// No digits or letters in it, so no heard form ("1", "a") can match
/// inside a mark.
fn mark(i: usize) -> String {
    let id = char::from_u32(0xE100 + i as u32).unwrap_or('\u{E0FF}');
    format!("\u{E000}{id}\u{E001}")
}

/// Fixes the transcript in place: every whole-word `heard` becomes `name`,
/// except a heard form made of real words (`is_word`): that one stays in the
/// transcript (the model wrote the name in the summary where it meant it).
/// Returns what changed, in the order of `fixes`; a fix that changed nothing
/// and isn't in the summary is left out. `summary` is the summary's text.
/// Each fix's `at` counts the name in the final transcript, after every fix.
pub fn apply(
    t: &mut Transcript,
    fixes: &[NameFix],
    summary: &str,
    is_word: &dyn Fn(&str) -> bool,
) -> Vec<AppliedFix> {
    let real: Vec<bool> = fixes
        .iter()
        .map(|f| is_real_word(&f.heard, is_word))
        .collect();
    let mut changed = vec![0u32; fixes.len()];
    for s in &mut t.segments {
        for (i, f) in fixes.iter().enumerate() {
            if real[i] {
                continue;
            }
            let (new, n) = fix_word::replace(&s.text, &f.heard, &mark(i));
            s.text = new;
            changed[i] += n as u32;
        }
    }
    // Each mark's place among its name's occurrences in the final text.
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); fixes.len()];
    let mut seen = vec![0usize; fixes.len()];
    for s in &mut t.segments {
        let finished = |text: &str| -> String {
            let mut out = text.to_string();
            for (i, f) in fixes.iter().enumerate() {
                out = out.replace(&mark(i), &f.name);
            }
            out
        };
        for (i, f) in fixes.iter().enumerate() {
            if real[i] {
                continue;
            }
            let m = mark(i);
            let mut from = 0;
            while let Some(pos) = s.text[from..].find(&m) {
                let p = from + pos;
                at[i].push(seen[i] + fix_word::count(&finished(&s.text[..p]), &f.name));
                from = p + m.len();
            }
        }
        s.text = finished(&s.text);
        for (i, f) in fixes.iter().enumerate() {
            seen[i] += fix_word::count(&s.text, &f.name);
        }
    }
    fixes
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let in_summary = fix_word::count(summary, &f.name) as u32;
            (changed[i] > 0 || (real[i] && in_summary > 0)).then(|| AppliedFix {
                heard: f.heard.clone(),
                name: f.name.clone(),
                kind: f.kind.clone(),
                searched: f.searched,
                transcript: changed[i],
                summary: in_summary,
                at: std::mem::take(&mut at[i]),
                undone: false,
                summary_at: Vec::new(),
                title_undone: false,
            })
        })
        .collect()
}

const SWAP: &str = "\u{E002}";

fn capitalize(w: &str) -> String {
    let mut c = w.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// `md` with `from` turned into `to` at the occurrences `idx` (counted in
/// `part`, as [`fix_word::fix_note`] counts them); returns the new note
/// and the indices of those places among `to`'s occurrences in `part`.
fn swap(
    md: &str,
    from: &str,
    to: &str,
    part: fix_word::Part,
    idx: &[usize],
    undoing: bool,
) -> (String, Vec<usize>) {
    let mut md = md.to_string();
    let mut idx = idx.to_vec();
    idx.sort_unstable();
    idx.dedup();
    // From the back: marking one doesn't move the earlier ones.
    for &i in idx.iter().rev() {
        md = fix_word::fix_note(&md, from, SWAP, Some((part, i))).0;
    }
    let mut out = Vec::new();
    while let Some(p) = md.find(SWAP) {
        out.push(fix_word::count_in_part(&md[..p], to, part));
        // At a sentence's start a lowercase form was written capitalised
        // ("Calendarly hat geantwortet."): it comes back that way.
        let starts = md[..p]
            .trim_end_matches([' ', '\t'])
            .chars()
            .next_back()
            .is_none_or(|c| matches!(c, '.' | '!' | '?' | '\n' | '*' | ':' | '#'))
            // A bullet's first word ("- calendarly").
            || md[..p].rsplit('\n').next().is_some_and(|l| l.trim() == "-");
        // Only a lowercase heard form put back for a capitalised name; a
        // name keeps its own spelling ("iPhone", "eBay").
        let back = undoing && to.starts_with(char::is_lowercase);
        let word = if starts && back {
            capitalize(to)
        } else {
            to.to_string()
        };
        md.replace_range(p..p + SWAP.len(), &word);
    }
    (md, out)
}

/// Every occurrence of `word` in `part`, as indices.
fn all_in(md: &str, word: &str, part: fix_word::Part) -> Vec<usize> {
    (0..fix_word::count_in_part(md, word, part)).collect()
}

/// Takes `fix` back in the note `md`: the transcript places Sokki changed
/// get the heard form again; the summary and the title too when the name
/// stands nowhere right in the transcript (then they only have it from the
/// fix). Returns the note and the fix as it is now (undone, with what to
/// redo).
pub fn undo(md: &str, fix: &AppliedFix) -> (String, AppliedFix) {
    undo_keeping_title(md, fix, false)
}

/// [`undo`]; with `keep_title` the note's title stays as it is (one the
/// person typed by hand).
pub fn undo_keeping_title(md: &str, fix: &AppliedFix, keep_title: bool) -> (String, AppliedFix) {
    use fix_word::Part;
    let mut f = fix.clone();
    if f.undone {
        return (md.to_string(), f);
    }
    let (mut md, at) = swap(md, &f.name, &f.heard, Part::Transcript, &f.at, true);
    f.at = at;
    f.summary_at.clear();
    f.title_undone = false;
    if fix_word::count_in_part(&md, &f.name, Part::Transcript) == 0 {
        let places = all_in(&md, &f.name, Part::Summary);
        let (m, s) = swap(&md, &f.name, &f.heard, Part::Summary, &places, true);
        md = m;
        f.summary_at = s;
        let titles = all_in(&md, &f.name, Part::Title);
        if !keep_title && !titles.is_empty() {
            md = swap(&md, &f.name, &f.heard, Part::Title, &titles, true).0;
            f.title_undone = true;
        }
    }
    f.undone = true;
    (md, f)
}

/// Makes `fix` again after [`undo`]: exactly the places the undo put back.
pub fn redo(md: &str, fix: &AppliedFix) -> (String, AppliedFix) {
    use fix_word::Part;
    let mut f = fix.clone();
    if !f.undone {
        return (md.to_string(), f);
    }
    let (mut md, at) = swap(md, &f.heard, &f.name, Part::Transcript, &f.at, false);
    f.at = at;
    md = swap(&md, &f.heard, &f.name, Part::Summary, &f.summary_at, false).0;
    if f.title_undone {
        let titles = all_in(&md, &f.heard, Part::Title);
        md = swap(&md, &f.heard, &f.name, Part::Title, &titles, false).0;
    }
    f.summary_at.clear();
    f.title_undone = false;
    f.undone = false;
    (md, f)
}

/// The title with `fix` taken back or made again, for the meeting's record.
pub fn title_after(title: &str, fix: &AppliedFix, undone: bool) -> String {
    if !fix.title_undone {
        return title.to_string();
    }
    if undone {
        let t = fix_word::replace(title, &fix.name, &fix.heard).0;
        // As in the note: a heard form at the title's start is capitalised.
        if t.starts_with(fix.heard.as_str()) && fix.name.starts_with(char::is_uppercase) {
            capitalize(&t)
        } else {
            t
        }
    } else {
        fix_word::replace(title, &fix.heard, &fix.name).0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Segment, TrackKind};

    fn seg(speaker: &str, text: &str) -> Segment {
        Segment {
            start_s: 0.0,
            end_s: 1.0,
            track: TrackKind::Mic,
            speaker: speaker.into(),
            text: text.into(),
        }
    }

    /// A written note: summary, then the transcript as the note shows it.
    fn note(t: &Transcript, summary: &str) -> String {
        let lines: Vec<String> = t
            .segments
            .iter()
            .map(|s| format!("**[00:00] {}:** {}\n", s.speaker, s.text))
            .collect();
        format!(
            "# Titel\n\n{summary}\n\n## Transkript\n\n{}",
            lines.join("\n")
        )
    }

    fn fix(heard: &str, name: &str, sure: bool) -> NameFix {
        NameFix {
            heard: heard.into(),
            name: name.into(),
            kind: "company".into(),
            searched: false,
            sure,
        }
    }

    #[test]
    fn the_rule_names_the_people_and_searches_only_with_web() {
        let mut c = NameCheck {
            web: true,
            people: vec!["Mara".into(), "Jonas".into()],
            watch: vec![("Colibrie".into(), "Kolibri".into())],
        };
        let r = rule(&c);
        assert!(r.contains("web search"));
        assert!(r.contains("(Mara, Jonas)"));
        assert!(r.contains("\"Colibrie\" was \"Kolibri\""));
        c.web = false;
        assert!(!rule(&c).contains("look up with web search"));
        assert!(rule(&c).contains("(Mara, Jonas)"));
    }

    #[test]
    fn the_schema_requires_the_list() {
        let s = with_fixes(crate::summary::summary_schema_cited());
        assert!(s["required"]
            .as_array()
            .unwrap()
            .contains(&json!("name_fixes")));
        assert!(s["properties"]["name_fixes"]["items"]["properties"]["sure"].is_object());
    }

    #[test]
    fn fixes_come_from_the_reply_and_a_reply_without_them_has_none() {
        let reply = r#"{"title":"T","summary":[],"name_fixes":[{"heard":"Colibrie","name":"Kolibri","kind":"company","searched":true,"sure":true}]}"#;
        assert_eq!(parse(reply).len(), 1);
        assert!(parse(reply)[0].searched);
        assert!(parse(r#"{"title":"T"}"#).is_empty());
        assert!(parse("no json").is_empty());
    }

    #[test]
    fn unsure_unchanged_and_people_are_never_used() {
        let people = vec!["Mara Lenz".to_string(), "Jonas".to_string()];
        let got = usable(
            &[
                fix("Colibrie", "Kolibri", true),
                fix("Zentavo", "Zentavo", true),
                fix("Brenwald", "Brennwald", false),
                fix("Lenz", "Lentz", true),
                fix("Jonas", "Jonah", true),
                fix("Colibrie", "Kolibri AG", true),
            ],
            &people,
        );
        assert_eq!(got, vec![fix("Colibrie", "Kolibri", true)]);
    }

    /// The system dictionary in these tests.
    fn word(w: &str) -> bool {
        ["lantern", "motion", "wir", "testen"].contains(&w.to_lowercase().as_str())
    }

    #[test]
    fn the_transcript_is_fixed_and_undo_puts_back_only_what_changed() {
        let mut t = Transcript {
            segments: vec![
                seg("Mara", "Kolibri ruft an, also Colibrie."),
                seg("Jonas", "Colibrie will den Preis. Colibries Büro nicht."),
            ],
        };
        let fixes = vec![fix("Colibrie", "Kolibri", true)];
        let done = apply(&mut t, &fixes, "- Kolibri will den Preis.", &word);
        assert_eq!(t.segments[0].text, "Kolibri ruft an, also Kolibri.");
        // A longer word stays ("Colibries").
        assert_eq!(
            t.segments[1].text,
            "Kolibri will den Preis. Colibries Büro nicht."
        );
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].transcript, 2);
        assert_eq!(done[0].summary, 1);
        // The first "Kolibri" was right already: places 1 and 2 are new.
        assert_eq!(done[0].at, vec![1, 2]);

        let note = note(&t, "- Kolibri will den Preis.");
        let (back, undone) = undo(&note, &done[0]);
        assert!(back.contains("Kolibri ruft an, also Colibrie."));
        assert!(back.contains("Colibrie will den Preis."));
        // The name stood right in the transcript: the summary keeps it.
        assert!(back.contains("- Kolibri will den Preis."));
        let (again, redone) = redo(&back, &undone);
        assert_eq!(again, note);
        assert_eq!(redone, done[0]);
    }

    #[test]
    fn undo_takes_summary_and_title_back_when_only_the_fix_put_the_name_there() {
        let mut t = Transcript {
            segments: vec![seg("Mara", "Wir testen Zelonis.")],
        };
        let summary = "- Celonis wird getestet.";
        let done = apply(&mut t, &[fix("Zelonis", "Celonis", true)], summary, &word);
        let note = format!(
            "---\ntitle: Celonis-Test\n---\n\n{}",
            note(&t, summary).replace("# Titel", "# Celonis-Test")
        );
        let (back, undone) = undo(&note, &done[0]);
        assert!(back.contains("Wir testen Zelonis."));
        assert!(back.contains("- Zelonis wird getestet."));
        assert!(back.contains("# Zelonis-Test"), "{back}");
        assert!(back.contains("title: Zelonis-Test"), "{back}");
        assert!(undone.title_undone);
        assert_eq!(title_after("Celonis-Test", &undone, true), "Zelonis-Test");
        let lower = AppliedFix {
            heard: "zelonis".into(),
            ..undone.clone()
        };
        assert_eq!(title_after("Celonis-Test", &lower, true), "Zelonis-Test");
        assert_eq!(redo(&back, &undone).0, note);
        assert_eq!(title_after("Zelonis-Test", &undone, false), "Celonis-Test");
    }

    /// Review 18.12.: two fixes to one name moved each other's places, so
    /// undo restored the wrong word. Now one fix per name, and places are
    /// counted in the final text.
    #[test]
    fn two_fixes_never_move_each_others_places() {
        let got = usable(
            &[
                fix("Zelonis", "Celonis", true),
                fix("Selonis", "Celonis", true),
            ],
            &[],
        );
        assert_eq!(got.len(), 1, "one fix per name");
        let mut t = Transcript {
            segments: vec![seg("Mara", "Selonis sagt, Zelonis passt zu Brite Lane.")],
        };
        let fixes = vec![
            fix("Zelonis", "Celonis", true),
            fix("Brite Lane", "Brightlane", true),
        ];
        let done = apply(&mut t, &fixes, "", &word);
        let note = note(&t, "");
        let (back, _) = undo(&note, &done[0]);
        assert!(
            back.contains("Selonis sagt, Zelonis passt zu Brightlane."),
            "{back}"
        );
    }

    /// Review 18.12.: "Kolibri" → "Kolibri AG" doubled the right name.
    #[test]
    fn a_heard_form_inside_the_name_is_never_used() {
        assert!(usable(&[fix("Kolibri", "Kolibri AG", true)], &[]).is_empty());
    }

    /// Review 18.12.: a real word stays in the transcript; the summary has
    /// the name where the model meant it, and undo takes that back.
    #[test]
    fn a_real_word_is_never_replaced_in_the_transcript() {
        let text = "Die Lantern im Video. Lantern hat angerufen.";
        let mut t = Transcript {
            segments: vec![seg("Mara", text)],
        };
        let summary = "- Lanternly hat angerufen.";
        let done = apply(&mut t, &[fix("Lantern", "Lanternly", true)], summary, &word);
        assert_eq!(t.segments[0].text, text);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].transcript, 0);
        let note = note(&t, summary);
        let (back, undone) = undo(&note, &done[0]);
        assert!(back.contains("- Lantern hat angerufen."));
        assert!(back.contains(text));
        let (again, _) = redo(&back, &undone);
        assert_eq!(again, note);
    }

    /// Review 18.12. (second): one name inside another moved places.
    #[test]
    fn a_name_inside_another_name_is_left_out() {
        let got = usable(
            &[
                fix("Zelonis", "Celonis", true),
                fix("Selonis Kloud", "Celonis Cloud", true),
            ],
            &[],
        );
        assert_eq!(got.len(), 1);
    }

    /// Review 18.12. (second): a lowercase heard form at a sentence's start
    /// comes back capitalised, as it stood.
    #[test]
    fn undo_gives_back_the_capital_at_a_sentence_start() {
        let mut t = Transcript {
            segments: vec![seg("Mara", "Calendarly hat geantwortet, sagt calendarly.")],
        };
        let done = apply(&mut t, &[fix("calendarly", "Calendly", true)], "", &word);
        let note = note(&t, "");
        let (back, _) = undo(&note, &done[0]);
        assert!(
            back.contains("Calendarly hat geantwortet, sagt calendarly."),
            "{back}"
        );
    }

    /// Review 18.12. (third): redo keeps a name's own spelling.
    #[test]
    fn redo_keeps_a_lowercase_name() {
        let mut t = Transcript {
            segments: vec![seg("Mara", "Eye Phone ist da.")],
        };
        let done = apply(&mut t, &[fix("Eye Phone", "iPhone", true)], "", &word);
        let note = note(&t, "");
        let (back, undone) = undo(&note, &done[0]);
        assert!(back.contains("Eye Phone ist da."));
        assert_eq!(redo(&back, &undone).0, note);
    }

    /// Review 18.12. (fourth): a heard form that holds another fix's name.
    #[test]
    fn a_heard_form_holding_another_name_is_left_out() {
        let got = usable(
            &[
                fix("Zelonis", "Celonis", true),
                fix("Celonis Klaud", "Celonis Cloud", true),
            ],
            &[],
        );
        assert_eq!(got.len(), 1);
    }

    /// Review 18.12. (fourth): a heard form that is a number never matches
    /// inside another fix's mark.
    #[test]
    fn a_number_never_matches_inside_a_mark() {
        let mut t = Transcript {
            segments: vec![seg("Mara", "Zelonis und Version 1.")],
        };
        let fixes: Vec<NameFix> = (0..3)
            .map(|i| fix(&format!("Heard{i}"), &format!("Name{i}"), true))
            .chain([fix("Zelonis", "Celonis", true), fix("1", "One", true)])
            .collect();
        apply(&mut t, &fixes, "", &word);
        assert_eq!(t.segments[0].text, "Celonis und Version One.");
    }

    /// Review 18.12. (sixth): overlapping heard forms.
    #[test]
    fn overlapping_heard_forms_are_left_out() {
        let got = usable(
            &[
                fix("Brite", "Bright", true),
                fix("Brite Lane", "Brightlane", true),
            ],
            &[],
        );
        assert_eq!(got.len(), 1);
    }

    /// Review 18.12. (seventh): a name holding a speaker's first name.
    #[test]
    fn a_name_holding_a_speaker_is_left_out() {
        let got = usable(
            &[fix("Mara Lens", "Mara Lenz", true)],
            &["Mara".to_string()],
        );
        assert!(got.is_empty());
    }

    /// Review 18.12. (eighth): one bad item keeps the others.
    #[test]
    fn a_bad_item_drops_only_itself() {
        let got = parse(
            r#"{"name_fixes":[{"heard":3},{"heard":"Calendarly","name":"Calendly","kind":"product","sure":true}]}"#,
        );
        assert_eq!(got.len(), 1);
    }

    /// Review 18.12. (RM): a title typed by hand stays on undo.
    #[test]
    fn undo_keeps_a_hand_typed_title() {
        let md = "---\ntitle: Celonis-Test\n---\n\nCelonis.";
        let f = AppliedFix {
            heard: "Zelonis".into(),
            name: "Celonis".into(),
            kind: "company".into(),
            searched: false,
            transcript: 0,
            summary: 1,
            at: Vec::new(),
            undone: false,
            summary_at: Vec::new(),
            title_undone: false,
        };
        let (back, undone) = undo_keeping_title(md, &f, true);
        assert!(back.contains("title: Celonis-Test"), "{back}");
        assert!(!undone.title_undone);
    }
}
