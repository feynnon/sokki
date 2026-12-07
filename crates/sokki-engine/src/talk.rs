//! How the person talks, counted on the Mac without a language model, for
//! the coach's two pages (`profile`, docs/research/coach-2026-11.md, "Two
//! pages"): talk share, questions and turn length per meeting; language
//! style matching (LSM) with each named person; and the person's numbers by
//! hour of day and weekday ("Chronotyp"). The model gets these as JSON and
//! draws them; it never counts them itself.
//!
//! LSM follows Ireland et al. 2011 (Psychological Science 22(1), 39–44):
//! per function-word category `1 - |a - b| / (a + b + 0.0001)` over the two
//! speakers' rates, averaged over the categories. The categories are small
//! German and English word lists in the spirit of LIWC's (personal and
//! impersonal pronouns, articles, prepositions, auxiliary verbs, adverbs,
//! conjunctions, negations, quantifiers), as the prototype of 3 Dec 2026
//! counted them.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

use crate::profile::MeetingText;

/// LSM needs this many words of each side, over the shared meetings.
pub const LSM_MIN_WORDS: usize = 800;
/// A meeting counts towards a pair's LSM when each side said this much in it.
const LSM_MIN_MEETING_WORDS: usize = 100;

const CATEGORIES: [(&str, &str); 9] = [
    ("ppron", "ich mich mir mein meine meinen du dich dir dein deine er sie ihn ihm ihr wir uns unser unsere euch euer i me my mine you your yours he him his she her we us our they them their"),
    ("ipron", "es das dies diese dieser man etwas nichts alles jemand it this that these those something anything nothing everything someone anyone"),
    ("article", "der die das den dem des ein eine einen einem einer the a an"),
    ("prep", "in an auf mit von zu für bei nach über unter aus durch um vor hinter zwischen of on at for with from to by about over under into through between"),
    ("auxverb", "bin bist ist sind seid war waren habe hast hat haben hatte hatten werde wirst wird werden würde kann kannst können muss müssen soll sollen am is are was were be been being have has had do does did will would shall should can could may might must"),
    ("adverb", "sehr auch noch schon nur halt eben eigentlich einfach mal so jetzt dann gerade wirklich ganz immer oft very also still just only really now then too quite always often"),
    ("conj", "und oder aber denn weil dass wenn als ob sondern sowie and or but because if when as that while although"),
    ("negate", "nicht kein keine keinen nie nein not no never none"),
    ("quant", "viel viele mehr wenig alle jede einige manche much many more few all each some most less"),
];

const METHOD: &str = "Counted on the Mac without a language model. Words: lowercased letters. Talk share: the person's words / all words in the meeting. Questions: '?' in the person's turns. LSM (language style matching, Ireland et al. 2011): 9 function-word categories (German and English lists), 1 - |a-b|/(a+b+0.0001) per category, averaged; only named people with at least 800 words on each side over meetings where both said 100+ words; typical conversations 0.7-0.9. Hours and weekdays: the meeting's local start.";

/// One meeting.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeetingNumbers {
    pub id: String,
    pub title: String,
    /// Local start, "2026-12-01T09:30".
    pub start: String,
    pub weekday: String,
    pub hour: u32,
    pub my_words: usize,
    pub all_words: usize,
    pub talk_share: f64,
    pub my_questions: usize,
    pub my_turns: usize,
    pub words_per_turn: f64,
    /// The named people who spoke.
    pub people: Vec<String>,
}

/// The person and one other, over the meetings they shared.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StyleMatch {
    pub person: String,
    pub meetings: usize,
    pub lsm: f64,
    pub my_words: usize,
    pub their_words: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Slot {
    /// "9" (hour of day) or "Mon".
    pub at: String,
    pub meetings: usize,
    pub words_per_turn: f64,
    pub questions_per_1000: f64,
}

/// Over a set of meetings.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Totals {
    pub meetings: usize,
    pub my_words: usize,
    pub median_talk_share: f64,
    pub questions_per_meeting: f64,
    pub questions_per_1000: f64,
    pub words_per_turn: f64,
}

/// What the "Wer du bist" page gets: everything over all meetings.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Lasting {
    pub usual: Totals,
    pub lsm: Vec<StyleMatch>,
    pub by_hour: Vec<Slot>,
    pub by_weekday: Vec<Slot>,
    pub method: String,
}

/// What the "Diese Woche" page gets: the week's meetings and totals, and
/// the usual totals to compare with.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Week {
    pub week: Totals,
    pub usual: Totals,
    pub meetings: Vec<MeetingNumbers>,
    pub method: String,
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn round(v: f64, places: i32) -> f64 {
    let f = 10f64.powi(places);
    (v * f).round() / f
}

