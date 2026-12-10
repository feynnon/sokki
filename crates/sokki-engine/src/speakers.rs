//! The speakers of a processed meeting, kept next to its audio so a name
//! given later can be remembered as a voice.

use meeting_core::pipeline::SpeakerInfo;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const SPEAKERS_FILE: &str = "speakers.json";

/// The summary as Sokki last wrote it ([`meeting_core::summary_names::fingerprint`]),
/// next to the meeting's audio: a summary without this mark was edited by
/// hand, and Sokki never writes a new one over it.
pub const SUMMARY_MARK_FILE: &str = "summary-mark.txt";

/// Marks the summary of note `md` as Sokki's own.
pub fn mark_summary(dir: &Path, md: &str) {
    let _ = std::fs::write(
        dir.join(SUMMARY_MARK_FILE),
        meeting_core::summary_names::fingerprint(md),
    );
}

/// Whether the summary of note `md` isn't as Sokki last wrote it (edited
/// by hand, or a meeting from before the mark: 3 Dec 2026).
pub fn summary_edited(dir: &Path, md: &str) -> bool {
    std::fs::read_to_string(dir.join(SUMMARY_MARK_FILE))
        .map(|m| m.trim() != meeting_core::summary_names::fingerprint(md))
        .unwrap_or(true)
}

