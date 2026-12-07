//! A coding CLI the person already has (Claude Code's `claude`, OpenAI's
//! `codex`, `opencode`) as the language model: one headless call per request, run as a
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
    /// OpenCode (`opencode run`), signed in to whatever providers the
    /// person set up there (Google, OpenAI, OpenCode Zen, …).
    OpenCode,
}

impl CliKind {
    /// The command's name on disk.
    pub fn binary(self) -> &'static str {
        match self {
            CliKind::Claude => "claude",
            CliKind::Codex => "codex",
            CliKind::OpenCode => "opencode",
        }
    }

    /// The name people know it by, for logs.
    pub fn label(self) -> &'static str {
        match self {
            CliKind::Claude => "Claude Code",
            CliKind::Codex => "Codex",
            CliKind::OpenCode => "OpenCode",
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
    /// For [`CliFailure::Limit`]: when the CLI may be asked again (Unix
    /// seconds), the reset the CLI named or a guess ([`LIMIT_WAIT`]).
    pub resets_at: Option<i64>,
    /// For [`CliFailure::Limit`]: the CLI wasn't asked at all, because a
    /// limit seen earlier still holds ([`limited_until`]). The host already
    /// heard about that limit.
    pub held: bool,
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
        if let Some(t) = self
            .resets_at
            .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        {
            let local = t.with_timezone(&chrono::Local);
            write!(f, " (until {})", local.format("%Y-%m-%d %H:%M"))?;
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
    /// Agent mode (workflows): the CLI works in a folder with tools. `None`:
    /// no tools at all, in an empty scratch folder (summaries, answers).
    pub agent: Option<Agent<'a>>,
}

/// What a CLI may do in agent mode: read and write files in `dir` (its
/// working folder) and run the commands in `commands`, nothing else. No
/// web, no MCP servers, none of the person's settings, hooks or skills.
/// Claude Code and Codex only; OpenCode refuses agent mode.
#[derive(Debug, Clone, Copy)]
pub struct Agent<'a> {
    pub dir: &'a Path,
    /// Command prefixes the agent may run, e.g. `"sokki search"`.
    pub commands: &'a [&'a str],
    /// A folder put first on the child's PATH (where `sokki` is).
    pub path_first: Option<&'a Path>,
    /// The person's own flags for what the agent may do, in place of
    /// Sokki's ([`default_agent_flags`]): Claude Code's `--tools`,
    /// `--permission-mode` and `--allowedTools`, Codex's `--sandbox` and
    /// `-c` lines. `None`: Sokki's, from `dir` and `commands`. Everything
    /// else on the command line (output format, schema, no MCP servers, no
    /// hooks) stays Sokki's, so the answer can still be read.
    pub flags: Option<&'a [String]>,
}

/// Sokki's flags for agent mode, as the Workflows page shows them and the
/// person may change them (`meetings.tasks_flags_claude`/`_codex`). Paths
/// are relative: the agent runs in the meeting's folder, and Claude Code
/// reads `./**` from there (checked 6 Dec 2026 with Claude Code: a read and
/// a write outside the folder are refused).
pub fn default_agent_flags(kind: CliKind, commands: &[&str]) -> String {
    match kind {
        CliKind::Codex => "--sandbox workspace-write -c 'web_search=\"disabled\"'".into(),
        _ => {
            let mut allowed = vec!["Read(./**)".to_string(), "Edit(./**)".to_string()];
            for c in commands {
                allowed.push(format!("Bash({c}:*)"));
            }
            format!(
                "--tools Read,Edit,Write,Bash --permission-mode dontAsk --allowedTools \"{}\"",
                allowed.join(",")
            )
        }
    }
}

/// Splits a line of flags the way a shell would: words apart at spaces,
/// '…' and "…" keep spaces, a backslash keeps the next character. Errors on
/// an open quote, so a typo doesn't quietly run something else.
pub fn split_flags(line: &str) -> std::result::Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut word = false;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                word = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => cur.push(c),
                        None => return Err("a ' is not closed".into()),
                    }
                }
            }
            '"' => {
                word = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(c) => cur.push(c),
                            None => return Err("a \" is not closed".into()),
                        },
                        Some(c) => cur.push(c),
                        None => return Err("a \" is not closed".into()),
                    }
                }
            }
            '\\' => {
                word = true;
                if let Some(c) = chars.next() {
                    cur.push(c);
                }
            }
            c if c.is_whitespace() => {
                if word {
                    out.push(std::mem::take(&mut cur));
                    word = false;
                }
            }
            c => {
                word = true;
                cur.push(c);
            }
        }
    }
    if word {
        out.push(cur);
    }
    Ok(out)
}

