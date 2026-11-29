//! Due dates for tasks, read from the task's own words ("bis Freitag",
//! "tomorrow") and worked out from the day of the meeting. The summary
//! keeps a stated deadline in the task's text (`summary.rs`: "including its
//! deadline if one was stated"), so no model is involved.
//!
//! Only the kinds of phrase real tasks used (58 tasks on Robin's Mac, 29 Nov
//! 2026; docs/research/memory-index-data-review-2026-11.md): a weekday after
//! bis/am/by/on/until, heute/today, morgen/tomorrow, diese Woche/this week,
//! and a written date (5.12., 5.12.2026, 2026-12-05). Anything else gets no
//! due date rather than a guess ("14 Tage", "monatlich", "last week").

use chrono::{Datelike, Duration, NaiveDate, Weekday};

/// A task's due date and the words it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    /// The phrase as the task writes it, e.g. "bis Freitag".
    pub text: String,
    pub date: NaiveDate,
}

struct Word<'a> {
    /// Lower case, without surrounding punctuation.
    w: String,
    start: usize,
    end: usize,
    raw: &'a str,
}

fn words(text: &str) -> Vec<Word<'_>> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        let part = c.is_alphanumeric() || matches!(c, '.' | '-' | '/');
        match (part, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                let raw = &text[s..i];
                // "Freitag." and "-Freitag": the word, not its punctuation;
                // "5.12." keeps its dots.
                let trimmed = raw.trim_matches(|c: char| c == '-' || c == '/');
                let trimmed = if trimmed.chars().any(|c| c.is_ascii_digit()) {
                    trimmed
                } else {
                    trimmed.trim_end_matches('.')
                };
                if !trimmed.is_empty() {
                    let off = raw.find(trimmed).unwrap_or(0);
                    out.push(Word {
                        w: trimmed.to_lowercase(),
                        start: s + off,
                        end: s + off + trimmed.len(),
                        raw: trimmed,
                    });
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

fn weekday(w: &str) -> Option<Weekday> {
    Some(match w {
        "montag" | "monday" => Weekday::Mon,
        "dienstag" | "tuesday" => Weekday::Tue,
        "mittwoch" | "wednesday" => Weekday::Wed,
        "donnerstag" | "thursday" => Weekday::Thu,
        "freitag" | "friday" => Weekday::Fri,
        "samstag" | "saturday" | "sonnabend" => Weekday::Sat,
        "sonntag" | "sunday" => Weekday::Sun,
        _ => return None,
    })
}

/// Words before a weekday that make it a deadline ("bis Freitag", "am
/// Montag", "by Friday").
const BEFORE_WEEKDAY: &[&str] = &["bis", "am", "zum", "by", "on", "until", "before", "due"];
/// Between those and the weekday ("bis nächsten Freitag", "by next Friday").
const NEXT: &[&str] = &["nächsten", "nächster", "nächste", "kommenden", "kommender", "next", "this", "diesen"];

/// The first day after `from` that is a `day` (one to seven days later).
fn next_weekday(from: NaiveDate, day: Weekday) -> NaiveDate {
    let ahead = (day.num_days_from_monday() as i64 - from.weekday().num_days_from_monday() as i64)
        .rem_euclid(7);
    from + Duration::days(if ahead == 0 { 7 } else { ahead })
}

/// The Friday of `from`'s week, or its Sunday once Friday has passed.
fn end_of_week(from: NaiveDate) -> NaiveDate {
    let monday = from - Duration::days(from.weekday().num_days_from_monday() as i64);
    let friday = monday + Duration::days(4);
    if from <= friday {
        friday
    } else {
        monday + Duration::days(6)
    }
}

/// "5.12.", "05.12.2026", "5.12.26" or "2026-12-05". A date without a year
/// more than a week before `from` is next year's.
fn written_date(w: &str, from: NaiveDate) -> Option<NaiveDate> {
    if let Ok(d) = NaiveDate::parse_from_str(w, "%Y-%m-%d") {
        return Some(d);
    }
    let parts: Vec<&str> = w.trim_end_matches('.').split('.').collect();
    let num = |s: &str| -> Option<u32> {
        (!s.is_empty() && s.len() <= 4 && s.chars().all(|c| c.is_ascii_digit()))
            .then(|| s.parse().ok())
            .flatten()
    };
    let (day, month, year) = match parts.as_slice() {
        [d, m] if w.ends_with('.') => (num(d)?, num(m)?, None),
        [d, m, y] => (num(d)?, num(m)?, Some(num(y)?)),
        _ => return None,
    };
    if !(1..=31).contains(&day) || !(1..=12).contains(&month) {
        return None;
    }
    match year {
        Some(y) => {
            let y = if y < 100 { 2000 + y as i32 } else { y as i32 };
            NaiveDate::from_ymd_opt(y, month, day)
        }
        None => {
            let this = NaiveDate::from_ymd_opt(from.year(), month, day)?;
            if this < from - Duration::days(7) {
                NaiveDate::from_ymd_opt(from.year() + 1, month, day)
            } else {
                Some(this)
            }
        }
    }
}

/// The due date in `task`, a task from a meeting on `said_on`. The first
/// phrase in the text counts.
pub fn parse(task: &str, said_on: NaiveDate) -> Option<Due> {
    let ws = words(task);
    let phrase = |a: usize, b: usize| task[ws[a].start..ws[b].end].to_string();
    for i in 0..ws.len() {
        let w = ws[i].w.as_str();
        let prev = i.checked_sub(1).map(|k| ws[k].w.as_str());
        if let Some(d) = written_date(w, said_on) {
            let from = match prev {
                Some(p) if BEFORE_WEEKDAY.contains(&p) => i - 1,
                _ => i,
            };
            return Some(Due { text: phrase(from, i), date: d });
        }
        if let Some(day) = weekday(w) {
            let (mut k, mut ok) = (i, false);
            if let Some(p) = prev {
                if NEXT.contains(&p) && i >= 2 && BEFORE_WEEKDAY.contains(&ws[i - 2].w.as_str()) {
                    (k, ok) = (i - 2, true);
                } else if BEFORE_WEEKDAY.contains(&p) {
                    (k, ok) = (i - 1, true);
                }
            }
            if ok {
                return Some(Due { text: phrase(k, i), date: next_weekday(said_on, day) });
            }
            continue;
        }
        match w {
            "heute" | "today" => {
                return Some(Due { text: ws[i].raw.to_string(), date: said_on });
            }
            // "heute Morgen", "am Morgen": the morning, not tomorrow.
            "morgen" if !matches!(prev, Some("heute" | "gestern" | "am" | "jeden" | "guten" | "den")) => {
                return Some(Due { text: ws[i].raw.to_string(), date: said_on + Duration::days(1) });
            }
            "tomorrow" => {
                return Some(Due { text: ws[i].raw.to_string(), date: said_on + Duration::days(1) });
            }
            "woche" | "week" if matches!(prev, Some("diese" | "dieser" | "this")) => {
                let from = if i >= 2 && matches!(ws[i - 2].w.as_str(), "in" | "bis" | "by") { i - 2 } else { i - 1 };
                return Some(Due { text: phrase(from, i), date: end_of_week(said_on) });
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn due(task: &str, on: &str) -> Option<(String, String)> {
        parse(task, d(on)).map(|x| (x.text, x.date.to_string()))
    }

    #[test]
    fn the_kinds_of_phrase_real_tasks_used() {
        // Made-up tasks in the shapes real ones had. Wednesday 18 Nov 2026.
        assert_eq!(
            due("Die Preisliste bis Freitag prüfen und an das Team schicken.", "2026-11-18"),
            Some(("bis Freitag".into(), "2026-11-20".into()))
        );
        assert_eq!(
            due("Am Freitag den Entwurf für das Plakat zeigen.", "2026-11-18"),
            Some(("Am Freitag".into(), "2026-11-20".into()))
        );
        // Friday 20 Nov: Monday is the 23rd.
        assert_eq!(
            due("Den Prototyp aufsetzen. Ziel: Am Montag fertig.", "2026-11-20"),
            Some(("Am Montag".into(), "2026-11-23".into()))
        );
        assert_eq!(
            due("Den Raum für heute um 15 Uhr buchen statt für gestern.", "2026-11-20"),
            Some(("heute".into(), "2026-11-20".into()))
        );
        // Monday 23 Nov.
        assert_eq!(
            due("Call the printer this week about the quote from last week.", "2026-11-23"),
            Some(("this week".into(), "2026-11-27".into()))
        );
        assert_eq!(
            due("Brief the design team in the stand-up tomorrow.", "2026-11-23"),
            Some(("tomorrow".into(), "2026-11-24".into()))
        );
        assert_eq!(
            due("Fix the export today and ship it today.", "2026-11-24"),
            Some(("today".into(), "2026-11-24".into()))
        );
    }

    #[test]
    fn what_is_not_a_deadline() {
        for t in [
            "Hotels vergleichen (max. 3h Fahrt, 80€ pro Nacht für 10 Tage).",
            "Feedbackrunden einführen (z.B. monatlich oder wöchentlich).",
            "Die Folien an Tom Muster wieder senden.",
            "Review the pull request for the export.",
            "Das Gespräch von heute Morgen zusammenfassen",
            "Freitag ist frei",
            "Version 2.0 testen",
        ] {
            // "heute" in "heute Morgen" is still today; the rest has none.
            if t.contains("heute") {
                assert_eq!(due(t, "2026-11-20").unwrap().0, "heute", "{t}");
            } else {
                assert_eq!(due(t, "2026-11-20"), None, "{t}");
            }
        }
    }

    #[test]
    fn weekdays_dates_and_weeks() {
        // Said on a Friday: "bis Freitag" is next Friday.
        assert_eq!(due("bis Freitag", "2026-11-20").unwrap().1, "2026-11-27");
        assert_eq!(due("bis nächsten Dienstag", "2026-11-20").unwrap(), ("bis nächsten Dienstag".into(), "2026-11-24".into()));
        assert_eq!(due("by next Friday", "2026-11-18").unwrap().1, "2026-11-20");
        assert_eq!(due("Angebot bis 5.12. schicken", "2026-11-20").unwrap(), ("bis 5.12.".into(), "2026-12-05".into()));
        assert_eq!(due("Abgabe 15.01.2027", "2026-11-20").unwrap().1, "2027-01-15");
        // No year, long past: next year's.
        assert_eq!(due("bis 10.1.", "2026-11-20").unwrap().1, "2027-01-10");
        assert_eq!(due("due 2026-12-01", "2026-11-20").unwrap().1, "2026-12-01");
        assert_eq!(due("morgen anrufen", "2026-11-20").unwrap().1, "2026-11-21");
        // Diese Woche on a Saturday: that Sunday.
        assert_eq!(due("noch diese Woche", "2026-11-21").unwrap(), ("diese Woche".into(), "2026-11-22".into()));
        assert_eq!(due("bis diese Woche", "2026-11-18").unwrap(), ("bis diese Woche".into(), "2026-11-20".into()));
        assert_eq!(due("Am 32.13. nichts", "2026-11-20"), None);
    }
}
