//! One recorded meeting in, one note out:
//! align tracks → echo cancellation → speakers → transcribe turns → dedup
//! and names → summary → Markdown note.
//!
//! The host brings the platform parts (its speech recogniser, its speaker
//! detector, known voices) and gets progress callbacks; everything else is
//! here, the same on every platform.

use anyhow::{bail, Result};
use meeting_core::pipeline::{self, Hooks, PipelineConfig, SpeakerInfo, SpeakerNamer};
use meeting_core::summary::{LlmConfig, LlmSummarizer};
use meeting_core::{Diarizer, MeetingMeta, MeetingNote, Track, TrackKind, Transcriber, Transcript};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::llm::{self, LlmSettings};
use crate::tracks::{align_tracks, TrackTiming};

/// The person's meeting settings that processing needs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// How the person appears in notes ("Ich", "Robin").
    pub user_name: String,
    /// Summary, decisions and tasks by the language model.
    pub summary: bool,
    /// Names and terms the summary spells right, even where speech
    /// recognition misheard them.
    pub glossary: Vec<String>,
    /// End the note with the Sokki line. Only a supporter
    /// (`supporter_code`) can turn it off; see [`Settings::sokki_line`].
    pub footer: bool,
    /// Proof of at least €20 paid ([`crate::supporter`]); empty: none.
    pub supporter_code: String,
    /// Where notes are written.
    pub notes_dir: PathBuf,
    pub llm: LlmSettings,
    /// The person's own language, for a note with no words to go by.
    /// None: German.
    pub language: Option<meeting_core::lang::Language>,
    /// The person's own prompt for the notes, replacing Sokki's
    /// ([`meeting_core::summary::DEFAULT_PROMPT`]). Empty: Sokki's.
    pub summary_prompt: String,
    /// Check names while the summary is written, on the web when the
    /// model can search ([`meeting_core::name_check`]). Only Claude Code
    /// and Codex; the others ignore it.
    pub name_check: bool,
    /// Confusions learned by earlier name checks that are real words
    /// ("Motion" for "Motionly"): told to the model, never replaced blindly.
    pub name_watch: Vec<(String, String)>,
    /// Exact fixes for the transcript ("Colibrie" → "Kolibri"), heard form
    /// first: the person's "heard as" list. Applied before the summary.
    /// (The Mac app passes none: learned confusions go to the model as
    /// `name_watch`, so every change shows under the summary.)
    pub heard_as: Vec<(String, String)>,
    /// More people the names check never searches or changes, besides the
    /// speakers and `user_name`: the calendar event's attendees.
    pub name_people: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            user_name: "Ich".into(),
            summary: true,
            glossary: Vec::new(),
            footer: true,
            supporter_code: String::new(),
            notes_dir: PathBuf::from("Notes"),
            llm: LlmSettings::default(),
            language: None,
            summary_prompt: String::new(),
            name_check: false,
            name_watch: Vec::new(),
            heard_as: Vec::new(),
            name_people: Vec::new(),
        }
    }
}

impl Settings {
    /// Whether notes end with the Sokki line: always, unless a supporter
    /// switched it off.
    pub fn sokki_line(&self) -> bool {
        self.footer || crate::supporter::verify(&self.supporter_code).is_none()
    }

    /// The Sokki line for a summary in `language` that goes anywhere (a
    /// mail, a chat post), or `None` when a supporter switched it off. The
    /// one place for mails and posts to ask; the note uses the same rule.
    pub fn sokki_line_text(&self, language: meeting_core::lang::Language) -> Option<&'static str> {
        let opts = self.note_options();
        opts.footer
            .then(|| meeting_core::note::sokki_line(language, opts.cloud_summary))
    }

    /// The note options these settings give.
    pub fn note_options(&self) -> meeting_core::note::NoteOptions {
        meeting_core::note::NoteOptions {
            footer: self.sokki_line(),
            cloud_summary: llm::leaves_device(&self.llm.provider),
            language: self.language,
        }
    }
}

/// What processing is doing, for progress displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Diarizing,
    Transcribing,
    Summarizing,
    Writing,
}

impl Stage {
    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Diarizing => "diarizing",
            Stage::Transcribing => "transcribing",
            Stage::Summarizing => "summarizing",
            Stage::Writing => "writing",
        }
    }
}

/// Why a note has no summary although summaries are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SummaryMissing {
    /// The language model was not ready (not running, not downloaded, no
    /// key). The host adds the summary once it is, with [`summarize_note`].
    Waiting,
    /// The language model answered, but the summary failed. The host tries
    /// again (the app every 10 s, `retry_summaries`) or when the person asks.
    Failed,
}

/// The meeting card's line for [`SummaryMissing::Waiting`].
pub const SUMMARY_WAITING: &str = "The summary follows once the language model is ready.";
/// The meeting card's line for [`SummaryMissing::Failed`].
pub const SUMMARY_FAILED: &str = "The summary couldn't be written.";

/// One recorded meeting.
pub struct Input {
    /// Decoded 16 kHz mono tracks.
    pub tracks: Vec<Track>,
    /// When each track started, to line them up.
    pub timing: Option<TrackTiming>,
    /// RFC 3339 local start time.
    pub started_at: String,
    /// The call app, if detection saw one ("Zoom", "Google Meet").
    pub source_app: Option<String>,
    /// The note from an earlier run, replaced instead of duplicated.
    pub previous_note: Option<PathBuf>,
    /// Problems from recording, carried into the note's record.
    pub warnings: Vec<String>,
    /// What was transcribed during the recording ([`crate::live`]).
    pub live: Option<crate::live::Live>,
    /// The meeting's id (its folder name), written into the note's
    /// frontmatter as `id:`.
    pub id: Option<String>,
    /// The meeting's folder: the transcript's sidecar
    /// ([`meeting_core::note::SEGMENTS_FILE`]) goes there.
    pub meeting_dir: Option<PathBuf>,
    /// What the person typed during the meeting, for the note's
    /// "Meine Notizen" section ([`meeting_core::own_notes`]).
    pub own_notes: Option<OwnNotes>,
}

/// The person's own notes of one meeting.
#[derive(Debug, Clone, Default)]
pub struct OwnNotes {
    /// The meeting's id (its folder name), written into the note.
    pub id: String,
    pub lines: Vec<meeting_core::own_notes::NoteLine>,
}

/// The platform parts.
pub struct Deps<'a> {
    pub transcriber: &'a dyn Transcriber,
    /// Dropped as soon as speakers are done, to free its memory.
    pub diarizer: Box<dyn Diarizer + 'a>,
    /// Problems the diarizer reports (e.g. "GPU failed, used the CPU"),
    /// read after it is done.
    pub diarizer_notes: Option<Arc<Mutex<Vec<String>>>>,
    /// Names known voices.
    pub namer: Option<&'a dyn SpeakerNamer>,
    /// Called with each stage and, when known, its progress (0–1).
    pub progress: &'a (dyn Fn(Stage, Option<f32>) + Sync),
    /// Asked before the summary: `true` saves the note without it, marked
    /// as waiting, for the host's retry (the Mac app: a meeting records).
    pub hold_summary: Option<&'a (dyn Fn() -> bool + Sync)>,
    /// Called once the transcript stands, before the summary is written:
    /// the host shows it while the summary is still being written.
    pub transcript_ready: Option<&'a (dyn Fn(&meeting_core::Transcript) + Sync)>,
    /// Asked right before the summary for the person's own notes as they
    /// are now, so lines typed while the meeting was being processed go in
    /// too. Its answer replaces [`Input::own_notes`], also `None` (the
    /// notes file is the truth: lines deleted meanwhile are gone). Without
    /// the hook, [`Input::own_notes`] stays.
    pub own_notes_now: Option<&'a (dyn Fn() -> Option<OwnNotes> + Sync)>,
    /// Whether a word is in the system's dictionary (the Mac's spell
    /// checker): a names check never replaces a real word in the transcript
    /// ([`meeting_core::name_check::apply`]). Without it, every word counts
    /// as real and the transcript keeps its words.
    pub is_word: Option<&'a (dyn Fn(&str) -> bool + Sync)>,
}

