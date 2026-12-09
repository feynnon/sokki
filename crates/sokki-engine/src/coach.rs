//! What the coach's pages share: a meeting's transcript lines merged into
//! numbered turns, where a quote sits in a turn, and how much of the
//! model's context one request may use (`crate::profile`, `crate::talk`).
//!
//! The coach used to read every meeting on its own and mark conversation
//! patterns ("Belege", margin notes). Robin dropped that on 8 Dec 2026: the
//! Coach keeps only "Wer du bist" and "Diese Woche"
//! (docs/research/coach-2026-11.md, "Only the two pages"). Marks written
//! before stay in each meeting's `coach.jsonl` and the index
//! (`sokki_index::coach`); nothing writes new ones.

use sokki_index::coach::TurnLine;
use sokki_index::items::{normalize, verify_quote, TurnRef};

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


/// The tokens one request may use: the context minus room for the answer.
pub fn budget(cfg: &meeting_core::summary::LlmConfig) -> usize {
    cfg.context_tokens
        .saturating_sub(cfg.max_output_tokens.min(cfg.context_tokens / 4))
        .max(2_000)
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
    fn turns_merge_one_speakers_segments() {
        let t = turns(&meeting());
        assert_eq!(t.len(), 4);
        assert_eq!(t[0].text(), "Okay. Und wer schickt die Dateien?");
        assert_eq!(t[3].segments.len(), 2);
        assert_eq!(t[3].start_ms, 70_000);
        // At most six segments per turn.
        let long: Vec<TurnLine> = (0..8)
            .map(|k| line(3_600_000 + k * 1000, "Kai", "Ja und dann."))
            .collect();
        let t = turns(&long);
        assert_eq!(
            t.iter().map(|t| t.segments.len()).collect::<Vec<_>>(),
            vec![6, 2]
        );
    }

    #[test]
    fn a_quote_is_found_in_its_turn_only() {
        let t = turns(&meeting());
        assert_eq!(quote_at(&t[3], "was brauchst du von mir"), Some(72_000));
        assert_eq!(quote_at(&t[3], "Mach ich"), None);
        assert_eq!(quote_at(&t[3], ""), None);
    }
}