/// A turn from someone with a name (not "Speaker 2", not "?").
fn named(speaker: &str) -> bool {
    let s = speaker.trim();
    !s.is_empty() && s != "?" && !s.starts_with("Speaker")
}

fn is_me(t: &crate::coach::Turn) -> bool {
    t.person_id.as_deref() == Some("me")
}

/// One meeting's numbers (None: the person didn't speak).
pub fn meeting(m: &MeetingText) -> Option<MeetingNumbers> {
    let mut mine = 0;
    let mut all = 0;
    let mut questions = 0;
    let mut turns = 0;
    let mut people: Vec<String> = Vec::new();
    for t in &m.turns {
        let text = t.text();
        let n = words(&text).len();
        all += n;
        if is_me(t) {
            mine += n;
            turns += 1;
            questions += text.matches('?').count();
        } else if named(&t.speaker) && !people.contains(&t.speaker) {
            people.push(t.speaker.clone());
        }
    }
    if turns == 0 {
        return None;
    }
    let start = m
        .meeting
        .started_ms
        .and_then(chrono::DateTime::from_timestamp_millis)
        .map(|d| d.with_timezone(&chrono::Local));
    use chrono::{Datelike, Timelike};
    Some(MeetingNumbers {
        id: m.meeting.id.clone(),
        title: m.meeting.title.clone().unwrap_or_default(),
        start: start
            .map(|d| d.format("%Y-%m-%dT%H:%M").to_string())
            .unwrap_or_default(),
        weekday: start.map(|d| d.weekday().to_string()).unwrap_or_default(),
        hour: start.map(|d| d.hour()).unwrap_or(0),
        my_words: mine,
        all_words: all,
        talk_share: round(mine as f64 / all.max(1) as f64, 3),
        my_questions: questions,
        my_turns: turns,
        words_per_turn: round(mine as f64 / turns.max(1) as f64, 1),
        people,
    })
}

/// Totals over some meetings' numbers.
pub fn totals(ms: &[&MeetingNumbers]) -> Totals {
    if ms.is_empty() {
        return Totals::default();
    }
    let mut shares: Vec<f64> = ms.iter().map(|m| m.talk_share).collect();
    shares.sort_by(|a, b| a.total_cmp(b));
    let median = if shares.len() % 2 == 1 {
        shares[shares.len() / 2]
    } else {
        (shares[shares.len() / 2 - 1] + shares[shares.len() / 2]) / 2.0
    };
    let words: usize = ms.iter().map(|m| m.my_words).sum();
    let questions: usize = ms.iter().map(|m| m.my_questions).sum();
    let turns: usize = ms.iter().map(|m| m.my_turns).sum();
    Totals {
        meetings: ms.len(),
        my_words: words,
        median_talk_share: round(median, 3),
        questions_per_meeting: round(questions as f64 / ms.len() as f64, 1),
        questions_per_1000: round(1000.0 * questions as f64 / words.max(1) as f64, 1),
        words_per_turn: round(words as f64 / turns.max(1) as f64, 1),
    }
}

fn rates(ws: &[String]) -> [f64; 9] {
    let sets: Vec<Vec<&str>> = CATEGORIES
        .iter()
        .map(|(_, list)| list.split_whitespace().collect())
        .collect();
    let mut counts = [0usize; 9];
    for w in ws {
        for (k, set) in sets.iter().enumerate() {
            if set.contains(&w.as_str()) {
                counts[k] += 1;
            }
        }
    }
    let n = ws.len().max(1) as f64;
    counts.map(|c| c as f64 / n)
}

/// Language style matching of two word lists (0..1, 1: the same style).
pub fn lsm(a: &[String], b: &[String]) -> f64 {
    let (ra, rb) = (rates(a), rates(b));
    let sum: f64 = ra
        .iter()
        .zip(rb.iter())
        .map(|(x, y)| 1.0 - (x - y).abs() / (x + y + 0.0001))
        .sum();
    sum / ra.len() as f64
}

