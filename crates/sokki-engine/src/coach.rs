//! The coach: reads one meeting's transcript with the language model the
//! person set for summaries and marks moments where someone showed a
//! conversation pattern (docs/research/coach-2026-11.md, rounds 5 and 6).
//!
//! - Every speaker is read, not only the person. Text and turn times only:
//!   no voice, no emotion, no score.
//! - One request per meeting (a meeting too long for the model's context is
//!   read in parts, each with the same turn numbers).
//! - The model answers `{"marks":[{"i","code","quote"}]}`. Code keeps a mark
//!   only when its quote is in that turn, word for word (case and
//!   punctuation aside, `sokki_index::items`), and drops the rest.
//! - The marks go to `coach.jsonl` next to the meeting's audio
//!   (`sokki_index::coach`), an empty file when nothing was found, so a
//!   meeting is read once.

use anyhow::{bail, Context, Result};
use serde_json::Value;
use sokki_index::coach::{self as store, CoachMark, TurnLine};
use sokki_index::items::{normalize, verify_quote, TurnRef};
use std::path::Path;

/// The prompt, exactly as tested on made-up and real meetings
/// (`$SOKKI_EVALS/coach-gottman-synth/prompt_work.txt`, round 6). The
/// transcript follows it.
pub const PROMPT: &str = "Du bist ein erfahrener Kommunikationscoach und liest ein automatisch erstelltes Transkript eines Arbeitsmeetings (Erkennungsfehler und falsche Sprecherzuordnung möglich). Finde Stellen, an denen eine Person ein typisches Gesprächsmuster zeigt. Im Arbeitsalltag sind diese Muster meist leise und höflich, nicht laut: markiere auch die milden Formen, aber nur, wenn die Stelle es wirklich zeigt. Höchstens ein Code pro Redebeitrag.

Codes:
- criticism: Kritik an der Person statt am Verhalten, auch milde („du machst das halt immer so“).
- contempt: Spitze, Sarkasmus, Herablassung, Augenrollen in Worten.
- defensiveness: rechtfertigt sich oder schiebt zurück, statt auf die Sache einzugehen („ja, aber ich hatte ja …“).
- stonewalling: zieht sich zurück, weicht aus, antwortet leer, während der andere etwas will.
- harsh_startup: eröffnet ein Thema mit Vorwurf.
- repair: entschärft, lenkt zurück, gibt Recht, entschuldigt sich, übernimmt Mitverantwortung, Humor in angespannter Lage.
- turning_toward: geht interessiert oder wertschätzend auf Idee, Anliegen oder Leistung des anderen ein.
- takes_task: zieht eine Aufgabe sofort an sich, obwohl jemand anderes sie übernehmen könnte oder angeboten hat.
- delegates: gibt eine Aufgabe bewusst ab oder lädt jemand konkret ein, sie zu übernehmen.
- steers: lenkt das Gespräch an sich, unterbricht, legt Richtung oder Ergebnis fest, bevor andere fertig sind.
- hedged_point: bringt einen wichtigen Punkt so vorsichtig oder verschachtelt, dass er untergeht.
- opinion_not_question: antwortet auf eine Idee anderer sofort mit eigener Meinung statt erst nachzufragen.
- good_question: stellt eine offene, echte Frage, die den anderen weiterdenken lässt.

Nicht markieren: normale Sachdiskussion, begründeter Widerspruch, Organisatorisches, kurze Rückmeldungen wie „ja“, „genau“, „mhm“.

Antworte nur mit JSON: {\"marks\":[{\"i\":<index>,\"code\":\"<code>\",\"quote\":\"<wörtliches Zitat aus dem Beitrag>\"}]}. Leere Liste, wenn nichts klar ist.

Transkript:
";

/// Consecutive segments of one speaker merged into one turn, at most this
/// many (as tested).
pub const MAX_SEGMENTS_PER_TURN: usize = 6;

/// One numbered turn of the prompt's transcript.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub i: usize,
    pub start_ms: i64,
    pub speaker: String,
    pub speaker_id: Option<String>,
    pub person_id: Option<String>,
    /// The merged segments: (start, end, text).
    pub segments: Vec<(i64, i64, String)>,
}

