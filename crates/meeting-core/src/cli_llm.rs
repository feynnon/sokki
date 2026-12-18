//! A coding CLI the person already has (Claude Code's `claude`, OpenAI's
//! `codex`, `opencode`, Google's Antigravity `agy`, GitHub's `copilot`) as the language model: one headless call per request, run as a
//! child process under the person's own login. Sokki never reads their
//! credentials; the CLI signs in as it always does. One exception: a
//! Copilot login kept in plain text (no keyring) is handed to that call's
//! child in its environment, never stored ([`copilot_home`]).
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
    /// Google's Antigravity CLI (`agy -p`), signed in to the person's Google
    /// account. Has a known hang ([`CliKind::known_issue`]).
    Antigravity,
    /// GitHub Copilot CLI (`copilot`, the prompt on stdin, never `-p`),
    /// signed in to the person's GitHub
    /// account with a Copilot plan (Copilot Free included).
    Copilot,
}

impl CliKind {
    /// The command's name on disk.
    pub fn binary(self) -> &'static str {
        match self {
            CliKind::Claude => "claude",
            CliKind::Codex => "codex",
            CliKind::OpenCode => "opencode",
            CliKind::Antigravity => "agy",
            CliKind::Copilot => "copilot",
        }
    }

    /// Every CLI Sokki knows, in the order it offers them.
    pub const ALL: [CliKind; 5] = [
        CliKind::Claude,
        CliKind::Codex,
        CliKind::OpenCode,
        CliKind::Antigravity,
        CliKind::Copilot,
    ];

    /// A known problem of this CLI that the person should hear about before
    /// picking it, as a stable code the host turns into text. `agy_hang`:
    /// `agy -p` can hang when another program starts it: the model answers,
    /// but print mode never sees the turn end, so Sokki's timeout stops it
    /// (google-antigravity/antigravity-cli#318,
    /// https://github.com/google-antigravity/antigravity-cli/issues/318;
    /// closed in Sep 2026, reported again for 1.2.3 and 1.4.10).
    pub fn known_issue(self) -> Option<&'static str> {
        match self {
            CliKind::Antigravity => Some("agy_hang"),
            _ => None,
        }
    }

    /// The file names it can have on disk: `claude` on macOS and Linux;
    /// on Windows the native `claude.exe` first, then an npm shim
    /// (`claude.cmd`).
    pub fn file_names(self) -> Vec<String> {
        if cfg!(windows) {
            ["exe", "cmd", "bat"]
                .iter()
                .map(|ext| format!("{}.{ext}", self.binary()))
                .collect()
        } else {
            vec![self.binary().to_string()]
        }
    }

    /// The name people know it by, for logs.
    pub fn label(self) -> &'static str {
        match self {
            CliKind::Claude => "Claude Code",
            CliKind::Codex => "Codex",
            CliKind::OpenCode => "OpenCode",
            CliKind::Antigravity => "Antigravity",
            CliKind::Copilot => "GitHub Copilot",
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
    /// Keep the run as a session the person can open again in their own
    /// agent app ([`resume_target`]). `None`: nothing is kept (Claude Code
    /// `--no-session-persistence`, Codex `--ephemeral`, OpenCode
    /// `--archived`). `Some(id)`: the ID the caller picked, a UUID. Claude
    /// Code and OpenCode run under it (OpenCode as `ses_<uuid without
    /// dashes>`, [`opencode_session_id`]); Codex and Antigravity pick their
    /// own. The ID to resume with comes back in [`CliAnswer::session`].
    pub session: Option<&'a str>,
    /// The model may search the web, and nothing else: a summary's names
    /// check ([`crate::summary`], `docs/research/summary-name-check-2026-12.md`).
    /// Claude Code gets its WebSearch tool alone, Codex `web_search="live"`.
    /// Ignored in agent mode and by the other CLIs, which can't allow
    /// search alone.
    pub web_search: bool,
}

