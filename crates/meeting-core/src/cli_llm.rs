//! A coding CLI the person already has (Claude Code's `claude`, OpenAI's
//! `codex`) as the language model: one headless call per request, run as a
//! child process under the person's own login. Sokki never reads their
//! credentials; the CLI signs in as it always does.
//!
//! Every call runs the CLI with everything but the model turned off: no
//! tools, no MCP servers, no hooks, no settings or project files, no saved
//! session, in an empty folder. The prompt goes in on stdin (not the
//! command line, where `ps` would show it), the answer comes back as JSON.
//! Flags and their reasons: `docs/research/cli-llm-provider-2026-11.md`.
//!
//! This is the one place besides the HTTP client in `summary.rs` where a
//! transcript leaves the computer, and only when the person picked a CLI.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use serde_json::Value;

/// Which CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CliKind {
    /// Anthropic's Claude Code (`claude -p`).
    Claude,
    /// OpenAI's Codex CLI (`codex exec`).
    Codex,
}

impl CliKind {
    /// The command's name on disk.
    pub fn binary(self) -> &'static str {
        match self {
            CliKind::Claude => "claude",
            CliKind::Codex => "codex",
        }
    }

    /// The name people know it by, for logs.
    pub fn label(self) -> &'static str {
        match self {
            CliKind::Claude => "Claude Code",
            CliKind::Codex => "Codex",
        }
    }
}

/// Why a CLI call failed, so the host can say what to do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliFailure {
    /// The CLI isn't installed (or the saved path is gone).
    Missing,
    /// The CLI runs but nobody is signed in.
    LoggedOut,
    /// The subscription's usage limit is reached for now.
    Limit,
    /// No answer in time; the CLI was stopped.
    Timeout,
    /// Anything else: an error from the CLI or the model, unreadable output.
    Failed,
}

impl CliFailure {
    /// A stable code for logs and notices.
    pub fn code(self) -> &'static str {
        match self {
            CliFailure::Missing => "missing",
            CliFailure::LoggedOut => "logged_out",
            CliFailure::Limit => "limit",
            CliFailure::Timeout => "timeout",
            CliFailure::Failed => "failed",
        }
    }
}

/// A failed CLI call. Comes wrapped in `anyhow::Error`; find it with
/// `err.downcast_ref::<CliError>()`.
#[derive(Debug, Clone)]
pub struct CliError {
    pub kind: CliKind,
    pub failure: CliFailure,
    /// The CLI's own words, shortened.
    pub detail: String,
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self.failure {
            CliFailure::Missing => "is not installed",
            CliFailure::LoggedOut => "is not signed in",
            CliFailure::Limit => "reached its usage limit",
            CliFailure::Timeout => "gave no answer in time",
            CliFailure::Failed => "failed",
        };
        write!(f, "{} {what}", self.kind.label())?;
        if !self.detail.is_empty() {
            write!(f, ": {}", self.detail)?;
        }
        Ok(())
    }
}

impl std::error::Error for CliError {}

/// One request to a CLI.
pub struct CliRequest<'a> {
    pub kind: CliKind,
    /// The CLI binary.
    pub binary: &'a Path,
    /// Model name or alias ("opus", "gpt-5.6-terra"); empty: the CLI's own default.
    pub model: &'a str,
    pub system: &'a str,
    pub prompt: &'a str,
    /// JSON schema the answer must follow, or `None` for plain text.
    pub schema: Option<&'a Value>,
    pub timeout: Duration,
    /// Run in macOS's background band (`taskpolicy -b`): work done while a
    /// meeting records.
    pub background: bool,
}

/// What a CLI answered.
#[derive(Debug, Clone)]
pub struct CliAnswer {
    /// The answer: JSON text when a schema was given, else plain text.
    pub text: String,
    /// The model that answered, as the CLI reports it (may be empty).
    pub model: String,
    pub elapsed: Duration,
}

/// Environment variables a Claude Code session sets for its children.
/// Removed, so a `claude` started by Sokki is a fresh run of its own even
/// when Sokki itself was started from inside Claude Code (development).
const CLAUDE_SESSION_VARS: &[&str] = &[
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_AGENT_SDK_VERSION",
    "CLAUDE_PID",
    "CLAUDE_EFFORT",
];

/// Folders a Mac app started from Finder doesn't have on its PATH, but
/// where CLIs (and `node`, which `codex` needs) are usually installed.
pub fn extra_dirs(home: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![
        home.join(".local/bin"),
        home.join(".claude/local"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        home.join(".npm-global/bin"),
        home.join(".bun/bin"),
        home.join(".volta/bin"),
        home.join(".local/share/mise/shims"),
        home.join(".asdf/shims"),
        home.join("Library/pnpm"),
        home.join(".cargo/bin"),
    ];
    // nvm: every installed Node version, newest name last.
    if let Ok(rd) = std::fs::read_dir(home.join(".nvm/versions/node")) {
        let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path().join("bin")).collect();
        v.sort();
        dirs.extend(v.into_iter().rev());
    }
    dirs
}