/// Claude Code's flags for agent mode: its file tools and Bash, each
/// limited by an allow rule; `dontAsk` refuses everything else without
/// asking (nobody is there to answer).
pub fn claude_agent_args(agent: &Agent) -> Vec<String> {
    if let Some(own) = agent.flags {
        return own.to_vec();
    }
    let dir = agent.dir.to_string_lossy();
    let dir = dir.trim_end_matches('/');
    let mut allowed = vec![format!("Read(/{dir}/**)"), format!("Edit(/{dir}/**)")];
    for c in agent.commands {
        allowed.push(format!("Bash({c}:*)"));
    }
    vec![
        "--tools".into(),
        "Read,Edit,Write,Bash".into(),
        "--permission-mode".into(),
        "dontAsk".into(),
        "--allowedTools".into(),
        allowed.join(","),
    ]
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
pub fn child_path(binary: &Path) -> String {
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
            // stream-json (needs --verbose in -p): the same result object
            // as the last line, and before it a `rate_limit_event` that
            // says when a used-up limit resets (`claude_limit`).
            cmd.args(["-p", "--output-format", "stream-json", "--verbose"]);
            match &req.agent {
                Some(a) => {
                    cmd.args(claude_agent_args(a));
                }
                None => {
                    cmd.args(["--tools", ""]);
                }
            }
            cmd.args([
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
            ]);
            match req.agent.as_ref().and_then(|a| a.flags) {
                Some(own) => {
                    cmd.args(own);
                }
                None => {
                    cmd.args([
                        "--sandbox",
                        if req.agent.is_some() {
                            "workspace-write"
                        } else {
                            "read-only"
                        },
                        "-c",
                        "web_search=\"disabled\"",
                    ]);
                }
            }
            cmd.args([
                "--color",
                "never",
                "--json",
                "-c",
                "approval_policy=\"never\"",
                "--cd",
            ]);
            cmd.arg(req.agent.as_ref().map_or(scratch, |a| a.dir));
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
        CliKind::OpenCode if req.agent.is_some() => {
            return Err(err(
                req.kind,
                CliFailure::Failed,
                "OpenCode can't run workflows; use Claude Code or Codex",
            ));
        }
        CliKind::OpenCode => {
            // OpenCode reads its config from $XDG_CONFIG_HOME/opencode. Sokki
            // points that at a config of its own: every tool denied, no MCP
            // servers, plugins or instructions of the person's, and an agent
            // whose prompt replaces OpenCode's. Sign-ins live in the data
            // folder, which stays the person's. `--standalone`: a private
            // server, not the person's background one with their config.
            let xdg = scratch.join("xdg");
            std::fs::create_dir_all(xdg.join("opencode"))?;
            let mut model = req.model.trim().to_string();
            if model.is_empty() {
                model = opencode_default_model().unwrap_or_default();
            }
            let config = serde_json::json!({
                "update": "disable",
                "permissions": [{ "action": "*", "resource": "*", "effect": "deny" }],
                "agents": { "sokki": { "mode": "primary", "system": opencode_system(req) } },
            });
            std::fs::write(xdg.join("opencode/opencode.json"), config.to_string())?;
            cmd.env("XDG_CONFIG_HOME", &xdg)
                .env("OPENCODE_DISABLE_PROJECT_CONFIG", "1")
                .env("OPENCODE_DISABLE_CLAUDE_CODE", "1")
                .args([
                    "run",
                    "--standalone",
                    "--agent",
                    "sokki",
                    "--format",
                    "json",
                    "--archived",
                ]);
            if !model.is_empty() {
                cmd.args(["--model", &model]);
            }
        }
    }
    for v in CLAUDE_SESSION_VARS {
        cmd.env_remove(v);
    }
    let mut path = child_path(req.binary);
    if let Some(first) = req.agent.as_ref().and_then(|a| a.path_first) {
        path = format!("{}:{path}", first.display());
    }
    cmd.env("PATH", path)
        .current_dir(req.agent.as_ref().map_or(scratch, |a| a.dir))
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

/// OpenCode's agent prompt: Sokki's, and the schema in words (`opencode
/// run` has no schema option).
fn opencode_system(req: &CliRequest) -> String {
    match req.schema {
        Some(schema) => format!(
            "{}\n\nAnswer with one JSON object only, no other text and no code fence, that follows this JSON schema:\n{schema}",
            req.system
        ),
        None => req.system.to_string(),
    }
}

/// The model the person picked in their own OpenCode config, used when
/// Sokki names none (its own config replaces theirs).
fn opencode_default_model() -> Option<String> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    ["opencode.json", "opencode.jsonc", "config.json"]
        .iter()
        .find_map(|f| std::fs::read_to_string(base.join("opencode").join(f)).ok())
        .and_then(|t| {
            // A line that starts with `"model":` is enough; JSONC comments
            // make a full parse unreliable.
            t.lines().find_map(|l| {
                let l = l.trim();
                let rest = l
                    .strip_prefix("\"model\"")?
                    .trim_start()
                    .strip_prefix(':')?;
                let v = rest.trim().trim_end_matches(',').trim();
                serde_json::from_str::<String>(v).ok()
            })
        })
        .filter(|m| !m.trim().is_empty())
}

