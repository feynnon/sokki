//! The CLI backend (`cli_llm`) against `scripts/fake-llm-cli`: the flags it
//! sends, the answers it reads, and what each failure becomes. No model,
//! no tokens.

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::*;
use meeting_core::cli_llm::{clear_limit, limited_until, logged_in, CliError, CliFailure, CliKind};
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
        for name in ["claude", "codex", "opencode"] {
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

fn cli_error(e: &anyhow::Error) -> CliError {
    e.chain()
        .find_map(|c| c.downcast_ref::<CliError>())
        .cloned()
        .unwrap_or_else(|| panic!("not a CLI error: {e:#}"))
}

fn failure(e: &anyhow::Error) -> CliFailure {
    cli_error(e).failure
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

#[test]
fn opencode_summarizes_with_its_own_config_and_every_tool_denied() {
    let fake = Fake::new("opencode-ok", "ok");
    let sum = LlmSummarizer::new(fake.cfg(CliKind::OpenCode))
        .summarize(&load_fixture("de_team_meeting.txt"))
        .unwrap();
    assert_eq!(sum.title, "Fake meeting about the test");
    let calls = fake.calls();
    for part in [
        "run --standalone --agent sokki --format json",
        "--model opus",
        r#""effect":"deny""#,
        r#""mode":"primary""#,
    ] {
        assert!(calls.contains(part), "missing {part} in {calls}");
    }
    let e = LlmSummarizer::new(Fake::new("opencode-out", "logged_out").cfg(CliKind::OpenCode))
        .summarize(&load_fixture("de_team_meeting.txt"))
        .unwrap_err();
    assert_eq!(failure(&e), CliFailure::Failed);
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
        "--output-format stream-json",
        "--verbose",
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
fn a_used_up_subscription_is_a_limit_with_its_reset() {
    let fake = Fake::new("limit", "limit");
    for (kind, hours) in [(CliKind::Claude, 1), (CliKind::Codex, 2)] {
        let e = LlmSummarizer::new(fake.cfg(kind))
            .summarize(&load_fixture("de_team_meeting.txt"))
            .unwrap_err();
        let e = cli_error(&e);
        assert_eq!(e.failure, CliFailure::Limit, "{e}");
        assert!(!e.held, "{e}");
        // Claude's rate_limit_event: in an hour; Codex's "try again at
        // h:mm PM": in two (to the minute).
        let at = e.resets_at.expect("a reset time");
        let want = now() + hours * 3600;
        assert!((at - want).abs() <= 90, "{kind:?}: {at} vs {want}");
        assert_eq!(limited_until(kind, &fake.bin(kind)), Some(at));
    }
}

#[test]
fn a_full_subscription_is_asked_once_not_by_every_job() {
    let fake = Fake::new("hold", "limit");
    let bin = fake.bin(CliKind::Claude);
    let sum = LlmSummarizer::new(fake.cfg(CliKind::Claude));
    let first = cli_error(&sum.provisional_title("[00:01] Anna: Hallo.").unwrap_err());
    assert!(!first.held);
    let calls = fake.calls().lines().count();
    // Every job after it, with any prompt, gets the limit at once and the
    // CLI isn't started.
    for _ in 0..3 {
        let e = cli_error(
            &sum.summarize(&load_fixture("de_team_meeting.txt"))
                .unwrap_err(),
        );
        assert_eq!(e.failure, CliFailure::Limit);
        assert!(e.held);
        assert_eq!(e.resets_at, first.resets_at);
    }
    assert_eq!(fake.calls().lines().count(), calls, "{}", fake.calls());
    // The reset came (or the person asked to try now): the next job asks
    // again and the answer clears the limit.
    std::fs::write(fake.dir.join("fake-cli-mode"), "ok").unwrap();
    assert!(clear_limit(&bin));
    assert_eq!(
        sum.provisional_title("[00:01] Anna: Hallo.").unwrap(),
        "Fake meeting about the test"
    );
    assert_eq!(limited_until(CliKind::Claude, &bin), None);
}

#[test]
fn a_limit_without_a_reset_time_rests_a_while() {
    let fake = Fake::new("vague", "limit_vague");
    for kind in [CliKind::Claude, CliKind::Codex] {
        let e = cli_error(
            &LlmSummarizer::new(fake.cfg(kind))
                .provisional_title("[00:01] Anna: Hallo.")
                .unwrap_err(),
        );
        assert_eq!(e.failure, CliFailure::Limit, "{e}");
        let wait = meeting_core::cli_llm::LIMIT_WAIT.as_secs() as i64;
        assert!((e.resets_at.unwrap() - now() - wait).abs() <= 5, "{e}");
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

/// Claude Code started ahead of its request (`Waiting`, the dictation
/// cleanup): the request goes in as one stream-json line, the answer comes
/// back, and nothing leaves the process on the command line.
#[test]
fn a_waiting_claude_answers_one_request_sent_later() {
    use meeting_core::cli_llm::{CliRequest, Waiting};
    let fake = Fake::new("waiting", "ok");
    let bin = fake.bin(CliKind::Claude);
    let req = CliRequest {
        kind: CliKind::Claude,
        binary: &bin,
        model: "sonnet",
        system: "You clean up a dictated transcript. (test)",
        prompt: "",
        schema: None,
        timeout: Duration::from_secs(20),
        background: false,
        agent: None,
    };
    let waiting = Waiting::start(&req).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    let answer = waiting
        .ask("also äh das ist ein Test", Duration::from_secs(20))
        .unwrap();
    assert_eq!(answer.text, "[cleaned] also das ist ein Test");
    let calls = fake.calls();
    assert!(calls.contains("--input-format stream-json"), "{calls}");
    assert!(
        calls.contains("--tools  ") || calls.contains("--tools "),
        "{calls}"
    );
    assert!(
        !calls.contains("das ist ein Test"),
        "the text never goes on the command line"
    );
}

/// A waiting process for a signed-out Claude Code reports it like `run`.
#[test]
fn a_waiting_claude_signed_out_is_a_logged_out_failure() {
    use meeting_core::cli_llm::{CliRequest, Waiting};
    let fake = Fake::new("waiting-out", "logged_out");
    let bin = fake.bin(CliKind::Claude);
    let req = CliRequest {
        kind: CliKind::Claude,
        binary: &bin,
        model: "",
        system: "You clean up a dictated transcript. (test)",
        prompt: "",
        schema: None,
        timeout: Duration::from_secs(20),
        background: false,
        agent: None,
    };
    let e = Waiting::start(&req)
        .unwrap()
        .ask("Hallo", Duration::from_secs(20))
        .unwrap_err();
    assert_eq!(failure(&e), CliFailure::LoggedOut);
}
