//! `sokki mcp`: Sokki as a local MCP server, so Claude Desktop, Claude Code,
//! Codex, Cursor and other clients can read the person's meetings, decisions,
//! tasks and dictations ([`tools`]), and `sokki mcp connect` to put it into
//! their settings ([`clients`]). The client starts the process and talks to it
//! over stdin and stdout ([`protocol`]): no port, no network, nothing runs
//! when no client does. It reads the same index as `sokki search`, so it works
//! while Sokki is closed.

mod clients;
mod protocol;
mod tools;

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::io::IsTerminal;

use crate::memory::Env;
use clients::{Client, Homes, State};

pub const HELP: &str = "\
AI programs (Claude Desktop, Claude Code, Codex, Cursor): a local MCP server, read only
  sokki mcp status [--json]                  Which programs are connected
  sokki mcp connect PROGRAM…|all [--json]    claude-desktop, claude-code, codex, cursor
  sokki mcp disconnect PROGRAM…|all [--json]
  sokki mcp                                  The server itself (the programs start it)
";

/// This binary, as the programs should start it: the real file, not a link
/// to it in `~/.local/bin`.
fn own_command() -> Result<String> {
    let exe = std::env::current_exe().context("can't tell where sokki is")?;
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    let text = exe.to_str().context("sokki's path isn't text")?;
    // Windows' canonical form starts with `\\?\`: the plain path instead,
    // as programs' settings files hold it.
    Ok(text
        .strip_prefix(r"\\?\")
        .filter(|rest| rest.as_bytes().get(1) == Some(&b':'))
        .unwrap_or(text)
        .to_string())
}

/// The AI programs on this computer and whether each reads Sokki now:
/// (name, where what it reads goes, connected). For `sokki docs privacy`.
pub fn programs() -> Vec<(String, String, bool)> {
    let (Ok(homes), Ok(command)) = (Homes::from_env(), own_command()) else {
        return Vec::new();
    };
    clients::ALL
        .iter()
        .map(|c| clients::status(&homes, *c, &command))
        .filter(|s| s.installed || s.state != State::Off)
        .map(|s| {
            (
                s.name.to_string(),
                s.goes_to.to_string(),
                s.state == State::Connected,
            )
        })
        .collect()
}

pub fn run(env: &dyn Fn() -> Result<Env>, words: &[&str]) -> Result<()> {
    let json = words.contains(&"--json");
    if let Some(flag) = words.iter().find(|w| w.starts_with('-') && **w != "--json") {
        bail!("unknown flag {flag} for `sokki mcp`. Known: --json");
    }
    let words: Vec<&str> = words.iter().copied().filter(|w| *w != "--json").collect();
    match words.as_slice() {
        [] => serve(env),
        ["status"] => report(&Homes::from_env()?, json),
        [what @ ("connect" | "disconnect"), who @ ..] if !who.is_empty() => {
            set(&Homes::from_env()?, *what == "connect", who, json)
        }
        _ => bail!("usage: sokki mcp [status | connect PROGRAM… | disconnect PROGRAM…]"),
    }
}

fn serve(env: &dyn Fn() -> Result<Env>) -> Result<()> {
    if std::io::stdin().is_terminal() {
        eprintln!(
            "sokki: this is Sokki's MCP server; an AI program starts it and talks to it here.\n\
             To connect one: sokki mcp connect claude-desktop|claude-code|codex|cursor"
        );
        return Ok(());
    }
    protocol::serve(
        std::io::stdin().lock(),
        std::io::stdout().lock(),
        &tools::SokkiTools { env },
    )?;
    Ok(())
}

fn statuses(homes: &Homes) -> Result<(String, Vec<clients::Status>)> {
    let command = own_command()?;
    let list = clients::ALL
        .into_iter()
        .map(|c| clients::status(homes, c, &command))
        .collect();
    Ok((command, list))
}

fn state_words(s: &clients::Status) -> &'static str {
    match s.state {
        State::Off if !s.installed => "not on this computer",
        state => file_words(state),
    }
}

fn file_words(state: State) -> &'static str {
    match state {
        State::Connected => "connected",
        State::Outdated => "needs connecting again",
        State::Taken => "another server is called sokki there",
        State::Unreadable => "settings can't be read",
        State::Off => "not connected",
    }
}

fn report(homes: &Homes, json: bool) -> Result<()> {
    let (command, list) = statuses(homes)?;
    if json {
        println!("{}", json!({ "command": command, "clients": list }));
        return Ok(());
    }
    for s in &list {
        // Several accounts: each file with its own state.
        if s.files.len() > 1 {
            println!("{:<15} {}", s.id, state_words(s));
            for f in &s.files {
                println!("{:<15} {:<38} {}", "", file_words(f.state), f.config);
            }
        } else {
            println!("{:<15} {:<38} {}", s.id, state_words(s), s.config);
        }
        if let Some(p) = &s.problem {
            println!("{:<15} {p}", "");
        }
    }
    Ok(())
}

fn leaves(client: Client) -> String {
    format!(
        "What {} reads from Sokki (transcripts, notes, dictations, names, addresses) goes to {} with the \
         conversation. Sokki itself sends nothing, and the server only reads.",
        client.name(),
        client.goes_to()
    )
}

fn set(homes: &Homes, on: bool, who: &[&str], json: bool) -> Result<()> {
    let command = own_command()?;
    let all = who == ["all"];
    let list: Vec<Client> = if all {
        clients::ALL
            .into_iter()
            .filter(|c| !on || homes.installed(*c))
            .collect()
    } else {
        who.iter()
            .map(|w| Client::parse(w))
            .collect::<Result<_>>()?
    };
    if list.is_empty() {
        bail!("none of Claude Desktop, Claude Code, Codex or Cursor is on this computer");
    }
    let mut done: Vec<Value> = Vec::new();
    let mut failed = Vec::new();
    for c in list {
        let changed = if on {
            clients::connect(homes, c, &command)
        } else {
            clients::disconnect(homes, c)
        };
        match changed {
            Ok(changed) => {
                if !json {
                    match (on, changed) {
                        (true, true) => {
                            println!("{}: connected. {}\n  {}", c.name(), c.then(), leaves(c))
                        }
                        (true, false) => println!("{}: already connected.", c.name()),
                        (false, true) => println!("{}: disconnected. {}", c.name(), c.then_off()),
                        (false, false) => println!("{}: wasn't connected.", c.name()),
                    }
                }
                let mut s = serde_json::to_value(clients::status(homes, c, &command))?;
                s["changed"] = json!(changed);
                done.push(s);
            }
            Err(e) => {
                let why = format!("{}: {e:#}", c.name());
                if json {
                    let mut s = serde_json::to_value(clients::status(homes, c, &command))?;
                    s["changed"] = json!(false);
                    s["error"] = json!(why);
                    done.push(s);
                }
                failed.push(why);
            }
        }
    }
    if json {
        println!("{}", json!({ "command": command, "clients": done }));
    }
    if !failed.is_empty() {
        bail!("{}", failed.join("\n"));
    }
    Ok(())
}