/// The result: the note and what a meeting list shows about it.
#[derive(Debug, Clone)]
pub struct Output {
    pub note_path: PathBuf,
    pub title: String,
    pub duration_s: f64,
    /// Speaker names in the transcript.
    pub speakers: Vec<String>,
    /// Speakers with their voice embeddings (for "remember this voice").
    pub speaker_info: Vec<SpeakerInfo>,
    /// One short sentence per problem, for the meeting card. The error
    /// text behind each is in the log.
    pub warnings: Vec<String>,
    /// Set when summaries are on but this note has none.
    pub summary_missing: Option<SummaryMissing>,
    /// Someone spoke on the call track (an online meeting).
    pub online: bool,
    pub transcript: Transcript,
    /// The tracks as processed (aligned, echo removed): the transcript's
    /// times refer to these.
    pub tracks: Vec<Track>,
    /// The model that wrote the summary ([`llm::model_key`]); `None`
    /// without one.
    pub summary_model: Option<String>,
    /// Names the summary's model corrected, fixed in the transcript too
    /// ([`meeting_core::name_check`]).
    pub name_fixes: Vec<meeting_core::name_check::AppliedFix>,
}

/// [`run`]'s error when nothing was said: speaker detection found no turn,
/// or all turns together hold fewer than [`MIN_WORDS`] words. A failed
/// transcription is not this ([`pipeline::PARTS_NOT_TRANSCRIBED`]): then the
/// audio had speech. No note is written and an earlier note stays as it was.
/// Hosts find it with `err.downcast_ref::<NoSpeech>()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoSpeech;

impl std::fmt::Display for NoSpeech {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("No speech found on any track; nothing saved.")
    }
}

impl std::error::Error for NoSpeech {}

/// Fewer words than this in a whole meeting is nothing said. A meeting
/// started by mistake (2026-11-27, 41 s) heard two words, a cough-length
/// turn, and got a note titled "meeting without content". The shortest real
/// meeting so far had 49 s and about 80 words.
pub const MIN_WORDS: usize = 5;

/// The words of all turns together.
fn word_count(r: &pipeline::PipelineResult) -> usize {
    r.transcript
        .segments
        .iter()
        .map(|s| s.text.split_whitespace().count())
        .sum()
}

/// The pipeline heard nothing worth a note: fewer than [`MIN_WORDS`] words,
/// and no transcription failed.
fn no_speech(r: &pipeline::PipelineResult) -> bool {
    word_count(r) < MIN_WORDS
        && !r
            .warnings
            .iter()
            .any(|w| w == pipeline::PARTS_NOT_TRANSCRIBED)
}