/// What a CLI may do in agent mode: read and write files in `dir` (its
/// working folder) and run the commands in `commands`, nothing else. No
/// web, no MCP servers, none of the person's settings, hooks or skills.
/// Claude Code, Codex and OpenCode; Antigravity refuses agent mode until a
/// real run proves its limits hold ([`AGY_AGENT_VERIFIED`]).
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
///
/// OpenCode and Antigravity: none. Their limits are a config Sokki writes
/// for each run ([`opencode_config`], [`agy_settings`]), not flags; flags
/// the person adds go on the command line next to it and can't widen it.
pub fn default_agent_flags(kind: CliKind, commands: &[&str]) -> String {
    match kind {
        CliKind::Codex => format!(
            "--sandbox workspace-write -c 'web_search=\"disabled\"' {}",
            CODEX_NO_TMP.map(|c| format!("-c {c}")).join(" ")
        ),
        // Copilot never runs as an agent (`run` refuses it).
        CliKind::OpenCode | CliKind::Antigravity | CliKind::Copilot => String::new(),
        CliKind::Claude => {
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

/// Codex's `workspace-write` sandbox also lets the agent write to `$TMPDIR`
/// and `/tmp` (found 14 Dec 2026: a file written outside the folder, in
/// `$TMPDIR`); these switch that off, so it writes only in its folder.
/// https://developers.openai.com/codex/config-reference
pub const CODEX_NO_TMP: [&str; 2] = [
    "sandbox_workspace_write.exclude_tmpdir_env_var=true",
    "sandbox_workspace_write.exclude_slash_tmp=true",
];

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
    /// The session to resume the run with ([`resume_target`]), when the
    /// request asked to keep one ([`CliRequest::session`]): Claude Code's
    /// `session_id`, Codex's `thread_id`, OpenCode's `sessionID`,
    /// Antigravity's `conversation_id`. `None` when none was kept.
    pub session: Option<String>,
    /// The Claude Code login that answered (its `CLAUDE_CONFIG_DIR`; `None`:
    /// the default login, or another CLI). A kept session lives in that
    /// login's folder, so it is resumed under it ([`resume_target`]).
    pub account: Option<PathBuf>,
}

/// Environment variables a Claude Code session sets for its children.
/// Removed, so a `claude` started by Sokki is a fresh run of its own even
/// when Sokki itself was started from inside Claude Code (development).
pub const CLAUDE_SESSION_VARS: &[&str] = &[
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

/// The person's home folder: `HOME`, on Windows `USERPROFILE`.
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// Windows: where the vendors' installers and the usual package managers
/// put CLIs (and `node`) for this user.
#[cfg(windows)]
pub fn extra_dirs(home: &Path) -> Vec<PathBuf> {
    let env_dir = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let mut dirs = vec![
        // Claude Code's native installer.
        home.join(".local").join("bin"),
        home.join(".bun").join("bin"),
        home.join("scoop").join("shims"),
        home.join(".cargo").join("bin"),
    ];
    if let Some(appdata) = env_dir("APPDATA") {
        // `npm i -g`: claude.cmd, codex.cmd.
        dirs.push(appdata.join("npm"));
    }
    if let Some(local) = env_dir("LOCALAPPDATA") {
        // Codex's PowerShell installer (`codex.exe`).
        dirs.push(
            local
                .join("Programs")
                .join("OpenAI")
                .join("Codex")
                .join("bin"),
        );
        dirs.push(local.join("Microsoft").join("WinGet").join("Links"));
        dirs.push(local.join("Volta").join("bin"));
        dirs.push(local.join("pnpm"));
        dirs.push(local.join("Programs").join("nodejs"));
    }
    if let Some(pf) = env_dir("ProgramFiles") {
        dirs.push(pf.join("nodejs"));
    }
    dirs
}

/// Folders a Mac app started from Finder doesn't have on its PATH, but
/// where CLIs (and `node`, which `codex` needs) are usually installed.
#[cfg(not(windows))]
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
    let home = home_dir();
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
    if let Some(p) = std::env::var_os("PATH") {
        parts.extend(std::env::split_paths(&p).map(|d| d.to_string_lossy().into_owned()));
    }
    #[cfg(not(windows))]
    for d in ["/usr/bin", "/bin", "/usr/sbin", "/sbin"] {
        parts.push(d.to_string());
    }
    let mut seen = std::collections::HashSet::new();
    parts.retain(|p| !p.is_empty() && seen.insert(p.clone()));
    join_path(&parts)
}

/// Folders joined as PATH wants them: `:` on macOS and Linux, `;` on
/// Windows.
pub fn join_path(parts: &[String]) -> String {
    parts.join(if cfg!(windows) { ";" } else { ":" })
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

/// The temp folder of one Codex agent run: inside its folder (the only
/// place its sandbox writes), named after the run's scratch folder so two
/// runs in one folder never share it.
fn agent_tmp(dir: &Path, scratch: &Path) -> PathBuf {
    let run = scratch
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("sokki-cli-{}", std::process::id()));
    dir.join(".sokki-tmp").join(run)
}

/// What no run uses any more in `<dir>/.sokki-tmp`: loose files (builds
/// before 17.12.2026 wrote there directly) and run folders a week old (a
/// run Sokki was quit during, or one whose kept session is that old).
fn tidy_agent_tmp(dir: &Path) {
    let Ok(old) = std::fs::read_dir(dir.join(".sokki-tmp")) else {
        return;
    };
    let week = std::time::Duration::from_secs(7 * 24 * 3600);
    for e in old.flatten() {
        let Ok(m) = std::fs::symlink_metadata(e.path()) else {
            continue;
        };
        if !m.is_dir() {
            let _ = std::fs::remove_file(e.path());
        } else if m
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > week)
        {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Removes a Codex agent run's temp folder ([`agent_tmp`]) when the run
/// ends: what the agent wrote there (here-documents, drafts) doesn't stay
/// in the meeting's folder for the next agent to read (second review
/// 17.12.2026). The empty `.sokki-tmp` stays: removing it could pull it
/// away from a run starting in the same folder.
struct AgentTmp(Option<PathBuf>);

impl Drop for AgentTmp {
    fn drop(&mut self) {
        // Only a run's own folder, never `.sokki-tmp` itself.
        if let Some(t) = self.0.as_ref().filter(|t| {
            t.parent()
                .and_then(|p| p.file_name())
                .is_some_and(|n| n == ".sokki-tmp")
        }) {
            let _ = std::fs::remove_dir_all(t);
        }
    }
}

/// The command line for one request. `scratch` is the empty working folder;
/// `account` the Claude Code login it runs under ([`accounts`]).
fn command(req: &CliRequest, scratch: &Path, account: Option<&Path>) -> Result<Command> {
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
                None if req.web_search => {
                    cmd.args(["--tools", "WebSearch", "--allowedTools", "WebSearch"]);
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
                "--disable-slash-commands",
            ]);
            match req.session {
                // Kept under the caller's ID, so `claude --resume <id>`
                // opens it (tested 14 Dec 2026).
                Some(id) => {
                    cmd.args(["--session-id", id]);
                }
                None => {
                    cmd.arg("--no-session-persistence");
                }
            }
            // Windows: from a file. A command line there holds 32K
            // characters, and only 8K through an npm `claude.cmd`.
            if cfg!(windows) {
                let f = scratch.join("system-prompt.txt");
                std::fs::write(&f, req.system)?;
                cmd.arg("--system-prompt-file").arg(f);
            } else {
                cmd.args(["--system-prompt", req.system]);
            }
            if !req.model.trim().is_empty() {
                cmd.args(["--model", req.model.trim()]);
            }
            if let Some(s) = req.schema {
                cmd.args(["--json-schema", &s.to_string()]);
            }
        }
        CliKind::Codex => {
            cmd.arg("exec");
            // Kept: Codex names the thread itself (`thread.started`).
            if req.session.is_none() {
                cmd.arg("--ephemeral");
            }
            cmd.args([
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
                        if req.web_search && req.agent.is_none() {
                            "web_search=\"live\""
                        } else {
                            "web_search=\"disabled\""
                        },
                    ]);
                    if req.agent.is_some() {
                        for c in CODEX_NO_TMP {
                            cmd.args(["-c", c]);
                        }
                    }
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
            if let Some(a) = &req.agent {
                // $TMPDIR and /tmp are closed to it ([`CODEX_NO_TMP`]); a
                // here-document, `mktemp` or a hook's own temp file go to a
                // folder inside its own instead (second review 17.12.2026),
                // one per run, removed after it ([`AgentTmp`]).
                let tmp = agent_tmp(a.dir, scratch);
                tidy_agent_tmp(a.dir);
                std::fs::create_dir_all(&tmp)?;
                cmd.env("TMPDIR", &tmp).env("TMPPREFIX", tmp.join("zsh"));
            }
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
        CliKind::Copilot if req.agent.is_some() => {
            return Err(err(
                req.kind,
                CliFailure::Failed,
                "GitHub Copilot can't run workflows yet; use Claude Code or Codex",
            ));
        }
        CliKind::Copilot => {
            // Prompt mode with the whole request on stdin (no `-p`: nothing
            // of it on the command line). Every tool hidden from the model,
            // no MCP servers, no AGENTS.md or other instructions, no
            // questions. Its config folder is a fresh one in the scratch
            // folder ([`copilot_home`]): none of the person's settings,
            // hooks, plugins or MCP servers, and the session it saves goes
            // with the scratch folder. Checked with Copilot CLI 1.0.128
            // (`docs/research/copilot-provider-2026-12.md`).
            copilot_home(&mut cmd, scratch)?;
            cmd.env("NO_COLOR", "1").args([
                "--output-format",
                "json",
                "--no-color",
                "--available-tools=",
                "--no-custom-instructions",
                "--disable-builtin-mcps",
                "--no-ask-user",
                "--no-auto-update",
                "--log-level",
                "none",
            ]);
            if !req.model.trim().is_empty() {
                cmd.args(["--model", req.model.trim()]);
            }
        }
        CliKind::OpenCode => {
            // OpenCode reads its config from $XDG_CONFIG_HOME/opencode. Sokki
            // points that at a config of its own ([`opencode_config`]): its
            // rules, no MCP servers, plugins or instructions of the
            // person's, and an agent whose prompt replaces OpenCode's.
            // Sign-ins and sessions live in the data folder, which stays the
            // person's, so a kept session opens in their own `opencode`.
            // `--standalone`: a private server, not the person's background
            // one with their config.
            let xdg = scratch.join("xdg");
            std::fs::create_dir_all(xdg.join("opencode"))?;
            let mut model = req.model.trim().to_string();
            if model.is_empty() {
                model = opencode_default_model().unwrap_or_default();
            }
            std::fs::write(
                xdg.join("opencode/opencode.json"),
                opencode_config(req).to_string(),
            )?;
            cmd.env("XDG_CONFIG_HOME", &xdg)
                .env("OPENCODE_DISABLE_PROJECT_CONFIG", "1")
                .env("OPENCODE_DISABLE_CLAUDE_CODE", "1")
                .args([
                    "run",
                    "--standalone",
                    "--agent",
                    opencode_agent(req),
                    "--format",
                    "json",
                ]);
            match req.session {
                Some(id) => {
                    cmd.args(["--session", &opencode_session_id(id)]);
                }
                None => {
                    cmd.arg("--archived");
                }
            }
            if !model.is_empty() {
                cmd.args(["--model", &model]);
            }
            if let Some(own) = req.agent.as_ref().and_then(|a| a.flags) {
                cmd.args(own);
            }
        }
        CliKind::Antigravity => {
            if req.agent.is_some() && !AGY_AGENT_VERIFIED {
                return Err(err(
                    req.kind,
                    CliFailure::Failed,
                    "Antigravity can't run workflows yet; use Claude Code, Codex or OpenCode",
                ));
            }
            // The prompt on stdin as one stream-json message (a prompt on
            // the command line would show in `ps`); the answer is the
            // `result` event. Settings for this run only (`--settings`,
            // never saved): Sokki's rules ([`agy_settings`]); `--sandbox`:
            // the terminal without network.
            cmd.args([
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--disable-slash-commands",
                "--sandbox",
                "--settings",
            ]);
            cmd.arg(agy_settings(req).to_string());
            if !req.model.trim().is_empty() {
                cmd.args(["--model", req.model.trim()]);
            }
            if let Some(s) = req.schema {
                let f = scratch.join("schema.json");
                std::fs::write(&f, s.to_string())?;
                cmd.arg("--json-schema").arg(f);
            }
            if let Some(own) = req.agent.as_ref().and_then(|a| a.flags) {
                cmd.args(own);
            }
        }
    }
    for v in CLAUDE_SESSION_VARS {
        cmd.env_remove(v);
    }
    if req.kind == CliKind::Claude {
        set_account(&mut cmd, account);
    }
    let mut path = child_path(req.binary);
    if let Some(first) = req.agent.as_ref().and_then(|a| a.path_first) {
        path = join_path(&[first.display().to_string(), path]);
    }
    let cwd = req.agent.as_ref().map_or(scratch, |a| a.dir);
    // PWD too: OpenCode takes its project folder from it, not from the
    // real working folder, so with Sokki's PWD its folder rules guarded the
    // wrong folder (found 14 Dec 2026: the agent wrote into the folder
    // Sokki was started from).
    cmd.env("PATH", path)
        .env("PWD", cwd)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Its own process group, so a timeout stops its children too.
        cmd.process_group(0);
    }
    no_window(&mut cmd);
    Ok(cmd)
}

/// Windows: the CLI runs without a console window of its own (Sokki is a
/// window app; each call would flash one).
pub fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Antigravity's agent mode is built ([`agy_settings`]) but off: `agy`
/// couldn't be signed in on the test Mac (14 Dec 2026), so no real run has
/// shown yet that a read, a write or a command outside the rules is
/// refused. Turn on once one has, as for OpenCode
/// (`docs/research/agent-handoff-2026-12.md`).
pub const AGY_AGENT_VERIFIED: bool = false;

/// Antigravity keeps every conversation, also one Sokki asks without a
/// session (a summary, an answer): `agy` 1.5.30 has no switch against it,
/// unlike Claude Code's `--no-session-persistence`, Codex's `--ephemeral`
/// and OpenCode's `--archived`. `agy conversations clean --yes <id>` could
/// delete it after the run, but `agy` keeps more next to it (`brain/<id>`,
/// `history.jsonl`, `implicit/`), and with `agy` not signed in on the test
/// Mac (17 Dec 2026) no real run has shown what is left. Until one has,
/// Sokki doesn't use Antigravity ([`agy_allowed`]): no transcript ends up
/// in the person's Antigravity history.
pub const AGY_FORGETS_VERIFIED: bool = false;

/// Whether Sokki may run Antigravity: once [`AGY_FORGETS_VERIFIED`], or
/// for a developer checking it (`SOKKI_TRY_AGY=1`, fake-CLI tests and the
/// real run that will turn it on).
pub fn agy_allowed() -> bool {
    AGY_FORGETS_VERIFIED || std::env::var_os("SOKKI_TRY_AGY").is_some_and(|v| v == "1")
}

/// OpenCode's name for a session Sokki keeps: OpenCode wants IDs that start
/// with "ses" ("Expected a string starting with \"ses\"", 14 Dec 2026), so
/// a UUID becomes `ses_<its hex>`. An ID that already starts with "ses"
/// stays as it is.
pub fn opencode_session_id(id: &str) -> String {
    let id = id.trim();
    if id.starts_with("ses") {
        id.to_string()
    } else {
        format!("ses_{}", id.replace('-', ""))
    }
}

/// The OpenCode agent Sokki runs as. A kept session runs as `build`, the
/// agent every OpenCode has, with Sokki's prompt and rules put over it for
/// this run: a session remembers its agent, and the person's own `opencode
/// --session <id>` refuses one it doesn't know ("Agent not found:
/// \"sokki\"", tested 14 Dec 2026).
fn opencode_agent(req: &CliRequest) -> &'static str {
    if req.session.is_some() {
        "build"
    } else {
        "sokki"
    }
}

/// OpenCode's permission rules for one run (OpenCode 2: `permissions`, the
/// last matching rule wins). No tools: everything denied. Agent mode: read,
/// edit, find and search in the working folder, `external_directory`
/// denied (anything outside it), and the shell only for Sokki's command
/// prefixes. The web, MCP servers, skills, sub-agents and questions stay
/// denied by the first rule, and `policies` turn off MCP servers, plugins,
/// skills and web search outright. Tested 14 Dec 2026 with OpenCode 2.4.1:
/// a read and a write outside the folder (also as `../`), `ls /`,
/// `date && cat …`, `date $(cat …)` and a web fetch are all refused; a read
/// and a write in the folder and an allowed command run.
pub fn opencode_permissions(agent: Option<&Agent>) -> Value {
    let rule = |action: &str, resource: &str, effect: &str| serde_json::json!({ "action": action, "resource": resource, "effect": effect });
    let mut rules = vec![rule("*", "*", "deny")];
    if let Some(a) = agent {
        for action in ["read", "edit", "glob", "grep"] {
            rules.push(rule(action, "*", "allow"));
        }
        rules.push(rule("external_directory", "*", "deny"));
        for c in a.commands {
            // "sokki get *" also matches the bare "sokki get".
            rules.push(rule("shell", &format!("{} *", c.trim()), "allow"));
        }
    }
    Value::Array(rules)
}

