//! `sokki doctor [--json]` on the Mac and on Windows: what keeps Sokki from
//! working, in plain words, each with the command that fixes it. The app
//! does the checking (`src-tauri/src/readiness.rs`): only the app can say
//! which permissions macOS gave Sokki.app, not the terminal running this.
//! While the app is closed, the doctor says so and shows the last
//! `readiness.json` the app wrote. `sokki doctor --fix CODE` has the app do
//! the fix (the exact settings pane, Sokki's page, macOS's own question).
//!
//! Exit status: 0 when nothing is an error (warnings allowed), 1 otherwise,
//! so an agent setting Sokki up can loop on it.

use anyhow::{Context, Result};
use serde_json::{json, Value};

use crate::api::{problem, Problem, Readiness, Request};

/// One line of the report: the codes it covers, its name, and what each
/// code means with what its fix does.
struct Check {
    name: &'static str,
    codes: &'static [&'static str],
    mac_only: bool,
}

const CHECKS: &[Check] = &[
    Check {
        name: "Microphone",
        codes: &[problem::MICROPHONE, problem::MICROPHONE_NOT_ASKED],
        mac_only: false,
    },
    Check {
        name: "Accessibility",
        codes: &[problem::ACCESSIBILITY],
        mac_only: true,
    },
    Check {
        name: "Screen Recording",
        codes: &[problem::SCREEN_RECORDING],
        mac_only: true,
    },
    Check {
        name: "Speech model",
        codes: &[problem::SPEECH_MODEL, problem::SPEECH_MODEL_DOWNLOADING],
        mac_only: false,
    },
    Check {
        name: "Summary model",
        codes: &[problem::SUMMARY_MODEL],
        mac_only: false,
    },
    Check {
        name: "Shortcut",
        codes: &[problem::SHORTCUT],
        mac_only: false,
    },
    Check {
        name: "Disk space",
        codes: &[problem::DISK_LOW],
        mac_only: false,
    },
    Check {
        name: "Version",
        codes: &[problem::UPDATE_AVAILABLE],
        mac_only: false,
    },
];

/// What is wrong, and what the fix does, in plain words.
fn says(p: &Problem) -> (String, &'static str) {
    let mac = cfg!(target_os = "macos");
    match p.code.as_str() {
        problem::MICROPHONE => (
            "Sokki may not use the microphone, so dictation and meetings record nothing.".into(),
            if mac {
                "opens System Settings › Privacy & Security › Microphone: switch Sokki on"
            } else {
                "opens Settings › Privacy › Microphone: allow desktop apps"
            },
        ),
        problem::MICROPHONE_NOT_ASKED => (
            "macOS hasn't asked yet whether Sokki may use the microphone.".into(),
            "macOS asks now: click Allow",
        ),
        problem::ACCESSIBILITY => (
            "Sokki.app has no Accessibility: it can't paste dictations or hear its shortcut. (This is Sokki's own permission, not your terminal's.)".into(),
            "macOS asks: Open System Settings, then switch Sokki on",
        ),
        problem::SCREEN_RECORDING => (
            "Screen Recording is off for Sokki. Only \"Meeting with screen\" needs it; everything else works.".into(),
            "opens System Settings › Privacy & Security › Screen & System Audio Recording: switch Sokki on",
        ),
        problem::SPEECH_MODEL => (
            "No speech model is downloaded, so nothing can be transcribed.".into(),
            "opens Sokki's Models page: pick one to download",
        ),
        problem::SPEECH_MODEL_DOWNLOADING => (
            "The speech model is still downloading.".into(),
            "opens Sokki's Models page to watch it",
        ),
        problem::SUMMARY_MODEL => (
            format!(
                "Meeting summaries are on, but the language model can't be used: {}.",
                llm_state(p.state.as_deref().unwrap_or("error"))
            ),
            "opens Sokki's Models page, where the language model is chosen",
        ),
        problem::SHORTCUT => (
            "The dictation shortcut isn't registered, so pressing it does nothing.".into(),
            "opens Sokki's Settings page, where the shortcut is set",
        ),
        problem::DISK_LOW => (
            format!(
                "Only {} free: a long meeting or a model download may not fit.",
                gb(p.free_bytes.unwrap_or(0))
            ),
            if mac {
                "opens System Settings › General › Storage"
            } else {
                "opens Settings › System › Storage"
            },
        ),
        problem::UPDATE_AVAILABLE => (
            format!(
                "Sokki {} is downloaded and waits to be installed.",
                p.newest.as_deref().unwrap_or("(newer)")
            ),
            "installs it now and restarts Sokki (not while a meeting records)",
        ),
        other => (other.to_string(), ""),
    }
}