/// Turns one meeting into a note. Blocking; minutes for an hour of audio.
/// Fails with [`NoSpeech`] when nobody said anything.
pub fn run(input: Input, deps: Deps, settings: &Settings) -> Result<Output> {
    let Input {
        mut tracks,
        timing,
        started_at,
        source_app,
        previous_note,
        mut warnings,
        live,
        id,
        meeting_dir,
        mut own_notes,
    } = input;
    let mut own_lines = own_notes
        .as_ref()
        .map(|o| meeting_core::own_notes::content_lines(&o.lines))
        .unwrap_or_default();
    tracks.retain(|t| !t.samples.is_empty());
    if tracks.is_empty() {
        bail!("The recording has no audio.");
    }
    let mut clock = StepClock::new(&tracks);
    let mut echo_from = Some(0);
    if let Some(t) = timing {
        if let Some(w) = align_tracks(&mut tracks, t.mic_first_us, t.system_first_us) {
            log::warn!("{w}");
            // Not lined up, the system track is no reference for the echo.
            echo_from = None;
        } else if tracks.len() > 1 {
            echo_from = crate::tracks::track_pads(t.mic_first_us, t.system_first_us).map(|p| p.1);
        }
    }
    // Remove the remote voices the mic picked up from the speakers, so they
    // are not found as an extra speaker on the mic. From where the system
    // track's audio starts: before it nothing played.
    let lined_up = echo_from;
    let mut echo_from = echo_from.filter(|f| meeting_core::aec::echo_applies(&tracks, *f));
    // A system track that started but stayed silent (RMS under 1e-4 from
    // its start; the tap delivered only zeros, 30.12.2026: three in-person
    // meetings, its first sample 39–80 s after the start): the call couldn't know
    // and filtered the mic against that silence, which keeps the speech
    // (`keeps_near_speech_when_the_far_end_is_silent`). Take its mic rather
    // than throw its transcript away and transcribe the whole mic again.
    let mut live = live;
    // Silent, not missing: a system track that reaches past `from`, with a
    // mic that does too (else `echo_applies` says no for another reason).
    let reaches =
        |k: TrackKind, f: usize| tracks.iter().any(|t| t.kind == k && t.samples.len() > f);
    let silent_reference = echo_from.is_none()
        && lined_up.is_some_and(|f| reaches(TrackKind::System, f) && reaches(TrackKind::Mic, f))
        && live
            .as_ref()
            .is_some_and(|l| l.echo_from == lined_up && !l.echo_broken);
    if silent_reference {
        echo_from = lined_up;
    }
    // The call cleaned the mic the same way already, when it lined it up
    // alike: take that instead of filtering it again.
    let taken = live
        .as_mut()
        .is_some_and(|l| crate::live::take_mic(l, timing, echo_from, &mut tracks));
    if silent_reference {
        if taken {
            log::info!("Live microphone taken although the system audio stayed silent");
        } else {
            // Not taken: the mic stays as recorded, as without the call.
            echo_from = None;
        }
    }
    if let (Some(f), false) = (echo_from, taken) {
        meeting_core::aec::cancel_echo_in_tracks(&mut tracks, f);
        clock.step("echo cancellation");
    } else {
        clock.skip();
    }
    let texts = live.as_ref().map(|l| l.texts.clone());
    let (pieces, live_turns) = match live.map(|l| crate::live::usable(l, timing, echo_from)) {
        Some((p, t)) => (Some(p), Some(t)),
        None => (None, None),
    };
    // Turns transcribed during the call come from there, by their audio.
    let cached = texts
        .as_deref()
        .map(|c| meeting_core::live::Cached::new(deps.transcriber, c));
    let transcriber: &dyn Transcriber = match &cached {
        Some(c) => c,
        None => deps.transcriber,
    };
    let duration_s = tracks.iter().map(|t| t.duration_s()).fold(0.0, f64::max);

    // Load the language model while speakers are detected (saves ~6 s
    // later), starting Ollama first if it is not running.
    let wants_llm = settings.summary;
    let preparing = wants_llm.then(|| llm::prepare(&settings.llm, &settings.user_name));

    // Speakers, transcription, dedup, names.
    (deps.progress)(Stage::Diarizing, None);
    let last_report = Mutex::new(Instant::now() - Duration::from_secs(5));
    let progress = |done: usize, total: usize| {
        let mut last = last_report.lock().unwrap_or_else(|e| e.into_inner());
        if last.elapsed() >= Duration::from_millis(700) || done == total {
            *last = Instant::now();
            (deps.progress)(Stage::Transcribing, Some(done as f32 / total.max(1) as f32));
        }
    };
    let cfg = PipelineConfig {
        user_name: settings.user_name.clone(),
        ..Default::default()
    };
    let result = pipeline::run_with(
        &tracks,
        deps.diarizer.as_ref(),
        transcriber,
        &cfg,
        Hooks {
            namer: deps.namer,
            progress: Some(&progress),
            pieces: pieces.as_deref(),
            turns: live_turns.as_deref(),
        },
    )?;
    for d in &result.details {
        log::warn!("{d}");
    }
    if result.voices_merged > 0 {
        log::info!(
            "Speakers: joined {} speaker(s) with the same voice on one track",
            result.voices_merged
        );
    }
    if no_speech(&result) {
        // Nothing was said on any track: no note (Robin, 2026-11-25: empty
        // meetings only fill the list). The host removes the meeting.
        log::info!(
            "No speech found on any track ({} turns, {} words): no note written",
            result.jobs,
            word_count(&result)
        );
        return Err(NoSpeech.into());
    }
    clock.add("speakers", result.speakers_s);
    clock.add("transcription", result.transcribe_s);
    clock.step("echo removal and names");
    if pieces.is_some() {
        log::info!(
            "{} of {} turns taken from the live transcript, {} transcribed during the call; speakers of {} tracks found during the call; mic {}",
            result.jobs_from_pieces,
            result.jobs,
            cached.as_ref().map_or(0, |c| c.hits()),
            live_turns.as_ref().map_or(0, Vec::len),
            if taken { "taken from the call" } else { "filtered again" }
        );
    }
    warnings.extend(result.warnings.iter().cloned());
    drop(deps.diarizer);
    if let Some(notes) = &deps.diarizer_notes {
        warnings.extend(notes.lock().unwrap_or_else(|p| p.into_inner()).drain(..));
    }

    if let Some(ready) = deps.transcript_ready {
        ready(&result.transcript);
    }

    // Without a ready language model the transcript is saved as it is, and
    // the summary follows later (see `summarize_note`).
    if let Some(p) = preparing {
        let _ = p.join();
    }
    let held = wants_llm && deps.hold_summary.is_some_and(|hold| hold());
    let llm_ready = wants_llm && !held && llm::is_ready(&settings.llm, &settings.user_name);
    clock.step("waiting for the language model");

    let mut transcript = result.transcript.clone();
    // The person's exact "heard as" fixes first: the summary reads the
    // transcript as the note will show it.
    // A real word is never replaced blindly (it may be meant as itself);
    // without a dictionary every heard form counts as one.
    if !settings.heard_as.is_empty() {
        let blind: Vec<&(String, String)> = settings
            .heard_as
            .iter()
            .filter(|(heard, _)| match deps.is_word {
                Some(f) => !meeting_core::name_check::is_real_word(heard, &f),
                None => false,
            })
            .collect();
        for s in &mut transcript.segments {
            for (heard, word) in &blind {
                s.text = meeting_core::fix_word::replace(&s.text, heard, word).0;
            }
        }
    }

    // Notes typed while the meeting was processed count too.
    if let Some(now) = deps.own_notes_now {
        own_notes = now();
        own_lines = own_notes
            .as_ref()
            .map(|o| meeting_core::own_notes::content_lines(&o.lines))
            .unwrap_or_default();
    }

    // Summary.
    let mut summary_missing = None;
    // The person's CLI failed and the built-in model wrote the summary.
    let mut built_in_did_it = false;
    let mut added: Vec<Vec<String>> = Vec::new();
    let mut found_names = Vec::new();
    let summary = if settings.summary && !transcript.segments.is_empty() {
        if llm_ready {
            (deps.progress)(Stage::Summarizing, None);
            // The built-in model loads here (part of the "summary" step)
            // and is freed when `model` is dropped, right after it.
            let added_cell = Mutex::new(Vec::new());
            let names_cell = Mutex::new(Vec::new());
            let result = llm::run_job(&settings.llm, &settings.user_name, false, |model| {
                let (summary, names) = summarize_checked(
                    &LlmSummarizer::new(with_name_check(
                        summary_config(settings, model),
                        settings,
                        &transcript,
                    )),
                    &transcript,
                )?;
                *names_cell.lock().unwrap_or_else(|p| p.into_inner()) = names;
                // With the model still loaded: what the transcript adds to
                // the person's own lines.
                if !own_lines.is_empty() {
                    *added_cell.lock().unwrap_or_else(|p| p.into_inner()) =
                        combine_logged(&own_lines, &transcript, settings, model);
                }
                Ok(summary)
            });
            added = added_cell.into_inner().unwrap_or_else(|p| p.into_inner());
            found_names = names_cell.into_inner().unwrap_or_else(|p| p.into_inner());
            let result = result.map(|(summary, fell_back)| {
                built_in_did_it = fell_back;
                summary
            });
            clock.step("summary");
            match result {
                Ok(s) => Some(s),
                Err(e) => {
                    log::warn!("No summary: {e:#}");
                    summary_missing = Some(SummaryMissing::Failed);
                    pipeline::warn_once(&mut warnings, SUMMARY_FAILED);
                    None
                }
            }
        } else {
            summary_missing = Some(SummaryMissing::Waiting);
            pipeline::warn_once(&mut warnings, SUMMARY_WAITING);
            None
        }
    } else {
        None
    };

    // Names the summary corrected: the transcript says them right too.
    let name_fixes = match &summary {
        Some(s) if !found_names.is_empty() => {
            let mut people = transcript.speakers();
            if !settings.user_name.trim().is_empty() {
                people.push(settings.user_name.clone());
            }
            people.extend(settings.name_people.iter().cloned());
            let usable = meeting_core::name_check::usable(&found_names, &people);
            let text = summary_text(s);
            let all_words = |_: &str| true;
            let is_word: &dyn Fn(&str) -> bool = match deps.is_word {
                Some(f) => f,
                None => &all_words,
            };
            let applied = meeting_core::name_check::apply(&mut transcript, &usable, &text, is_word);
            log::info!(
                "Names check: {} reported, {} used, {} fixed in the transcript",
                found_names.len(),
                usable.len(),
                applied.len()
            );
            applied
        }
        _ => Vec::new(),
    };

    // The note.
    (deps.progress)(Stage::Writing, None);
    let note = MeetingNote {
        meta: MeetingMeta {
            id,
            started_at,
            duration_s,
            source_app,
        },
        transcript: transcript.clone(),
        summary,
    };
    // Reprocessing replaces the earlier note instead of adding a second one.
    if let Some(old) = previous_note {
        if old.starts_with(&settings.notes_dir) && old.exists() {
            let _ = std::fs::remove_file(&old);
        }
    }
    let mut opts = settings.note_options();
    if built_in_did_it {
        opts.cloud_summary = false;
    }
    let summary_model = note
        .summary
        .as_ref()
        .map(|_| written_by(settings, built_in_did_it));
    let note_path = meeting_core::note::write_note(&settings.notes_dir, &note, &opts)?;
    // Lines typed while the summary was written count too (the page keeps
    // the editor open); each keeps the additions of its line read before.
    // `None` is the truth here too: the notes were deleted meanwhile.
    if let Some(now) = deps.own_notes_now {
        let later = now();
        let lines = later
            .as_ref()
            .map(|o| meeting_core::own_notes::content_lines(&o.lines))
            .unwrap_or_default();
        if lines != own_lines {
            added = additions_for(&lines, &own_lines, &added);
            own_lines = lines;
            own_notes = later;
        }
    }
    if let Some(o) = own_notes.as_ref().filter(|_| !own_lines.is_empty()) {
        write_own_notes(&note_path, &o.id, &own_lines, &added)?;
    }
    // Times, tracks and speaker ids per paragraph, for the index
    // (`crates/sokki-index`). A failure costs the index its exact times,
    // never the note.
    if let Some(dir) = &meeting_dir {
        if let Err(e) = meeting_core::note::write_segment_lines(dir, &note.transcript) {
            log::warn!("No segments.jsonl for the index: {e:#}");
        }
    }
    let title = meeting_core::note::note_title(&note);
    clock.step("writing the note");
    clock.finish();
    let online = result
        .transcript
        .segments
        .iter()
        .any(|s| s.track == TrackKind::System);
    Ok(Output {
        note_path,
        title,
        duration_s,
        speakers: result.transcript.speakers(),
        speaker_info: result.speakers,
        warnings,
        summary_missing,
        online,
        transcript,
        tracks,
        summary_model,
        name_fixes,
    })
}

