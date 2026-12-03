//! "Share my typos": word pairs for finding better autocorrect rules (Robin, 3 Dec 2026:
//! "solche Daten auch von Nutzern reinholen … die typos und direktes Umfeld … unter Bestätigung
//! von denen").
//!
//! What a rule search needs is the slip, not the text (docs/research/typing-truth-2026-12.md).
//! So once a day, with the switch on, Sokki sends pairs it already has on this Mac:
//!
//! - the word judge's typos, as the user's own language model fixed them (`word_judge.jsonl`),
//!   with the word before;
//! - autocorrect's fixes: kept, undone (the model was wrong) and known but not made
//!   (`autocorrect_fixes.jsonl`).
//!
//! Each pair is the typed word, the word meant, the kind of slip, the language and the
//! keyboard layout. A pair leaves only if the word meant is a word the Mac's spell checker
//! knows and not one of the user's own words (Wörterbuch, glossary, learned), so names and
//! private terms stay here. The word before goes along only if it is a lower-case dictionary
//! word. Never a sentence. The counter checks the shape again (`counter/src/index.js`,
//! `/typos`).

use std::collections::HashSet;
use std::path::Path;

use serde_json::{json, Value};
use tauri::AppHandle;

/// At most this many pairs a day, in calls of at most [`PER_CALL`].
const PER_DAY: usize = 1000;
const PER_CALL: usize = 200;

/// One pair, as the counter takes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pair {
    pub typed: String,
    pub meant: String,
    pub kind: &'static str,
    pub source: &'static str,
    pub lang: String,
    pub before: String,
    /// ms since 1970 (the newest, when several were merged)
    pub at: i64,
    /// how often this pair came ([`merge`])
    pub n: u32,
}

impl Pair {
    fn json(&self, layout: &str) -> Value {
        json!({
            "typed": self.typed,
            "meant": self.meant,
            "kind": self.kind,
            "source": self.source,
            "lang": self.lang,
            "layout": layout,
            "before": self.before,
            "after": "",
            "n": self.n,
        })
    }
}

/// The kind of slip that turns `meant` into `typed` (the counter's list).
pub fn kind(typed: &str, meant: &str) -> &'static str {
    if typed == meant {
        return "same";
    }
    if typed.split_whitespace().count() != meant.split_whitespace().count()
        || (typed.contains(' ') && typed.replace(' ', "") == meant.replace(' ', ""))
    {
        return "space";
    }
    let (t, m) = (typed.to_lowercase(), meant.to_lowercase());
    if t == m {
        return "case";
    }
    let plain = |s: &str| -> String {
        s.chars()
            .map(|c| match c {
                'ä' => 'a',
                'ö' => 'o',
                'ü' => 'u',
                'ß' => 's',
                c => c,
            })
            .collect()
    };
    if plain(&t) == plain(&m)
        || t.replace("ae", "a").replace("oe", "o").replace("ue", "u") == plain(&m)
    {
        return "umlaut";
    }
    let (a, b): (Vec<char>, Vec<char>) = (t.chars().collect(), m.chars().collect());
    if a.len() == b.len() {
        let d: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
        if d.len() == 2 && d[1] == d[0] + 1 && a[d[0]] == b[d[1]] && a[d[1]] == b[d[0]] {
            return "swap";
        }
        if d.len() == 1 {
            return "wrong";
        }
    }
    let drop_one = |long: &[char], short: &[char]| {
        (0..long.len())
            .any(|i| long[..i] == short[..i.min(short.len())] && long[i + 1..] == short[i..])
    };
    if a.len() + 1 == b.len() && drop_one(&b, &a) {
        return "missing";
    }
    if a.len() == b.len() + 1 && drop_one(&a, &b) {
        return "extra";
    }
    "several"
}

/// Letters (and a space, apostrophe or hyphen inside), 2 to 40 characters, at most two words
/// (a slip across a space or a missing space; never a phrase).
fn plain_words(s: &str) -> bool {
    let n = s.chars().count();
    (2..=40).contains(&n)
        && s.split_whitespace().count() <= 2
        && s.chars().next().is_some_and(char::is_alphabetic)
        && s.chars()
            .all(|c| c.is_alphabetic() || c == ' ' || c == '\'' || c == '’' || c == '-')
}

/// Keeps the pairs that may leave this Mac and fills in their language. `known(word, lang)`:
/// the spell checker knows the word in that language; `own`: the user's own words, lower case.
pub fn filter(
    pairs: Vec<Pair>,
    langs: &[String],
    own: &HashSet<String>,
    known: &dyn Fn(&str, &str) -> bool,
) -> Vec<Pair> {
    let mine = |w: &str| {
        w.split_whitespace()
            .any(|x| own.contains(&x.to_lowercase()))
    };
    let lang_of = |w: &str| -> Option<String> {
        langs
            .iter()
            .find(|l| w.split_whitespace().all(|x| known(x, l)))
            .cloned()
    };
    let mut out = Vec::new();
    for mut p in pairs {
        if p.typed == p.meant
            || !plain_words(&p.typed)
            || !plain_words(&p.meant)
            || mine(&p.typed)
            || mine(&p.meant)
        {
            continue;
        }
        let Some(lang) = lang_of(&p.meant) else {
            continue; // not a dictionary word: maybe a name
        };
        p.lang = short_language(&lang);
        let b = p.before.trim();
        p.before = if b.chars().count() >= 2
            && b.chars().count() <= 30
            && b.chars().all(|c| c.is_alphabetic() && c.is_lowercase())
            && !own.contains(b)
            && langs.iter().any(|l| known(b, l))
        {
            b.to_string()
        } else {
            String::new()
        };
        out.push(p);
    }
    out
}

