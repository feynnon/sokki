//! sokki-engine: the part of Sokki every host shares.
//!
//! - [`process`]: one recorded meeting in, one Markdown note out. The host
//!   passes in its speech recogniser and speaker detector (the macOS app uses
//!   Sokki's engine and a GPU worker; the Linux service its own).
//! - [`lifecycle`]: the meeting lifecycle (idle → asking → recording) as a
//!   pure state machine, so "never record without a yes" is testable.
//! - [`live`]: transcribing a meeting while it is recorded, so only the
//!   tail is left after the call.
//! - [`llm`]: language-model settings, status, starting Ollama and
//!   downloading a model.
//! - [`cleanup`]: cleaning up a dictation with a local model while it is
//!   spoken.
//! - [`hooks`]: the person's own commands, run on events (HOOKS.md).
//! - [`profile`], [`vocab`]: the coach's weekly profile of the person and
//!   their vocabulary, counted without a model.
//! - [`supporter`]: supporter codes (who may switch off the Sokki line).
//! - [`feedback`]: a problem or wish sent to Sokki, with what Sokki found.
//! - [`tracks`], [`speakers`]: small shared pieces (track alignment, the
//!   speakers file).
//!
//! No platform code lives here; see ARCHITECTURE.md.

#[cfg(feature = "asr")]
pub mod asr;
pub mod cleanup;
pub mod cli_install;
pub mod coach;
pub mod download_link;
pub mod embed;
pub mod feedback;
pub mod hooks;
pub mod lifecycle;
pub mod live;
pub mod llm;
pub mod process;
pub mod profile;
pub mod speakers;
pub mod supporter;
pub mod talk;
pub mod tracks;
pub mod vocab;
pub mod voices;
pub mod window_context;
pub mod workflows;

pub use process::{
    provisional_title, rewrite_summary, run, summarize_note, Deps, Input, NoSpeech, Output,
    OwnNotes, Settings, Stage, Summarized, SummaryMissing, MIN_WORDS, SUMMARY_FAILED,
    SUMMARY_WAITING,
};
