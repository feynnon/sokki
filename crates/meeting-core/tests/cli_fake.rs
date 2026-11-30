//! The CLI backend (`cli_llm`) against `scripts/fake-llm-cli`: the flags it
//! sends, the answers it reads, and what each failure becomes. No model,
//! no tokens.

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::*;
use meeting_core::cli_llm::{logged_in, CliError, CliFailure, CliKind};
use meeting_core::summary::{LlmConfig, LlmSummarizer};
use meeting_core::Summarizer;

/// A folder with the fake linked as `claude` and `codex`, a log of the
/// calls, and the mode file.
struct Fake {
    dir: PathBuf,
}

impl Fake {
    fn new(tag: &str, mode: &str) -> Fake {
        let dir = std::env::temp_dir().join(format!("sokki-fake-cli-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fake-llm-cli");
        for name in ["claude", "codex"] {
            std::fs::copy(&script, dir.join(name)).unwrap();
        }
        std::fs::write(dir.join("fake-cli-mode"), mode).unwrap();
        Fake { dir }
    }
    fn bin(&self, kind: CliKind) -> PathBuf {
        self.dir.join(kind.binary())
    }
    fn cfg(&self, kind: CliKind) -> LlmConfig {
        LlmConfig::cli(kind, self.bin(kind).to_string_lossy(), "opus")
    }
    /// The arguments of every call, as the fake logged them.
    fn calls(&self) -> String {
        std::fs::read_to_string(self.dir.join("calls.log")).unwrap_or_default()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn failure(e: &anyhow::Error) -> CliFailure {
    e.chain()
        .find_map(|c| c.downcast_ref::<CliError>())
        .map(|c| c.failure)
        .unwrap_or_else(|| panic!("not a CLI error: {e:#}"))
}

#[test]
fn claude_summarizes_with_everything_but_the_model_off() {
    let fake = Fake::new("claude-ok", "ok");
    let (sum, stats) = LlmSummarizer::new(fake.cfg(CliKind::Claude))
        .summarize_with_stats(&load_fixture("de_team_meeting.txt"))
        .unwrap();
    assert_eq!(sum.title, "Fake meeting about the test");
    assert_eq!(sum.decisions.len(), 1);
    assert_eq!(stats.requests, 1);
    let calls = fake.calls();
    for flag in [
        "-p",
        "--output-format json",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--disable-slash-commands",
        "disableAllHooks",
        "--model opus",
        "--json-schema",
    ] {
        assert!(calls.contains(flag), "missing {flag} in {calls}");
    }
    // The transcript goes in on stdin, never on the command line.
    assert!(!calls.contains("Budget"), "{calls}");
}

#[test]
fn codex_summarizes_in_an_empty_folder_without_the_persons_config() {
    let fake = Fake::new("codex-ok", "ok");
    let sum = LlmSummarizer::new(fake.cfg(CliKind::Codex))
        .summarize_with_stats(&load_fixture("de_team_meeting.txt"))
        .unwrap()
        .0;
    assert_eq!(sum.action_items.len(), 1);
}

#[test]
fn plain_answers_need_no_schema() {
    let fake = Fake::new("plain", "ok");
    for kind in [CliKind::Claude, CliKind::Codex] {
        let title = LlmSummarizer::new(fake.cfg(kind))
            .provisional_title("[00:01] Anna: Wir planen das Sommerfest.")
            .unwrap();
        assert_eq!(title, "Fake meeting about the test");
    }
}

#[test]
fn a_signed_out_cli_says_so_and_spends_nothing() {
    let fake = Fake::new("out", "logged_out");
    for kind in [CliKind::Claude, CliKind::Codex] {
        assert_eq!(logged_in(kind, &fake.bin(kind)), Some(false));
        let e = LlmSummarizer::new(fake.cfg(kind))
            .summarize(&load_fixture("de_team_meeting.txt"))
            .unwrap_err();
        assert_eq!(failure(&e), CliFailure::LoggedOut, "{e:#}");
    }
    let ok = Fake::new("in", "ok");
    assert_eq!(
        logged_in(CliKind::Claude, &ok.bin(CliKind::Claude)),
        Some(true)
    );
}

#[test]
fn a_used_up_subscription_is_a_limit() {
    let fake = Fake::new("limit", "limit");
    for kind in [CliKind::Claude, CliKind::Codex] {
        let e = LlmSummarizer::new(fake.cfg(kind))
            .summarize(&load_fixture("de_team_meeting.txt"))
            .unwrap_err();
        assert_eq!(failure(&e), CliFailure::Limit, "{e:#}");
    }
}

#[test]
fn a_hanging_cli_is_stopped_at_the_timeout() {
    let fake = Fake::new("hang", "hang");
    let cfg = LlmConfig {
        timeout: Duration::from_secs(2),
        ..fake.cfg(CliKind::Claude)
    };
    let t0 = Instant::now();
    let e = LlmSummarizer::new(cfg)
        .summarize(&load_fixture("de_team_meeting.txt"))
        .unwrap_err();
    assert_eq!(failure(&e), CliFailure::Timeout, "{e:#}");
    assert!(t0.elapsed() < Duration::from_secs(10), "{:?}", t0.elapsed());
}

#[test]
fn garbage_and_a_missing_cli_are_failures_not_panics() {
    let fake = Fake::new("garbage", "garbage");
    let e = LlmSummarizer::new(fake.cfg(CliKind::Codex))
        .summarize(&load_fixture("de_team_meeting.txt"))
        .unwrap_err();
    assert_eq!(failure(&e), CliFailure::Failed, "{e:#}");
    let gone = LlmConfig::cli(CliKind::Claude, "/nonexistent/claude", "");
    let e = LlmSummarizer::new(gone)
        .summarize(&load_fixture("de_team_meeting.txt"))
        .unwrap_err();
    assert_eq!(failure(&e), CliFailure::Missing, "{e:#}");
}