/// What goes in on stdin. Codex has no separate system prompt in `exec`,
/// so the instructions come first; OpenCode gets its in the agent.
fn stdin_text(req: &CliRequest) -> String {
    match req.kind {
        CliKind::Claude | CliKind::OpenCode => req.prompt.to_string(),
        CliKind::Codex if req.agent.is_some() => format!("{}\n\n{}", req.system, req.prompt),
        CliKind::Codex => format!(
            "{}\n\nDo not run commands, read files or browse; answer from the text below only.\n\n{}",
            req.system, req.prompt
        ),
    }
}

/// The CLI's words, trimmed to 300 characters.
fn shorten(detail: &str) -> String {
    let detail = detail.trim();
    if detail.chars().count() > 300 {
        detail.chars().take(300).collect::<String>() + "…"
    } else {
        detail.to_string()
    }
}

fn err(kind: CliKind, failure: CliFailure, detail: impl Into<String>) -> anyhow::Error {
    let detail = shorten(&detail.into());
    anyhow!(CliError {
        kind,
        failure,
        detail,
        resets_at: None,
        held: false,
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
    // "You've hit your session limit · resets 6pm", "… weekly limit",
    // "… Opus limit" (Claude Code); "You’ve hit your usage limit" (Codex,
    // with a typographic apostrophe).
    let hit_a_limit = t.contains("hit your") && t.contains("limit");
    if hit_a_limit
        || t.contains("usage limit")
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

// ------------------------------------------------------------ usage limits

/// How long a CLI rests after a usage limit that named no reset time.
/// Then the next job tries again; a limit that still holds starts another
/// rest. 30 min: a 5-hour window rarely has less left when it's hit.
pub const LIMIT_WAIT: Duration = Duration::from_secs(30 * 60);

/// The longest rest believed: a weekly limit plus an hour. A reset further
/// out is a misread.
const LIMIT_MAX: i64 = 8 * 24 * 3600;

/// Limits seen, by CLI binary: until when each rests (Unix seconds). In
/// memory: after a restart the first job asks again and finds out.
static LIMITS: std::sync::Mutex<Vec<(PathBuf, i64)>> = std::sync::Mutex::new(Vec::new());

fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Until when (Unix seconds) the CLI at `binary` rests after a usage limit,
/// or `None` when it may be asked. Every caller of [`run`] goes through
/// this, so a full subscription is asked once, not by every job.
pub fn limited_until(binary: &Path) -> Option<i64> {
    let now = now_secs();
    let mut l = LIMITS.lock().unwrap_or_else(|e| e.into_inner());
    l.retain(|(_, until)| *until > now);
    l.iter().find(|(b, _)| b == binary).map(|(_, until)| *until)
}

/// Notes a usage limit; returns until when the CLI rests.
pub fn note_limit(binary: &Path, resets_at: Option<i64>) -> i64 {
    let now = now_secs();
    let until = match resets_at {
        Some(t) if t > now && t - now <= LIMIT_MAX => t,
        // A reset that has passed (clock skew, a stale message): a short rest.
        Some(t) if t <= now => now + 60,
        _ => now + LIMIT_WAIT.as_secs() as i64,
    };
    let mut l = LIMITS.lock().unwrap_or_else(|e| e.into_inner());
    l.retain(|(b, _)| b != binary);
    l.push((binary.to_path_buf(), until));
    until
}

/// Forgets a limit: the CLI answered, or the person asked to try now.
/// Returns whether one was noted.
pub fn clear_limit(binary: &Path) -> bool {
    let mut l = LIMITS.lock().unwrap_or_else(|e| e.into_inner());
    let before = l.len();
    l.retain(|(b, _)| b != binary);
    l.len() != before
}

/// Claude Code's `rate_limit_event` lines (`--output-format stream-json`):
/// whether one says the request was turned away, and its `resetsAt`
/// (Unix seconds). Looked at before the result's text, which only says it
/// in words ("You've hit your session limit · resets 6pm").
fn claude_limit(out: &str) -> Option<Option<i64>> {
    let mut rejected: Option<Option<i64>> = None;
    for line in out.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if v["type"] != "rate_limit_event" {
            continue;
        }
        let info = &v["rate_limit_info"];
        if info["status"] == "rejected" {
            rejected = Some(info["resetsAt"].as_i64());
        }
    }
    rejected
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// The reset time a CLI's limit message names, as Unix seconds, read in
/// the computer's time zone. Forms seen in the CLIs (sources:
/// `docs/research/cli-subscription-limits-2026-12.md`):
/// "usage limit reached|1764500000", "resets 6pm", "resets 3pm
/// (Europe/Berlin)", "resets Dec 3, 9am", "try again in 2 hours 5
/// minutes", "try again at 3:05 PM", "try again at Dec 3rd, 2026 9:00 AM".
pub fn reset_from_text(text: &str, now: chrono::DateTime<chrono::Local>) -> Option<i64> {
    use chrono::{Datelike, TimeZone};
    let t = text.to_lowercase();
    // Older Claude Code: "Claude AI usage limit reached|<unix seconds>".
    if let Some(i) = t.find("limit reached|") {
        let digits: String = t[i + "limit reached|".len()..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if let Ok(n) = digits.parse::<i64>() {
            return Some(if n > 100_000_000_000 { n / 1000 } else { n });
        }
    }
    // "try again in 2 hours 5 minutes", "resets in 3 days 4 hours".
    for key in ["try again in ", "resets in "] {
        if let Some(i) = t.find(key) {
            let words: Vec<&str> = t[i + key.len()..]
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|w| !w.is_empty() && *w != "and")
                .take(8)
                .collect();
            let mut secs = 0i64;
            let mut k = 0;
            while k + 1 < words.len() {
                let Ok(n) = words[k].parse::<i64>() else {
                    break;
                };
                let unit = words[k + 1].trim_end_matches(['.', ')']);
                secs += n * match unit {
                    u if u.starts_with("day") => 86_400,
                    u if u.starts_with("hour") || u == "h" => 3_600,
                    u if u.starts_with("min") || u == "m" => 60,
                    u if u.starts_with("sec") || u == "s" => 1,
                    _ => break,
                };
                k += 2;
            }
            if secs > 0 {
                return Some(now.timestamp() + secs);
            }
        }
    }
    // "try again at 3:05 PM", "resets 6pm", "resets Dec 3, 9am".
    let key = ["try again at ", "resets at ", "resets "]
        .into_iter()
        .find_map(|k| t.find(k).map(|i| i + k.len()))?;
    let rest: Vec<&str> = t[key..]
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .take(6)
        .collect();
    let mut date: Option<(u32, u32, Option<i32>)> = None;
    let mut idx = 0;
    if let Some(m) = rest
        .first()
        .and_then(|w| MONTHS.iter().position(|m| w.starts_with(m)))
    {
        let day: u32 = rest
            .get(1)?
            .trim_end_matches(|c: char| c.is_ascii_alphabetic())
            .parse()
            .ok()?;
        idx = 2;
        let year = rest.get(2).and_then(|w| w.parse::<i32>().ok());
        if year.is_some() {
            idx = 3;
        }
        date = Some((m as u32 + 1, day, year));
    }
    // The clock time: "3:05", "6pm", "9:00 am", "18:00".
    let word = rest.get(idx)?;
    let next = rest.get(idx + 1).copied().unwrap_or("");
    let (clock, suffix) = match word.find(|c: char| c.is_ascii_alphabetic()) {
        Some(i) => (&word[..i], &word[i..]),
        None => (*word, next),
    };
    let mut parts = clock.split(':');
    let mut hour: u32 = parts.next()?.parse().ok()?;
    let minute: u32 = match parts.next() {
        Some(m) => m.get(..2)?.parse().ok()?,
        None => 0,
    };
    match suffix.trim_matches(|c: char| !c.is_ascii_alphabetic()) {
        "pm" | "p.m" if hour < 12 => hour += 12,
        "am" | "a.m" if hour == 12 => hour = 0,
        "pm" | "am" | "p.m" | "a.m" => {}
        // A bare number with no colon isn't a time ("resets 3 days ...").
        _ if !clock.contains(':') => return None,
        _ => {}
    }
    if hour > 23 || minute > 59 {
        return None;
    }
    let day = match date {
        Some((m, d, y)) => {
            let mut y = y.unwrap_or(now.year());
            let mut day = chrono::NaiveDate::from_ymd_opt(y, m, d)?;
            // "Jan 2" read in late December is next year.
            if y == now.year() && day < now.date_naive() - chrono::Duration::days(1) {
                y += 1;
                day = chrono::NaiveDate::from_ymd_opt(y, m, d)?;
            }
            day
        }
        None => now.date_naive(),
    };
    let at = chrono::Local
        .from_local_datetime(&day.and_hms_opt(hour, minute, 0)?)
        .earliest()?;
    // A time without a date that has passed today is tomorrow's.
    let at = if date.is_none() && at <= now {
        at + chrono::Duration::days(1)
    } else {
        at
    };
    Some(at.timestamp())
}

/// Runs one request and returns the answer. While a usage limit seen
/// earlier holds ([`limited_until`]), it doesn't ask the CLI and returns
/// that limit at once (`held`).
pub fn run(req: &CliRequest) -> Result<CliAnswer> {
    let started = Instant::now();
    if !req.binary.is_file() {
        return Err(err(
            req.kind,
            CliFailure::Missing,
            req.binary.display().to_string(),
        ));
    }
    if let Some(until) = limited_until(req.binary) {
        return Err(anyhow!(CliError {
            kind: req.kind,
            failure: CliFailure::Limit,
            detail: "not asked while its usage limit holds".into(),
            resets_at: Some(until),
            held: true,
        }));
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
    answer(
        req.kind,
        req.binary,
        req.model,
        &out,
        &errtext,
        &status.to_string(),
        req.schema.is_some(),
        elapsed,
    )
}

/// The answer in a CLI's output, or its failure (a usage limit noted).
#[allow(clippy::too_many_arguments)]
fn answer(
    kind: CliKind,
    binary: &Path,
    model: &str,
    out: &str,
    errtext: &str,
    status: &str,
    structured: bool,
    elapsed: Duration,
) -> Result<CliAnswer> {
    let parsed = match kind {
        CliKind::Claude => parse_claude(out, structured),
        CliKind::Codex => parse_codex(out),
        CliKind::OpenCode => parse_opencode(out, structured),
    };
    match parsed {
        Ok((text, answered_by)) => {
            clear_limit(binary);
            Ok(CliAnswer {
                text,
                model: if answered_by.is_empty() {
                    model.trim().to_string()
                } else {
                    answered_by
                },
                elapsed,
            })
        }
        Err(why) => {
            let detail = if why.is_empty() {
                format!("exit {status}: {}", errtext.trim())
            } else {
                why
            };
            let all = format!("{detail}\n{errtext}");
            let event = match kind {
                CliKind::Claude => claude_limit(out),
                CliKind::Codex | CliKind::OpenCode => None,
            };
            let failure = if event.is_some() {
                CliFailure::Limit
            } else {
                classify(&all)
            };
            let mut e = CliError {
                kind,
                failure,
                detail: shorten(&detail),
                resets_at: None,
                held: false,
            };
            if failure == CliFailure::Limit {
                let named = event
                    .flatten()
                    .or_else(|| reset_from_text(&all, chrono::Local::now()));
                e.resets_at = Some(note_limit(binary, named));
                log::warn!(
                    "{} usage limit: resting until {} ({})",
                    kind.label(),
                    e.resets_at.unwrap_or_default(),
                    if named.is_some() {
                        "the reset it named"
                    } else {
                        "no reset named; a guess"
                    }
                );
            }
            Err(anyhow!(e))
        }
    }
}

/// A Claude Code process started ahead of its one request, waiting for it
/// on stdin (`--input-format stream-json`): the CLI's start and sign-in
/// (about 0.5 s) happen before the text exists, so a short request is
/// answered in the time the model takes. Measured 3.12.2026 for a dictation
/// cleanup step of ~64 words: 1.2–1.3 s started ahead, 1.65 s started with
/// the request, 2.2–2.7 s with `claude -p` and the text as argument
/// (`docs/research/dictation-2s-2026-12.md`). One request per process, so
/// no step sees another's text. Dropping it stops the process.
pub struct Waiting {
    kind: CliKind,
    binary: PathBuf,
    model: String,
    child: Option<std::process::Child>,
    started: Instant,
    _scratch: Scratch,
}

impl Waiting {
    /// Starts the CLI for one request under `system`; `req.prompt` is
    /// ignored (it comes with [`ask`](Self::ask)). Claude Code only, no
    /// schema, no agent.
    pub fn start(req: &CliRequest) -> Result<Self> {
        if req.kind != CliKind::Claude || req.agent.is_some() || req.schema.is_some() {
            return Err(err(
                req.kind,
                CliFailure::Failed,
                "a waiting process is for plain Claude Code requests only",
            ));
        }
        if !req.binary.is_file() {
            return Err(err(
                req.kind,
                CliFailure::Missing,
                req.binary.display().to_string(),
            ));
        }
        if let Some(until) = limited_until(req.binary) {
            return Err(anyhow!(CliError {
                kind: req.kind,
                failure: CliFailure::Limit,
                detail: "not asked while its usage limit holds".into(),
                resets_at: Some(until),
                held: true,
            }));
        }
        let scratch = Scratch::new()?;
        let mut cmd = command(req, &scratch.0)?;
        cmd.args(["--input-format", "stream-json"]);
        let child = cmd
            .spawn()
            .map_err(|e| err(req.kind, CliFailure::Missing, e.to_string()))?;
        Ok(Self {
            kind: req.kind,
            binary: req.binary.to_path_buf(),
            model: req.model.trim().to_string(),
            child: Some(child),
            started: Instant::now(),
            _scratch: scratch,
        })
    }

    /// How long the process has been waiting.
    pub fn age(&self) -> Duration {
        self.started.elapsed()
    }

    /// Sends `prompt` and waits up to `timeout` for the answer. A usage limit
    /// is noted as with [`run`].
    pub fn ask(mut self, prompt: &str, timeout: Duration) -> Result<CliAnswer> {
        let asked = Instant::now();
        let mut child = self.child.take().context_missing(self.kind)?;
        let line = serde_json::json!({
            "type": "user",
            "message": {"role": "user", "content": prompt},
        })
        .to_string();
        let mut stdin = child.stdin.take();
        let writer = std::thread::spawn(move || {
            if let Some(s) = stdin.as_mut() {
                let _ = s.write_all(line.as_bytes());
                let _ = s.write_all(b"\n");
            }
            // Dropping closes stdin: one request, then the CLI ends.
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
            if asked.elapsed() >= timeout {
                stop(&mut child);
                break None;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let _ = writer.join();
        let out = out_reader.join().unwrap_or_default();
        let errtext = err_reader.join().unwrap_or_default();
        let Some(status) = status else {
            return Err(err(
                self.kind,
                CliFailure::Timeout,
                format!("stopped after {:.1} s", timeout.as_secs_f64()),
            ));
        };
        answer(
            self.kind,
            &self.binary,
            &self.model,
            &out,
            &errtext,
            &status.to_string(),
            false,
            asked.elapsed(),
        )
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            // Unused: stop it on a thread of its own, nobody waits for it.
            let _ = std::thread::Builder::new()
                .name("cli-stop".into())
                .spawn(move || stop(&mut child));
        }
    }
}

trait ContextMissing<T> {
    fn context_missing(self, kind: CliKind) -> Result<T>;
}

impl<T> ContextMissing<T> for Option<T> {
    fn context_missing(self, kind: CliKind) -> Result<T> {
        self.ok_or_else(|| err(kind, CliFailure::Failed, "the process is gone"))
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

/// Claude Code's `--output-format stream-json` (or `json`): the result
/// object is the last `"type":"result"` line. Returns the answer and the
/// model, or the error text.
fn parse_claude(out: &str, structured: bool) -> std::result::Result<(String, String), String> {
    let objects = || {
        out.lines().rev().filter_map(|l| {
            serde_json::from_str::<Value>(l.trim())
                .ok()
                .filter(|v| v.is_object())
        })
    };
    let v: Value = objects()
        .find(|v| v["type"] == "result")
        .or_else(|| objects().next())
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

/// OpenCode's `run --format json`: one event per line; the answer is the
/// `text` parts after the last `step_start`, an error is an `error` event.
fn parse_opencode(out: &str, structured: bool) -> std::result::Result<(String, String), String> {
    let mut answer = String::new();
    for line in out.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        match v["type"].as_str().unwrap_or_default() {
            "step_start" => answer.clear(),
            "text" => answer.push_str(v["part"]["text"].as_str().unwrap_or_default()),
            "error" => {
                let e = &v["error"];
                let msg = e["message"]
                    .as_str()
                    .or_else(|| e["data"]["message"].as_str())
                    .unwrap_or("error");
                return Err(match e["type"].as_str().or_else(|| e["name"].as_str()) {
                    Some(t) => format!("{t}: {msg}"),
                    None => msg.to_string(),
                });
            }
            _ => {}
        }
    }
    let mut a = answer.trim();
    if structured {
        // A model without a schema option may still fence its JSON.
        if let Some(inner) = a.strip_prefix("```") {
            let inner = inner.trim_start_matches("json");
            a = inner.trim().trim_end_matches("```").trim();
        }
    }
    if a.is_empty() {
        return Err(first_line(out));
    }
    Ok((a.to_string(), String::new()))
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
        // Many providers, each signed in its own way: no one answer.
        CliKind::OpenCode => return None,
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
        CliKind::OpenCode => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_mode_allows_its_folder_and_named_commands_only() {
        let dir = Path::new("/tmp/sokki-ws");
        let a = Agent {
            dir,
            commands: &["sokki search", "sokki get"],
            path_first: None,
            flags: None,
        };
        let args = claude_agent_args(&a);
        let allowed = &args[args.iter().position(|x| x == "--allowedTools").unwrap() + 1];
        assert_eq!(
            allowed,
            "Read(//tmp/sokki-ws/**),Edit(//tmp/sokki-ws/**),Bash(sokki search:*),Bash(sokki get:*)"
        );
        let mode = &args[args.iter().position(|x| x == "--permission-mode").unwrap() + 1];
        assert_eq!(
            mode, "dontAsk",
            "anything not allowed is refused, never asked"
        );
        let req = CliRequest {
            kind: CliKind::OpenCode,
            binary: Path::new("/bin/true"),
            model: "",
            system: "",
            prompt: "",
            schema: None,
            timeout: Duration::from_secs(1),
            background: false,
            agent: Some(a),
        };
        assert!(command(&req, dir).is_err(), "OpenCode has no agent mode");
    }

    #[test]
    fn flags_split_like_a_shell() {
        assert_eq!(
            split_flags(
                r#"--a b  --allowedTools "Read(./**),Bash(sokki get:*)" -c web_search=\"x\" 'c d'"#
            )
            .unwrap(),
            [
                "--a",
                "b",
                "--allowedTools",
                "Read(./**),Bash(sokki get:*)",
                "-c",
                "web_search=\"x\"",
                "c d"
            ]
        );
        assert!(split_flags("--x \"open").is_err());
        assert_eq!(split_flags("  ").unwrap(), Vec::<String>::new());
    }

    #[test]
    fn sokkis_flags_keep_the_agent_in_its_folder() {
        let claude = split_flags(&default_agent_flags(CliKind::Claude, &["sokki get"])).unwrap();
        assert_eq!(
            claude,
            [
                "--tools",
                "Read,Edit,Write,Bash",
                "--permission-mode",
                "dontAsk",
                "--allowedTools",
                "Read(./**),Edit(./**),Bash(sokki get:*)"
            ]
        );
        let codex = split_flags(&default_agent_flags(CliKind::Codex, &[])).unwrap();
        assert_eq!(
            codex,
            [
                "--sandbox",
                "workspace-write",
                "-c",
                "web_search=\"disabled\""
            ]
        );
    }

    fn argv(req: &CliRequest) -> Vec<String> {
        let c = command(req, Path::new("/tmp")).unwrap();
        c.get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn the_persons_own_flags_replace_sokkis_and_nothing_else() {
        let own = vec![
            "--permission-mode".to_string(),
            "bypassPermissions".to_string(),
        ];
        let dir = Path::new("/tmp/sokki-ws");
        let mut req = CliRequest {
            kind: CliKind::Claude,
            binary: Path::new("/bin/true"),
            model: "sonnet",
            system: "S",
            prompt: "P",
            schema: None,
            timeout: Duration::from_secs(1),
            background: false,
            agent: Some(Agent {
                dir,
                commands: &["sokki get"],
                path_first: None,
                flags: Some(&own),
            }),
        };
        let a = argv(&req);
        assert!(a.contains(&"bypassPermissions".to_string()));
        assert!(!a.contains(&"--allowedTools".to_string()));
        assert!(!a.contains(&"dontAsk".to_string()));
        for kept in [
            "--strict-mcp-config",
            "--no-session-persistence",
            "--output-format",
        ] {
            assert!(a.contains(&kept.to_string()), "{kept} stays Sokki's");
        }
        let codex_own = vec!["--sandbox".to_string(), "danger-full-access".to_string()];
        req.kind = CliKind::Codex;
        req.agent = Some(Agent {
            dir,
            commands: &[],
            path_first: None,
            flags: Some(&codex_own),
        });
        let a = argv(&req);
        assert!(a.contains(&"danger-full-access".to_string()));
        assert!(!a.contains(&"workspace-write".to_string()));
        assert!(!a.contains(&"web_search=\"disabled\"".to_string()));
        assert!(a.contains(&"approval_policy=\"never\"".to_string()));
        req.agent = Some(Agent {
            dir,
            commands: &[],
            path_first: None,
            flags: None,
        });
        let a = argv(&req);
        assert!(a.contains(&"workspace-write".to_string()));
        assert!(a.contains(&"web_search=\"disabled\"".to_string()));
    }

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
        // The forms the CLIs print today (docs/research/cli-subscription-limits-2026-12.md).
        for limit in [
            "You've hit your session limit · resets 2:40pm (Europe/Istanbul)",
            "You've hit your weekly limit · resets 6pm (Europe/Paris)",
            "You've hit your Opus limit · resets Dec 3, 9am",
            "You\u{2019}ve hit your usage limit. Upgrade to Pro (https://chatgpt.com/explore/pro), visit https://chatgpt.com/settings/usage to purchase more credits or try again at 3:05 PM.",
            "Quota exceeded. Check your plan and billing details.",
            "exceeded retry limit, last status: 429 Too Many Requests, request id: x",
            "API Error: Rate limit reached",
        ] {
            assert_eq!(classify(limit), CliFailure::Limit, "{limit}");
        }
    }

    /// 2 Dec 2026, 14:00 on this computer's clock.
    fn two_pm() -> chrono::DateTime<chrono::Local> {
        use chrono::TimeZone;
        chrono::Local
            .with_ymd_and_hms(2026, 12, 2, 14, 0, 0)
            .earliest()
            .unwrap()
    }

    fn local(y: i32, m: u32, d: u32, h: u32, min: u32) -> i64 {
        use chrono::TimeZone;
        chrono::Local
            .with_ymd_and_hms(y, m, d, h, min, 0)
            .earliest()
            .unwrap()
            .timestamp()
    }

    #[test]
    fn the_reset_time_is_read_from_every_form_the_clis_print() {
        let now = two_pm();
        let cases: [(&str, Option<i64>); 11] = [
            (
                "You've hit your session limit · resets 6pm (Europe/Berlin)",
                Some(local(2026, 12, 2, 18, 0)),
            ),
            (
                "You've hit your session limit · resets 2:40pm",
                Some(local(2026, 12, 2, 14, 40)),
            ),
            // Already past today: tomorrow.
            (
                "You've hit your limit · resets 11am (America/Chicago)",
                Some(local(2026, 12, 3, 11, 0)),
            ),
            (
                "You've hit your weekly limit · resets Dec 5, 9am (Europe/Berlin)",
                Some(local(2026, 12, 5, 9, 0)),
            ),
            (
                "You've hit your weekly limit · resets Jan 2, 2027, 12am",
                Some(local(2027, 1, 2, 0, 0)),
            ),
            (
                "You\u{2019}ve hit your usage limit. … or try again at 3:05 PM.",
                Some(local(2026, 12, 2, 15, 5)),
            ),
            (
                "You\u{2019}ve hit your usage limit. Try again at Dec 3rd, 2026 9:00 AM.",
                Some(local(2026, 12, 3, 9, 0)),
            ),
            (
                "You've hit your usage limit. Try again at 12:30 PM.",
                Some(local(2026, 12, 3, 12, 30)),
            ),
            (
                "Claude AI usage limit reached|1764500000",
                Some(1_764_500_000),
            ),
            (
                "Rate limited. Try again in 2 hours 5 minutes.",
                Some(now.timestamp() + 2 * 3600 + 300),
            ),
            (
                "You\u{2019}ve hit your usage limit. Upgrade to Plus to continue using Codex, or try again later.",
                None,
            ),
        ];
        for (text, want) in cases {
            assert_eq!(reset_from_text(text, now), want, "{text}");
        }
    }

    #[test]
    fn claudes_rate_limit_event_says_when_it_resets() {
        let rejected = concat!(
            r#"{"type":"system","subtype":"init"}"#,
            "\n",
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1796842800,"rateLimitType":"five_hour"}}"#,
            "\n",
            r#"{"type":"result","subtype":"success","is_error":true,"result":"You've hit your session limit · resets 6pm"}"#
        );
        assert_eq!(claude_limit(rejected), Some(Some(1_796_842_800)));
        // What a working call sends: allowed, not a limit.
        let allowed = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1796842800,"rateLimitType":"seven_day"}}"#;
        assert_eq!(claude_limit(allowed), None);
        // The result is still found behind the event.
        assert_eq!(
            parse_claude(rejected, false).unwrap_err(),
            "You've hit your session limit · resets 6pm"
        );
    }

    #[test]
    fn a_limit_is_held_until_it_resets_and_cleared_by_an_answer() {
        let bin = Path::new("/test/register/claude");
        assert_eq!(limited_until(bin), None);
        let now = now_secs();
        // The reset the CLI named.
        assert_eq!(note_limit(bin, Some(now + 3600)), now + 3600);
        assert_eq!(limited_until(bin), Some(now + 3600));
        // Another binary isn't held.
        assert_eq!(limited_until(Path::new("/test/register/codex")), None);
        assert!(clear_limit(bin));
        assert_eq!(limited_until(bin), None);
        // No reset named: a rest of LIMIT_WAIT.
        let wait = LIMIT_WAIT.as_secs() as i64;
        assert!((note_limit(bin, None) - now - wait).abs() <= 2);
        // A reset in the past or absurdly far out is not believed.
        assert!(note_limit(bin, Some(now - 10)) <= now_secs() + 60);
        assert!((note_limit(bin, Some(now + 30 * 86_400)) - now - wait).abs() <= 2);
        // A rest that has run out holds nothing.
        for (b, u) in LIMITS.lock().unwrap().iter_mut() {
            if b == bin {
                *u = now - 1;
            }
        }
        assert_eq!(limited_until(bin), None);
    }

    #[test]
    fn opencode_events_give_the_last_steps_text_or_the_error() {
        let ok = r#"{"type":"step_start","part":{}}
{"type":"text","part":{"type":"text","text":"```json\n{\"a\":1}\n```"}}
{"type":"step_finish","part":{"reason":"stop"}}"#;
        assert_eq!(parse_opencode(ok, true).unwrap().0, r#"{"a":1}"#);
        let bad = r#"{"type":"error","error":{"type":"provider.no-route","message":"Model unavailable: google/x"}}"#;
        assert_eq!(
            parse_opencode(bad, false).unwrap_err(),
            "provider.no-route: Model unavailable: google/x"
        );
        assert!(parse_opencode("", false).is_err());
    }

    #[test]
    fn a_missing_opencode_fails_cleanly() {
        let e = run(&CliRequest {
            kind: CliKind::OpenCode,
            binary: Path::new("/nonexistent/opencode"),
            model: "google/gemini-4-neon",
            system: "s",
            prompt: "p",
            schema: None,
            timeout: Duration::from_secs(5),
            background: false,
            agent: None,
        })
        .unwrap_err();
        let c = e.downcast_ref::<CliError>().unwrap();
        assert_eq!(c.failure, CliFailure::Missing);
        assert_eq!(c.kind, CliKind::OpenCode);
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