/// Sokki's whole OpenCode config for one run ([`opencode_permissions`]).
fn opencode_config(req: &CliRequest) -> Value {
    let deny =
        |action: &str| serde_json::json!({ "action": action, "resource": "*", "effect": "deny" });
    let mut agents = serde_json::Map::new();
    // The rules go on the agent too: a kept session runs as OpenCode's
    // built-in `build`, whose own rules allow everything. OpenCode 2.4.1
    // puts the top-level rules after them (last match wins), so they hold
    // already (`opencode debug agents --standalone`, 17 Dec 2026); on the
    // agent they hold also if a later OpenCode orders them the other way.
    agents.insert(
        opencode_agent(req).to_string(),
        serde_json::json!({
            "mode": "primary",
            "system": opencode_system(req),
            "permissions": opencode_permissions(req.agent.as_ref()),
        }),
    );
    serde_json::json!({
        "update": "disable",
        "share": "disabled",
        "websearch": false,
        "permissions": opencode_permissions(req.agent.as_ref()),
        "policies": [
            deny("mcp.use"),
            deny("plugin.use"),
            deny("skill.use"),
            deny("websearch.use"),
        ],
        "agents": agents,
    })
}

/// Antigravity's settings for one run (`agy --settings`, never saved; keys
/// of its settings.json, https://antigravity.google/docs/permissions/?tab=cli).
/// "Deny > Ask > Allow", so a folder can't be allowed under a deny of all
/// files: without tools every action is denied; in agent mode files in the
/// working folder are allowed and everything outside it stays off
/// (`allowNonWorkspaceAccess`), commands only with Sokki's prefixes, and the
/// web and MCP denied. From the docs only, see [`AGY_AGENT_VERIFIED`].
pub fn agy_settings(req: &CliRequest) -> Value {
    let web = ["read_url(*)", "execute_url(*)", "download_url(*)", "mcp(*)"];
    let mut deny: Vec<String> = web.iter().map(|s| s.to_string()).collect();
    let mut allow: Vec<String> = Vec::new();
    match &req.agent {
        None => {
            deny.extend(
                // Paths are recursive; commands take a regex.
                ["read_file(/)", "write_file(/)", "command(regex:.*)"]
                    .iter()
                    .map(|s| s.to_string()),
            );
        }
        Some(a) => {
            let dir = a.dir.to_string_lossy();
            let dir = dir.trim_end_matches('/');
            allow.push(format!("read_file({dir})"));
            allow.push(format!("write_file({dir})"));
            for c in a.commands {
                allow.push(format!("command({})", c.trim()));
            }
        }
    }
    serde_json::json!({
        "agentMode": "auto",
        "toolPermission": "proceed-in-sandbox",
        "enableTerminalSandbox": true,
        "allowNonWorkspaceAccess": false,
        "permissions": { "allow": allow, "deny": deny },
    })
}

/// OpenCode's agent prompt: Sokki's, and the schema in words (`opencode
/// run` has no schema option).
fn opencode_system(req: &CliRequest) -> String {
    with_schema(req.system, req.schema)
}

/// The instructions with the answer's JSON schema in words, for a CLI
/// without a schema option (OpenCode, Copilot).
fn with_schema(system: &str, schema: Option<&Value>) -> String {
    match schema {
        Some(schema) => format!(
            "{system}\n\nAnswer with one JSON object only, no other text and no code fence, that follows this JSON schema:\n{schema}"
        ),
        None => system.to_string(),
    }
}