/// A note that got its summary later.
#[derive(Debug, Clone, PartialEq)]
pub struct Summarized {
    /// Where the note is now: renamed after the summary's title unless the
    /// person had renamed it.
    pub note_path: PathBuf,
    /// The summary's title, if it has one.
    pub title: Option<String>,
    /// The model that wrote it ([`llm::model_key`]).
    pub summary_model: String,
}

/// Adds the summary to a note written without one (the language model was
/// not ready then), from the note's own transcript, so it works after the
/// audio is deleted and keeps the person's edits. Fails when the note has
/// no transcript or has a summary already.
pub fn summarize_note(
    note_path: &Path,
    settings: &Settings,
    own_notes: Option<&OwnNotes>,
) -> Result<Summarized> {
    use anyhow::Context;
    let md = std::fs::read_to_string(note_path)
        .with_context(|| format!("reading {}", note_path.display()))?;
    let transcript = meeting_core::note::transcript_from_note(&md);
    if transcript.segments.is_empty() {
        bail!("the note has no transcript to summarize");
    }
    let own_lines = own_notes
        .map(|o| meeting_core::own_notes::content_lines(&o.lines))
        .unwrap_or_default();
    let ((summary, added), built_in_did_it) =
        llm::run_job(&settings.llm, &settings.user_name, false, |model| {
            let summary = summarize_logged(
                &LlmSummarizer::new(summary_config(settings, model)),
                &transcript,
            )?;
            let added = if own_lines.is_empty() {
                Vec::new()
            } else {
                combine_logged(&own_lines, &transcript, settings, model)
            };
            Ok((summary, added))
        })?;
    let mut opts = settings.note_options();
    if built_in_did_it {
        opts.cloud_summary = false;
    }
    let summary_model = written_by(settings, built_in_did_it);
    let mut new_md = meeting_core::note::add_summary(&md, &summary, &opts)
        .context("the note has a summary already")?;
    if let Some(o) = own_notes.filter(|_| !own_lines.is_empty()) {
        new_md = meeting_core::own_notes::set_section(&new_md, &o.id, &blocks(&own_lines, &added));
    }
    let title = Some(summary.title.trim().to_string()).filter(|t| !t.is_empty());
    let new_stem = note_path
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| meeting_core::note::summarized_file_stem(s, &summary.title));
    let dir = note_path.parent().unwrap_or(Path::new("."));
    if let Some(stem) = new_stem {
        for n in 1..1000 {
            let name = if n == 1 {
                format!("{stem}.md")
            } else {
                format!("{stem} {n}.md")
            };
            let path = dir.join(name);
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut f) => {
                    use std::io::Write;
                    f.write_all(new_md.as_bytes())
                        .with_context(|| format!("writing {}", path.display()))?;
                    let _ = std::fs::remove_file(note_path);
                    return Ok(Summarized {
                        note_path: path,
                        title,
                        summary_model,
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e).with_context(|| format!("creating {}", path.display())),
            }
        }
    }
    // Keep the name: write next to it, then replace it in one step.
    let tmp = note_path.with_extension("md.tmp");
    std::fs::write(&tmp, new_md.as_bytes())
        .with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, note_path)
        .with_context(|| format!("replacing {}", note_path.display()))?;
    Ok(Summarized {
        note_path: note_path.to_path_buf(),
        title,
        summary_model,
    })
}

/// A new summary for a note that has one ("Neu zusammenfassen"), from its
/// transcript with the prompt and model set now.
pub struct Rewrite {
    pub summary: meeting_core::MeetingSummary,
    pub summary_model: String,
    options: meeting_core::note::NoteOptions,
}

impl Rewrite {
    /// `md` with the new summary where the old one stood; title, own notes
    /// and transcript stay. `None` when `md` has no summary sections.
    pub fn apply(&self, md: &str) -> Option<String> {
        let new = meeting_core::summary_names::replace_summary_sections(md, &self.summary)?;
        Some(meeting_core::note::update_footer(&new, &self.options))
    }
}

/// Writes nothing: the caller puts the result into the note as it is then.
pub fn rewrite_summary(md: &str, settings: &Settings) -> Result<Rewrite> {
    let transcript = meeting_core::note::transcript_from_note(md);
    if transcript.segments.is_empty() {
        bail!("the note has no transcript to summarize");
    }
    let (summary, built_in_did_it) =
        llm::run_job(&settings.llm, &settings.user_name, false, |model| {
            summarize_logged(
                &LlmSummarizer::new(summary_config(settings, model)),
                &transcript,
            )
        })?;
    // An empty answer must not wipe the summary that is there.
    if summary.summary.trim().is_empty() && summary.tldr.trim().is_empty() {
        bail!("the model gave no summary");
    }
    let mut options = settings.note_options();
    if built_in_did_it {
        options.cloud_summary = false;
    }
    Ok(Rewrite {
        summary,
        summary_model: written_by(settings, built_in_did_it),
        options,
    })
}

/// Brings the summary of note `md` (renamed already) along with a speaker
/// named again ([`meeting_core::summary_names`]). The model is the one set
/// for summaries, in the background band; when it isn't ready the names
/// are replaced word by word. Writes nothing: the caller applies the
/// outcome when the note still has the summary it was made from.
pub fn summary_after_rename(
    md: &str,
    rename: &meeting_core::summary_names::Rename,
    hand_edited: bool,
    settings: &Settings,
) -> meeting_core::summary_names::Outcome {
    let ready = || settings.summary && llm::is_ready(&settings.llm, &settings.user_name);
    meeting_core::summary_names::update(
        md,
        rename,
        hand_edited,
        |system, user| {
            if !ready() {
                bail!("the summary model is not ready");
            }
            llm::run_job(&settings.llm, &settings.user_name, true, |model| {
                LlmSummarizer::new(summary_config(settings, model)).chat_plain(system, user)
            })
            .map(|(answer, _)| answer)
        },
        |transcript| {
            if !ready() {
                bail!("the summary model is not ready");
            }
            llm::run_job(&settings.llm, &settings.user_name, true, |model| {
                summarize_logged(
                    &LlmSummarizer::new(summary_config(settings, model)),
                    transcript,
                )
            })
            .map(|(summary, _)| summary)
        },
    )
}