/// PATH for the child: the CLI's own folder first (so a `node` installed
/// next to it is found), then the usual install folders, then Sokki's PATH.
fn child_path(binary: &Path) -> String {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = binary.parent() {
        dirs.push(d.to_path_buf());
    }
    // A symlinked CLI (Homebrew, npm) keeps its `node` next to the target.
    if let Ok(real) = std::fs::canonicalize(binary) {
        if let Some(d) = real.parent() {
            dirs.push(d.to_path_buf());
        }
    }
    dirs.extend(extra_dirs(&home));
    let mut parts: Vec<String> = dirs
        .into_iter()
        .filter(|d| d.is_dir())
        .map(|d| d.to_string_lossy().into_owned())
        .collect();
    if let Ok(p) = std::env::var("PATH") {
        parts.extend(p.split(':').map(str::to_string));
    }
    for d in ["/usr/bin", "/bin", "/usr/sbin", "/sbin"] {
        parts.push(d.to_string());
    }
    let mut seen = std::collections::HashSet::new();
    parts.retain(|p| !p.is_empty() && seen.insert(p.clone()));
    parts.join(":")
}

/// A fresh empty folder for one call, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self> {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("sokki-cli-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Ok(Scratch(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The command line for one request. `scratch` is the empty working folder.
fn command(req: &CliRequest, scratch: &Path) -> Result<Command> {
    let mut cmd = if req.background && cfg!(target_os = "macos") {
        let mut c = Command::new("/usr/sbin/taskpolicy");
        c.arg("-b").arg(req.binary);
        c
    } else {
        Command::new(req.binary)
    };
    match req.kind {
        CliKind::Claude => {
            // Not `--bare`: it reads only ANTHROPIC_API_KEY, never the
            // person's subscription login.
            cmd.args([
                "-p",
                "--output-format",
                "json",
                "--tools",
                "",
                "--strict-mcp-config",
                "--setting-sources",
                "",
                "--settings",
                r#"{"disableAllHooks":true}"#,
                "--no-session-persistence",
                "--disable-slash-commands",
                "--system-prompt",
                req.system,
            ]);
            if !req.model.trim().is_empty() {
                cmd.args(["--model", req.model.trim()]);
            }
            if let Some(s) = req.schema {
                cmd.args(["--json-schema", &s.to_string()]);
            }
        }
        CliKind::Codex => {
            cmd.args([
                "exec",
                "--ephemeral",
                "--ignore-user-config",
                "--ignore-rules",
                "--skip-git-repo-check",
                "--sandbox",
                "read-only",
                "--color",
                "never",
                "--json",
                "-c",
                "approval_policy=\"never\"",
                "-c",
                "web_search=\"disabled\"",
                "--cd",
            ]);
            cmd.arg(scratch);
            if !req.model.trim().is_empty() {
                cmd.args(["--model", req.model.trim()]);
            }
            if let Some(s) = req.schema {
                let f = scratch.join("schema.json");
                std::fs::write(&f, s.to_string())?;
                cmd.arg("--output-schema").arg(f);
            }
            cmd.arg("-");
        }
    }
    for v in CLAUDE_SESSION_VARS {
        cmd.env_remove(v);
    }
    cmd.env("PATH", child_path(req.binary))
        .current_dir(scratch)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Its own process group, so a timeout stops its children too.
        cmd.process_group(0);
    }
    Ok(cmd)
}

/// What goes in on stdin. Codex has no separate system prompt in `exec`,
/// so the instructions come first.
fn stdin_text(req: &CliRequest) -> String {
    match req.kind {
        CliKind::Claude => req.prompt.to_string(),
        CliKind::Codex => format!(
            "{}\n\nDo not run commands, read files or browse; answer from the text below only.\n\n{}",
            req.system, req.prompt
        ),
    }
}

fn err(kind: CliKind, failure: CliFailure, detail: impl Into<String>) -> anyhow::Error {
    let mut detail: String = detail.into().trim().to_string();
    if detail.chars().count() > 300 {
        detail = detail.chars().take(300).collect::<String>() + "…";
    }
    anyhow!(CliError {
        kind,
        failure,
        detail
    })
}