/// LSM of the person with each named person, strongest first.
pub fn style_matches(meetings: &[&MeetingText]) -> Vec<StyleMatch> {
    // person -> (my words, their words, meetings)
    let mut pairs: BTreeMap<String, (Vec<String>, Vec<String>, usize)> = BTreeMap::new();
    for m in meetings {
        let mine: Vec<String> = m
            .turns
            .iter()
            .filter(|t| is_me(t))
            .flat_map(|t| words(&t.text()))
            .collect();
        if mine.len() < LSM_MIN_MEETING_WORDS {
            continue;
        }
        let mut theirs: HashMap<&str, Vec<String>> = HashMap::new();
        for t in m.turns.iter().filter(|t| !is_me(t) && named(&t.speaker)) {
            theirs
                .entry(t.speaker.as_str())
                .or_default()
                .extend(words(&t.text()));
        }
        for (who, ws) in theirs {
            if ws.len() < LSM_MIN_MEETING_WORDS {
                continue;
            }
            let e = pairs.entry(who.to_string()).or_default();
            e.0.extend(mine.iter().cloned());
            e.1.extend(ws);
            e.2 += 1;
        }
    }
    let mut out: Vec<StyleMatch> = pairs
        .into_iter()
        .filter(|(_, (a, b, _))| a.len() >= LSM_MIN_WORDS && b.len() >= LSM_MIN_WORDS)
        .map(|(person, (a, b, n))| StyleMatch {
            lsm: round(lsm(&a, &b), 3),
            person,
            meetings: n,
            my_words: a.len(),
            their_words: b.len(),
        })
        .collect();
    out.sort_by(|a, b| b.lsm.total_cmp(&a.lsm));
    out
}

fn slots(ms: &[&MeetingNumbers], key: impl Fn(&MeetingNumbers) -> String) -> Vec<Slot> {
    // key -> (words, turns, questions, meetings), in first-seen order of the sorted keys
    let mut by: BTreeMap<String, (usize, usize, usize, usize)> = BTreeMap::new();
    for m in ms {
        let e = by.entry(key(m)).or_default();
        e.0 += m.my_words;
        e.1 += m.my_turns;
        e.2 += m.my_questions;
        e.3 += 1;
    }
    by.into_iter()
        .map(|(at, (w, t, q, n))| Slot {
            at,
            meetings: n,
            words_per_turn: round(w as f64 / t.max(1) as f64, 1),
            questions_per_1000: round(1000.0 * q as f64 / w.max(1) as f64, 1),
        })
        .collect()
}

/// The numbers for "Wer du bist", over `all` meetings.
pub fn lasting(all: &[MeetingText]) -> Lasting {
    let per: Vec<MeetingNumbers> = all.iter().filter_map(meeting).collect();
    let refs: Vec<&MeetingNumbers> = per.iter().collect();
    let mut by_hour = slots(&refs, |m| format!("{:02}", m.hour));
    for s in &mut by_hour {
        s.at = s.at.trim_start_matches('0').to_string();
        if s.at.is_empty() {
            s.at = "0".into();
        }
    }
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let mut by_weekday = slots(&refs, |m| m.weekday.clone());
    by_weekday.sort_by_key(|s| DAYS.iter().position(|d| *d == s.at).unwrap_or(7));
    let with_me: Vec<&MeetingText> = all.iter().collect();
    Lasting {
        usual: totals(&refs),
        lsm: style_matches(&with_me),
        by_hour,
        by_weekday,
        method: METHOD.into(),
    }
}

