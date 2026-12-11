//! Putting `sokki mcp` into the AI programs' own settings, so nobody copies
//! JSON around: one call per program adds the entry `sokki`, another takes it
//! out. The program's settings are the truth for whether it is connected;
//! Sokki keeps no switch of its own.
//!
//! These files are the person's, and hold more than ours (Claude Code keeps
//! its whole state in `.claude.json`). So: only the one entry is added,
//! changed or removed; JSON keeps its key order and TOML its comments; a file
//! that can't be read as what it is stays untouched; a write replaces the
//! file in one step with its permissions, through a symlink if it is one; and
//! an entry named `sokki` that isn't ours is never overwritten.
//!
//! Where each program looks:
//! - Claude Desktop: `claude_desktop_config.json`, key `mcpServers`
//!   (modelcontextprotocol.io/docs/develop/connect-local-servers). Windows:
//!   `%APPDATA%\Claude`; the MSIX install (Store, WinGet, claude.ai's
//!   installer) reads its own copy under
//!   `%LOCALAPPDATA%\Packages\Claude_*\LocalCache\Roaming\Claude`
//!   (anthropics/claude-code#26073, #25579), so both get the entry.
//! - Claude Code, all projects: `~/.claude.json`, or `.claude.json` in
//!   `CLAUDE_CONFIG_DIR` (code.claude.com/docs/en/mcp). A person with a
//!   second account has a second file (the docs' example is
//!   `CLAUDE_CONFIG_DIR=~/.claude-work`, code.claude.com/docs/en/env-vars);
//!   every one found in `~/.claude` and `~/.claude-*` gets the entry too, so
//!   "Claude Code" means each of them.
//! - Codex (CLI, IDE and ChatGPT's desktop app): `config.toml` in
//!   `~/.codex` or `CODEX_HOME`, table `mcp_servers`
//!   (developers.openai.com/codex/mcp)
//! - Cursor, all projects: `~/.cursor/mcp.json` (cursor.com/docs/mcp)

use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The entry's name in every program.
const NAME: &str = "sokki";
/// What the entry runs the command with.
const ARG: &str = "mcp";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Client {
    ClaudeDesktop,
    ClaudeCode,
    Codex,
    Cursor,
}

pub const ALL: [Client; 4] = [
    Client::ClaudeDesktop,
    Client::ClaudeCode,
    Client::Codex,
    Client::Cursor,
];

impl Client {
    pub fn id(self) -> &'static str {
        match self {
            Client::ClaudeDesktop => "claude-desktop",
            Client::ClaudeCode => "claude-code",
            Client::Codex => "codex",
            Client::Cursor => "cursor",
        }
    }

    pub fn parse(s: &str) -> Result<Client> {
        ALL.into_iter()
            .find(|c| c.id() == s)
            .ok_or_else(|| anyhow!("unknown program {s:?}: {}", ALL.map(Client::id).join(", ")))
    }

    pub fn name(self) -> &'static str {
        match self {
            Client::ClaudeDesktop => "Claude Desktop",
            Client::ClaudeCode => "Claude Code",
            Client::Codex => "Codex",
            Client::Cursor => "Cursor",
        }
    }

    /// Who gets what the program reads from Sokki, as the program is set up
    /// out of the box.
    pub fn goes_to(self) -> &'static str {
        match self {
            Client::ClaudeDesktop | Client::ClaudeCode => "Anthropic",
            Client::Codex => "OpenAI",
            Client::Cursor => "Cursor and its AI providers",
        }
    }

    /// What makes the program see a change.
    pub fn then(self) -> &'static str {
        match self {
            Client::ClaudeDesktop => "Quit Claude and open it again.",
            Client::ClaudeCode => "New Claude Code sessions have it; running ones don't.",
            Client::Codex => "New Codex sessions have it; running ones don't.",
            Client::Cursor => "Restart Cursor.",
        }
    }

    /// The same, after taking the entry out.
    pub fn then_off(self) -> &'static str {
        match self {
            Client::ClaudeCode | Client::Codex => "Running sessions keep it until they end.",
            Client::ClaudeDesktop | Client::Cursor => self.then(),
        }
    }
}