/// "de_DE", "de-DE", "de" -> "de"; anything else -> "other".
fn short_language(code: &str) -> String {
    let c: String = code.chars().take(2).collect::<String>().to_lowercase();
    if c.len() == 2 && c.chars().all(|x| x.is_ascii_lowercase()) {
        c
    } else {
        "other".into()
    }
}

/// The last word of `context` before its final word (the judged word ends the context).
pub fn word_before(context: &str) -> String {
    let words: Vec<&str> = context
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    if words.len() >= 2 {
        words[words.len() - 2].to_string()
    } else {
        String::new()
    }
}

/// Pairs from the word judge and autocorrect's list, newer than `since` (ms).
fn collect(app: &AppHandle, data: &Path, since: i64) -> Vec<Pair> {
    let mut out = Vec::new();
    for j in crate::word_judge::read_all(app) {
        let typo = matches!(
            j.verdict,
            crate::word_judge::Verdict::Typo | crate::word_judge::Verdict::Misspelling
        );
        if j.t > since && typo && !j.undone && !j.correct.is_empty() {
            out.push(Pair {
                typed: j.word.clone(),
                meant: j.correct.clone(),
                kind: kind(&j.word, &j.correct),
                source: "judge",
                lang: String::new(),
                before: j.before.clone(),
                at: j.t,
                n: 1,
            });
        }
    }
    if let Ok(body) = std::fs::read_to_string(data.join("autocorrect_fixes.jsonl")) {
        for line in body.lines() {
            let Ok(v) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let at = v["at"]
                .as_str()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|d| d.timestamp_millis())
                .unwrap_or(0);
            let source = match v["what"].as_str() {
                Some("fixed") => "fixed",
                Some("undone") | Some("reverted") => "undone",
                Some("missed") => "missed",
                _ => continue,
            };
            let (Some(typed), Some(fix)) = (v["typed"].as_str(), v["fix"].as_str()) else {
                continue;
            };
            if at > since {
                out.push(Pair {
                    typed: typed.to_string(),
                    meant: fix.to_string(),
                    kind: kind(typed, fix),
                    source,
                    lang: String::new(),
                    before: String::new(),
                    at,
                    n: 1,
                });
            }
        }
    }
    out.sort_by_key(|p| p.at);
    out
}