/// The numbers for "Diese Woche": `week` (the week's meetings) against
/// `all`.
pub fn week(week: &[&MeetingText], all: &[MeetingText]) -> Week {
    let per_week: Vec<MeetingNumbers> = week.iter().filter_map(|m| meeting(m)).collect();
    let per_all: Vec<MeetingNumbers> = all.iter().filter_map(meeting).collect();
    Week {
        week: totals(&per_week.iter().collect::<Vec<_>>()),
        usual: totals(&per_all.iter().collect::<Vec<_>>()),
        meetings: per_week,
        method: METHOD.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coach::turns;
    use sokki_index::coach::{RecentMeeting, TurnLine};

    fn line(s: i64, sp: &str, me: bool, text: &str) -> TurnLine {
        TurnLine {
            start_ms: s,
            end_ms: s + 4_000,
            speaker: sp.into(),
            speaker_id: Some(format!("s-{sp}")),
            person_id: Some(if me { "me".into() } else { sp.to_lowercase() }),
            text: text.into(),
        }
    }

    fn meeting_of(id: &str, started_ms: i64, lines: Vec<TurnLine>) -> MeetingText {
        MeetingText {
            meeting: RecentMeeting {
                id: id.into(),
                title: Some(format!("Runde {id}")),
                started_ms: Some(started_ms),
            },
            turns: turns(&lines),
        }
    }

    #[test]
    fn same_words_match_fully_and_other_words_less() {
        let a = words("ich glaube, dass wir das mit der Druckerei einfach mal so machen");
        assert!((lsm(&a, &a) - 1.0).abs() < 1e-3);
        let b = words("Lieferzeiten Druckerei Fotos Agentur Budget Termin");
        assert!(lsm(&a, &b) < 0.5, "{}", lsm(&a, &b));
    }

    #[test]
    fn a_meeting_counts_talk_share_questions_and_named_people() {
        let m = meeting_of(
            "m1",
            1_764_576_000_000,
            vec![
                line(
                    0,
                    "Jonas",
                    false,
                    "Wer schickt die Dateien an die Druckerei",
                ),
                line(
                    5_000,
                    "Mara",
                    true,
                    "Mach ich. Brauchst du noch was? Oder Lena?",
                ),
                line(9_000, "Speaker 3", false, "Ja"),
            ],
        );
        let n = super::meeting(&m).unwrap();
        assert_eq!(n.my_words, 8);
        assert_eq!(n.all_words, 7 + 8 + 1);
        assert_eq!(n.my_questions, 2);
        assert_eq!(n.my_turns, 1);
        assert_eq!(
            n.people,
            vec!["Jonas".to_string()],
            "unnamed speakers are left out"
        );
        assert!((n.talk_share - 0.5).abs() < 1e-3);
        // Without the person: nothing.
        let other = meeting_of("m2", 0, vec![line(0, "Jonas", false, "Hallo")]);
        assert!(super::meeting(&other).is_none());
    }

    #[test]
    fn lsm_needs_enough_words_on_both_sides() {
        let me =
            "ich glaube, dass wir das mit der Druckerei einfach mal so machen und dann schauen wir";
        let jonas =
            "das ist eine gute Idee und ich mache dann die Fotos mit der Agentur, wenn es passt";
        let many = |sp: &str, me_: bool, text: &str, from: i64| -> Vec<TurnLine> {
            (0..12)
                .map(|k| line(from + k * 10_000, sp, me_, text))
                .collect()
        };
        let mut lines = many("Mara", true, me, 0);
        lines.extend(many("Jonas", false, jonas, 200_000));
        lines.push(line(400_000, "Lea", false, "Kurz von mir: passt."));
        // 12 turns × 16–17 words ≈ 200 words each per meeting: five
        // meetings make 800+.
        let ms: Vec<MeetingText> = (0..5)
            .map(|k| {
                meeting_of(
                    &format!("m{k}"),
                    1_764_576_000_000 + k * 86_400_000,
                    lines.clone(),
                )
            })
            .collect();
        let refs: Vec<&MeetingText> = ms.iter().collect();
        let out = style_matches(&refs);
        assert_eq!(out.len(), 1, "Lea said too little: {out:?}");
        assert_eq!(out[0].person, "Jonas");
        assert_eq!(out[0].meetings, 5);
        assert!(out[0].lsm > 0.5 && out[0].lsm <= 1.0);
        // Too few meetings: none.
        assert!(style_matches(&refs[..2]).is_empty());
    }

    #[test]
    fn lasting_and_week_numbers() {
        let at = |day: i64, hour: i64| 1_764_547_200_000 + day * 86_400_000 + hour * 3_600_000;
        let ms = vec![
            meeting_of(
                "a",
                at(0, 9),
                vec![
                    line(0, "Mara", true, "Was brauchst du? Wann?"),
                    line(5_000, "Jonas", false, "Morgen früh wäre gut für mich"),
                ],
            ),
            meeting_of(
                "b",
                at(1, 14),
                vec![
                    line(0, "Mara", true, "Das mache ich heute noch fertig"),
                    line(5_000, "Lea", false, "Super danke"),
                ],
            ),
        ];
        let l = lasting(&ms);
        assert_eq!(l.usual.meetings, 2);
        assert_eq!(l.usual.questions_per_meeting, 1.0);
        assert_eq!(l.by_hour.iter().map(|s| s.meetings).sum::<usize>(), 2);
        assert_eq!(l.by_weekday.len(), 2);
        assert!(l.method.contains("Ireland et al. 2011"));
        let w = week(&[&ms[1]], &ms);
        assert_eq!(w.week.meetings, 1);
        assert_eq!(w.usual.meetings, 2);
        assert_eq!(w.meetings[0].id, "b");
        assert_eq!(w.week.questions_per_meeting, 0.0);
        let json = serde_json::to_string(&w).unwrap();
        assert!(json.contains("\"median_talk_share\""));
    }
}