impl Turn {
    pub fn text(&self) -> String {
        self.segments
            .iter()
            .map(|s| s.2.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Merges the index's turn lines into the prompt's turns.
pub fn turns(lines: &[TurnLine]) -> Vec<Turn> {
    let mut out: Vec<Turn> = Vec::new();
    for l in lines.iter().filter(|l| !l.text.trim().is_empty()) {
        if let Some(last) = out.last_mut() {
            if last.speaker == l.speaker && last.segments.len() < MAX_SEGMENTS_PER_TURN {
                last.segments.push((l.start_ms, l.end_ms, l.text.clone()));
                continue;
            }
        }
        out.push(Turn {
            i: out.len(),
            start_ms: l.start_ms,
            speaker: l.speaker.clone(),
            speaker_id: l.speaker_id.clone(),
            person_id: l.person_id.clone(),
            segments: vec![(l.start_ms, l.end_ms, l.text.clone())],
        });
    }
    out
}

/// `[i] mm:ss Speaker: text`, one turn per line (minutes run past 59).
pub fn transcript(turns: &[Turn]) -> String {
    turns
        .iter()
        .map(|t| {
            format!(
                "[{}] {:02}:{:02} {}: {}",
                t.i,
                t.start_ms / 60_000,
                t.start_ms / 1000 % 60,
                t.speaker,
                t.text()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Splits the turns into parts whose prompt fits `budget_tokens`; one part
/// when the whole meeting fits.
pub fn parts(turns: &[Turn], budget_tokens: usize) -> Vec<&[Turn]> {
    let room = budget_tokens
        .saturating_sub(meeting_core::lang::estimate_tokens(PROMPT))
        .max(500);
    let mut out = Vec::new();
    let mut from = 0;
    let mut used = 0;
    for (k, t) in turns.iter().enumerate() {
        let line = meeting_core::lang::estimate_tokens(&transcript(std::slice::from_ref(t))) + 1;
        if k > from && used + line > room {
            out.push(&turns[from..k]);
            from = k;
            used = 0;
        }
        used += line;
    }
    if from < turns.len() {
        out.push(&turns[from..]);
    }
    out
}

/// A mark as the model proposed it.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposed {
    pub i: usize,
    pub code: String,
    pub quote: String,
}

/// Reads the model's answer: the JSON object with `marks`, wherever it is
/// in the text (fences, a sentence before or after).
pub fn parse(answer: &str) -> Result<Vec<Proposed>> {
    let value = find_json(answer).context("no JSON with \"marks\" in the answer")?;
    let Some(list) = value.get("marks").and_then(Value::as_array) else {
        bail!("the answer has no \"marks\" list");
    };
    let mut out = Vec::new();
    for m in list {
        let i = match m.get("i") {
            Some(Value::Number(n)) => n.as_u64().map(|v| v as usize),
            Some(Value::String(s)) => s.trim().trim_matches(['[', ']']).parse().ok(),
            _ => None,
        };
        let code = m.get("code").and_then(Value::as_str).unwrap_or_default();
        let quote = m.get("quote").and_then(Value::as_str).unwrap_or_default();
        if let Some(i) = i {
            out.push(Proposed {
                i,
                code: code.trim().to_string(),
                quote: quote.trim().to_string(),
            });
        }
    }
    Ok(out)
}

fn find_json(text: &str) -> Option<Value> {
    // The widest object first, then each "{" from the left.
    let end = text.rfind('}')?;
    for (start, _) in text.match_indices('{') {
        if start >= end {
            break;
        }
        if let Ok(v) = serde_json::from_str::<Value>(&text[start..=end]) {
            if v.get("marks").is_some() {
                return Some(v);
            }
        }
        // A closing brace before the last one (text with braces after the JSON).
        for (close, _) in text[start..end].rmatch_indices('}') {
            if let Ok(v) = serde_json::from_str::<Value>(&text[start..=start + close]) {
                if v.get("marks").is_some() {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// Why proposed marks were dropped.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dropped {
    /// A code the prompt doesn't have.
    pub unknown_code: usize,
    /// A turn number that isn't in the transcript.
    pub no_turn: usize,
    /// The quote is not in that turn.
    pub quote_not_found: usize,
    /// A second code on one turn (the prompt allows one).
    pub second_on_turn: usize,
}

impl Dropped {
    pub fn total(&self) -> usize {
        self.unknown_code + self.no_turn + self.quote_not_found + self.second_on_turn
    }
}

/// Keeps the proposed marks whose quote is in their turn, with the time of
/// the segment where the quote is.
pub fn verify(
    turns: &[Turn],
    proposed: &[Proposed],
    model: &str,
    created_at: &str,
) -> (Vec<CoachMark>, Dropped) {
    let mut kept: Vec<CoachMark> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut dropped = Dropped::default();
    for p in proposed {
        if !store::is_code(&p.code) {
            dropped.unknown_code += 1;
            continue;
        }
        let Some(turn) = turns.iter().find(|t| t.i == p.i) else {
            dropped.no_turn += 1;
            continue;
        };
        let Some(at_ms) = quote_at(turn, &p.quote) else {
            dropped.quote_not_found += 1;
            continue;
        };
        if !seen.insert(p.i) {
            dropped.second_on_turn += 1;
            continue;
        }
        kept.push(CoachMark {
            code: p.code.clone(),
            at_ms,
            speaker: turn.speaker.clone(),
            speaker_id: turn.speaker_id.clone(),
            person_id: turn.person_id.clone(),
            quote: p.quote.clone(),
            model: model.to_string(),
            created_at: created_at.to_string(),
            feedback: None,
        });
    }
    (kept, dropped)
}

/// Where in the turn the quote starts, if it is there word for word.
pub(crate) fn quote_at(turn: &Turn, quote: &str) -> Option<i64> {
    let q = normalize(quote);
    if q.is_empty() || !normalize(&turn.text()).contains(&q) {
        return None;
    }
    let refs: Vec<TurnRef> = turn
        .segments
        .iter()
        .map(|(s, e, t)| TurnRef {
            start_ms: *s,
            end_ms: *e,
            text: t,
        })
        .collect();
    let end = turn
        .segments
        .iter()
        .map(|s| s.1)
        .max()
        .unwrap_or(turn.start_ms);
    // In one segment or across two; across more, the turn's start.
    Some(
        verify_quote(
            &refs,
            quote,
            turn.start_ms,
            (end - turn.start_ms).max(0) + 1,
        )
        .unwrap_or(turn.start_ms),
    )
}

/// What reading one meeting gave.
#[derive(Debug, Clone, Default)]
pub struct Outcome {
    pub marks: Vec<CoachMark>,
    pub proposed: usize,
    pub dropped: Dropped,
    pub requests: usize,
    pub turns: usize,
}

/// Reads the turns with `chat(system, user)`: the prompt, then the
/// transcript (in parts when it doesn't fit `budget_tokens`).
pub fn analyze(
    turns: &[Turn],
    chat: &mut dyn FnMut(&str, &str) -> Result<String>,
    budget_tokens: usize,
    model: &str,
    created_at: &str,
) -> Result<Outcome> {
    let mut out = Outcome {
        turns: turns.len(),
        ..Outcome::default()
    };
    for part in parts(turns, budget_tokens) {
        let answer = chat(PROMPT, &transcript(part))?;
        out.requests += 1;
        let proposed = parse(&answer)?;
        out.proposed += proposed.len();
        let (kept, dropped) = verify(turns, &proposed, model, created_at);
        out.marks.extend(kept);
        out.dropped.unknown_code += dropped.unknown_code;
        out.dropped.no_turn += dropped.no_turn;
        out.dropped.quote_not_found += dropped.quote_not_found;
        out.dropped.second_on_turn += dropped.second_on_turn;
    }
    out.marks.sort_by_key(|m| m.at_ms);
    Ok(out)
}

/// The tokens one request may use: the context minus room for the answer.
pub fn budget(cfg: &meeting_core::summary::LlmConfig) -> usize {
    cfg.context_tokens
        .saturating_sub(cfg.max_output_tokens.min(cfg.context_tokens / 4))
        .max(2_000)
}

/// Reads one indexed meeting and writes its `coach.jsonl` into
/// `meeting_dir`. Nothing is written when the model fails, so the meeting
/// is read again later.
pub fn run_meeting(
    ix: &sokki_index::Index,
    meeting_id: &str,
    meeting_dir: &Path,
    chat: &mut dyn FnMut(&str, &str) -> Result<String>,
    budget_tokens: usize,
    model: &str,
) -> Result<Outcome> {
    let lines = store::meeting_turns(ix, meeting_id)?;
    let turns = turns(&lines);
    let created_at = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
    let out = if turns.is_empty() {
        Outcome::default()
    } else {
        analyze(&turns, chat, budget_tokens, model, &created_at)?
    };
    store::write_marks(meeting_dir, &out.marks)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(s: i64, sp: &str, text: &str) -> TurnLine {
        TurnLine {
            start_ms: s,
            end_ms: s + 4_000,
            speaker: sp.into(),
            speaker_id: Some(format!("s-{sp}")),
            person_id: Some(sp.to_lowercase()),
            text: text.into(),
        }
    }

    fn meeting() -> Vec<TurnLine> {
        vec![
            line(0, "Jonas", "Okay."),
            line(2_000, "Jonas", "Und wer schickt die Dateien?"),
            line(5_000, "Mara", "Mach ich, ich hab ja eh die Druckerei."),
            line(
                65_000,
                "Lena",
                "Ich kann bei der Agentur wegen der Fotos fragen.",
            ),
            line(70_000, "Mara", "Super."),
            line(72_000, "Mara", "Was brauchst du von mir dafür?"),
        ]
    }

    #[test]
    fn the_prompt_is_the_tested_one() {
        assert!(PROMPT.starts_with("Du bist ein erfahrener Kommunikationscoach"));
        assert!(PROMPT.ends_with("Transkript:\n"));
        for code in sokki_index::coach::CODES {
            assert!(PROMPT.contains(&format!("- {code}: ")), "{code}");
        }
        // The tested file, when this Mac has it (never in the repo).
        let file = std::env::var("SOKKI_EVALS")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| {
                std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default())
                    .join("sokki-evals")
            })
            .join("coach-gottman-synth/prompt_work.txt");
        if let Ok(tested) = std::fs::read_to_string(file) {
            assert_eq!(PROMPT.trim_end(), tested.trim_end());
        }
    }

    #[test]
    fn turns_merge_one_speakers_segments() {
        let t = turns(&meeting());
        assert_eq!(t.len(), 4);
        assert_eq!(t[0].text(), "Okay. Und wer schickt die Dateien?");
        assert_eq!(t[3].segments.len(), 2);
        assert_eq!(
            transcript(&t),
            "[0] 00:00 Jonas: Okay. Und wer schickt die Dateien?\n\
             [1] 00:05 Mara: Mach ich, ich hab ja eh die Druckerei.\n\
             [2] 01:05 Lena: Ich kann bei der Agentur wegen der Fotos fragen.\n\
             [3] 01:10 Mara: Super. Was brauchst du von mir dafür?"
        );
        // At most six segments per turn; minutes go past 59.
        let long: Vec<TurnLine> = (0..8)
            .map(|k| line(3_600_000 + k * 1000, "Kai", "Ja und dann."))
            .collect();
        let t = turns(&long);
        assert_eq!(
            t.iter().map(|t| t.segments.len()).collect::<Vec<_>>(),
            vec![6, 2]
        );
        assert!(transcript(&t).starts_with("[0] 60:00 Kai:"));
    }

    #[test]
    fn a_long_meeting_is_read_in_parts() {
        let lines: Vec<TurnLine> = (0..400)
            .map(|k| {
                line(
                    k * 10_000,
                    if k % 2 == 0 { "Mara" } else { "Jonas" },
                    "Wir sollten das Angebot der Druckerei bis Freitag noch einmal prüfen.",
                )
            })
            .collect();
        let t = turns(&lines);
        assert_eq!(parts(&t, 1_000_000).len(), 1);
        let p = parts(&t, 3_000);
        assert!(p.len() > 2);
        assert_eq!(p.iter().map(|x| x.len()).sum::<usize>(), 400);
        assert_eq!(p[1][0].i, p[0].len(), "turn numbers stay global");
    }

    #[test]
    fn the_answer_is_found_in_junk() {
        let a = "Hier ist das Ergebnis:\n```json\n{\"marks\":[{\"i\":1,\"code\":\"takes_task\",\"quote\":\"Mach ich\"},{\"i\":\"3\",\"code\":\"good_question\",\"quote\":\"Was brauchst du von mir dafür?\"}]}\n```\nViel Erfolg! {Ende}";
        let p = parse(a).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(
            p[1],
            Proposed {
                i: 3,
                code: "good_question".into(),
                quote: "Was brauchst du von mir dafür?".into()
            }
        );
        assert_eq!(parse("{\"marks\":[]}").unwrap(), vec![]);
        assert!(parse("Keine Muster gefunden.").is_err());
        assert!(parse("{\"result\": 1}").is_err());
    }

    #[test]
    fn a_made_up_quote_is_dropped() {
        let t = turns(&meeting());
        let proposed = vec![
            Proposed {
                i: 1,
                code: "takes_task".into(),
                quote: "mach ich, ich hab ja EH die Druckerei".into(),
            },
            // Not said by anyone.
            Proposed {
                i: 2,
                code: "delegates".into(),
                quote: "Lena, magst du das übernehmen?".into(),
            },
            // Said, but in another turn.
            Proposed {
                i: 0,
                code: "steers".into(),
                quote: "Was brauchst du von mir dafür?".into(),
            },
            // The second segment of turn 3: its own time.
            Proposed {
                i: 3,
                code: "good_question".into(),
                quote: "Was brauchst du von mir dafür?".into(),
            },
            Proposed {
                i: 3,
                code: "turning_toward".into(),
                quote: "Super.".into(),
            },
            Proposed {
                i: 9,
                code: "repair".into(),
                quote: "Okay.".into(),
            },
            Proposed {
                i: 0,
                code: "rolls_eyes".into(),
                quote: "Okay.".into(),
            },
        ];
        let (kept, dropped) = verify(&t, &proposed, "fake", "2026-11-30T10:00:00+01:00");
        assert_eq!(kept.len(), 2);
        assert_eq!(
            (
                kept[0].code.as_str(),
                kept[0].at_ms,
                kept[0].speaker.as_str()
            ),
            ("takes_task", 5_000, "Mara")
        );
        assert_eq!(kept[1].at_ms, 72_000);
        assert_eq!(kept[1].person_id.as_deref(), Some("mara"));
        assert_eq!(
            dropped,
            Dropped {
                unknown_code: 1,
                no_turn: 1,
                quote_not_found: 2,
                second_on_turn: 1
            }
        );
    }

    #[test]
    fn a_meeting_is_read_once_into_its_file() {
        let t = turns(&meeting());
        let mut calls = Vec::new();
        let mut chat = |system: &str, user: &str| -> Result<String> {
            calls.push((system.to_string(), user.to_string()));
            Ok("{\"marks\":[{\"i\":1,\"code\":\"takes_task\",\"quote\":\"Mach ich\"},{\"i\":2,\"code\":\"criticism\",\"quote\":\"Das hat niemand gesagt\"}]}".into())
        };
        let out = analyze(&t, &mut chat, 100_000, "fake", "2026-11-30T10:00:00+01:00").unwrap();
        assert_eq!(
            (
                out.requests,
                out.proposed,
                out.marks.len(),
                out.dropped.total()
            ),
            (1, 2, 1, 1)
        );
        assert_eq!(calls[0].0, PROMPT);
        assert!(calls[0].1.starts_with("[0] 00:00 Jonas:"));
        let mut failing = |_: &str, _: &str| -> Result<String> { bail!("offline") };
        assert!(analyze(&t, &mut failing, 100_000, "fake", "x").is_err());
    }
}