/// Writes `new` over note `path` (which had `old`), keeping the summary's
/// mark when the summary was Sokki's.
pub fn write_note_keeping_mark(
    dir: &Path,
    path: &Path,
    old: &str,
    new: &str,
) -> std::io::Result<()> {
    let ours = !summary_edited(dir, old);
    std::fs::write(path, new)?;
    if ours {
        mark_summary(dir, new);
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SavedSpeaker {
    pub name: String,
    pub embedding: Option<Vec<f32>>,
    /// The track the voice is on: "mic" or "system". Missing in meetings
    /// processed before 2026-11-26.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<String>,
    /// Speech time in the transcript, seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speech_s: Option<f64>,
    /// A few seconds of this voice, kept after the meeting's sound is
    /// deleted so the user can still hear who it is (file name in the
    /// meeting folder's `samples/`; `meetings.speaker_sample_hours`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<String>,
}

pub fn save(dir: &Path, speakers: &[SpeakerInfo]) {
    let saved: Vec<SavedSpeaker> = speakers
        .iter()
        .map(|s| SavedSpeaker {
            name: s.name.clone(),
            embedding: s.embedding.clone(),
            track: Some(
                match s.track {
                    meeting_core::TrackKind::Mic => "mic",
                    meeting_core::TrackKind::System => "system",
                }
                .to_string(),
            ),
            speech_s: Some(s.speech_s),
            sample: None,
        })
        .collect();
    if let Ok(text) = serde_json::to_string(&saved) {
        let _ = std::fs::write(dir.join(SPEAKERS_FILE), text);
    }
}

pub fn load(dir: &Path) -> Vec<SavedSpeaker> {
    std::fs::read_to_string(dir.join(SPEAKERS_FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// "Nur meine Stimme merken": removes the voice embedding of every speaker
/// in `dir`'s speakers file for whom `keep` is false (everyone but the
/// user). Names, tracks and speech time stay, so naming later still works;
/// only recognising the voice in other meetings doesn't. Returns how many
/// voices went.
pub fn drop_voices(dir: &Path, keep: impl Fn(&str) -> bool) -> std::io::Result<usize> {
    let mut speakers = load(dir);
    let mut n = 0;
    for s in &mut speakers {
        if s.embedding.is_some() && !keep(&s.name) {
            s.embedding = None;
            n += 1;
        }
    }
    if n > 0 {
        let text = serde_json::to_string(&speakers).map_err(std::io::Error::other)?;
        let tmp = dir.join(format!("{SPEAKERS_FILE}.tmp"));
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, dir.join(SPEAKERS_FILE))?;
    }
    Ok(n)
}

/// Renames a speaker in the note, the speakers file and the transcript's
/// sidecar (`segments.jsonl`). Returns the speaker's voice embedding, if
/// any, so the host can remember the voice.
pub fn rename(
    dir: &Path,
    note: Option<&Path>,
    from: &str,
    to: &str,
) -> anyhow::Result<Option<Vec<f32>>> {
    use anyhow::Context;
    let to = to.trim();
    if to.is_empty() {
        anyhow::bail!("The new name is empty.");
    }
    if let Some(path) = note {
        let md =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let renamed = meeting_core::note::rename_speaker_in_markdown(&md, from, to);
        write_note_keeping_mark(dir, path, &md, &renamed)
            .with_context(|| format!("saving {}", path.display()))?;
    }
    let mut speakers = load(dir);
    let embedding = speakers
        .iter()
        .find(|s| s.name == from)
        .and_then(|s| s.embedding.clone());
    for s in &mut speakers {
        if s.name == from {
            s.name = to.to_string();
        }
    }
    let speakers = join_same_names(speakers);
    std::fs::write(dir.join(SPEAKERS_FILE), serde_json::to_string(&speakers)?)?;
    meeting_core::note::rename_in_segment_lines(dir, from, to)?;
    Ok(embedding)
}

/// Takes speaker `who` out of a meeting: the note's transcript lines, the
/// speakers file and the sidecar. Returns the speaker's voice, so the host
/// can forget it where it was learned, and how many transcript lines went.
pub fn drop(
    dir: &Path,
    note: Option<&Path>,
    who: &str,
) -> anyhow::Result<(Option<Vec<f32>>, usize)> {
    use anyhow::Context;
    let header = |l: &str| {
        l.starts_with("**[")
            && l.split_once("] ")
                .is_some_and(|(_, r)| r.starts_with(&format!("{who}:**")))
    };
    let mut lines = 0;
    if let Some(path) = note {
        let md =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        lines = md.lines().filter(|l| header(l)).count();
        let out = meeting_core::note::drop_speaker_in_markdown(&md, who);
        write_note_keeping_mark(dir, path, &md, &out)
            .with_context(|| format!("saving {}", path.display()))?;
    }
    let mut speakers = load(dir);
    let embedding = speakers
        .iter()
        .find(|s| s.name == who)
        .and_then(|s| s.embedding.clone());
    speakers.retain(|s| s.name != who);
    std::fs::write(dir.join(SPEAKERS_FILE), serde_json::to_string(&speakers)?)?;
    let segments = meeting_core::note::drop_in_segment_lines(dir, who)?;
    Ok((embedding, if note.is_some() { lines } else { segments }))
}

/// Speakers with the same name are one speaker: Robin gave a second
/// speaker of a meeting the name of someone who already spoke (30 Nov 2026)
/// and saw two chips with that name. The one with the most speech keeps its
/// voice and track; the speech time is the sum.
pub fn join_same_names(speakers: Vec<SavedSpeaker>) -> Vec<SavedSpeaker> {
    let mut out: Vec<SavedSpeaker> = Vec::with_capacity(speakers.len());
    for s in speakers {
        let Some(kept) = out.iter_mut().find(|k| k.name == s.name) else {
            out.push(s);
            continue;
        };
        let (a, b) = (kept.speech_s.unwrap_or(0.0), s.speech_s.unwrap_or(0.0));
        let total = (kept.speech_s.is_some() || s.speech_s.is_some()).then_some(a + b);
        if b > a || (kept.embedding.is_none() && s.embedding.is_some()) {
            kept.embedding = s.embedding;
            kept.track = s.track;
        }
        kept.speech_s = total;
    }
    out
}

/// Whether a name is still a placeholder ("Speaker 2", "Sprecher 3").
pub fn is_placeholder(name: &str) -> bool {
    let mut words = name.split_whitespace();
    matches!(
        (words.next(), words.next(), words.next()),
        (Some("Speaker" | "Sprecher" | "Sprecherin"), Some(n), None) if n.parse::<u32>().is_ok()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_voices_keeps_only_the_users_voice() {
        let dir = std::env::temp_dir().join(format!("sokki-drop-voices-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let d = DirGuard(dir);
        let all = vec![
            saved("Alex Muster", 0.1, "mic", 30.0),
            saved("Speaker 2", 0.2, "system", 20.0),
            saved("Kim Beispiel", 0.3, "system", 10.0),
        ];
        std::fs::write(d.path().join(SPEAKERS_FILE), serde_json::to_string(&all).unwrap())
            .unwrap();
        assert_eq!(drop_voices(d.path(), |n| n == "Alex Muster").unwrap(), 2);
        let after = load(d.path());
        assert_eq!(after.len(), 3);
        assert!(after[0].embedding.is_some());
        assert!(after[1].embedding.is_none() && after[2].embedding.is_none());
        assert_eq!(after[2].name, "Kim Beispiel");
        assert_eq!(after[1].speech_s, Some(20.0));
        // Nothing left to drop: the file isn't written again.
        assert_eq!(drop_voices(d.path(), |n| n == "Alex Muster").unwrap(), 0);
    }

    struct DirGuard(std::path::PathBuf);
    impl DirGuard {
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for DirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn saved(name: &str, e: f32, track: &str, speech: f64) -> SavedSpeaker {
        SavedSpeaker {
            name: name.into(),
            embedding: Some(vec![e; 3]),
            track: Some(track.into()),
            speech_s: Some(speech),
            sample: None,
        }
    }

    #[test]
    fn naming_a_speaker_after_someone_who_spoke_leaves_one_speaker() {
        let dir = std::env::temp_dir().join(format!("sokki-join-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let before = vec![
            saved("Mara Lind", 1.0, "system", 1442.0),
            saved("Jonas Berg", 2.0, "mic", 466.0),
            saved("Speaker 2", 3.0, "mic", 594.0),
        ];
        std::fs::write(
            dir.join(SPEAKERS_FILE),
            serde_json::to_string(&before).unwrap(),
        )
        .unwrap();
        rename(&dir, None, "Speaker 2", "Mara Lind").unwrap();
        let after = load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(after.len(), 2, "{after:?}");
        let mara = after.iter().find(|s| s.name == "Mara Lind").unwrap();
        assert_eq!(mara.speech_s, Some(1442.0 + 594.0));
        // The longer one's voice and track.
        assert_eq!(mara.embedding, Some(vec![1.0; 3]));
        assert_eq!(mara.track.as_deref(), Some("system"));
    }

    #[test]
    fn a_speaker_that_is_no_person_leaves_speakers_note_and_segments() {
        let dir = std::env::temp_dir().join(format!("sokki-drop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let speakers = vec![
            saved("Jonas Berg", 2.0, "mic", 466.0),
            saved("Speaker 2", 3.0, "mic", 594.0),
        ];
        std::fs::write(
            dir.join(SPEAKERS_FILE),
            serde_json::to_string(&speakers).unwrap(),
        )
        .unwrap();
        let line = |who: &str, at: u64| {
            format!(
                "{{\"start_ms\":{at},\"end_ms\":{},\"track\":\"mic\",\"speaker_id\":\"s1\",\"speaker\":\"{who}\"}}\n",
                at + 900
            )
        };
        let segs = dir.join(meeting_core::note::SEGMENTS_FILE);
        std::fs::write(&segs, line("Jonas Berg", 0) + &line("Speaker 2", 1000)).unwrap();
        let note = dir.join("note.md");
        std::fs::write(
            &note,
            "## Transkript\n\n**[00:00] Jonas Berg:** Hallo.\n\n**[00:01] Speaker 2:** allo\n",
        )
        .unwrap();
        let (voice, lines) = drop(&dir, Some(&note), "Speaker 2").unwrap();
        assert_eq!(voice, Some(vec![3.0; 3]));
        assert_eq!(lines, 1);
        assert_eq!(load(&dir).len(), 1);
        let segs = std::fs::read_to_string(&segs).unwrap();
        assert!(segs.contains("Jonas Berg") && !segs.contains("Speaker 2"));
        let note = std::fs::read_to_string(&note).unwrap();
        assert!(note.contains("Hallo.") && !note.contains("Speaker 2"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn placeholders() {
        assert!(is_placeholder("Speaker 2"));
        assert!(is_placeholder("Sprecher 10"));
        assert!(!is_placeholder("Anna"));
        assert!(!is_placeholder("Speaker Anna"));
    }
}