/// Sorts an error text from a CLI into a [`CliFailure`].
pub fn classify(text: &str) -> CliFailure {
    let t = text.to_lowercase();
    if t.contains("not logged in")
        || t.contains("please run /login")
        || t.contains("401 unauthorized")
        || t.contains("missing bearer")
        || t.contains("invalid api key")
        || t.contains("oauth token has expired")
        || t.contains("authentication_error")
        || t.contains("please log in")
        || t.contains("codex login")
    {
        return CliFailure::LoggedOut;
    }
    if t.contains("usage limit")
        || t.contains("hit your limit")
        || t.contains("rate limit")
        || t.contains("rate_limit")
        || t.contains("limit reached")
        || t.contains("out of credits")
        || t.contains("quota")
        || t.contains("429")
    {
        return CliFailure::Limit;
    }
    CliFailure::Failed
}

/// Runs one request and returns the answer.
pub fn run(req: &CliRequest) -> Result<CliAnswer> {
    let started = Instant::now();
    if !req.binary.is_file() {
        return Err(err(
            req.kind,
            CliFailure::Missing,
            req.binary.display().to_string(),
        ));
    }
    let scratch = Scratch::new()?;
    let mut child = command(req, &scratch.0)?
        .spawn()
        .map_err(|e| err(req.kind, CliFailure::Missing, e.to_string()))?;
    let input = stdin_text(req);
    let mut stdin = child.stdin.take();
    let writer = std::thread::spawn(move || {
        if let Some(s) = stdin.as_mut() {
            let _ = s.write_all(input.as_bytes());
        }
        // Dropping closes stdin: the CLI reads to its end.
    });
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let out_reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(o) = stdout.as_mut() {
            let _ = o.read_to_string(&mut s);
        }
        s
    });
    let err_reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(o) = stderr.as_mut() {
            let _ = o.read_to_string(&mut s);
        }
        s
    });
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break Some(st);
        }
        if started.elapsed() >= req.timeout {
            stop(&mut child);
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let _ = writer.join();
    let out = out_reader.join().unwrap_or_default();
    let errtext = err_reader.join().unwrap_or_default();
    let elapsed = started.elapsed();
    let Some(status) = status else {
        return Err(err(
            req.kind,
            CliFailure::Timeout,
            format!("stopped after {} s", req.timeout.as_secs()),
        ));
    };
    let parsed = match req.kind {
        CliKind::Claude => parse_claude(&out, req.schema.is_some()),
        CliKind::Codex => parse_codex(&out),
    };
    match parsed {
        Ok((text, model)) => Ok(CliAnswer {
            text,
            model: if model.is_empty() {
                req.model.trim().to_string()
            } else {
                model
            },
            elapsed,
        }),
        Err(why) => {
            let detail = if why.is_empty() {
                format!("exit {status}: {}", errtext.trim())
            } else {
                why
            };
            Err(err(
                req.kind,
                classify(&format!("{detail}\n{errtext}")),
                detail,
            ))
        }
    }
}

/// Stops the CLI and everything it started.
fn stop(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let pgid = child.id().to_string();
        let _ = Command::new("/bin/kill")
            .args(["-TERM", &format!("-{pgid}")])
            .stderr(Stdio::null())
            .status();
        std::thread::sleep(Duration::from_millis(300));
        let _ = Command::new("/bin/kill")
            .args(["-KILL", &format!("-{pgid}")])
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Claude Code's `--output-format json`: one result object. Returns the
/// answer and the model, or the error text.
fn parse_claude(out: &str, structured: bool) -> std::result::Result<(String, String), String> {
    // The result is the last JSON line (warnings may come before it).
    let v: Value = out
        .lines()
        .rev()
        .find_map(|l| {
            serde_json::from_str::<Value>(l.trim())
                .ok()
                .filter(|v| v.is_object())
        })
        .or_else(|| serde_json::from_str(out.trim()).ok())
        .ok_or_else(|| first_line(out))?;
    let result = v["result"].as_str().unwrap_or_default();
    if v["is_error"].as_bool().unwrap_or(false)
        || v["subtype"].as_str().is_some_and(|s| s != "success")
    {
        let why = if result.is_empty() {
            v["terminal_reason"].as_str().unwrap_or("error").to_string()
        } else {
            result.to_string()
        };
        return Err(why);
    }
    let model = v["modelUsage"]
        .as_object()
        .and_then(|m| m.keys().next().cloned())
        .unwrap_or_default();
    if structured {
        if let Some(s) = v.get("structured_output").filter(|s| !s.is_null()) {
            return Ok((s.to_string(), model));
        }
    }
    if result.trim().is_empty() {
        return Err("empty answer".into());
    }
    Ok((result.to_string(), model))
}

/// Codex's `exec --json`: one event per line; the answer is the last
/// `agent_message`, an error is `turn.failed` or `error`.
fn parse_codex(out: &str) -> std::result::Result<(String, String), String> {
    let mut answer: Option<String> = None;
    let mut failure: Option<String> = None;
    let mut last_error: Option<String> = None;
    for line in out.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        match v["type"].as_str().unwrap_or_default() {
            "item.completed" if v["item"]["type"] == "agent_message" => {
                answer = v["item"]["text"].as_str().map(str::to_string);
            }
            "turn.failed" => {
                failure = v["error"]["message"].as_str().map(str::to_string);
            }
            "error" => {
                last_error = v["message"].as_str().map(str::to_string);
            }
            _ => {}
        }
    }
    if let Some(f) = failure {
        return Err(f);
    }
    match answer {
        Some(a) if !a.trim().is_empty() => Ok((a, String::new())),
        _ => Err(last_error.unwrap_or_else(|| first_line(out))),
    }
}