/// Where this person's programs keep their settings.
#[derive(Debug, Clone)]
pub struct Homes {
    pub home: PathBuf,
    pub claude_config_dir: Option<PathBuf>,
    pub codex_home: Option<PathBuf>,
    /// Folders that hold installed apps; none in tests.
    pub app_dirs: Vec<PathBuf>,
    /// Windows' `%APPDATA%` and `%LOCALAPPDATA%`; in tests (and unset)
    /// the folders under the home.
    pub appdata: Option<PathBuf>,
    pub local_appdata: Option<PathBuf>,
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

impl Homes {
    /// From the environment. `SOKKI_MCP_HOME` (tests) is a made-up home
    /// folder and the only place looked at: no variable of the person's
    /// points anywhere else then.
    pub fn from_env() -> Result<Homes> {
        if let Some(home) = env_dir("SOKKI_MCP_HOME") {
            return Ok(Homes::only(home));
        }
        // Windows has no HOME: USERPROFILE.
        let home = env_dir("HOME")
            .or_else(|| env_dir("USERPROFILE").filter(|_| cfg!(windows)))
            .context("HOME is not set")?;
        let app_dirs = if cfg!(target_os = "macos") {
            vec![PathBuf::from("/Applications"), home.join("Applications")]
        } else {
            Vec::new()
        };
        Ok(Homes {
            claude_config_dir: env_dir("CLAUDE_CONFIG_DIR"),
            codex_home: env_dir("CODEX_HOME"),
            app_dirs,
            appdata: env_dir("APPDATA").filter(|_| cfg!(windows)),
            local_appdata: env_dir("LOCALAPPDATA").filter(|_| cfg!(windows)),
            home,
        })
    }

    pub fn only(home: PathBuf) -> Homes {
        Homes {
            home,
            claude_config_dir: None,
            codex_home: None,
            app_dirs: Vec::new(),
            appdata: None,
            local_appdata: None,
        }
    }

    fn roaming(&self) -> PathBuf {
        self.appdata
            .clone()
            .unwrap_or_else(|| self.home.join("AppData").join("Roaming"))
    }

    fn local(&self) -> PathBuf {
        self.local_appdata
            .clone()
            .unwrap_or_else(|| self.home.join("AppData").join("Local"))
    }

    fn claude_desktop_dir(&self) -> PathBuf {
        if cfg!(target_os = "macos") {
            self.home.join("Library/Application Support/Claude")
        } else if cfg!(windows) {
            self.roaming().join("Claude")
        } else {
            self.home.join(".config/Claude")
        }
    }

    /// Windows: the MSIX Claude app's packages (`Claude_<publisher id>`).
    fn claude_packages(&self) -> Vec<PathBuf> {
        if !cfg!(windows) {
            return Vec::new();
        }
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(self.local().join("Packages"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("Claude_"))
            .map(|e| e.path())
            .collect();
        dirs.sort();
        dirs
    }

    fn codex_dir(&self) -> PathBuf {
        self.codex_home
            .clone()
            .unwrap_or_else(|| self.home.join(".codex"))
    }

    pub fn config_file(&self, client: Client) -> PathBuf {
        match client {
            Client::ClaudeDesktop => self.claude_desktop_dir().join("claude_desktop_config.json"),
            Client::ClaudeCode => self
                .claude_config_dir
                .as_ref()
                .unwrap_or(&self.home)
                .join(".claude.json"),
            Client::Codex => self.codex_dir().join("config.toml"),
            Client::Cursor => self.home.join(".cursor/mcp.json"),
        }
    }

    /// Every settings file of the program: [`Self::config_file`] first, and
    /// for Claude Code the files of other accounts that are there.
    pub fn config_files(&self, client: Client) -> Vec<PathBuf> {
        let mut files = vec![self.config_file(client)];
        if client == Client::ClaudeDesktop {
            // The MSIX app's own copy, which is the one it reads.
            for package in self.claude_packages() {
                files.push(
                    package
                        .join("LocalCache")
                        .join("Roaming")
                        .join("Claude")
                        .join("claude_desktop_config.json"),
                );
            }
        }
        if client != Client::ClaudeCode {
            return files;
        }
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&self.home)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| {
                let name = e.file_name();
                let name = name.to_string_lossy();
                name == ".claude" || name.starts_with(".claude-")
            })
            .map(|e| e.path())
            .collect();
        dirs.sort();
        for dir in std::iter::once(self.home.clone()).chain(dirs) {
            let file = dir.join(".claude.json");
            // The same file twice, by another name or through a link, once.
            let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            if file.is_file() && files.iter().all(|f| real(f) != real(&file)) {
                files.push(file);
            }
        }
        files
    }

