//! The transcript of a meeting that is still being processed, so its page
//! can show it before the note is written (Robin, 2026-12-15: "I should be
//! able to … see the transcript already"). Two kinds, in memory only:
//!
//! - right after the stop, what the live transcript heard during the call
//!   (no speakers, `final: false`);
//! - once transcription is done, the real transcript with its speakers, the
//!   one the note will hold (`final: true`), while the summary is written.
//!
//! Gone when processing ends: the note holds it from then on. A restart in
//! between loses it; the page then waits for the note as before.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::Serialize;
use specta::Type;

/// What a processing meeting's page shows as its transcript.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct EarlyTranscript {
    /// Lines as the finished note's transcript reads in the app
    /// ("[00:03] Speaker 2: Hi."); the live kind has no speaker
    /// ("[00:03] Hi.").
    pub text: String,
    /// The real transcript (speakers found); `false`: the live text.
    #[serde(rename = "final")]
    pub is_final: bool,
}

static EARLY: Mutex<Option<HashMap<String, EarlyTranscript>>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut HashMap<String, EarlyTranscript>) -> R) -> R {
    let mut g = EARLY.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

/// The live text heard during the call, kept at the stop.
pub fn set_live(id: &str, lines: &[(f64, String)]) {
    let text = lines
        .iter()
        .filter(|(_, t)| !t.trim().is_empty())
        .map(|(s, t)| format!("[{}] {}", meeting_core::format_mmss(*s), t.trim()))
        .collect::<Vec<_>>()
        .join("\n");
    if text.is_empty() {
        return;
    }
    with(|m| {
        // Never over the real one.
        if !m.get(id).is_some_and(|e| e.is_final) {
            m.insert(
                id.to_string(),
                EarlyTranscript {
                    text,
                    is_final: false,
                },
            );
        }
    });
}

/// The transcript as it stands after transcription, before the summary.
pub fn set_final(id: &str, transcript: &meeting_core::Transcript) {
    let text = meeting_core::note::plain_transcript(transcript);
    // Nothing transcribed: the live text, if any, stays.
    if text.trim().is_empty() {
        return;
    }
    with(|m| {
        m.insert(
            id.to_string(),
            EarlyTranscript {
                text,
                is_final: true,
            },
        )
    });
}

pub fn get(id: &str) -> Option<EarlyTranscript> {
    with(|m| m.get(id).cloned())
}

/// Processing ended: the note has it now (or there is none).
pub fn clear(id: &str) {
    with(|m| m.remove(id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use meeting_core::{Segment, TrackKind, Transcript};

    #[test]
    fn live_text_first_then_the_real_transcript_then_gone() {
        let id = "early-test";
        set_live(id, &[(4.0, " Für den Herbst ".into()), (9.5, "".into())]);
        assert_eq!(
            get(id),
            Some(EarlyTranscript {
                text: "[00:04] Für den Herbst".into(),
                is_final: false
            })
        );
        let t = Transcript {
            segments: vec![Segment {
                start_s: 4.0,
                end_s: 6.0,
                track: TrackKind::System,
                speaker: "Speaker 1".into(),
                text: "Für den Herbst haben wir viertausend Euro.".into(),
            }],
        };
        set_final(id, &t);
        // A late live copy doesn't replace it.
        set_live(id, &[(1.0, "zu spät".into())]);
        let e = get(id).unwrap();
        assert!(e.is_final);
        assert_eq!(
            e.text,
            "[00:04] Speaker 1: Für den Herbst haben wir viertausend Euro."
        );
        clear(id);
        assert_eq!(get(id), None);
    }
}