/// The same pair (typed, meant, source, word before) once, with how often it came: a fix the
/// user makes daily ("claude" -> "Claude") is one row at the counter, not dozens. Oldest first.
pub fn merge(pairs: Vec<Pair>) -> Vec<Pair> {
    let mut by: std::collections::HashMap<(String, String, &'static str, String), Pair> =
        std::collections::HashMap::new();
    for p in pairs {
        let key = (p.typed.clone(), p.meant.clone(), p.source, p.before.clone());
        by.entry(key)
            .and_modify(|q| {
                q.n = q.n.saturating_add(p.n).min(1000);
                q.at = q.at.max(p.at);
            })
            .or_insert(p);
    }
    let mut out: Vec<Pair> = by.into_values().collect();
    out.sort_by(|a, b| {
        (a.at, &a.typed, &a.before, a.source).cmp(&(b.at, &b.typed, &b.before, b.source))
    });
    out
}

/// "qwertz", "qwerty", "azerty" from the keyboard's top letter row, else "".
fn layout(app: &AppHandle) -> String {
    #[cfg(target_os = "macos")]
    let top = crate::autocorrect::keyboard_rows(app)
        .map(|r| r[0].trim().to_lowercase())
        .unwrap_or_default();
    #[cfg(not(target_os = "macos"))]
    let top = {
        let _ = app;
        String::new()
    };
    ["qwertz", "qwerty", "azerty"]
        .into_iter()
        .find(|l| top.starts_with(l))
        .unwrap_or("")
        .to_string()
}

/// Sends the pairs gathered since `since` (ms). Returns the newest pair's time and how many
/// were sent; Err (nothing sent) leaves `since` for the next try.
pub fn send(
    app: &AppHandle,
    data_dir: &Path,
    voice_dir: &Path,
    since: i64,
    post: &dyn Fn(&Path, &str, Value) -> anyhow::Result<()>,
    id: &str,
) -> anyhow::Result<(i64, usize)> {
    let s = crate::settings::get_settings(app);
    let own: HashSet<String> = s
        .all_vocabulary()
        .iter()
        .flat_map(|w| {
            w.split_whitespace()
                .map(str::to_lowercase)
                .collect::<Vec<_>>()
        })
        .collect();
    let mut langs: Vec<String> = s.spoken_languages.clone();
    if langs.is_empty() {
        langs = vec!["de".into(), "en".into()];
    }
    #[cfg(target_os = "macos")]
    let known = |w: &str, l: &str| sokki_journal::mac::spell_known(w, &[l.to_string()]);
    #[cfg(not(target_os = "macos"))]
    let known = |_: &str, _: &str| false;
    // merged first: the spell checker then looks at each pair once
    let mut pairs = filter(merge(collect(app, data_dir, since)), &langs, &own, &known);
    pairs.truncate(PER_DAY);
    let layout = layout(app);
    let mut newest = since;
    let mut sent = 0;
    for chunk in pairs.chunks(PER_CALL) {
        let body = json!({
            "id": id,
            "pairs": chunk.iter().map(|p| p.json(&layout)).collect::<Vec<_>>(),
        });
        if let Err(e) = post(voice_dir, "typos", body) {
            if sent == 0 {
                return Err(e);
            }
            // what went out stays sent; the rest comes with the next try
            log::warn!("Your data: typos partly sent: {e:#}");
            break;
        }
        sent += chunk.len();
        newest = newest.max(chunk.iter().map(|p| p.at).max().unwrap_or(newest));
    }
    if pairs.is_empty() {
        // nothing to send: still move on, so filtered pairs aren't looked at again
        newest = chrono::Utc::now().timestamp_millis();
    }
    Ok((newest, sent))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(typed: &str, meant: &str, before: &str) -> Pair {
        Pair {
            typed: typed.into(),
            meant: meant.into(),
            kind: kind(typed, meant),
            source: "judge",
            lang: String::new(),
            before: before.into(),
            at: 1,
            n: 1,
        }
    }

    #[test]
    fn the_same_pair_goes_once_with_its_count() {
        let mut later = pair("claude", "Claude", "");
        later.at = 5;
        let got = merge(vec![
            pair("claude", "Claude", ""),
            pair("nciht", "nicht", "das"),
            later,
            pair("nciht", "nicht", ""),
        ]);
        let short: Vec<_> = got
            .iter()
            .map(|p| (p.typed.as_str(), p.before.as_str(), p.n, p.at))
            .collect();
        assert_eq!(
            short,
            vec![
                ("nciht", "", 1, 1),
                ("nciht", "das", 1, 1),
                ("claude", "", 2, 5)
            ]
        );
    }

    #[test]
    fn kinds_of_slips() {
        assert_eq!(kind("nciht", "nicht"), "swap");
        assert_eq!(kind("nict", "nicht"), "missing");
        assert_eq!(kind("nichtt", "nicht"), "extra");
        assert_eq!(kind("nucht", "nicht"), "wrong");
        assert_eq!(kind("wielange", "wie lange"), "space");
        assert_eq!(kind("wi rhaben", "wir haben"), "space");
        assert_eq!(kind("UNterlagen", "Unterlagen"), "case");
        assert_eq!(kind("konnen", "können"), "umlaut");
        assert_eq!(kind("verwrirredn", "verwirrend"), "several");
    }

    #[test]
    fn only_dictionary_words_leave_and_never_the_users_own() {
        let dict = ["nicht", "das", "können", "wir", "haben", "Montag"];
        let known = |w: &str, _: &str| dict.contains(&w);
        let own: HashSet<String> = ["zorbix".to_string()].into_iter().collect();
        let langs = vec!["de".to_string()];
        let got = filter(
            vec![
                pair("nciht", "nicht", "das"),
                pair("Tarnsio", "Tarnisio", ""), // a name: not in the dictionary
                pair("zorbxi", "zorbix", ""),    // the user's own word
                pair("konnen", "können", "Lea"), // a capitalised word before: dropped
                pair("wi rhaben", "wir haben", ""), // two words, both known
                pair("nciht", "nicht", "hallo, du"),
                pair("mo ntag", "Montag", ""),
                pair("a1b", "ab", ""),
                pair("teh plan", "the plan works now", ""), // a phrase
            ],
            &langs,
            &own,
            &known,
        );
        let typed: Vec<_> = got
            .iter()
            .map(|p| (p.typed.as_str(), p.before.as_str()))
            .collect();
        assert_eq!(
            typed,
            vec![
                ("nciht", "das"),
                ("konnen", ""),
                ("wi rhaben", ""),
                ("nciht", ""),
                ("mo ntag", "")
            ]
        );
        assert!(got.iter().all(|p| p.lang == "de"));
    }

    #[test]
    fn the_word_before_the_judged_word() {
        assert_eq!(word_before("Ich habe das nciht"), "das");
        assert_eq!(word_before("nciht"), "");
        assert_eq!(word_before("Gut. Nciht"), "Gut");
    }
}