/// A title for a meeting that still records, from what its live transcript
/// has heard so far ([`crate::live::Heard`]). `background`: the built-in
/// model runs in the background band, below the recording.
pub fn provisional_title(heard: &str, settings: &Settings, background: bool) -> Result<String> {
    if heard.split_whitespace().next().is_none() {
        bail!("nothing heard yet");
    }
    llm::run_job(&settings.llm, &settings.user_name, background, |model| {
        LlmSummarizer::new(summary_config(settings, model)).provisional_title(heard)
    })
    .map(|(title, _)| title)
}

/// The model that wrote a summary: the person's, or the built-in one that
/// stood in for their CLI.
fn written_by(settings: &Settings, built_in_did_it: bool) -> String {
    if built_in_did_it {
        llm::model_key(&LlmSettings {
            provider: llm::BUILTIN.into(),
            ..settings.llm.clone()
        })
    } else {
        llm::model_key(&settings.llm)
    }
}

/// The language model config for summaries: the person's dictionary goes
/// into the prompt, so names come out spelled right; their own prompt too.
fn summary_config(settings: &Settings, model: &llm::Llm) -> LlmConfig {
    LlmConfig {
        glossary: settings.glossary.clone(),
        prompt: settings.summary_prompt.trim().to_string(),
        ..model.config()
    }
}

/// The additions for `lines` from those made for `before` (`added`), by
/// the line's text, each old line used once and in order (repeated lines
/// such as "-" pair one to one): a line typed or changed since has none.
fn additions_for(lines: &[String], before: &[String], added: &[Vec<String>]) -> Vec<Vec<String>> {
    let mut next = 0;
    lines
        .iter()
        .map(|l| match before[next..].iter().position(|b| b == l) {
            Some(i) => {
                let at = next + i;
                next = at + 1;
                added.get(at).cloned().unwrap_or_default()
            }
            None => Vec::new(),
        })
        .collect()
}

/// The person's lines with Sokki's additions (none where `added` has none).
fn blocks(lines: &[String], added: &[Vec<String>]) -> Vec<meeting_core::own_notes::NoteBlock> {
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| meeting_core::own_notes::NoteBlock {
            line: l.clone(),
            added: added.get(i).cloned().unwrap_or_default(),
        })
        .collect()
}

/// Puts the "Meine Notizen" section into a written note.
fn write_own_notes(
    note_path: &Path,
    id: &str,
    lines: &[String],
    added: &[Vec<String>],
) -> Result<()> {
    use anyhow::Context;
    let md = std::fs::read_to_string(note_path)
        .with_context(|| format!("reading {}", note_path.display()))?;
    let new_md = meeting_core::own_notes::set_section(&md, id, &blocks(lines, added));
    std::fs::write(note_path, new_md).with_context(|| format!("writing {}", note_path.display()))
}

/// What the transcript adds to each own note line; nothing (logged) when
/// the model fails, so the note keeps the person's lines either way.
fn combine_logged(
    lines: &[String],
    transcript: &Transcript,
    settings: &Settings,
    model: &llm::Llm,
) -> Vec<Vec<String>> {
    let started = Instant::now();
    // Its own client: plain replies, not the summary's JSON schema.
    let llm = LlmSummarizer::new(summary_config(settings, model));
    match llm.combine_notes(lines, transcript) {
        Ok(added) => {
            log::info!(
                "Own notes: {} lines, {} with additions, {:.1} s",
                lines.len(),
                added.iter().filter(|a| !a.is_empty()).count(),
                started.elapsed().as_secs_f64()
            );
            added
        }
        Err(e) => {
            log::warn!("Own notes: no additions: {e:#}");
            Vec::new()
        }
    }
}

/// A summary's words, for counting where a name stands in it.
fn summary_text(s: &meeting_core::MeetingSummary) -> String {
    let mut t = vec![s.title.clone(), s.tldr.clone(), s.summary.clone()];
    t.extend(s.decisions.iter().cloned());
    t.extend(s.action_items.iter().map(|a| a.text.clone()));
    t.join("\n")
}

/// `cfg` with the names check, when it is on and the model is Claude Code
/// or Codex (they can allow web search alone; `cli_llm`). People from the
/// meeting are named in the rule, never searched.
fn with_name_check(mut cfg: LlmConfig, settings: &Settings, transcript: &Transcript) -> LlmConfig {
    use meeting_core::cli_llm::CliKind;
    use meeting_core::summary::Backend;
    if settings.name_check && matches!(cfg.backend, Backend::Cli(CliKind::Claude | CliKind::Codex))
    {
        let mut people = transcript.speakers();
        if !settings.user_name.trim().is_empty() && !people.contains(&settings.user_name) {
            people.push(settings.user_name.clone());
        }
        for p in &settings.name_people {
            if !p.trim().is_empty() && !people.contains(p) {
                people.push(p.clone());
            }
        }
        cfg.name_check = Some(meeting_core::name_check::NameCheck {
            web: true,
            people,
            watch: settings.name_watch.clone(),
        });
    }
    cfg
}

/// [`summarize_logged`], plus the names the check found (none without it).
fn summarize_checked(
    llm: &LlmSummarizer,
    transcript: &Transcript,
) -> Result<(
    meeting_core::MeetingSummary,
    Vec<meeting_core::name_check::NameFix>,
)> {
    let names = std::sync::Mutex::new(Vec::new());
    let summary = summarize_logged_with(llm, transcript, |st| {
        *names.lock().unwrap_or_else(|p| p.into_inner()) = st.name_fixes.clone();
    })?;
    Ok((
        summary,
        names.into_inner().unwrap_or_else(|p| p.into_inner()),
    ))
}

/// Summarizes and logs how: size, single request or parts, time.
fn summarize_logged(
    llm: &LlmSummarizer,
    transcript: &Transcript,
) -> Result<meeting_core::MeetingSummary> {
    summarize_logged_with(llm, transcript, |_| {})
}

fn summarize_logged_with(
    llm: &LlmSummarizer,
    transcript: &Transcript,
    stats: impl FnOnce(&meeting_core::summary::SummaryStats),
) -> Result<meeting_core::MeetingSummary> {
    let started = Instant::now();
    let cfg = llm.config();
    match llm.summarize_with_stats(transcript) {
        Ok((summary, st)) => {
            stats(&st);
            let how = if st.map_reduce {
                format!("in {} parts", st.chunks)
            } else {
                "in one request".to_string()
            };
            log::info!(
                "Summary by {}: ~{} tokens {how}, {} requests, {:.1} s",
                cfg.model,
                st.estimated_tokens,
                st.requests,
                st.elapsed.as_secs_f64()
            );
            Ok(summary)
        }
        Err(e) => {
            let tokens = meeting_core::lang::estimate_tokens(&transcript.to_plain_text());
            log::warn!(
                "Summary by {} failed after {:.1} s (~{tokens} tokens, timeout {} s per request)",
                cfg.model,
                started.elapsed().as_secs_f64(),
                llm.request_timeout(tokens).as_secs()
            );
            Err(e)
        }
    }
}

/// Times the steps of one meeting and logs each as it ends, so a slow
/// meeting can be read from the log: "Meeting step speakers: 95.2 s".
struct StepClock {
    started: Instant,
    last: Instant,
    /// Seconds of steps measured elsewhere since `last` (see `add`).
    inside: f64,
    steps: Vec<(&'static str, f64)>,
}

impl StepClock {
    fn new(tracks: &[Track]) -> Self {
        let audio: Vec<String> = tracks
            .iter()
            .map(|t| {
                let kind = match t.kind {
                    TrackKind::Mic => "mic",
                    TrackKind::System => "system",
                };
                format!("{kind} {}", minutes(t.duration_s()))
            })
            .collect();
        log::info!("Meeting processing starts: {}", audio.join(", "));
        let now = Instant::now();
        StepClock {
            started: now,
            last: now,
            inside: 0.0,
            steps: Vec::new(),
        }
    }

