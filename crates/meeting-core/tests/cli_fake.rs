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
        for name in ["claude", "codex", "opencode", "agy", "copilot"] {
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

/// Antigravity is off in Sokki until it can delete what it keeps
/// (`cli_llm::AGY_FORGETS_VERIFIED`); these tests check how it would run.
fn try_agy() {
    std::env::set_var("SOKKI_TRY_AGY", "1");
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
fn copilot_summarizes_with_every_tool_hidden_in_a_folder_of_its_own() {
    let fake = Fake::new("copilot-ok", "ok");
    let cfg = LlmConfig::cli(
        CliKind::Copilot,
        fake.bin(CliKind::Copilot).to_string_lossy(),
        "",
    );
    let sum = LlmSummarizer::new(cfg)
        .summarize(&load_fixture("de_team_meeting.txt"))
        .unwrap();
    assert_eq!(sum.title, "Fake meeting about the test");
    let calls = fake.calls();
    for part in [
        "--output-format json",
        "--available-tools=",
        "--no-custom-instructions",
        "--disable-builtin-mcps",
        "--no-ask-user",
    ] {
        assert!(calls.contains(part), "{part} missing in {calls}");
    }
    // No model named: Copilot picks ("Auto"), the only choice on Copilot Free.
    assert!(!calls.contains("--model"), "{calls}");
    assert_eq!(
        logged_in(CliKind::Copilot, &fake.bin(CliKind::Copilot)),
        Some(true)
    );
}

#[test]
fn copilot_signed_out_or_without_a_plan_is_signed_out() {
    for mode in ["logged_out", "no_plan"] {
        let fake = Fake::new(&format!("copilot-{mode}"), mode);
        let bin = fake.bin(CliKind::Copilot);
        assert_eq!(logged_in(CliKind::Copilot, &bin), Some(false), "{mode}");
        // An account only for a valid sign-in: Einrichten then says "no
        // plan" instead of signing in again. An expired login that still
        // names itself must sign in again.
        let a = meeting_core::cli_llm::auth_status(CliKind::Copilot, &bin, None).unwrap();
        let want = (mode == "no_plan").then(|| "fake-user".to_string());
        assert_eq!(a.account, want, "{mode}");
        let e = LlmSummarizer::new(LlmConfig::cli(CliKind::Copilot, bin.to_string_lossy(), ""))
            .summarize(&load_fixture("de_team_meeting.txt"))
            .unwrap_err();
        assert_eq!(failure(&e), CliFailure::LoggedOut, "{mode}: {e:#}");
    }
    // A plan named in the status counts even with no allowance listed
    // (an organisation's seat may list none).
    let fake = Fake::new("copilot-plan_no_quota", "plan_no_quota");
    assert_eq!(
        logged_in(CliKind::Copilot, &fake.bin(CliKind::Copilot)),
        Some(true)
    );
    let fake = Fake::new("copilot-limit", "limit");
    let bin = fake.bin(CliKind::Copilot);
    let e = LlmSummarizer::new(LlmConfig::cli(CliKind::Copilot, bin.to_string_lossy(), ""))
        .summarize(&load_fixture("de_team_meeting.txt"))
        .unwrap_err();
    assert_eq!(failure(&e), CliFailure::Limit, "{e:#}");
    assert!(limited_until(CliKind::Copilot, &bin).is_some());
    clear_limit(&bin);
}

/// The real GitHub Copilot CLI ($COPILOT_REAL_BIN) end to end against
/// GitHub, on the signed-in account's plan (Copilot Free counts): a made-up
/// meeting in, a summary out. Spends one request of the plan. Not in CI.
#[test]
#[ignore]
fn real_copilot_summarizes_with_github() {
    let bin = PathBuf::from(std::env::var_os("COPILOT_REAL_BIN").expect("COPILOT_REAL_BIN"));
    assert_eq!(
        logged_in(CliKind::Copilot, &bin),
        Some(true),
        "signed in with a plan"
    );
    let cfg = LlmConfig::cli(CliKind::Copilot, bin.to_string_lossy(), "");
    let started = Instant::now();
    let sum = LlmSummarizer::new(cfg)
        .summarize(&load_fixture("de_team_meeting.txt"))
        .unwrap();
    eprintln!(
        "real copilot (GitHub) wrote the summary in {:.1} s: {sum:#?}",
        started.elapsed().as_secs_f64()
    );
    assert!(!sum.title.trim().is_empty());
}

/// The real GitHub Copilot CLI ($COPILOT_REAL_BIN) end to end, answered by
/// `scripts/fake-openai-server.py` through Copilot's own-provider variables
/// instead of GitHub (how to run it: that script's header). Checks Sokki's
/// flags against the real CLI, the events it prints, and that the model
/// was offered no tools. Not in CI: it needs the CLI and the server.
#[test]
#[ignore]
fn real_copilot_summarizes_through_a_stand_in_model() {
    let Some(bin) = std::env::var_os("COPILOT_REAL_BIN") else {
        panic!("set COPILOT_REAL_BIN and COPILOT_PROVIDER_BASE_URL");
    };
    let cfg = LlmConfig::cli(CliKind::Copilot, PathBuf::from(bin).to_string_lossy(), "");
    let started = Instant::now();
    let sum = LlmSummarizer::new(cfg)
        .summarize(&load_fixture("de_team_meeting.txt"))
        .unwrap();
    assert_eq!(sum.title, "Fake meeting about the test");
    eprintln!(
        "real copilot answered in {:.1} s",
        started.elapsed().as_secs_f64()
    );
}

/// The real Copilot CLI's sign-in check ($COPILOT_REAL_BIN): it must
/// answer (signed in or not) within the check's 15 s; `EXPECT_COPILOT`
/// ("in" or "out") says which.
#[test]
#[ignore]
fn real_copilot_says_whether_it_is_signed_in() {
    let bin = PathBuf::from(std::env::var_os("COPILOT_REAL_BIN").expect("COPILOT_REAL_BIN"));
    let started = Instant::now();
    let a = meeting_core::cli_llm::auth_status(CliKind::Copilot, &bin, None).expect("an answer");
    eprintln!(
        "copilot sign-in: {} (account known: {}) in {:.1} s",
        a.logged_in,
        a.account.is_some(),
        started.elapsed().as_secs_f64()
    );
    match std::env::var("EXPECT_COPILOT").as_deref() {
        Ok("in") => assert!(a.logged_in),
        Ok("out") => assert!(!a.logged_in),
        _ => {}
    }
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
        session: None,
        kind: CliKind::Claude,
        binary: &bin,
        model: "sonnet",
        system: "You clean up a dictated transcript. (test)",
        prompt: "",
        schema: None,
        timeout: Duration::from_secs(20),
        background: false,
        agent: None,
        web_search: false,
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
        session: None,
        kind: CliKind::Claude,
        binary: &bin,
        model: "",
        system: "You clean up a dictated transcript. (test)",
        prompt: "",
        schema: None,
        timeout: Duration::from_secs(20),
        background: false,
        agent: None,
        web_search: false,
    };
    let e = Waiting::start(&req)
        .unwrap()
        .ask("Hallo", Duration::from_secs(20))
        .unwrap_err();
    assert_eq!(failure(&e), CliFailure::LoggedOut);
}

/// Antigravity: the prompt on stdin as one stream-json message, Sokki's
/// settings for this run only, every tool denied; signed out it prints a
/// sign-in address and exits 0, which is a signed-out failure.
#[test]
fn antigravity_summarizes_with_every_tool_denied() {
    try_agy();
    let fake = Fake::new("agy-ok", "ok");
    let sum = LlmSummarizer::new(fake.cfg(CliKind::Antigravity))
        .summarize(&load_fixture("de_team_meeting.txt"))
        .unwrap();
    assert_eq!(sum.title, "Fake meeting about the test");
    let calls = fake.calls();
    for part in [
        "agy -p --input-format stream-json --output-format stream-json",
        "--disable-slash-commands",
        "--sandbox",
        "--settings",
        "command(regex:.*)",
        "read_url(*)",
        "--model opus",
        "--json-schema",
    ] {
        assert!(calls.contains(part), "missing {part} in {calls}");
    }
    assert!(
        !calls.contains("Budget"),
        "the transcript never goes on the command line"
    );
    let e = LlmSummarizer::new(Fake::new("agy-out", "logged_out").cfg(CliKind::Antigravity))
        .summarize(&load_fixture("de_team_meeting.txt"))
        .unwrap_err();
    assert_eq!(failure(&e), CliFailure::LoggedOut, "{e:#}");
    let fake = Fake::new("agy-status", "ok");
    assert_eq!(
        logged_in(CliKind::Antigravity, &fake.bin(CliKind::Antigravity)),
        Some(true)
    );
    let fake = Fake::new("agy-status-out", "logged_out");
    assert_eq!(
        logged_in(CliKind::Antigravity, &fake.bin(CliKind::Antigravity)),
        Some(false)
    );
}

/// The hang of antigravity-cli#318 (the turn never ends): Sokki's timeout
/// stops it and says so.
#[test]
fn a_hanging_antigravity_is_stopped_by_the_timeout() {
    use meeting_core::cli_llm::{run, CliRequest};
    try_agy();
    let fake = Fake::new("agy-hang", "hang");
    let bin = fake.bin(CliKind::Antigravity);
    let started = Instant::now();
    let e = run(&CliRequest {
        kind: CliKind::Antigravity,
        binary: &bin,
        model: "",
        system: "s",
        prompt: "p",
        schema: None,
        timeout: Duration::from_secs(2),
        background: false,
        agent: None,
        session: None,
        web_search: false,
    })
    .unwrap_err();
    assert_eq!(failure(&e), CliFailure::Timeout);
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(CliKind::Antigravity.known_issue(), Some("agy_hang"));
}

/// A kept session: each CLI runs so it can be resumed, and the answer says
/// with which ID.
#[test]
fn a_kept_session_comes_back_with_its_id() {
    use meeting_core::cli_llm::{run, CliRequest};
    try_agy();
    let id = "0b9f2c3e-6d1a-4c8e-9f7b-2a5d4e3c1b0a";
    let fake = Fake::new("sessions", "ok");
    for (kind, want, flag) in [
        (
            CliKind::Claude,
            id.to_string(),
            format!("--session-id {id}"),
        ),
        (
            CliKind::Codex,
            "00000000-fake".to_string(),
            "exec --ignore-user-config".to_string(),
        ),
        (
            CliKind::OpenCode,
            "ses_0b9f2c3e6d1a4c8e9f7b2a5d4e3c1b0a".to_string(),
            "--session ses_0b9f2c3e6d1a4c8e9f7b2a5d4e3c1b0a".to_string(),
        ),
        (
            CliKind::Antigravity,
            "fake-conversation-1".to_string(),
            "agy -p".to_string(),
        ),
    ] {
        let bin = fake.bin(kind);
        let a = run(&CliRequest {
            kind,
            binary: &bin,
            model: "",
            system: "s",
            prompt: "p",
            schema: None,
            timeout: Duration::from_secs(20),
            background: false,
            agent: None,
            session: Some(id),
            web_search: false,
        })
        .unwrap_or_else(|e| panic!("{kind:?}: {e:#}"));
        assert_eq!(a.session.as_deref(), Some(want.as_str()), "{kind:?}");
        assert!(
            fake.calls().contains(&flag),
            "{kind:?}: {flag} in {}",
            fake.calls()
        );
    }
    let calls = fake.calls();
    assert!(!calls.contains("--no-session-persistence"), "{calls}");
    assert!(!calls.contains("--ephemeral"), "{calls}");
    assert!(!calls.contains("--archived"), "{calls}");
}