    fn has_app(&self, name: &str) -> bool {
        self.app_dirs.iter().any(|d| d.join(name).is_dir())
    }

    /// Whether the program is on this computer, judged by what it leaves
    /// behind.
    pub fn installed(&self, client: Client) -> bool {
        let file = self.config_files(client).iter().any(|f| f.is_file());
        file || match client {
            Client::ClaudeDesktop => {
                self.claude_desktop_dir().is_dir()
                    || self.has_app("Claude.app")
                    || !self.claude_packages().is_empty()
                    // Windows' older installer (Squirrel).
                    || (cfg!(windows) && self.local().join("AnthropicClaude").is_dir())
            }
            Client::ClaudeCode => {
                self.home.join(".claude").is_dir()
                    || self.claude_config_dir.as_ref().is_some_and(|d| d.is_dir())
            }
            Client::Codex => self.codex_dir().is_dir(),
            Client::Cursor => self.home.join(".cursor").is_dir() || self.has_app("Cursor.app"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Off,
    /// The program has the entry, for this `sokki`.
    Connected,
    /// Our entry, but for another `sokki` (moved, or an old build) or
    /// switched off in the program: connecting again repairs it.
    Outdated,
    /// Something else is called `sokki` there; Sokki leaves it alone.
    Taken,
    /// The file can't be read; Sokki leaves it alone.
    Unreadable,
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub id: &'static str,
    pub name: &'static str,
    pub installed: bool,
    pub state: State,
    pub config: String,
    /// One per settings file: more than one with several accounts.
    pub files: Vec<FileState>,
    pub goes_to: &'static str,
    pub then: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileState {
    pub config: String,
    pub state: State,
}

/// One state for all of a program's files: a file Sokki has to leave alone
/// counts first, and files that differ need connecting again.
fn overall(files: &[FileState]) -> State {
    let any = |s: State| files.iter().any(|f| f.state == s);
    if any(State::Unreadable) {
        State::Unreadable
    } else if any(State::Taken) {
        State::Taken
    } else if files.windows(2).any(|w| w[0].state != w[1].state) {
        State::Outdated
    } else {
        files.first().map_or(State::Off, |f| f.state)
    }
}

/// The entry as found in a program's file.
struct Entry {
    command: Option<String>,
    args: Vec<String>,
    disabled: bool,
}

impl Entry {
    /// One Sokki wrote: some `sokki` binary run as `sokki mcp`.
    fn ours(&self) -> bool {
        self.command
            .as_deref()
            .and_then(|c| Path::new(c).file_name())
            .is_some_and(|f| f == "sokki" || f == "sokki.exe")
            && self.args == [ARG]
    }

    fn state(&self, command: &str) -> State {
        if !self.ours() {
            State::Taken
        } else if self.command.as_deref() != Some(command) || self.disabled {
            State::Outdated
        } else {
            State::Connected
        }
    }
}

fn read(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("can't read {}", path.display())),
    }
}

// --- JSON: Claude Desktop, Claude Code, Cursor ---------------------------

fn json_root(text: Option<&str>) -> Result<Map<String, Value>> {
    let text = text.unwrap_or("").trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(text).context("it isn't valid JSON")? {
        Value::Object(m) => {
            if m.get("mcpServers")
                .is_some_and(|s| !s.is_object() && !s.is_null())
            {
                bail!("its mcpServers isn't an object");
            }
            Ok(m)
        }
        _ => bail!("it isn't a JSON object"),
    }
}

fn json_entry(root: &Map<String, Value>) -> Option<Entry> {
    let e = root.get("mcpServers")?.get(NAME)?;
    Some(Entry {
        command: e["command"].as_str().map(str::to_string),
        args: e["args"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|a| a.as_str().unwrap_or("").to_string())
            .collect(),
        disabled: e["disabled"] == true,
    })
}

/// The file's new text with the entry added or removed; `None`: no change.
fn json_edit(client: Client, text: Option<&str>, command: Option<&str>) -> Result<Option<String>> {
    let mut root = json_root(text)?;
    let found = json_entry(&root);
    if found.as_ref().is_some_and(|e| !e.ours()) {
        match command {
            Some(_) => bail!("there is already another MCP server called {NAME:?} in it"),
            None => return Ok(None),
        }
    }
    let before = Value::Object(root.clone());
    match command {
        Some(command) => {
            let servers = root.entry("mcpServers").or_insert_with(|| json!({}));
            if servers.is_null() {
                *servers = json!({});
            }
            let servers = servers
                .as_object_mut()
                .context("its mcpServers isn't an object")?;
            // What the person added to the entry (env, timeouts) stays.
            let mut entry = servers
                .get(NAME)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            if client != Client::ClaudeDesktop {
                entry.insert("type".into(), json!("stdio"));
            }
            entry.insert("command".into(), json!(command));
            entry.insert("args".into(), json!([ARG]));
            entry.remove("disabled");
            servers.insert(NAME.into(), Value::Object(entry));
        }
        None => {
            if found.is_none() {
                return Ok(None);
            }
            if let Some(servers) = root.get_mut("mcpServers").and_then(Value::as_object_mut) {
                servers.shift_remove(NAME);
            }
        }
    }
    let after = Value::Object(root);
    if after == before {
        return Ok(None);
    }
    let mut out = serde_json::to_string_pretty(&after)?;
    if text.is_none_or(|t| t.ends_with('\n')) {
        out.push('\n');
    }
    Ok(Some(out))
}

// --- TOML: Codex ----------------------------------------------------------

fn toml_doc(text: Option<&str>) -> Result<toml_edit::DocumentMut> {
    let doc: toml_edit::DocumentMut = text.unwrap_or("").parse().context("it isn't valid TOML")?;
    if doc.get("mcp_servers").is_some_and(|s| !s.is_table_like()) {
        bail!("its mcp_servers isn't a table");
    }
    Ok(doc)
}

fn toml_entry(doc: &toml_edit::DocumentMut) -> Option<Entry> {
    let e = doc.get("mcp_servers")?.as_table_like()?.get(NAME)?;
    let e = e.as_table_like();
    let get = |k: &str| e.and_then(|e| e.get(k));
    Some(Entry {
        command: get("command").and_then(|c| c.as_str()).map(str::to_string),
        args: get("args")
            .and_then(|a| a.as_array())
            .into_iter()
            .flatten()
            .map(|a| a.as_str().unwrap_or("").to_string())
            .collect(),
        disabled: get("enabled").and_then(|v| v.as_bool()) == Some(false),
    })
}

fn toml_edit_file(text: Option<&str>, command: Option<&str>) -> Result<Option<String>> {
    use toml_edit::{value, Array, Item, Table};
    let mut doc = toml_doc(text)?;
    let found = toml_entry(&doc);
    if found.as_ref().is_some_and(|e| !e.ours()) {
        match command {
            Some(_) => bail!("there is already another MCP server called {NAME:?} in it"),
            None => return Ok(None),
        }
    }
    match command {
        Some(command) => {
            if found
                .as_ref()
                .is_some_and(|e| e.command.as_deref() == Some(command) && !e.disabled)
            {
                return Ok(None);
            }
            if doc.get("mcp_servers").is_none() {
                let mut t = Table::new();
                // Only `[mcp_servers.sokki]` appears, no empty parent.
                t.set_implicit(true);
                doc.insert("mcp_servers", Item::Table(t));
            }
            let inline = doc["mcp_servers"].is_inline_table();
            let servers = doc["mcp_servers"]
                .as_table_like_mut()
                .context("its mcp_servers isn't a table")?;
            if !servers.contains_key(NAME) {
                let new = if inline {
                    value(toml_edit::InlineTable::new())
                } else {
                    Item::Table(Table::new())
                };
                servers.insert(NAME, new);
            }
            let entry = servers
                .get_mut(NAME)
                .and_then(Item::as_table_like_mut)
                .context("its mcp_servers.sokki isn't a table")?;
            let mut args = Array::new();
            args.push(ARG);
            entry.insert("command", value(command));
            entry.insert("args", value(args));
            entry.remove("enabled");
        }
        None => {
            if found.is_none() {
                return Ok(None);
            }
            if let Some(servers) = doc["mcp_servers"].as_table_like_mut() {
                servers.remove(NAME);
            }
        }
    }
    Ok(Some(doc.to_string()))
}

// --- Both ------------------------------------------------------------------

fn entry_of(client: Client, text: Option<&str>) -> Result<Option<Entry>> {
    Ok(match client {
        Client::Codex => toml_entry(&toml_doc(text)?),
        _ => json_entry(&json_root(text)?),
    })
}

fn edit(client: Client, text: Option<&str>, command: Option<&str>) -> Result<Option<String>> {
    match client {
        Client::Codex => toml_edit_file(text, command),
        _ => json_edit(client, text, command),
    }
}

pub fn status(homes: &Homes, client: Client, command: &str) -> Status {
    let mut problems = Vec::new();
    let files: Vec<FileState> = homes
        .config_files(client)
        .into_iter()
        .map(|path| {
            let found = read(&path).and_then(|t| entry_of(client, t.as_deref()));
            let state = match found {
                Ok(None) => State::Off,
                Ok(Some(e)) => e.state(command),
                Err(e) => {
                    problems.push(format!("{}: {e:#}", path.display()));
                    State::Unreadable
                }
            };
            FileState {
                config: path.to_string_lossy().into_owned(),
                state,
            }
        })
        .collect();
    Status {
        id: client.id(),
        name: client.name(),
        installed: homes.installed(client),
        state: overall(&files),
        config: homes.config_file(client).to_string_lossy().into_owned(),
        files,
        goes_to: client.goes_to(),
        then: client.then(),
        problem: (!problems.is_empty()).then(|| problems.join("; ")),
    }
}

/// Replaces `path` in one step. `seen` is what it held when read: if the
/// program wrote it meanwhile, nothing is written and the caller reads again.
fn replace(path: &Path, seen: Option<&str>, new: &str) -> Result<bool> {
    #[cfg(unix)]
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    // Through a symlink (settings kept in a dotfiles folder), not over it.
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = target.parent().context("no folder")?;
    std::fs::create_dir_all(dir).with_context(|| format!("can't create {}", dir.display()))?;
    // A new file may later hold keys of other servers: for this user only.
    // (Windows: the user's own folders are private by their rights.)
    #[cfg(unix)]
    let mode = std::fs::metadata(&target)
        .map(|m| m.permissions().mode() & 0o7777)
        .unwrap_or(0o600);
    let name = target
        .file_name()
        .context("no file name")?
        .to_string_lossy();
    let tmp = dir.join(format!(".{name}.sokki-{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let written = (|| -> Result<bool> {
        let mut open = std::fs::OpenOptions::new();
        open.write(true).create_new(true);
        #[cfg(unix)]
        open.mode(0o600);
        let mut f = open.open(&tmp)?;
        f.write_all(new.as_bytes())?;
        #[cfg(unix)]
        f.set_permissions(std::fs::Permissions::from_mode(mode))?;
        f.sync_all()?;
        if read(path)?.as_deref() != seen {
            return Ok(false);
        }
        std::fs::rename(&tmp, &target)?;
        Ok(true)
    })();
    let _ = std::fs::remove_file(&tmp);
    written.with_context(|| format!("can't write {}", target.display()))
}

/// Changes every settings file of the program. One that can't be changed
/// doesn't keep the others from being changed; it is reported afterwards.
fn change(homes: &Homes, client: Client, command: Option<&str>) -> Result<bool> {
    let mut changed = false;
    let mut failed = Vec::new();
    for path in homes.config_files(client) {
        match change_file(&path, client, command) {
            Ok(c) => changed |= c,
            Err(e) => failed.push(format!("{e:#}")),
        }
    }
    if !failed.is_empty() {
        bail!("{}", failed.join("; "));
    }
    Ok(changed)
}

fn change_file(path: &Path, client: Client, command: Option<&str>) -> Result<bool> {
    for _ in 0..5 {
        let text = read(path)?;
        let new = edit(client, text.as_deref(), command)
            .with_context(|| format!("left {} as it is", path.display()))?;
        let Some(new) = new else { return Ok(false) };
        if replace(path, text.as_deref(), &new)? {
            return Ok(true);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    bail!(
        "{} keeps changing; try again with {} closed",
        path.display(),
        client.name()
    )
}

/// Adds (or repairs) the entry. True when the file changed.
pub fn connect(homes: &Homes, client: Client, command: &str) -> Result<bool> {
    if !homes.installed(client) {
        bail!(
            "{} isn't set up on this computer (no {})",
            client.name(),
            homes.config_file(client).display()
        );
    }
    change(homes, client, Some(command))
}

/// Takes our entry out. True when the file changed.
pub fn disconnect(homes: &Homes, client: Client) -> Result<bool> {
    change(homes, client, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    const CMD: &str = "/Applications/Sokki.app/Contents/Resources/resources/bin/sokki";

    fn homes(name: &str) -> Homes {
        let d =
            std::env::temp_dir().join(format!("sokki-mcp-clients-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Homes::only(d)
    }

    fn put(h: &Homes, c: Client, text: &str) -> PathBuf {
        let p = h.config_file(c);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        p
    }

    fn text(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    #[test]
    fn nothing_is_created_for_a_program_that_is_not_there() {
        let h = homes("absent");
        for c in ALL {
            assert!(!h.installed(c));
            assert_eq!(status(&h, c, CMD).state, State::Off);
            assert!(connect(&h, c, CMD).is_err());
            assert!(!disconnect(&h, c).unwrap());
            assert!(!h.config_file(c).exists());
        }
        let _ = std::fs::remove_dir_all(&h.home);
    }

    #[test]
    fn claude_code_means_every_account() {
        let mut h = homes("accounts");
        let other = h.home.join(".claude-work");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::create_dir_all(h.home.join(".claude-empty")).unwrap();
        let main = put(&h, Client::ClaudeCode, "{\"mine\": 1}\n");
        let second = other.join(".claude.json");
        std::fs::write(&second, "{\"theirs\": 2}\n").unwrap();
        // From the app (no variable) and from a terminal of either account.
        for dir in [None, Some(other.clone())] {
            h.claude_config_dir = dir;
            assert!(connect(&h, Client::ClaudeCode, CMD).unwrap());
            for p in [&main, &second] {
                assert!(text(p).contains("\"sokki\""), "{}", p.display());
            }
            let s = status(&h, Client::ClaudeCode, CMD);
            assert_eq!((s.state, s.files.len()), (State::Connected, 2));
            assert!(disconnect(&h, Client::ClaudeCode).unwrap());
            for (p, key) in [(&main, "mine"), (&second, "theirs")] {
                let v: Value = serde_json::from_str(&text(p)).unwrap();
                assert!(v["mcpServers"].get("sokki").is_none());
                assert!(v[key].is_number(), "the rest stays");
            }
        }
        assert!(!h.home.join(".claude-empty/.claude.json").exists());
        // One account missing: connecting again repairs it.
        h.claude_config_dir = None;
        connect(&h, Client::ClaudeCode, CMD).unwrap();
        std::fs::write(&second, "{}").unwrap();
        assert_eq!(status(&h, Client::ClaudeCode, CMD).state, State::Outdated);
        // A broken file stays as it is and doesn't hold back the other.
        std::fs::write(&main, "{}").unwrap();
        std::fs::write(&second, "not json").unwrap();
        assert!(connect(&h, Client::ClaudeCode, CMD).is_err());
        assert!(text(&main).contains("\"sokki\""));
        assert_eq!(text(&second), "not json");
        let s = status(&h, Client::ClaudeCode, CMD);
        assert_eq!(s.state, State::Unreadable);
        assert!(s.problem.unwrap().contains(".claude-work"));
        let _ = std::fs::remove_dir_all(&h.home);
    }

    #[test]
    fn connect_then_disconnect_keeps_the_rest() {
        let h = homes("keep");
        let before = "{\n  \"zeta\": 1,\n  \"cost\": 0.30000000000000004,\n  \"mcpServers\": {\n    \"other\": {\n      \"command\": \"npx\",\n      \"env\": {\n        \"TOKEN\": \"made-up\"\n      }\n    }\n  },\n  \"alpha\": \"ü 😀\"\n}\n";
        for c in [Client::ClaudeDesktop, Client::ClaudeCode, Client::Cursor] {
            let p = put(&h, c, before);
            #[cfg(unix)]
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o640)).unwrap();
            assert!(connect(&h, c, CMD).unwrap());
            let v: Value = serde_json::from_str(&text(&p)).unwrap();
            assert_eq!(v["mcpServers"]["sokki"]["command"], CMD);
            assert_eq!(v["mcpServers"]["sokki"]["args"], json!(["mcp"]));
            assert_eq!(v["mcpServers"]["other"]["env"]["TOKEN"], "made-up");
            assert_eq!(
                v["mcpServers"]["sokki"].get("type").is_some(),
                c != Client::ClaudeDesktop
            );
            #[cfg(unix)]
            assert_eq!(
                std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
                0o640
            );
            assert_eq!(status(&h, c, CMD).state, State::Connected);
            assert!(!connect(&h, c, CMD).unwrap(), "twice changes nothing");
            assert!(disconnect(&h, c).unwrap());
            // Order, numbers and text as they were.
            assert_eq!(text(&p), before, "{}", c.id());
        }
        let _ = std::fs::remove_dir_all(&h.home);
    }

    #[test]
    fn codex_keeps_comments_and_other_tables() {
        let h = homes("codex");
        let before = "# my settings\nmodel = \"made-up\" # keep\n\n[mcp_servers.other]\ncommand = \"npx\"\n\n[projects.\"/tmp/x\"]\ntrust_level = \"trusted\"\n";
        let p = put(&h, Client::Codex, before);
        assert!(connect(&h, Client::Codex, CMD).unwrap());
        let t = text(&p);
        assert!(t.contains("# my settings") && t.contains("# keep"), "{t}");
        assert!(
            t.contains(&format!(
                "[mcp_servers.sokki]\ncommand = \"{CMD}\"\nargs = [\"mcp\"]"
            )),
            "{t}"
        );
        assert_eq!(status(&h, Client::Codex, CMD).state, State::Connected);
        assert!(!connect(&h, Client::Codex, CMD).unwrap());
        assert!(disconnect(&h, Client::Codex).unwrap());
        assert_eq!(text(&p), before);
        let _ = std::fs::remove_dir_all(&h.home);
    }

    #[test]
    fn a_new_file_is_private_and_holds_only_ours() {
        let h = homes("new");
        std::fs::create_dir_all(h.home.join(".cursor")).unwrap();
        std::fs::create_dir_all(h.home.join(".codex")).unwrap();
        for c in [Client::Cursor, Client::Codex] {
            assert!(connect(&h, c, CMD).unwrap());
            let p = h.config_file(c);
            #[cfg(unix)]
            assert_eq!(
                std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
                0o600
            );
            assert!(p.is_file());
        }
        assert_eq!(
            text(&h.config_file(Client::Codex)),
            format!("[mcp_servers.sokki]\ncommand = \"{CMD}\"\nargs = [\"mcp\"]\n")
        );
        let _ = std::fs::remove_dir_all(&h.home);
    }

    #[test]
    fn another_sokki_is_repaired_and_a_strangers_entry_left_alone() {
        let h = homes("stale");
        let old = r#"{"mcpServers":{"sokki":{"command":"/old/place/sokki","args":["mcp"],"env":{"A":"b"}}}}"#;
        let p = put(&h, Client::Cursor, old);
        assert_eq!(status(&h, Client::Cursor, CMD).state, State::Outdated);
        assert!(connect(&h, Client::Cursor, CMD).unwrap());
        let v: Value = serde_json::from_str(&text(&p)).unwrap();
        assert_eq!(v["mcpServers"]["sokki"]["command"], CMD);
        assert_eq!(v["mcpServers"]["sokki"]["env"]["A"], "b");

        let theirs = r#"{"mcpServers":{"sokki":{"command":"npx","args":["someone-elses"]}}}"#;
        let p = put(&h, Client::Cursor, theirs);
        assert_eq!(status(&h, Client::Cursor, CMD).state, State::Taken);
        assert!(connect(&h, Client::Cursor, CMD).is_err());
        assert!(!disconnect(&h, Client::Cursor).unwrap());
        assert_eq!(text(&p), theirs);

        let p = put(
            &h,
            Client::Codex,
            "[mcp_servers.sokki]\ncommand = \"/x/sokki\"\nargs = [\"mcp\"]\nenabled = false\n",
        );
        assert_eq!(status(&h, Client::Codex, "/x/sokki").state, State::Outdated);
        assert!(connect(&h, Client::Codex, "/x/sokki").unwrap());
        assert!(!text(&p).contains("enabled"));
        let _ = std::fs::remove_dir_all(&h.home);
    }

    #[test]
    fn a_broken_file_is_never_overwritten() {
        let h = homes("broken");
        for (c, broken) in [
            (Client::ClaudeDesktop, "{ \"mcpServers\": {"),
            (Client::ClaudeCode, "[1, 2]"),
            (Client::Cursor, "{\"mcpServers\": 3}"),
            (Client::Codex, "model = \n"),
        ] {
            let p = put(&h, c, broken);
            assert_eq!(status(&h, c, CMD).state, State::Unreadable, "{}", c.id());
            assert!(connect(&h, c, CMD).is_err());
            assert!(disconnect(&h, c).is_err());
            assert_eq!(text(&p), broken);
        }
        let _ = std::fs::remove_dir_all(&h.home);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_file_stays_a_link() {
        let h = homes("link");
        let real = h.home.join("dotfiles/mcp.json");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, "{}").unwrap();
        let p = h.config_file(Client::Cursor);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&real, &p).unwrap();
        assert!(connect(&h, Client::Cursor, CMD).unwrap());
        assert!(std::fs::symlink_metadata(&p)
            .unwrap()
            .file_type()
            .is_symlink());
        assert!(text(&real).contains("sokki"));
        let _ = std::fs::remove_dir_all(&h.home);
    }

    /// Windows: the MSIX Claude app reads its own copy; both get the entry,
    /// and the copy counts as the program being there.
    #[cfg(windows)]
    #[test]
    fn claude_desktop_msix_copy_gets_the_entry_too() {
        let h = homes("msix");
        let package = h.home.join("AppData/Local/Packages/Claude_madeup123");
        std::fs::create_dir_all(&package).unwrap();
        assert!(h.installed(Client::ClaudeDesktop));
        let files = h.config_files(Client::ClaudeDesktop);
        assert_eq!(files.len(), 2, "{files:?}");
        assert!(files[0].ends_with("AppData/Roaming/Claude/claude_desktop_config.json"));
        assert!(files[1].starts_with(&package));
        let cmd = r"C:\Users\x\AppData\Local\Sokki\resources\bin\sokki.exe";
        assert!(connect(&h, Client::ClaudeDesktop, cmd).unwrap());
        for f in &files {
            let v: Value = serde_json::from_str(&text(f)).unwrap();
            assert_eq!(v["mcpServers"]["sokki"]["command"], cmd);
        }
        assert_eq!(
            status(&h, Client::ClaudeDesktop, cmd).state,
            State::Connected
        );
        assert!(disconnect(&h, Client::ClaudeDesktop).unwrap());
        let _ = std::fs::remove_dir_all(&h.home);
    }
}