    /// The step that ends now: the time since the last step, less the
    /// steps added with `add` meanwhile.
    fn step(&mut self, name: &'static str) {
        let s = (self.last.elapsed().as_secs_f64() - self.inside).max(0.0);
        self.skip();
        self.record(name, s);
    }

    /// Time up to now belongs to no step worth naming.
    fn skip(&mut self) {
        self.last = Instant::now();
        self.inside = 0.0;
    }

    /// A step measured elsewhere, within the time up to the next `step`.
    fn add(&mut self, name: &'static str, seconds: f64) {
        self.inside += seconds;
        self.record(name, seconds);
    }

    fn record(&mut self, name: &'static str, seconds: f64) {
        log::info!("Meeting step {name}: {seconds:.1} s");
        self.steps.push((name, seconds));
    }

    /// One line with every step.
    fn finish(&self) {
        let list: Vec<String> = self
            .steps
            .iter()
            .map(|(n, s)| format!("{n} {s:.1} s"))
            .collect();
        log::info!(
            "Meeting processed in {:.1} s: {}",
            self.started.elapsed().as_secs_f64(),
            list.join(", ")
        );
    }

    #[cfg(test)]
    fn names(&self) -> Vec<&'static str> {
        self.steps.iter().map(|(n, _)| *n).collect()
    }
}

/// "40:50" for 2450 s.
fn minutes(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    format!("{}:{:02} min", s / 60, s % 60)
}