/// Copilot's config folder for one call, inside the call's scratch folder,
/// set on `cmd` with the sign-in. The folder holds only who is signed in
/// (`loggedInUsers`, `lastLoggedInUser`, from the person's own
/// `config.json`), so Copilot finds the login in the system's credential
/// store (kept under "copilot-cli" and the account's host and name, whatever
/// the folder). No settings, hooks, MCP servers or trusted folders.
///
/// A login Copilot kept in that file in plain text instead (no keyring,
/// e.g. Linux) can't be found from another folder ("Not authenticated",
/// seen 16 Dec 2026), so its token goes to the child in
/// `COPILOT_GITHUB_TOKEN`, never into a file: a crash leaves nothing behind.
/// Not when the person set a token variable themselves; Copilot reads those
/// first anyway.
fn copilot_home(cmd: &mut Command, scratch: &Path) -> Result<()> {
    let dir = scratch.join("copilot-home");
    std::fs::create_dir_all(&dir)?;
    let own = std::env::var_os("COPILOT_HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".copilot"));
    let login = std::fs::read_to_string(own.join("config.json"))
        .ok()
        .and_then(|t| copilot_login(&t));
    if let Some((who, token)) = login {
        std::fs::write(dir.join("config.json"), who.to_string())?;
        let own_token = ["COPILOT_GITHUB_TOKEN", "GH_TOKEN", "GITHUB_TOKEN"]
            .iter()
            .any(|v| std::env::var_os(v).is_some_and(|t| !t.is_empty()));
        if let Some(t) = token.filter(|_| !own_token) {
            cmd.env("COPILOT_GITHUB_TOKEN", t);
        }
    }
    cmd.env("COPILOT_HOME", dir);
    Ok(())
}

/// The sign-in from Copilot's `config.json` (JSON with `//` comment lines),
/// in either spelling Copilot has used: who is signed in (nothing else),
/// and the token of the last login when Copilot kept it in the file
/// (`authTokens`, keyed "host:login", each `{"token": …}` or the token).
fn copilot_login(config: &str) -> Option<(Value, Option<String>)> {
    let text: String = config
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let v: Value = serde_json::from_str(&text).ok()?;
    let mut who = serde_json::Map::new();
    let mut tokens = None;
    let mut last = None;
    for (k, val) in v.as_object()? {
        match k.replace('_', "").to_lowercase().as_str() {
            "loggedinusers" => {
                who.insert(k.clone(), val.clone());
            }
            "lastloggedinuser" => {
                who.insert(k.clone(), val.clone());
                last = Some(val);
            }
            "authtokens" | "copilottokens" => tokens = Some(val),
            _ => {}
        }
    }
    if who.is_empty() {
        return None;
    }
    let token = last.zip(tokens).and_then(|(last, tokens)| {
        let key = format!("{}:{}", last["host"].as_str()?, last["login"].as_str()?);
        let t = &tokens[key.as_str()];
        t["token"].as_str().or(t.as_str()).map(str::to_string)
    });
    Some((Value::Object(who), token))
}

/// The model the person picked in their own OpenCode config, used when
/// Sokki names none (its own config replaces theirs).
fn opencode_default_model() -> Option<String> {
    let home = Some(home_dir()).filter(|h| !h.as_os_str().is_empty())?;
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
        // One stream-json message; no separate system prompt either.
        CliKind::Antigravity => {
            let text = if req.agent.is_some() {
                format!("{}\n\n{}", req.system, req.prompt)
            } else {
                format!(
                    "{}\n\nDo not run commands, read files or browse; answer from the text below only.\n\n{}",
                    req.system, req.prompt
                )
            };
            serde_json::json!({ "event": "user", "message": { "content": text } }).to_string()
                + "\n"
        }
        CliKind::Codex if req.agent.is_some() => format!("{}\n\n{}", req.system, req.prompt),
        CliKind::Codex => format!(
            "{}\n\nDo not run commands, read files or browse; answer from the text below only.\n\n{}",
            req.system, req.prompt
        ),
        // No system prompt and no schema option in `copilot`: Sokki's
        // instructions come first, the schema in words ([`with_schema`]).
        CliKind::Copilot => format!(
            "{}\n\nDo not run commands, read files or browse; answer from the text below only.\n\n{}",
            with_schema(req.system, req.schema),
            req.prompt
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
pub fn classify_for(kind: CliKind, text: &str) -> CliFailure {
    // Antigravity's own sign-in words. Only for it: in another CLI's error
    // they can be a tool's output (a site answering 401 "authentication
    // required"), not the CLI's login (second review 17.12.2026).
    let t = text.to_lowercase();
    if kind == CliKind::Antigravity
        && (t.contains("authentication required") || t.contains("not signed in"))
    {
        return CliFailure::LoggedOut;
    }
    classify(text)
}

/// [`classify_for`] for any CLI: the words every CLI's errors share.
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
        || t.contains("no authentication information found")
        || t.contains("access denied by policy settings")
        || t.contains("copilot subscription does not include")
        || t.starts_with("authentication:")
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

/// Limits seen, by CLI binary and login: until when each rests (Unix
/// seconds). In memory: after a restart the first job asks again and
/// finds out.
type Limits = Vec<(PathBuf, Option<PathBuf>, i64)>;
static LIMITS: std::sync::Mutex<Limits> = std::sync::Mutex::new(Vec::new());

fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

fn limits() -> std::sync::MutexGuard<'static, Limits> {
    let now = now_secs();
    let mut l = LIMITS.lock().unwrap_or_else(|e| e.into_inner());
    l.retain(|(_, _, until)| *until > now);
    l
}

/// Until when (Unix seconds) the CLI at `binary` rests after usage limits,
/// or `None` when it may be asked: when every login of it ([`accounts`])
/// is at its limit, the earliest time one of them resets. Every caller of
/// [`run`] goes through this, so a full subscription is asked once, not
/// by every job.
pub fn limited_until(kind: CliKind, binary: &Path) -> Option<i64> {
    let l = limits();
    let mut earliest: Option<i64> = None;
    for account in accounts(kind) {
        let until = l
            .iter()
            .find(|(b, a, _)| b == binary && *a == account)
            .map(|(_, _, until)| *until)?;
        earliest = Some(earliest.map_or(until, |e| e.min(until)));
    }
    earliest
}

/// Until when one login of the CLI rests after its usage limit, or `None`
/// when it may be asked. `account`: its config folder, `None` the default.
pub fn account_limited_until(binary: &Path, account: Option<&Path>) -> Option<i64> {
    limits()
        .iter()
        .find(|(b, a, _)| b == binary && a.as_deref() == account)
        .map(|(_, _, until)| *until)
}

/// Notes a usage limit of one login; returns until when it rests.
pub fn note_limit(binary: &Path, account: Option<&Path>, resets_at: Option<i64>) -> i64 {
    let now = now_secs();
    let until = match resets_at {
        Some(t) if t > now && t - now <= LIMIT_MAX => t,
        // A reset that has passed (clock skew, a stale message): a short rest.
        Some(t) if t <= now => now + 60,
        _ => now + LIMIT_WAIT.as_secs() as i64,
    };
    let mut l = limits();
    l.retain(|(b, a, _)| !(b == binary && a.as_deref() == account));
    l.push((binary.to_path_buf(), account.map(Path::to_path_buf), until));
    until
}

/// Forgets the limits of every login of the CLI: the person asked to try
/// now. Returns whether one was noted.
pub fn clear_limit(binary: &Path) -> bool {
    let mut l = limits();
    let before = l.len();
    l.retain(|(b, _, _)| b != binary);
    l.len() != before
}

/// Forgets one login's limit: it answered.
fn clear_account_limit(binary: &Path, account: Option<&Path>) {
    limits().retain(|(b, a, _)| !(b == binary && a.as_deref() == account));
}

// ------------------------------------------------------- Claude Code logins

/// Claude Code's logins besides the default one: their config folders
/// (`CLAUDE_CONFIG_DIR`), in the order they are asked. Set by the host
/// ([`set_claude_dirs`]), which finds them (`sokki_engine::llm`).
static CLAUDE_DIRS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Sets Claude Code's other logins: config folders a second subscription
/// lives in (T3 Code's provider instances, `meetings.cli_claude_config_dirs`).
pub fn set_claude_dirs(dirs: Vec<PathBuf>) {
    let mut d = CLAUDE_DIRS.lock().unwrap_or_else(|e| e.into_inner());
    if *d != dirs {
        log::info!(
            "Claude Code: {} login(s) besides the default one",
            dirs.len()
        );
        *d = dirs;
    }
}

/// The logins a request to `kind` may run under, in the order they are
/// asked: `None` is the default one (`~/.claude`, no `CLAUDE_CONFIG_DIR`),
/// then Claude Code's other config folders ([`set_claude_dirs`]). One
/// login for every other CLI.
///
/// Claude Code keeps each folder's sign-in apart: on macOS in the Keychain
/// item "Claude Code-credentials-<first 8 hex of sha256(folder)>" (no
/// suffix without `CLAUDE_CONFIG_DIR`). So the default login must run
/// without the variable, never with `~/.claude` in it
/// (`docs/research/claude-two-subscriptions-2026-12.md`).
pub fn accounts(kind: CliKind) -> Vec<Option<PathBuf>> {
    let mut v = vec![None];
    if kind == CliKind::Claude {
        v.extend(
            CLAUDE_DIRS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .cloned()
                .map(Some),
        );
    }
    v
}

/// The login the next request to the CLI runs under: the first one not at
/// its limit. `None` when every one is.
pub fn writing_account(kind: CliKind, binary: &Path) -> Option<Option<PathBuf>> {
    accounts(kind)
        .into_iter()
        .find(|a| account_limited_until(binary, a.as_deref()).is_none())
}

/// Runs Claude Code under one login: its config folder in
/// `CLAUDE_CONFIG_DIR`, or the default one without the variable.
fn set_account(cmd: &mut Command, account: Option<&Path>) {
    match account {
        Some(dir) => {
            cmd.env("CLAUDE_CONFIG_DIR", dir);
        }
        None => {
            cmd.env_remove("CLAUDE_CONFIG_DIR");
        }
    }
}

fn account_name(account: Option<&Path>) -> String {
    account.map_or_else(|| "default login".into(), |d| d.display().to_string())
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

/// Runs one request and returns the answer. With several Claude Code
/// logins ([`accounts`]) it asks them in turn: one at its usage limit or
/// signed out hands the request to the next. While every login's limit
/// holds ([`limited_until`]), it doesn't ask the CLI and returns that
/// limit at once (`held`).
pub fn run(req: &CliRequest) -> Result<CliAnswer> {
    if req.kind == CliKind::Antigravity && !agy_allowed() {
        return Err(err(
            req.kind,
            CliFailure::Failed,
            "Antigravity keeps every conversation; Sokki doesn't use it until it can delete them",
        ));
    }
    if !req.binary.is_file() {
        return Err(err(
            req.kind,
            CliFailure::Missing,
            req.binary.display().to_string(),
        ));
    }
    let accounts = accounts(req.kind);
    let several = accounts.len() > 1;
    // A limit this call ran into (not one held from before).
    let mut hit: Option<CliError> = None;
    // A login that was signed out, when another one is left to ask.
    let mut signed_out: Option<anyhow::Error> = None;
    for account in &accounts {
        let account = account.as_deref();
        if account_limited_until(req.binary, account).is_some() {
            continue;
        }
        let e = match run_as(req, account) {
            Ok(a) => {
                if hit.is_some() || signed_out.is_some() {
                    log::info!(
                        "{}: answered under {} after another login could not",
                        req.kind.label(),
                        account_name(account)
                    );
                }
                return Ok(a);
            }
            Err(e) => e,
        };
        let Some(ce) = e.downcast_ref::<CliError>().cloned() else {
            return Err(e);
        };
        match ce.failure {
            CliFailure::Limit if several => {
                log::warn!(
                    "{}: {} is at its usage limit; the next login takes over",
                    req.kind.label(),
                    account_name(account)
                );
                hit = Some(ce);
            }
            CliFailure::LoggedOut if several => {
                log::warn!(
                    "{}: {} is signed out; the next login takes over",
                    req.kind.label(),
                    account_name(account)
                );
                signed_out.get_or_insert(e);
            }
            _ => return Err(e),
        }
    }
    let Some(until) = limited_until(req.kind, req.binary) else {
        // No login at its limit is left: the first one signed out says why.
        return Err(signed_out
            .unwrap_or_else(|| err(req.kind, CliFailure::Failed, "no login could be asked")));
    };
    Err(anyhow!(match hit {
        // Hit in this call: the host hears about it, with the earliest reset.
        Some(mut e) => {
            e.resets_at = Some(until);
            e
        }
        None => CliError {
            kind: req.kind,
            failure: CliFailure::Limit,
            detail: "not asked while its usage limit holds".into(),
            resets_at: Some(until),
            held: true,
        },
    }))
}

/// [`run`] under one login, without looking at limits.
fn run_as(req: &CliRequest, account: Option<&Path>) -> Result<CliAnswer> {
    let started = Instant::now();
    let scratch = Scratch::new()?;
    // A run that keeps its session keeps its temp folder too: "Weiter in …"
    // resumes a history that may name files there. [`tidy_agent_tmp`]
    // removes it after a week.
    let _tmp = AgentTmp(
        req.agent
            .as_ref()
            .filter(|_| req.kind == CliKind::Codex && req.session.is_none())
            .map(|a| agent_tmp(a.dir, &scratch.0)),
    );
    let mut child = command(req, &scratch.0, account)?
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
        account,
        req.model,
        &out,
        &errtext,
        &status.to_string(),
        req.schema.is_some(),
        req.session,
        elapsed,
    )
}

/// The answer in a CLI's output, or its failure (a usage limit noted).
#[allow(clippy::too_many_arguments)]
fn answer(
    kind: CliKind,
    binary: &Path,
    account: Option<&Path>,
    model: &str,
    out: &str,
    errtext: &str,
    status: &str,
    structured: bool,
    session: Option<&str>,
    elapsed: Duration,
) -> Result<CliAnswer> {
    let parsed = match kind {
        CliKind::Claude => parse_claude(out, structured),
        CliKind::Codex => parse_codex(out),
        CliKind::OpenCode => parse_opencode(out, structured),
        CliKind::Antigravity => parse_agy(out, structured),
        CliKind::Copilot => parse_copilot(out, structured),
    };
    match parsed {
        Ok((text, answered_by)) => {
            clear_account_limit(binary, account);
            Ok(CliAnswer {
                text,
                model: if answered_by.is_empty() {
                    model.trim().to_string()
                } else {
                    answered_by
                },
                elapsed,
                session: session.and_then(|asked| session_id(kind, out, asked)),
                account: account.map(Path::to_path_buf),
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
                CliKind::Codex | CliKind::OpenCode | CliKind::Antigravity | CliKind::Copilot => {
                    None
                }
            };
            let failure = if event.is_some() {
                CliFailure::Limit
            } else {
                classify_for(kind, &all)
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
                e.resets_at = Some(note_limit(binary, account, named));
                log::warn!(
                    "{} usage limit ({}): resting until {} ({})",
                    kind.label(),
                    account_name(account),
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
    /// The login it runs under ([`accounts`]).
    account: Option<PathBuf>,
    /// For asking another login when this one is at its limit.
    system: String,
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
        let Some(account) = writing_account(req.kind, req.binary) else {
            return Err(anyhow!(CliError {
                kind: req.kind,
                failure: CliFailure::Limit,
                detail: "not asked while its usage limit holds".into(),
                resets_at: limited_until(req.kind, req.binary),
                held: true,
            }));
        };
        let scratch = Scratch::new()?;
        let mut cmd = command(req, &scratch.0, account.as_deref())?;
        cmd.args(["--input-format", "stream-json"]);
        let child = cmd
            .spawn()
            .map_err(|e| err(req.kind, CliFailure::Missing, e.to_string()))?;
        Ok(Self {
            kind: req.kind,
            binary: req.binary.to_path_buf(),
            model: req.model.trim().to_string(),
            account,
            system: req.system.to_string(),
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
    /// is noted as with [`run`], and the request goes to the next login
    /// that isn't at its limit, if there is one.
    pub fn ask(mut self, prompt: &str, timeout: Duration) -> Result<CliAnswer> {
        // Skipped when another request found this login's limit since it
        // started.
        let mut hit_here = false;
        if account_limited_until(&self.binary, self.account.as_deref()).is_none() {
            match self.ask_here(prompt, timeout) {
                Ok(a) => return Ok(a),
                Err(e)
                    if e.downcast_ref::<CliError>()
                        .is_none_or(|c| c.failure != CliFailure::Limit) =>
                {
                    return Err(e)
                }
                Err(_) => hit_here = true,
            }
        }
        let req = CliRequest {
            kind: self.kind,
            binary: &self.binary,
            model: &self.model,
            system: &self.system,
            prompt,
            schema: None,
            timeout,
            background: false,
            agent: None,
            session: None,
            web_search: false,
        };
        run(&req).map_err(|e| {
            // This login's limit was hit now: not one the host heard of.
            match e.downcast_ref::<CliError>() {
                Some(c) if c.held && hit_here => {
                    let mut c = c.clone();
                    c.held = false;
                    anyhow!(c)
                }
                _ => e,
            }
        })
    }

    fn ask_here(&mut self, prompt: &str, timeout: Duration) -> Result<CliAnswer> {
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
            self.account.as_deref(),
            &self.model,
            &out,
            &errtext,
            &status.to_string(),
            false,
            None,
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
    // Windows: the whole tree (a `.cmd` shim starts `node`, which starts
    // the CLI's helpers).
    #[cfg(windows)]
    {
        let mut kill = Command::new("taskkill");
        kill.args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        no_window(&mut kill);
        let _ = kill.status();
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

/// Antigravity's `-p --output-format stream-json` (or `json`): the answer
/// is the `result` event's `response` (`structured_output` with a schema),
/// a failure its `error` or a `status` other than SUCCESS
/// (https://antigravity.google/docs/cli/headless). Signed out, `agy -p`
/// prints a sign-in address in plain text and exits 0 (seen 14 Dec 2026):
/// that text comes back as the error, which [`classify_for`] reads as signed
/// out.
fn parse_agy(out: &str, structured: bool) -> std::result::Result<(String, String), String> {
    let objects: Vec<Value> = out
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .filter(|v| v.is_object())
        .collect();
    let is_result =
        |v: &&Value| v["type"] == "result" || v["event"] == "result" || v.get("status").is_some();
    let Some(v) = objects
        .iter()
        .rev()
        .find(is_result)
        .or_else(|| objects.last())
    else {
        return Err(first_line(out));
    };
    let error = match &v["error"] {
        Value::String(e) => Some(e.clone()),
        Value::Object(o) => Some(
            o.get("message")
                .and_then(Value::as_str)
                .unwrap_or("error")
                .to_string(),
        ),
        _ => None,
    };
    let status = v["status"].as_str().unwrap_or("SUCCESS");
    if error.is_some() || status != "SUCCESS" {
        return Err(error.unwrap_or_else(|| format!("status {status}")));
    }
    let model = v["model"].as_str().unwrap_or_default().to_string();
    if structured {
        if let Some(s) = v.get("structured_output").filter(|s| !s.is_null()) {
            return Ok((s.to_string(), model));
        }
    }
    let text = v["response"]
        .as_str()
        .or_else(|| v["result"].as_str())
        .unwrap_or_default()
        .trim();
    if text.is_empty() {
        return Err("empty answer".into());
    }
    Ok((text.to_string(), model))
}

/// The ID a kept run can be resumed with, from the CLI's output: Claude
/// Code's `session_id` (else the one Sokki gave it), Codex's `thread_id`
/// in `thread.started`, OpenCode's `sessionID` (else the one Sokki gave
/// it), Antigravity's `conversation_id`.
fn session_id(kind: CliKind, out: &str, asked: &str) -> Option<String> {
    let field = match kind {
        CliKind::Claude => "session_id",
        CliKind::Codex => "thread_id",
        CliKind::OpenCode => "sessionID",
        CliKind::Antigravity => "conversation_id",
        // Copilot runs only as a language model, never kept.
        CliKind::Copilot => return None,
    };
    let found = out
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .find_map(|v| {
            v[field]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        });
    found.or_else(|| match kind {
        CliKind::Claude => Some(asked.to_string()),
        CliKind::OpenCode => Some(opencode_session_id(asked)),
        CliKind::Codex | CliKind::Antigravity | CliKind::Copilot => None,
    })
}

/// Copilot's `--output-format json`: one event per line. The answer is the
/// main agent's last `assistant.message` (sub-agents carry an `agentId`);
/// an error is a `session.error` (`errorType` "authentication", "quota",
/// "rate_limit", …). Without either, the reason is on stderr.
fn parse_copilot(out: &str, structured: bool) -> std::result::Result<(String, String), String> {
    let mut answer: Option<(String, String)> = None;
    let mut failure: Option<String> = None;
    for line in out.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        let d = &v["data"];
        match v["type"].as_str().unwrap_or_default() {
            "assistant.message" if v.get("agentId").is_none() => {
                let text = d["content"].as_str().unwrap_or_default();
                if !text.trim().is_empty() {
                    let model = d["model"].as_str().unwrap_or_default().to_string();
                    answer = Some((text.to_string(), model));
                }
            }
            "session.error" => {
                let msg = d["message"].as_str().unwrap_or("error");
                failure = Some(match d["errorType"].as_str() {
                    // "rate_limit: …", "quota: …": `classify` reads the kind.
                    Some(t) => format!("{}: {msg}", t.replace('_', " ")),
                    None => msg.to_string(),
                });
            }
            _ => {}
        }
    }
    // An answer wins over an error Copilot got past (it retries a
    // passing rate limit by itself): the summary is there.
    let Some((text, model)) = answer else {
        // Signed out: nothing on stdout but the closing `result` line.
        return Err(failure.unwrap_or_default());
    };
    let mut a = text.trim();
    if structured {
        if let Some(inner) = a.strip_prefix("```") {
            let inner = inner.trim_start_matches("json");
            a = inner.trim().trim_end_matches("```").trim();
        }
    }
    Ok((a.to_string(), model))
}

fn first_line(s: &str) -> String {
    s.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("no output")
        .to_string()
}

// ------------------------------------------------------- opening a session

/// How the person opens a kept run again in their own agent app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeTarget {
    /// A link the agent's app opens (`codex://threads/<id>`).
    Url(String),
    /// A command to run in `cwd` with `env` set; `terminal`: in a terminal
    /// window (the CLI is interactive there), else on its own (it opens the
    /// agent's app).
    Command {
        program: PathBuf,
        args: Vec<String>,
        cwd: PathBuf,
        env: Vec<(String, String)>,
        terminal: bool,
    },
}

/// How to open the session `session` ([`CliAnswer::session`]) that the CLI
/// at `binary` kept for a run in `dir` (sessions are filed by folder, so
/// the command runs there):
///
/// - Claude Code: `claude --resume <id> --desktop` (opens it in the Claude
///   app) when the app is installed, else `claude --resume <id>` in a
///   terminal. Claude has no link for a session. A run under another login
///   than the default ([`CliAnswer::account`]) is resumed in a terminal
///   with that login's `CLAUDE_CONFIG_DIR`: its session is filed there, and
///   the Claude app reads only its own login's.
/// - Codex: `codex://threads/<id>` when the Codex app is installed (today
///   the ChatGPT app, bundle `com.openai.codex`, which registers `codex:`),
///   else `codex resume <id>` in a terminal.
/// - OpenCode: `opencode --session <id>` in a terminal. The OpenCode app
///   registers `opencode:`, but no link for a session is documented (only
///   `open-project` and `new-session`), and the app runs its own older CLI.
/// - Antigravity: `agy --conversation <id>` in a terminal; no link either.
///
/// Facts and tests: `docs/research/agent-handoff-2026-12.md`.
pub fn resume_target(
    kind: CliKind,
    binary: &Path,
    session: &str,
    dir: &Path,
    account: Option<&Path>,
) -> ResumeTarget {
    resume_target_with(kind, binary, session, dir, account, &installed_app)
}

/// [`resume_target`] with the app check given (tests).
fn resume_target_with(
    kind: CliKind,
    binary: &Path,
    session: &str,
    dir: &Path,
    account: Option<&Path>,
    has_app: &dyn Fn(AgentApp) -> bool,
) -> ResumeTarget {
    let session = session.trim().to_string();
    let account = account.filter(|_| kind == CliKind::Claude);
    let env: Vec<(String, String)> = account
        .map(|a| ("CLAUDE_CONFIG_DIR".to_string(), a.display().to_string()))
        .into_iter()
        .collect();
    let command = |args: Vec<String>, terminal: bool| ResumeTarget::Command {
        program: binary.to_path_buf(),
        args,
        cwd: dir.to_path_buf(),
        env: env.clone(),
        terminal,
    };
    match kind {
        CliKind::Claude if account.is_none() && has_app(AgentApp::Claude) => {
            command(vec!["--resume".into(), session, "--desktop".into()], false)
        }
        CliKind::Claude => command(vec!["--resume".into(), session], true),
        CliKind::Codex if has_app(AgentApp::Codex) => {
            ResumeTarget::Url(format!("codex://threads/{session}"))
        }
        CliKind::Codex => command(vec!["resume".into(), session], true),
        CliKind::OpenCode => command(
            vec!["--session".into(), opencode_session_id(&session)],
            true,
        ),
        CliKind::Antigravity => command(vec!["--conversation".into(), session], true),
        // Never reached: Copilot runs no workflows, so no session is kept.
        CliKind::Copilot => command(vec!["--resume".into(), session], true),
    }
}

/// An agent's desktop app that can open a kept session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AgentApp {
    /// Claude (`claude --resume <id> --desktop` opens it there).
    Claude,
    /// The Codex app, or the ChatGPT app that took it in (`codex:` links).
    Codex,
}

/// Whether the app is installed: in /Applications or ~/Applications, and
/// for Codex one whose Info.plist names `codex` (its URL scheme or bundle
/// ID; an older ChatGPT app has neither). macOS only.
fn installed_app(app: AgentApp) -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let names: &[&str] = match app {
        AgentApp::Claude => &["Claude.app"],
        AgentApp::Codex => &["Codex.app", "ChatGPT.app"],
    };
    let home = home_dir();
    let roots = [PathBuf::from("/Applications"), home.join("Applications")];
    roots.iter().any(|root| {
        names.iter().any(|n| {
            let app_dir = root.join(n);
            match app {
                AgentApp::Claude => app_dir.is_dir(),
                AgentApp::Codex => std::fs::read(app_dir.join("Contents/Info.plist"))
                    .is_ok_and(|b| b.windows(5).any(|w| w == b"codex")),
            }
        })
    })
}

/// One login's state, as the CLI reports it without spending tokens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthStatus {
    pub logged_in: bool,
    /// The account's address (Claude Code only).
    pub email: Option<String>,
    /// "max", "pro", … (Claude Code only).
    pub plan: Option<String>,
    /// GitHub Copilot: the GitHub account it is signed in to, also when
    /// that account has no Copilot plan (`logged_in` false).
    pub account: Option<String>,
}

/// Whether the CLI is signed in, asked without spending tokens:
/// `claude auth status` (JSON, `loggedIn`) or `codex login status` (exit
/// code). `None` when the CLI couldn't be asked. The default login.
pub fn logged_in(kind: CliKind, binary: &Path) -> Option<bool> {
    auth_status(kind, binary, None).map(|a| a.logged_in)
}

/// [`logged_in`] for one login ([`accounts`]), with its address and plan.
/// Reads only what the CLI prints, never its credentials.
pub fn auth_status(kind: CliKind, binary: &Path, account: Option<&Path>) -> Option<AuthStatus> {
    let mut cmd = Command::new(binary);
    match kind {
        CliKind::Claude => cmd.args(["auth", "status", "--json"]),
        CliKind::Codex => cmd.args(["login", "status"]),
        // Many providers, each signed in its own way: no one answer.
        CliKind::OpenCode => return None,
        // Exit 0 if signed in, 1 otherwise.
        CliKind::Antigravity => cmd.args(["login", "--status"]),
        CliKind::Copilot => return copilot_auth(binary),
    };
    for v in CLAUDE_SESSION_VARS {
        cmd.env_remove(v);
    }
    if kind == CliKind::Claude {
        set_account(&mut cmd, account);
    }
    let scratch = Scratch::new().ok()?;
    cmd.env("PATH", child_path(binary))
        .current_dir(&scratch.0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    no_window(&mut cmd);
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
        CliKind::Claude => {
            let v = serde_json::from_str::<Value>(out.trim()).ok();
            let text = |k: &str| {
                v.as_ref()
                    .and_then(|v| v[k].as_str())
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            };
            Some(AuthStatus {
                logged_in: v
                    .as_ref()
                    .and_then(|v| v["loggedIn"].as_bool())
                    .unwrap_or(status.success()),
                email: text("email"),
                plan: text("subscriptionType"),
                account: None,
            })
        }
        CliKind::Codex | CliKind::Antigravity => Some(AuthStatus {
            logged_in: status.success(),
            ..Default::default()
        }),
        CliKind::OpenCode | CliKind::Copilot => None,
    }
}

/// GitHub Copilot has no status command; its server mode (`copilot
/// --headless --stdio`, JSON-RPC as the Copilot SDK speaks it) answers
/// `auth.getStatus` (signed in, and as whom) and `account.getQuota` (the
/// plan's allowances: none when the account has no Copilot plan) without
/// a model call. About 1–2 s. Signed in counts only with a plan: a `gh`
/// sign-in alone makes Copilot "authenticated", but every request is then
/// refused ("Access denied by policy settings", seen 16 Dec 2026).
fn copilot_auth(binary: &Path) -> Option<AuthStatus> {
    let scratch = Scratch::new().ok()?;
    let mut cmd = Command::new(binary);
    copilot_home(&mut cmd, &scratch.0).ok()?;
    cmd.args([
        "--headless",
        "--stdio",
        "--no-auto-update",
        "--log-level",
        "none",
    ])
    .env("PATH", child_path(binary))
    .current_dir(&scratch.0)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Its own process group, so `stop` ends its helpers too.
        cmd.process_group(0);
    }
    no_window(&mut cmd);
    let mut child = cmd.spawn().ok()?;
    let mut stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel::<Value>();
    std::thread::spawn(move || {
        let mut r = std::io::BufReader::new(stdout);
        while let Some(msg) = read_rpc(&mut r) {
            if tx.send(msg).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut ask = |id: u64, method: &str| -> Option<Value> {
        let body = serde_json::json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {}})
            .to_string();
        write!(stdin, "Content-Length: {}\r\n\r\n{body}", body.len()).ok()?;
        stdin.flush().ok()?;
        loop {
            let left = deadline.checked_duration_since(Instant::now())?;
            let msg = rx.recv_timeout(left).ok()?;
            // A reply, not a request or notification from the server.
            let reply = msg.get("method").is_none()
                && (msg.get("result").is_some() || msg.get("error").is_some());
            if reply && msg["id"].as_u64() == Some(id) {
                return Some(msg);
            }
        }
    };
    let status = ask(1, "auth.getStatus");
    let quota = status
        .as_ref()
        .filter(|s| s["result"]["isAuthenticated"] == true)
        .and_then(|_| ask(2, "account.getQuota"));
    drop(ask);
    stop(&mut child);
    let result = status?.get("result")?.clone();
    let signed_in = result["isAuthenticated"].as_bool()?;
    // The account only for a valid sign-in: an expired one may still name
    // its login, and "signed in, no plan" would then stop a new sign-in.
    let account = result["login"]
        .as_str()
        .filter(|l| signed_in && !l.is_empty())
        .map(str::to_string);
    // No plan only when both say so: no plan named in the status
    // (`copilotPlan`, or the user's `copilot_plan`) and a quota answer with
    // no allowance at all (an unlimited plan still lists its kinds, as
    // `isUnlimitedEntitlement`; Copilot 1.0.128's RPC schema). No answer
    // about the quota: trust the sign-in.
    let plan_named = [
        &result["copilotPlan"],
        &result["copilotUser"]["copilot_plan"],
    ]
    .iter()
    .any(|p| p.as_str().is_some_and(|p| !p.is_empty()));
    let allowance = quota
        .and_then(|q| q.get("result").cloned())
        .and_then(|r| r["quotaSnapshots"].as_object().map(|o| !o.is_empty()))
        .unwrap_or(true);
    let has_plan = plan_named || allowance;
    Some(AuthStatus {
        logged_in: signed_in && has_plan,
        account,
        ..Default::default()
    })
}

/// One JSON-RPC message (`Content-Length` header, blank line, body).
fn read_rpc(r: &mut impl std::io::BufRead) -> Option<Value> {
    let mut len = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse::<usize>().ok();
            }
        }
    }
    let mut body = vec![0u8; len?];
    r.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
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
            session: None,
            kind: CliKind::OpenCode,
            binary: Path::new("/bin/true"),
            model: "",
            system: "",
            prompt: "",
            schema: None,
            timeout: Duration::from_secs(1),
            background: false,
            agent: Some(a),
            web_search: false,
        };
        let scratch = Scratch::new().unwrap();
        assert!(
            command(&req, &scratch.0, None).is_ok(),
            "OpenCode has an agent mode"
        );
        let agy = CliRequest {
            kind: CliKind::Antigravity,
            ..req
        };
        assert_eq!(
            command(&agy, &scratch.0, None).is_err(),
            !AGY_AGENT_VERIFIED,
            "Antigravity's agent mode is off until a real run proves it"
        );
    }

    fn req<'a>(kind: CliKind, session: Option<&'a str>) -> CliRequest<'a> {
        CliRequest {
            kind,
            binary: Path::new("/bin/true"),
            model: "",
            system: "S",
            prompt: "P",
            schema: None,
            timeout: Duration::from_secs(1),
            background: false,
            agent: None,
            session,
            web_search: false,
        }
    }

    const ID: &str = "0b9f2c3e-6d1a-4c8e-9f7b-2a5d4e3c1b0a";

    #[test]
    fn a_session_is_kept_only_when_asked() {
        // Claude Code: under the caller's ID instead of no persistence.
        let off = argv(&req(CliKind::Claude, None));
        assert!(off.contains(&"--no-session-persistence".to_string()));
        assert!(!off.contains(&"--session-id".to_string()));
        let on = argv(&req(CliKind::Claude, Some(ID)));
        assert!(!on.contains(&"--no-session-persistence".to_string()));
        let i = on.iter().position(|a| a == "--session-id").unwrap();
        assert_eq!(on[i + 1], ID);
        // Everything else stays Sokki's.
        for kept in ["--strict-mcp-config", "--disable-slash-commands"] {
            assert!(on.contains(&kept.to_string()), "{kept}");
        }
        // Codex: not ephemeral; it names the thread itself.
        assert!(argv(&req(CliKind::Codex, None)).contains(&"--ephemeral".to_string()));
        let on = argv(&req(CliKind::Codex, Some(ID)));
        assert!(!on.contains(&"--ephemeral".to_string()));
        assert!(!on.iter().any(|a| a.contains(ID)));
        assert!(on.contains(&"--ignore-user-config".to_string()));
        // OpenCode: a `ses_` ID, not archived, as the agent every OpenCode has.
        let off = argv(&req(CliKind::OpenCode, None));
        assert!(off.contains(&"--archived".to_string()));
        assert!(!off.contains(&"--session".to_string()));
        assert_eq!(
            off[off.iter().position(|a| a == "--agent").unwrap() + 1],
            "sokki"
        );
        let on = argv(&req(CliKind::OpenCode, Some(ID)));
        assert!(!on.contains(&"--archived".to_string()));
        let i = on.iter().position(|a| a == "--session").unwrap();
        assert_eq!(on[i + 1], "ses_0b9f2c3e6d1a4c8e9f7b2a5d4e3c1b0a");
        assert_eq!(
            on[on.iter().position(|a| a == "--agent").unwrap() + 1],
            "build"
        );
    }

    #[test]
    fn opencode_session_ids_start_with_ses() {
        assert_eq!(
            opencode_session_id(ID),
            "ses_0b9f2c3e6d1a4c8e9f7b2a5d4e3c1b0a"
        );
        assert_eq!(opencode_session_id("ses_abc"), "ses_abc");
    }

    #[test]
    fn opencode_rules_keep_the_agent_in_its_folder() {
        let rules = |a: Option<&Agent>| -> Vec<(String, String, String)> {
            opencode_permissions(a)
                .as_array()
                .unwrap()
                .iter()
                .map(|r| {
                    (
                        r["action"].as_str().unwrap().to_string(),
                        r["resource"].as_str().unwrap().to_string(),
                        r["effect"].as_str().unwrap().to_string(),
                    )
                })
                .collect()
        };
        let none = rules(None);
        assert_eq!(none, [("*".into(), "*".into(), "deny".into())]);
        let a = Agent {
            dir: Path::new("/tmp/ws"),
            commands: &["sokki get"],
            path_first: None,
            flags: None,
        };
        let r = rules(Some(&a));
        // Deny everything first; the last matching rule wins.
        assert_eq!(r[0], ("*".into(), "*".into(), "deny".into()));
        let has = |act: &str, res: &str, eff: &str| {
            r.iter().any(|x| x.0 == act && x.1 == res && x.2 == eff)
        };
        assert!(has("read", "*", "allow"));
        assert!(has("edit", "*", "allow"));
        assert!(has("external_directory", "*", "deny"));
        assert!(has("shell", "sokki get *", "allow"));
        assert!(!r.iter().any(|x| x.0 == "webfetch" || x.0 == "websearch"));
        // The external_directory deny comes after the allows.
        let ext = r.iter().position(|x| x.0 == "external_directory").unwrap();
        let read = r.iter().position(|x| x.0 == "read").unwrap();
        assert!(ext > read);
        let mut q = req(CliKind::OpenCode, None);
        q.agent = Some(a);
        let cfg = opencode_config(&q);
        let policies = cfg["policies"].as_array().unwrap();
        for p in ["mcp.use", "plugin.use", "skill.use", "websearch.use"] {
            assert!(
                policies
                    .iter()
                    .any(|x| x["action"] == p && x["effect"] == "deny"),
                "{p}"
            );
        }
        assert_eq!(cfg["websearch"], false);
        assert_eq!(cfg["agents"]["sokki"]["permissions"], cfg["permissions"]);
        // A kept session runs as `build`: Sokki's rules go on it too.
        let mut kept = req(CliKind::OpenCode, Some(ID));
        kept.agent = Some(a);
        let cfg = opencode_config(&kept);
        assert!(cfg["agents"].get("sokki").is_none());
        assert_eq!(cfg["agents"]["build"]["permissions"], cfg["permissions"]);
        assert!(has("external_directory", "*", "deny"));
    }

    #[test]
    fn antigravity_is_not_run_while_it_keeps_every_conversation() {
        if agy_allowed() {
            return; // SOKKI_TRY_AGY=1 in this shell
        }
        let e = run(&req(CliKind::Antigravity, None)).unwrap_err();
        let e = e.downcast_ref::<CliError>().unwrap();
        assert_eq!(e.failure, CliFailure::Failed);
        assert!(e.to_string().contains("keeps every conversation"), "{e}");
    }

    #[test]
    fn antigravity_reads_stdin_and_denies_every_tool_without_an_agent() {
        let a = argv(&req(CliKind::Antigravity, None));
        let c = {
            let scratch = Scratch::new().unwrap();
            let c = command(&req(CliKind::OpenCode, None), &scratch.0, None).unwrap();
            let pwd = c
                .get_envs()
                .find(|(k, _)| *k == "PWD")
                .and_then(|(_, v)| v.map(|v| v.to_os_string()));
            assert_eq!(
                pwd.as_deref(),
                Some(scratch.0.as_os_str()),
                "PWD is the run's folder"
            );
            c.get_current_dir().map(Path::to_path_buf)
        };
        assert!(c.is_some());
        for f in [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "--disable-slash-commands",
            "--sandbox",
        ] {
            assert!(a.contains(&f.to_string()), "{f}");
        }
        // The prompt never on the command line.
        assert!(!a.contains(&"P".to_string()));
        let settings: Value =
            serde_json::from_str(&a[a.iter().position(|x| x == "--settings").unwrap() + 1])
                .unwrap();
        let deny: Vec<&str> = settings["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        for d in [
            "read_file(/)",
            "write_file(/)",
            "command(regex:.*)",
            "read_url(*)",
            "mcp(*)",
        ] {
            assert!(deny.contains(&d), "{d}");
        }
        assert_eq!(settings["allowNonWorkspaceAccess"], false);
        let line: Value =
            serde_json::from_str(stdin_text(&req(CliKind::Antigravity, None)).trim()).unwrap();
        assert_eq!(line["event"], "user");
        assert!(line["message"]["content"].as_str().unwrap().ends_with("P"));
        // In agent mode the folder and Sokki's commands are allowed.
        let mut q = req(CliKind::Antigravity, None);
        q.agent = Some(Agent {
            dir: Path::new("/tmp/ws/"),
            commands: &["sokki get"],
            path_first: None,
            flags: None,
        });
        let s = agy_settings(&q);
        let allow: Vec<&str> = s["permissions"]["allow"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(
            allow,
            [
                "read_file(/tmp/ws)",
                "write_file(/tmp/ws)",
                "command(sokki get)"
            ]
        );
        assert!(!s["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "read_file(/)"));
    }

    #[test]
    fn antigravity_json_gives_the_answer_or_the_failure() {
        let ok = concat!(
            r#"{"type":"init","conversation_id":"c-123"}"#,
            "\n",
            r#"{"type":"result","conversation_id":"c-123","status":"SUCCESS","response":"OK","num_turns":1}"#
        );
        assert_eq!(parse_agy(ok, false).unwrap().0, "OK");
        assert_eq!(
            session_id(CliKind::Antigravity, ok, ID).as_deref(),
            Some("c-123")
        );
        // The plain json envelope, with a schema.
        let structured = r#"{"conversation_id":"c-9","status":"SUCCESS","response":"{\"a\":1}","structured_output":{"a":1}}"#;
        assert_eq!(parse_agy(structured, true).unwrap().0, r#"{"a":1}"#);
        let failed = r#"{"conversation_id":"c-9","status":"ERROR","error":"unknown model: x"}"#;
        assert_eq!(parse_agy(failed, false).unwrap_err(), "unknown model: x");
        // Signed out: a sign-in address in plain text, exit 0.
        let signed_out = "Authentication required. Please visit the URL to log in:\n  https://accounts.google.com/o/oauth2/auth?x\n";
        let e = parse_agy(signed_out, false).unwrap_err();
        assert_eq!(
            classify_for(CliKind::Antigravity, &e),
            CliFailure::LoggedOut
        );
        // The same words from another CLI's tool output are no sign-out.
        let tool = "curl: (22) The requested URL returned error: 401 authentication required";
        assert_ne!(classify_for(CliKind::Claude, tool), CliFailure::LoggedOut);
        assert!(CliKind::Antigravity.known_issue().is_some());
        assert!(CliKind::OpenCode.known_issue().is_none());
    }

    #[test]
    fn the_session_id_comes_from_each_clis_output() {
        let claude = r#"{"type":"result","subtype":"success","is_error":false,"result":"OK","session_id":"abc"}"#;
        assert_eq!(
            session_id(CliKind::Claude, claude, ID).as_deref(),
            Some("abc")
        );
        assert_eq!(session_id(CliKind::Claude, "", ID).as_deref(), Some(ID));
        let codex = "{\"type\":\"thread.started\",\"thread_id\":\"019b-thread\"}\n{\"type\":\"turn.completed\"}";
        assert_eq!(
            session_id(CliKind::Codex, codex, ID).as_deref(),
            Some("019b-thread")
        );
        assert_eq!(session_id(CliKind::Codex, "", ID), None);
        let oc = r#"{"type":"text","sessionID":"ses_xyz","part":{"text":"OK"}}"#;
        assert_eq!(
            session_id(CliKind::OpenCode, oc, ID).as_deref(),
            Some("ses_xyz")
        );
        // Through `answer`: kept only when asked.
        let bin = Path::new("/test/register/claude-session");
        let kept = answer(
            CliKind::Claude,
            bin,
            None,
            "",
            claude,
            "",
            "0",
            false,
            Some(ID),
            Duration::ZERO,
        )
        .unwrap();
        assert_eq!(kept.session.as_deref(), Some("abc"));
        let not = answer(
            CliKind::Claude,
            bin,
            None,
            "",
            claude,
            "",
            "0",
            false,
            None,
            Duration::ZERO,
        )
        .unwrap();
        assert_eq!(not.session, None);
    }

    #[test]
    fn each_agent_opens_its_session_its_own_way() {
        let bin = Path::new("/usr/local/bin/x");
        let dir = Path::new("/tmp/meeting");
        let cmd = |args: &[&str], terminal: bool| ResumeTarget::Command {
            program: bin.to_path_buf(),
            args: args.iter().map(|a| a.to_string()).collect(),
            cwd: dir.to_path_buf(),
            env: Vec::new(),
            terminal,
        };
        let all = |_: AgentApp| true;
        let none = |_: AgentApp| false;
        let t = |k, has: &dyn Fn(AgentApp) -> bool| resume_target_with(k, bin, ID, dir, None, has);
        assert_eq!(
            t(CliKind::Claude, &all),
            cmd(&["--resume", ID, "--desktop"], false)
        );
        assert_eq!(t(CliKind::Claude, &none), cmd(&["--resume", ID], true));
        assert_eq!(
            t(CliKind::Codex, &all),
            ResumeTarget::Url(format!("codex://threads/{ID}"))
        );
        assert_eq!(t(CliKind::Codex, &none), cmd(&["resume", ID], true));
        for has in [&all as &dyn Fn(AgentApp) -> bool, &none] {
            assert_eq!(
                t(CliKind::OpenCode, has),
                cmd(&["--session", "ses_0b9f2c3e6d1a4c8e9f7b2a5d4e3c1b0a"], true)
            );
            assert_eq!(
                t(CliKind::Antigravity, has),
                cmd(&["--conversation", ID], true)
            );
        }
        // Only the Claude app opens Claude, only the Codex app Codex.
        let claude_only = |a: AgentApp| a == AgentApp::Claude;
        assert_eq!(t(CliKind::Codex, &claude_only), cmd(&["resume", ID], true));
        // A run under a second Claude login resumes under it, in a terminal:
        // its session is filed in that login's folder.
        let b = Path::new("/Users/x/.claude-b");
        let ResumeTarget::Command { env, terminal, .. } =
            resume_target_with(CliKind::Claude, bin, ID, dir, Some(b), &all)
        else {
            panic!("a command");
        };
        assert!(terminal);
        assert_eq!(
            env,
            [(
                "CLAUDE_CONFIG_DIR".to_string(),
                "/Users/x/.claude-b".to_string()
            )]
        );
        // Only Claude has logins.
        assert_eq!(
            resume_target_with(CliKind::OpenCode, bin, ID, dir, Some(b), &all),
            cmd(&["--session", "ses_0b9f2c3e6d1a4c8e9f7b2a5d4e3c1b0a"], true)
        );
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
                "web_search=\"disabled\"",
                "-c",
                CODEX_NO_TMP[0],
                "-c",
                CODEX_NO_TMP[1],
            ]
        );
    }

    fn argv(req: &CliRequest) -> Vec<String> {
        let scratch = Scratch::new().unwrap();
        let c = command(req, &scratch.0, None).unwrap();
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
            session: None,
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
            web_search: false,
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
        for c in CODEX_NO_TMP {
            assert!(a.contains(&c.to_string()), "{c}");
        }
    }

    /// A Codex agent run's temp folder is its own and goes with it.
    #[test]
    fn a_codex_runs_temp_folder_goes_with_it() {
        let d = std::env::temp_dir().join(format!("sokki-agent-tmp-{}", std::process::id()));
        let (one, two) = (Scratch::new().unwrap(), Scratch::new().unwrap());
        let (a, b) = (agent_tmp(&d, &one.0), agent_tmp(&d, &two.0));
        assert_ne!(a, b);
        assert!(a.starts_with(d.join(".sokki-tmp")));
        for t in [&a, &b] {
            std::fs::create_dir_all(t).unwrap();
            std::fs::write(t.join("draft"), "x").unwrap();
        }
        drop(AgentTmp(Some(a.clone())));
        assert!(!a.exists() && b.exists());
        drop(AgentTmp(Some(b.clone())));
        assert!(!b.exists());
        // An older build's loose file goes before the next run.
        std::fs::write(d.join(".sokki-tmp/tmp.old"), "x").unwrap();
        tidy_agent_tmp(&d);
        assert!(!d.join(".sokki-tmp/tmp.old").exists());
        let _ = std::fs::remove_dir_all(d);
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
        // Codex: one login, so its limit is the CLI's.
        let bin = Path::new("/test/register/codex");
        let k = CliKind::Codex;
        assert_eq!(limited_until(k, bin), None);
        let now = now_secs();
        // The reset the CLI named.
        assert_eq!(note_limit(bin, None, Some(now + 3600)), now + 3600);
        assert_eq!(limited_until(k, bin), Some(now + 3600));
        // Another binary isn't held.
        assert_eq!(limited_until(k, Path::new("/test/register/other")), None);
        assert!(clear_limit(bin));
        assert_eq!(limited_until(k, bin), None);
        // No reset named: a rest of LIMIT_WAIT.
        let wait = LIMIT_WAIT.as_secs() as i64;
        assert!((note_limit(bin, None, None) - now - wait).abs() <= 2);
        // A reset in the past or absurdly far out is not believed.
        assert!(note_limit(bin, None, Some(now - 10)) <= now_secs() + 60);
        assert!((note_limit(bin, None, Some(now + 30 * 86_400)) - now - wait).abs() <= 2);
        // A rest that has run out holds nothing.
        for (b, _, u) in LIMITS.lock().unwrap().iter_mut() {
            if b == bin {
                *u = now - 1;
            }
        }
        assert_eq!(limited_until(k, bin), None);
    }

    #[test]
    fn each_login_rests_on_its_own_and_the_cli_only_when_all_do() {
        let bin = Path::new("/test/register/claude-two");
        let second = PathBuf::from("/test/register/.claude-second");
        set_claude_dirs(vec![second.clone()]);
        let k = CliKind::Claude;
        let now = now_secs();
        assert_eq!(writing_account(k, bin), Some(None));
        note_limit(bin, None, Some(now + 3600));
        // The default login rests; the second one writes.
        assert_eq!(limited_until(k, bin), None);
        assert_eq!(writing_account(k, bin), Some(Some(second.clone())));
        note_limit(bin, Some(&second), Some(now + 600));
        // Both rest: the CLI rests until the first of them resets.
        assert_eq!(writing_account(k, bin), None);
        assert_eq!(limited_until(k, bin), Some(now + 600));
        clear_account_limit(bin, Some(&second));
        assert_eq!(writing_account(k, bin), Some(Some(second)));
        assert!(clear_limit(bin));
        assert_eq!(writing_account(k, bin), Some(None));
        set_claude_dirs(Vec::new());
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
            session: None,
            kind: CliKind::OpenCode,
            binary: Path::new("/nonexistent/opencode"),
            model: "google/gemini-4-neon",
            system: "s",
            prompt: "p",
            schema: None,
            timeout: Duration::from_secs(5),
            background: false,
            agent: None,
            web_search: false,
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
    fn copilot_events_give_the_main_agents_answer_or_the_error() {
        // Lines as Copilot CLI 1.0.128 prints them (`--output-format json`).
        let ok = concat!(
            r#"{"type":"session.start","data":{"selectedModel":"auto"}}"#,
            "\n",
            r#"{"type":"assistant.message","agentId":"sub-1","data":{"content":"from a sub-agent","model":"x"}}"#,
            "\n",
            r#"{"type":"assistant.message","data":{"content":"```json\n{\"title\":\"T\"}\n```","model":"gpt-6-luna","toolRequests":[]}}"#,
            "\n",
            r#"{"type":"result","exitCode":0}"#,
        );
        assert_eq!(
            parse_copilot(ok, true).unwrap(),
            (r#"{"title":"T"}"#.to_string(), "gpt-6-luna".to_string())
        );
        let limit = r#"{"type":"session.error","data":{"errorType":"rate_limit","message":"You have exceeded your rate limit."}}"#;
        assert_eq!(
            classify(&parse_copilot(limit, false).unwrap_err()),
            CliFailure::Limit
        );
        // An error Copilot got past doesn't throw the answer away.
        let retried = format!("{limit}\n{ok}");
        assert_eq!(parse_copilot(&retried, true).unwrap().1, "gpt-6-luna");
        let quota =
            r#"{"type":"session.error","data":{"errorType":"quota","message":"Plan: 100% used"}}"#;
        assert_eq!(
            classify(&parse_copilot(quota, false).unwrap_err()),
            CliFailure::Limit
        );
        let auth = r#"{"type":"session.error","data":{"errorType":"authentication","errorCode":"no_account","message":"No account"}}"#;
        assert_eq!(
            classify(&parse_copilot(auth, false).unwrap_err()),
            CliFailure::LoggedOut
        );
        // Signed out: only the closing line on stdout, the reason on stderr.
        assert_eq!(
            parse_copilot(r#"{"type":"result","exitCode":1}"#, false).unwrap_err(),
            ""
        );
        assert_eq!(
            classify("Error: No authentication information found."),
            CliFailure::LoggedOut
        );
        // A GitHub account without a Copilot plan (seen 16 Dec 2026).
        assert_eq!(
            classify("Error: Access denied by policy settings (Request ID: X)"),
            CliFailure::LoggedOut
        );
    }

    #[test]
    fn copilots_folder_gets_the_sign_in_and_nothing_else() {
        let config = r#"// User settings belong in settings.json.
// This file is managed automatically.
{
  "firstLaunchAt": "2026-12-16T18:58:09.505Z",
  "authTokens": {"https://github.com:someone": {"token": "gho_secret"}},
  "loggedInUsers": [{"host": "https://github.com", "login": "someone"}],
  "lastLoggedInUser": {"host": "https://github.com", "login": "someone"},
  "trustedFolders": ["/x"]
}"#;
        let (who, token) = copilot_login(config).unwrap();
        assert_eq!(who["lastLoggedInUser"]["login"], "someone");
        assert_eq!(who["loggedInUsers"][0]["login"], "someone");
        let text = who.to_string();
        assert!(!text.contains("gho_") && !text.contains("trustedFolders"));
        // A login kept in plain text comes along for the child's
        // environment, never for the folder ("Not authenticated" without
        // it, 16 Dec 2026). As Copilot 1.0.128 writes it: `{"token": …}`.
        assert_eq!(token.as_deref(), Some("gho_secret"));
        // The older spelling, a bare token.
        let old = r#"{"last_logged_in_user": {"host": "h", "login": "l"}, "copilot_tokens": {"h:l": "t"}, "trusted_folders": []}"#;
        let (who, token) = copilot_login(old).unwrap();
        assert_eq!(who["last_logged_in_user"]["login"], "l");
        assert!(who.get("copilot_tokens").is_none() && who.get("trusted_folders").is_none());
        assert_eq!(token.as_deref(), Some("t"));
        // Keychain login: no token in the file.
        let keychain = r#"{"lastLoggedInUser": {"host": "h", "login": "l"}}"#;
        assert_eq!(copilot_login(keychain).unwrap().1, None);
        assert!(copilot_login(r#"{"firstLaunchAt": "x"}"#).is_none());
    }

    #[test]
    fn copilot_runs_without_tools_and_has_no_agent_mode() {
        let scratch = Scratch::new().unwrap();
        let schema = serde_json::json!({"type": "object"});
        let req = CliRequest {
            kind: CliKind::Copilot,
            binary: Path::new("/usr/local/bin/copilot"),
            model: "",
            system: "Sys",
            prompt: "Transcript",
            schema: Some(&schema),
            timeout: Duration::from_secs(5),
            background: false,
            agent: None,
            session: None,
            web_search: false,
        };
        let cmd = command(&req, &scratch.0, None).unwrap();
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        for want in [
            "--available-tools=",
            "--no-custom-instructions",
            "--disable-builtin-mcps",
            "--no-ask-user",
            "json",
        ] {
            assert!(args.iter().any(|a| a == want), "{want} in {args:?}");
        }
        // Nothing of the request on the command line; all of it on stdin.
        assert!(!args.iter().any(|a| a.contains("Transcript") || a == "-p"));
        let home = cmd
            .get_envs()
            .find(|(k, _)| *k == "COPILOT_HOME")
            .and_then(|(_, v)| v)
            .unwrap();
        assert!(Path::new(home).starts_with(&scratch.0));
        let input = stdin_text(&req);
        assert!(input.starts_with("Sys") && input.ends_with("Transcript"));
        assert!(input.contains("JSON schema"));
        let dir = PathBuf::from("/tmp");
        let agent = CliRequest {
            agent: Some(Agent {
                dir: &dir,
                commands: &[],
                path_first: None,
                flags: None,
            }),
            ..req
        };
        assert!(command(&agent, &scratch.0, None).is_err());
    }

    #[test]
    #[cfg(not(windows))]
    fn the_childs_path_finds_node_next_to_the_cli() {
        let p = child_path(Path::new("/opt/homebrew/bin/codex"));
        assert!(p.split(':').any(|d| d == "/usr/bin"));
        assert!(!p.contains("::"));
    }
}