fn llm_state(state: &str) -> &'static str {
    match state {
        "no_cli" => "its command line (Claude Code, Codex, Copilot) isn't installed",
        "logged_out" => "its command line is signed out",
        "limited" => "the subscription's usage limit is reached for now",
        "no_key" => "no API key is set",
        "no_ollama" => "Ollama isn't installed",
        "not_running" => "Ollama isn't running",
        "model_missing" => "the model isn't downloaded",
        _ => "it doesn't answer",
    }
}

fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

/// The command that starts the app (never its binary from a shell on the
/// Mac: it would get the shell's permissions).
fn start_command() -> String {
    if cfg!(target_os = "macos") {
        "open -g -a Sokki".into()
    } else {
        format!("Start-Process \"{}\"", crate::mac::app_bin().display())
    }
}

/// The app's answer, or the last file it wrote and `false` for "not running".
/// A running app older than this command answers "unknown request": running,
/// but no readiness.
fn read() -> Result<(bool, Option<Readiness>)> {
    if crate::client::connect().is_ok() {
        return match crate::client::request(&Request::Readiness) {
            Ok(reply) => Ok((true, reply.readiness)),
            Err(e) if format!("{e:#}").contains("unknown request") => Ok((true, None)),
            // Running, but the answer broke off (e.g. while it restarts).
            Err(e) => Err(e).context("Sokki is running but didn't answer; try again"),
        };
    }
    let path = crate::mac::data_dir().join("readiness.json");
    let last = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    Ok((false, last))
}

pub fn run(json_out: bool) -> Result<()> {
    let (running, r) = read()?;
    let mut problems = r.as_ref().map(|r| r.problems.clone()).unwrap_or_default();
    if !running {
        problems.insert(
            0,
            Problem {
                code: problem::NOT_RUNNING.into(),
                level: "error".into(),
                fix: Some(start_command()),
                free_bytes: None,
                newest: None,
                state: None,
            },
        );
    }
    if running && r.is_none() {
        problems.push(Problem {
            code: problem::APP_TOO_OLD.into(),
            level: "error".into(),
            fix: None,
            free_bytes: None,
            newest: None,
            state: None,
        });
    }
    let errors = problems.iter().any(|p| p.level == "error");
    if json_out {
        println!(
            "{}",
            serde_json::to_string_pretty(&report(running, r.as_ref(), &problems))?
        );
    } else {
        print_text(running, r.as_ref(), &problems);
    }
    if errors {
        std::process::exit(1);
    }
    Ok(())
}

fn report(running: bool, r: Option<&Readiness>, problems: &[Problem]) -> Value {
    json!({
        "running": running,
        "version": r.map(|r| r.version.as_str()),
        "checked_at": r.map(|r| r.checked_at.as_str()),
        // The same test as the exit status: warnings don't count.
        "ready": !problems.iter().any(|p| p.level == "error"),
        "problems": problems,
    })
}