/// Expands a leading `~/` in a configured path.
pub fn expand_home(path: &str) -> PathBuf {
    // Windows has no HOME: `meeting_core`'s home falls back to USERPROFILE.
    match path.strip_prefix("~/").or_else(|| {
        if cfg!(windows) {
            path.strip_prefix("~\\")
        } else {
            None
        }
    }) {
        Some(rest) => meeting_core::cli_llm::home_dir().join(rest),
        None => Path::new(path).to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracks::WholeTrack;
    use meeting_core::SAMPLE_RATE;

    /// Says the same words for every turn.
    struct Parrot;

    impl Transcriber for Parrot {
        fn transcribe(&self, _samples: &[f32]) -> Result<String> {
            Ok("Hallo zusammen, das ist ein Test.".into())
        }
    }

    fn tone(seconds: f64) -> Vec<f32> {
        (0..(seconds * SAMPLE_RATE as f64) as usize)
            .map(|i| (i as f32 * 0.05).sin() * 0.3)
            .collect()
    }

    #[test]
    fn writes_a_note_without_language_model() {
        let dir = std::env::temp_dir().join(format!("sokki-engine-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let settings = Settings {
            summary: false,
            notes_dir: dir.clone(),
            ..Default::default()
        };
        let stages = Mutex::new(Vec::new());
        let progress = |s: Stage, _p: Option<f32>| stages.lock().unwrap().push(s);
        let out = run(
            Input {
                tracks: vec![Track {
                    kind: TrackKind::Mic,
                    samples: tone(3.0),
                }],
                timing: None,
                started_at: "2026-11-19T10:00:00+01:00".into(),
                source_app: Some("Google Meet".into()),
                previous_note: None,
                warnings: vec![],
                live: None,
                id: None,
                meeting_dir: None,
                own_notes: None,
            },
            Deps {
                transcriber: &Parrot,
                diarizer: Box::new(WholeTrack),
                diarizer_notes: None,
                namer: None,
                progress: &progress,
                hold_summary: None,
                transcript_ready: None,
                own_notes_now: None,
                is_word: None,
            },
            &settings,
        )
        .unwrap();
        let text = std::fs::read_to_string(&out.note_path).unwrap();
        assert!(text.contains("das ist ein Test"), "{text}");
        assert!(!out.online);
        assert_eq!(
            stages.lock().unwrap().first().copied(),
            Some(Stage::Diarizing)
        );
        assert_eq!(stages.lock().unwrap().last().copied(), Some(Stage::Writing));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn mic_input(seconds: f64) -> Input {
        Input {
            tracks: vec![Track {
                kind: TrackKind::Mic,
                samples: tone(seconds),
            }],
            timing: None,
            started_at: "2026-11-19T10:00:00+01:00".into(),
            source_app: None,
            previous_note: None,
            warnings: vec![],
            live: None,
            id: None,
            meeting_dir: None,
            own_notes: None,
        }
    }

    /// An OpenAI-style server on this machine that answers every request
    /// with the same summary. Returns its base URL ("…/v1").
    fn fake_llm() -> String {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let (mut line, mut length) = (String::new(), 0usize);
                while reader.read_line(&mut line).unwrap_or(0) > 2 {
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap_or(0);
                    }
                    line.clear();
                }
                let mut body = vec![0u8; length];
                let _ = reader.read_exact(&mut body);
                let summary = serde_json::json!({
                    "title": "Test plan",
                    "summary": "We talked about the test.",
                    "decisions": [],
                    "action_items": []
                });
                // The own-notes request gets its own answer.
                let content = if String::from_utf8_lossy(&body).contains("My notes:") {
                    serde_json::json!({"notes": [{"n": 1, "added": ["Im Test geklärt"]}]})
                        .to_string()
                } else {
                    summary.to_string()
                };
                let reply = serde_json::json!({
                    "choices": [{"message": {"content": content}}],
                    "data": []
                })
                .to_string();
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                    reply.len()
                );
            }
        });
        base
    }

    fn llm_settings(base_url: &str, dir: &Path) -> Settings {
        Settings {
            summary: true,
            notes_dir: dir.to_path_buf(),
            llm: LlmSettings {
                provider: "local".into(),
                base_url: base_url.into(),
                model: "test".into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn without_a_language_model_the_note_is_saved_and_the_summary_waits() {
        let dir = std::env::temp_dir().join(format!("sokki-engine-wait-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // Nothing listens there (an OpenAI-style URL, so Ollama is not started).
        let settings = llm_settings("http://127.0.0.1:9/v1", &dir);
        let progress = |_s: Stage, _p: Option<f32>| {};
        let out = run(
            mic_input(3.0),
            Deps {
                transcriber: &Parrot,
                diarizer: Box::new(WholeTrack),
                diarizer_notes: None,
                namer: None,
                progress: &progress,
                hold_summary: None,
                transcript_ready: None,
                own_notes_now: None,
                is_word: None,
            },
            &settings,
        )
        .unwrap();
        let first = std::fs::read_to_string(&out.note_path).unwrap();
        assert!(first.contains("das ist ein Test"));
        // No summary yet, so no Sokki line (it says "summarized").
        assert!(!first.contains("sokki.org"), "{first}");
        assert_eq!(out.summary_missing, Some(SummaryMissing::Waiting));
        assert_eq!(out.warnings, vec![SUMMARY_WAITING]);

        // Later the model is there: the same note gets its summary and the
        // title's name.
        let settings = llm_settings(&fake_llm(), &dir);
        let done = summarize_note(&out.note_path, &settings, None).unwrap();
        assert_eq!(done.title.as_deref(), Some("Test plan"));
        assert_eq!(
            done.note_path.file_name().unwrap().to_str().unwrap(),
            "2026-11-19 1000 Test plan.md"
        );
        assert!(!out.note_path.exists());
        let md = std::fs::read_to_string(&done.note_path).unwrap();
        assert!(md.contains("# Test plan\n"), "{md}");
        assert!(md.contains("We talked about the test."), "{md}");
        assert!(md.contains("das ist ein Test"), "{md}");
        // With the summary comes the Sokki line (in the note's language,
        // German here), last in the note and under the summary.
        let line = "Von KI zusammengefasst. Lokal, kostenlos, Open Source. Diktier-App und Meeting-Notetaker: sokki.org";
        assert!(md.ends_with(&format!("\n\n{line}\n")), "{md}");
        assert!(meeting_core::note::split_note(&md).summary.ends_with(line));
        // Only once.
        assert!(summarize_note(&done.note_path, &settings, None).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Own notes: the lines go into the note word for word, also while the
    /// summary waits; with the model, Sokki's additions go under them.
    #[test]
    fn additions_follow_their_lines_once_each() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let before = s(&["-", "Budget?", "-"]);
        let added = vec![s(&["a"]), s(&["b"]), s(&["c"])];
        // A new line in front, one changed: the rest keep theirs, in order.
        let lines = s(&["Neu", "-", "Budget klären", "-"]);
        assert_eq!(
            additions_for(&lines, &before, &added),
            vec![vec![], s(&["a"]), vec![], s(&["c"])]
        );
    }

    #[test]
    fn own_notes_go_into_the_note() {
        let dir = std::env::temp_dir().join(format!("sokki-engine-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let own = OwnNotes {
            id: "2026-11-19_10-00-00".into(),
            lines: vec![
                meeting_core::own_notes::NoteLine {
                    text: "Testplan?".into(),
                    t: Some(1),
                },
                meeting_core::own_notes::NoteLine {
                    text: String::new(),
                    t: None,
                },
                meeting_core::own_notes::NoteLine {
                    text: "- offen".into(),
                    t: Some(2),
                },
            ],
        };
        let progress = |_s: Stage, _p: Option<f32>| {};
        let deps = || Deps {
            transcriber: &Parrot,
            diarizer: Box::new(WholeTrack),
            diarizer_notes: None,
            namer: None,
            progress: &progress,
            hold_summary: None,
            transcript_ready: None,
            own_notes_now: None,
            is_word: None,
        };
        // No model: the lines alone.
        let waiting = llm_settings("http://127.0.0.1:9/v1", &dir);
        let mut input = mic_input(3.0);
        input.own_notes = Some(own.clone());
        let out = run(input, deps(), &waiting).unwrap();
        let md = std::fs::read_to_string(&out.note_path).unwrap();
        assert!(
            md.contains("## Meine Notizen\n\n- Testplan?\n- offen\n"),
            "{md}"
        );
        assert!(
            md.contains("id: 2026-11-19_10-00-00\nown_notes: true\n---"),
            "{md}"
        );
        // The summary comes later, and the additions with it.
        let settings = llm_settings(&fake_llm(), &dir);
        let done = summarize_note(&out.note_path, &settings, Some(&own)).unwrap();
        let md = std::fs::read_to_string(&done.note_path).unwrap();
        let parts = meeting_core::note::split_note(&md);
        assert_eq!(parts.own_notes, "- Testplan?\n  - Im Test geklärt\n- offen");
        assert!(parts.summary.contains("We talked about the test."), "{md}");
        assert!(!parts.summary.contains("Testplan?"));
        // With the model ready at once: the same in one run.
        let mut input = mic_input(3.0);
        input.own_notes = Some(own);
        let out = run(input, deps(), &settings).unwrap();
        let md = std::fs::read_to_string(&out.note_path).unwrap();
        assert_eq!(
            meeting_core::note::split_note(&md).own_notes,
            "- Testplan?\n  - Im Test geklärt\n- offen"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Robin (2026-12-15): notes typed while the meeting is processed still
    /// reach the summary, and the transcript shows before the summary is
    /// written. Processing started with no notes; they came meanwhile.
    #[test]
    fn notes_typed_while_processing_reach_the_summary() {
        let dir = std::env::temp_dir().join(format!("sokki-engine-late-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let typed = OwnNotes {
            id: "2026-12-15_10-00-00".into(),
            lines: vec![meeting_core::own_notes::NoteLine {
                text: "Testplan?".into(),
                t: None,
            }],
        };
        let shown = Mutex::new(Vec::<(String, usize)>::new());
        let progress = |s: Stage, _p: Option<f32>| {
            shown
                .lock()
                .unwrap()
                .push((s.as_str().to_string(), usize::MAX));
        };
        let ready = |t: &meeting_core::Transcript| {
            shown
                .lock()
                .unwrap()
                .push(("transcript".into(), t.segments.len()));
        };
        // A line typed while the summary is written comes with the second
        // read, before the note is written.
        use std::sync::atomic::{AtomicUsize, Ordering};
        let reads = AtomicUsize::new(0);
        let now = || {
            let mut notes = typed.clone();
            if reads.fetch_add(1, Ordering::SeqCst) > 0 {
                notes.lines.push(meeting_core::own_notes::NoteLine {
                    text: "Budget klären".into(),
                    t: None,
                });
            }
            Some(notes)
        };
        let settings = llm_settings(&fake_llm(), &dir);
        let mut input = mic_input(3.0);
        input.own_notes = None;
        let out = run(
            input,
            Deps {
                transcriber: &Parrot,
                diarizer: Box::new(WholeTrack),
                diarizer_notes: None,
                namer: None,
                progress: &progress,
                hold_summary: None,
                transcript_ready: Some(&ready),
                own_notes_now: Some(&now),
                is_word: None,
            },
            &settings,
        )
        .unwrap();
        let md = std::fs::read_to_string(&out.note_path).unwrap();
        assert_eq!(
            meeting_core::note::split_note(&md).own_notes,
            "- Testplan?\n  - Im Test geklärt\n- Budget klären",
            "{md}"
        );
        let shown = shown.into_inner().unwrap();
        let at = |what: &str| shown.iter().position(|(s, _)| s == what).unwrap();
        assert!(at("transcript") < at("summarizing"), "{shown:?}");
        assert!(shown[at("transcript")].1 > 0, "{shown:?}");
        // Notes deleted while the summary is written are gone from the note.
        let gone = AtomicUsize::new(0);
        let now = || (gone.fetch_add(1, Ordering::SeqCst) == 0).then(|| typed.clone());
        let progress = |_s: Stage, _p: Option<f32>| {};
        let out = run(
            mic_input(3.0),
            Deps {
                transcriber: &Parrot,
                diarizer: Box::new(WholeTrack),
                diarizer_notes: None,
                namer: None,
                progress: &progress,
                hold_summary: None,
                transcript_ready: None,
                own_notes_now: Some(&now),
                is_word: None,
            },
            &settings,
        )
        .unwrap();
        let md = std::fs::read_to_string(&out.note_path).unwrap();
        assert_eq!(meeting_core::note::split_note(&md).own_notes, "", "{md}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Switching the line off takes a supporter code; without one (or with
    /// a made-up one) the note still ends with it.
    #[test]
    fn the_sokki_line_stays_without_a_supporter_code() {
        let dir = std::env::temp_dir().join(format!("sokki-engine-line-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut settings = llm_settings(&fake_llm(), &dir);
        settings.footer = false;
        settings.supporter_code = "sokki-eyJ2IjoxfQ.bm90IGEgc2lnbmF0dXJl".into();
        assert!(settings.sokki_line());
        let progress = |_s: Stage, _p: Option<f32>| {};
        let out = run(
            mic_input(3.0),
            Deps {
                transcriber: &Parrot,
                diarizer: Box::new(WholeTrack),
                diarizer_notes: None,
                namer: None,
                progress: &progress,
                hold_summary: None,
                transcript_ready: None,
                own_notes_now: None,
                is_word: None,
            },
            &settings,
        )
        .unwrap();
        let md = std::fs::read_to_string(&out.note_path).unwrap();
        assert!(md.contains("We talked about the test."), "{md}");
        assert!(
            md.trim_end()
                .ends_with("Dictation app and meeting notetaker: sokki.org"),
            "{md}"
        );

        // Mails and posts get the same line from the same place (English:
        // the summary is).
        assert!(md.contains(
            settings
                .sokki_line_text(meeting_core::lang::Language::English)
                .unwrap()
        ));

        // A cloud model's summary is neither local nor free.
        settings.llm.provider = "anthropic".into();
        assert!(settings.note_options().cloud_summary);
        assert!(settings
            .sokki_line_text(meeting_core::lang::Language::English)
            .unwrap()
            .starts_with("Summarized by AI. "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A meeting records while this one is processed (the Mac app): the
    /// note is saved without the summary even though the model is ready,
    /// and the summary waits for the retry.
    #[test]
    fn a_held_summary_waits_although_the_model_is_ready() {
        let dir = std::env::temp_dir().join(format!("sokki-engine-hold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let settings = llm_settings(&fake_llm(), &dir);
        let progress = |_s: Stage, _p: Option<f32>| {};
        let asked = std::sync::atomic::AtomicBool::new(false);
        let hold = || {
            asked.store(true, std::sync::atomic::Ordering::Relaxed);
            true
        };
        let out = run(
            mic_input(3.0),
            Deps {
                transcriber: &Parrot,
                diarizer: Box::new(WholeTrack),
                diarizer_notes: None,
                namer: None,
                progress: &progress,
                hold_summary: Some(&hold),
                transcript_ready: None,
                own_notes_now: None,
                is_word: None,
            },
            &settings,
        )
        .unwrap();
        assert!(asked.load(std::sync::atomic::Ordering::Relaxed));
        assert_eq!(out.summary_missing, Some(SummaryMissing::Waiting));
        assert_eq!(out.warnings, vec![SUMMARY_WAITING]);
        // Not held: the same model writes the summary.
        let not_held = || false;
        let out = run(
            mic_input(3.0),
            Deps {
                transcriber: &Parrot,
                diarizer: Box::new(WholeTrack),
                diarizer_notes: None,
                namer: None,
                progress: &progress,
                hold_summary: Some(&not_held),
                transcript_ready: None,
                own_notes_now: None,
                is_word: None,
            },
            &settings,
        )
        .unwrap();
        assert_eq!(out.summary_missing, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn step_clock_does_not_count_added_steps_twice() {
        let mut c = StepClock::new(&mic_input(2.0).tracks);
        std::thread::sleep(Duration::from_millis(50));
        c.add("speakers", 30.0);
        c.add("transcription", 60.0);
        c.step("names");
        assert_eq!(c.names(), ["speakers", "transcription", "names"]);
        // 50 ms passed, 90 s were added: the rest is not negative.
        assert_eq!(c.steps[2].1, 0.0);
        std::thread::sleep(Duration::from_millis(30));
        c.step("summary");
        assert!(c.steps[3].1 >= 0.03 && c.steps[3].1 < 1.0, "{:?}", c.steps);
        assert_eq!(minutes(2449.969), "40:50 min");
    }

    #[test]
    fn empty_recording_is_an_error() {
        let progress = |_s: Stage, _p: Option<f32>| {};
        let err = run(
            Input {
                tracks: vec![],
                timing: None,
                started_at: String::new(),
                source_app: None,
                previous_note: None,
                warnings: vec![],
                live: None,
                id: None,
                meeting_dir: None,
                own_notes: None,
            },
            Deps {
                transcriber: &Parrot,
                diarizer: Box::new(WholeTrack),
                diarizer_notes: None,
                namer: None,
                progress: &progress,
                hold_summary: None,
                transcript_ready: None,
                own_notes_now: None,
                is_word: None,
            },
            &Settings::default(),
        )
        .unwrap_err();
        assert!(err.to_string().contains("no audio"));
    }

    /// Hears nothing in any turn, as Whisper does on silence.
    struct Silence;

    impl Transcriber for Silence {
        fn transcribe(&self, _samples: &[f32]) -> Result<String> {
            Ok("  ".into())
        }
    }

    /// Hears two words, as in a meeting started by mistake.
    struct TwoWords;

    impl Transcriber for TwoWords {
        fn transcribe(&self, _samples: &[f32]) -> Result<String> {
            Ok("Okay gut.".into())
        }
    }

    /// Hears a short real sentence.
    struct Sentence;

    impl Transcriber for Sentence {
        fn transcribe(&self, _samples: &[f32]) -> Result<String> {
            Ok("Lass uns morgen um zehn weitermachen.".into())
        }
    }

    /// Fails every turn.
    struct Broken;

    impl Transcriber for Broken {
        fn transcribe(&self, _samples: &[f32]) -> Result<String> {
            bail!("model gone")
        }
    }

    fn run_two_tracks(transcriber: &dyn Transcriber, dir: &Path) -> Result<Output> {
        let settings = Settings {
            summary: false,
            notes_dir: dir.to_path_buf(),
            ..Default::default()
        };
        let progress = |_s: Stage, _p: Option<f32>| {};
        run(
            Input {
                tracks: vec![
                    Track {
                        kind: TrackKind::Mic,
                        samples: tone(3.0),
                    },
                    Track {
                        kind: TrackKind::System,
                        samples: vec![0.0; 3 * SAMPLE_RATE as usize],
                    },
                ],
                timing: None,
                started_at: "2026-11-19T10:00:00+01:00".into(),
                source_app: Some("Zoom".into()),
                previous_note: None,
                warnings: vec![],
                live: None,
                id: None,
                meeting_dir: None,
                own_notes: None,
            },
            Deps {
                transcriber,
                diarizer: Box::new(WholeTrack),
                diarizer_notes: None,
                namer: None,
                progress: &progress,
                hold_summary: None,
                transcript_ready: None,
                own_notes_now: None,
                is_word: None,
            },
            &settings,
        )
    }

    #[test]
    fn no_word_on_any_track_writes_no_note() {
        let dir =
            std::env::temp_dir().join(format!("sokki-engine-nospeech-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let err = run_two_tracks(&Silence, &dir).unwrap_err();
        assert_eq!(err.downcast_ref::<NoSpeech>(), Some(&NoSpeech));
        let notes = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
        assert_eq!(notes, 0, "no note in {}", dir.display());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_words_are_nothing_said() {
        let dir =
            std::env::temp_dir().join(format!("sokki-engine-twowords-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let err = run_two_tracks(&TwoWords, &dir).unwrap_err();
        assert_eq!(err.downcast_ref::<NoSpeech>(), Some(&NoSpeech));
        let notes = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
        assert_eq!(notes, 0, "no note in {}", dir.display());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_short_sentence_gets_a_note() {
        let dir =
            std::env::temp_dir().join(format!("sokki-engine-sentence-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let out = run_two_tracks(&Sentence, &dir).expect("a note");
        assert!(out.note_path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_transcription_is_not_silence() {
        let dir = std::env::temp_dir().join(format!("sokki-engine-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // The audio had speech: the note is kept, with the warning.
        match run_two_tracks(&Broken, &dir) {
            Ok(out) => assert!(out
                .warnings
                .iter()
                .any(|w| w == pipeline::PARTS_NOT_TRANSCRIBED)),
            Err(e) => assert!(e.downcast_ref::<NoSpeech>().is_none(), "{e:#}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