fn first_line(s: &str) -> String {
    s.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("no output")
        .to_string()
}

/// Whether the CLI is signed in, asked without spending tokens:
/// `claude auth status` (JSON, `loggedIn`) or `codex login status` (exit
/// code). `None` when the CLI couldn't be asked.
pub fn logged_in(kind: CliKind, binary: &Path) -> Option<bool> {
    let mut cmd = Command::new(binary);
    match kind {
        CliKind::Claude => cmd.args(["auth", "status", "--json"]),
        CliKind::Codex => cmd.args(["login", "status"]),
    };
    for v in CLAUDE_SESSION_VARS {
        cmd.env_remove(v);
    }
    let scratch = Scratch::new().ok()?;
    cmd.env("PATH", child_path(binary))
        .current_dir(&scratch.0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().ok()?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if started.elapsed() < Duration::from_secs(15) => {
                std::thread::sleep(Duration::from_millis(50))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let mut out = String::new();
    if let Some(mut o) = child.stdout.take() {
        let _ = o.read_to_string(&mut out);
    }
    match kind {
        CliKind::Claude => serde_json::from_str::<Value>(out.trim())
            .ok()
            .and_then(|v| v["loggedIn"].as_bool())
            .or(Some(status.success())),
        CliKind::Codex => Some(status.success()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_sorted_by_what_the_person_can_do() {
        assert_eq!(
            classify("Not logged in · Please run /login"),
            CliFailure::LoggedOut
        );
        assert_eq!(
            classify("unexpected status 401 Unauthorized: Missing bearer or basic authentication"),
            CliFailure::LoggedOut
        );
        assert_eq!(
            classify("Claude AI usage limit reached|1764500000"),
            CliFailure::Limit
        );
        assert_eq!(
            classify("You've hit your usage limit. Upgrade to Pro"),
            CliFailure::Limit
        );
        assert_eq!(
            classify("The 'x' model is not supported when using Codex with a ChatGPT account."),
            CliFailure::Failed
        );
    }

    #[test]
    fn claude_json_gives_the_structured_answer_and_the_model() {
        let out = r#"{"type":"result","subtype":"success","is_error":false,"result":"{\"a\":1}","structured_output":{"a":1},"modelUsage":{"claude-sonnet-5-5":{}}}"#;
        let (text, model) = parse_claude(out, true).unwrap();
        assert_eq!(text, r#"{"a":1}"#);
        assert_eq!(model, "claude-sonnet-5-5");
        let (text, _) = parse_claude(out, false).unwrap();
        assert_eq!(text, r#"{"a":1}"#);
        let bad = r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login","terminal_reason":"api_error"}"#;
        assert_eq!(
            parse_claude(bad, true).unwrap_err(),
            "Not logged in · Please run /login"
        );
    }

    #[test]
    fn codex_jsonl_gives_the_last_message_or_the_failure() {
        let ok = "{\"type\":\"thread.started\"}\n{\"type\":\"item.completed\",\"item\":{\"type\":\"reasoning\",\"text\":\"hm\"}}\n{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"OK\"}}\n{\"type\":\"turn.completed\"}";
        assert_eq!(parse_codex(ok).unwrap().0, "OK");
        let bad = "{\"type\":\"error\",\"message\":\"Reconnecting... 1/5\"}\n{\"type\":\"turn.failed\",\"error\":{\"message\":\"unexpected status 401 Unauthorized\"}}";
        assert_eq!(
            parse_codex(bad).unwrap_err(),
            "unexpected status 401 Unauthorized"
        );
    }

    #[test]
    fn the_childs_path_finds_node_next_to_the_cli() {
        let p = child_path(Path::new("/opt/homebrew/bin/codex"));
        assert!(p.split(':').any(|d| d == "/usr/bin"));
        assert!(!p.contains("::"));
    }
}