fn print_text(running: bool, r: Option<&Readiness>, problems: &[Problem]) {
    match (running, r) {
        (true, Some(r)) => println!("Sokki {}", r.version),
        (false, Some(r)) => println!(
            "Sokki {} is not running. As it last saw this computer ({}, readiness.json):",
            r.version, r.checked_at
        ),
        (true, None) => println!("Sokki"),
        (false, None) => println!("Sokki is not running, and has never checked this computer."),
    }
    let line = |todo: bool, name: &str| {
        println!("  {}  {name}", if todo { "todo" } else { "ok  " });
    };
    if !running {
        line(true, "Sokki is not running");
        println!(
            "        Fix: {}   (starts it in the background)",
            start_command()
        );
    } else {
        line(false, "Sokki is running");
    }
    if r.is_none() {
        if running {
            println!(
                "  todo  The running Sokki is older than this command and can't check itself yet."
            );
            println!("        It updates itself within the hour; then run sokki doctor again.");
        }
        return;
    }
    let mut shown = vec![problem::NOT_RUNNING, problem::APP_TOO_OLD];
    for c in CHECKS {
        if c.mac_only && !cfg!(target_os = "macos") {
            continue;
        }
        shown.extend(c.codes);
        let mine: Vec<&Problem> = problems
            .iter()
            .filter(|p| c.codes.contains(&p.code.as_str()))
            .collect();
        if mine.is_empty() {
            line(false, c.name);
        }
        for p in mine {
            println!(
                "  {}  {}: {}",
                if p.level == "error" { "todo" } else { "note" },
                c.name,
                says(p).0
            );
            print_fix(p);
        }
    }
    // Codes from a newer app this doctor doesn't know yet.
    for p in problems
        .iter()
        .filter(|p| !shown.contains(&p.code.as_str()))
    {
        println!("  todo  {}", p.code);
        print_fix(p);
    }
    if !problems.iter().any(|p| p.level == "error") {
        println!("Ready.");
    }
}

fn print_fix(p: &Problem) {
    let Some(cmd) = &p.fix else { return };
    let what = says(p).1;
    if what.is_empty() {
        println!("        Fix: {cmd}");
    } else {
        println!("        Fix: {cmd}   ({what})");
    }
}

/// `sokki doctor --fix CODE`: the app does the fix.
pub fn fix(code: &str) -> Result<()> {
    crate::client::request(&Request::Fix {
        problem: code.to_string(),
    })
    .with_context(|| format!("couldn't fix {code}"))?;
    let what = says(&Problem {
        code: code.to_string(),
        level: String::new(),
        fix: None,
        free_bytes: None,
        newest: None,
        state: None,
    })
    .1;
    if !what.is_empty() {
        println!("Done: {what}.");
    }
    println!("Then check again: sokki doctor");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(code: &str) -> Problem {
        Problem {
            code: code.into(),
            level: "error".into(),
            fix: Some(crate::api::fix_command(code)),
            free_bytes: Some(1_200_000_000),
            newest: Some("9.9.9".into()),
            state: Some("logged_out".into()),
        }
    }

    /// Every code the app can report has words and a fix that says what
    /// it does.
    #[test]
    fn every_code_has_words_and_a_fix() {
        for c in CHECKS {
            for code in c.codes {
                let (what, fix) = says(&p(code));
                assert!(what.len() > 20, "{code}: {what}");
                assert!(!fix.is_empty(), "{code}: no fix");
                assert!(
                    !fix.contains("go to"),
                    "{code}: a fix without the way there"
                );
            }
        }
        assert!(says(&p(problem::SUMMARY_MODEL)).0.contains("signed out"));
        assert!(says(&p(problem::DISK_LOW)).0.contains("1.2 GB"));
        assert!(says(&p(problem::UPDATE_AVAILABLE)).0.contains("9.9.9"));
    }

    #[test]
    fn json_report_lists_problems_only() {
        let r = Readiness {
            v: 1,
            version: "0.2.0".into(),
            checked_at: "2026-12-25T22:00:00+01:00".into(),
            problems: vec![],
        };
        let v = report(true, Some(&r), &[]);
        assert_eq!(v["ready"], true);
        assert_eq!(v["problems"], json!([]));
        let mut warning = p(problem::SCREEN_RECORDING);
        warning.level = "warning".into();
        let v = report(true, Some(&r), std::slice::from_ref(&warning));
        assert_eq!(v["ready"], true, "a warning alone is ready");
        let v = report(true, Some(&r), &[p(problem::ACCESSIBILITY)]);
        assert_eq!(v["ready"], false);
        assert_eq!(v["problems"][0]["fix"], "sokki doctor --fix accessibility");
    }
}
