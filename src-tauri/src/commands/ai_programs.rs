//! The AI programs Sokki can connect to itself (setup's "Ask your AI" screen
//! and Settings › AI programs). The work is `sokki mcp` (crates/sokki), the
//! command inside the app: what the programs' own settings say is the truth,
//! so there is no setting of Sokki's behind these switches.

use std::process::Command;
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;

use super::workflows::sokki_bin;

const CLAUDE_DESKTOP: &str = "claude-desktop";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AiProgramState {
    Off,
    Connected,
    /// Sokki's entry, but not in every file or for another `sokki`:
    /// connecting again repairs it.
    Outdated,
    /// Another server is called `sokki` there; Sokki leaves it alone.
    Taken,
    /// The program's settings can't be read; Sokki leaves them alone.
    Unreadable,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AiProgram {
    /// `claude-desktop`, `claude-code`, `codex` or `cursor`.
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub state: AiProgramState,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct AiPrograms {
    /// Empty where Sokki can't connect any (no `sokki` in this build).
    pub programs: Vec<AiProgram>,
    /// The Claude app has been running since before its entry changed here.
    pub reopen_claude: bool,
}

#[derive(Deserialize)]
struct Answer {
    clients: Vec<AiProgram>,
}

/// When Sokki last changed the Claude app's settings, in this run.
static CLAUDE_CHANGED: Mutex<Option<f64>> = Mutex::new(None);

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// `sokki mcp …`. `None` where there is nothing to run: a build without the
/// command, or a test app without a made-up home (`SOKKI_MCP_HOME`), which
/// must never touch the person's real AI programs.
fn mcp(app: &AppHandle, args: &[&str]) -> Option<Command> {
    if crate::test_mic::active() && std::env::var_os("SOKKI_MCP_HOME").is_none() {
        return None;
    }
    let mut command = Command::new(sokki_bin(app)?);
    command.arg("mcp").args(args);
    meeting_core::cli_llm::no_window(&mut command);
    Some(command)
}

fn parse(stdout: &[u8]) -> Result<Vec<AiProgram>, String> {
    serde_json::from_slice::<Answer>(stdout)
        .map(|a| a.clients)
        .map_err(|e| format!("sokki mcp answered something else: {e}"))
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn ai_programs(app: AppHandle) -> Result<AiPrograms, String> {
    blocking(move || {
        let Some(mut command) = mcp(&app, &["status", "--json"]) else {
            return Ok(AiPrograms {
                programs: Vec::new(),
                reopen_claude: false,
            });
        };
        let out = command.output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        let changed = *CLAUDE_CHANGED.lock().unwrap_or_else(|e| e.into_inner());
        Ok(AiPrograms {
            programs: parse(&out.stdout)?,
            reopen_claude: changed.is_some_and(claude::running_since_before),
        })
    })
    .await
}

/// Connects (or disconnects) the given programs: Sokki writes their settings.
/// An error names each program it couldn't change; the others are changed.
#[tauri::command]
#[specta::specta]
pub async fn ai_programs_set(app: AppHandle, ids: Vec<String>, on: bool) -> Result<(), String> {
    blocking(move || {
        if ids.is_empty() {
            return Ok(());
        }
        let verb = if on { "connect" } else { "disconnect" };
        let mut args = vec![verb];
        args.extend(ids.iter().map(String::as_str));
        args.push("--json");
        let mut command = mcp(&app, &args).ok_or("this build has no sokki command")?;
        let started = Instant::now();
        let out = command.output().map_err(|e| e.to_string())?;
        if ids.iter().any(|id| id == CLAUDE_DESKTOP) {
            *CLAUDE_CHANGED.lock().unwrap_or_else(|e| e.into_inner()) = Some(now());
        }
        log::info!(
            "AI programs: {verb} {} in {} ms, {}",
            ids.join(", "),
            started.elapsed().as_millis(),
            if out.status.success() { "ok" } else { "failed" }
        );
        if out.status.success() {
            return Ok(());
        }
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        log::warn!("AI programs: {why}");
        Err(why)
    })
    .await
}

/// Quits the Claude app and opens it again, so it reads its settings anew.
/// Only on the person's click. Claude may ask before it quits; if it doesn't
/// go, nothing else happens.
#[tauri::command]
#[specta::specta]
pub async fn ai_programs_reopen_claude() -> Result<(), String> {
    blocking(|| {
        if crate::test_mic::active() {
            log::info!("AI programs: test mode, the Claude app is left alone");
        } else {
            claude::reopen()?;
        }
        *CLAUDE_CHANGED.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    })
    .await
}

#[cfg(target_os = "macos")]
mod claude {
    use std::process::Command;
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::{NSArray, NSString};

    const BUNDLE: &str = "com.anthropic.claudefordesktop";

    fn running() -> Retained<NSArray<NSRunningApplication>> {
        NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(BUNDLE))
    }

    /// Whether a Claude app runs that started before `time` (epoch seconds).
    pub fn running_since_before(time: f64) -> bool {
        running().iter().any(|a| {
            a.launchDate()
                .is_none_or(|d| d.timeIntervalSince1970() < time)
        })
    }

    pub fn reopen() -> Result<(), String> {
        let before = running();
        for app in before.iter() {
            app.terminate();
        }
        let asked = Instant::now();
        while !before.iter().all(|a| a.isTerminated()) {
            if asked.elapsed() > Duration::from_secs(15) {
                return Err("the Claude app didn't quit".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        // `-g`: the person stays in Sokki.
        let opened = Command::new("/usr/bin/open")
            .args(["-g", "-b", BUNDLE])
            .status()
            .map_err(|e| e.to_string())?;
        if !opened.success() {
            return Err("the Claude app didn't open".into());
        }
        Ok(())
    }
}

#[cfg(not(target_os = "macos"))]
mod claude {
    pub fn running_since_before(_time: f64) -> bool {
        false
    }

    pub fn reopen() -> Result<(), String> {
        Err("only on the Mac".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_sokki_mcp_status_prints() {
        let out = br#"{"command":"/x/sokki","clients":[
            {"id":"claude-code","name":"Claude Code","installed":true,"state":"outdated",
             "config":"/h/.claude.json","files":[],"goes_to":"Anthropic","then":"x"},
            {"id":"cursor","name":"Cursor","installed":false,"state":"off",
             "config":"/h/.cursor/mcp.json","files":[],"goes_to":"Cursor","then":"x"}]}"#;
        let programs = parse(out).unwrap();
        assert_eq!(programs.len(), 2);
        assert_eq!(programs[0].state, AiProgramState::Outdated);
        assert!(!programs[1].installed);
        assert!(parse(b"sokki: no such command").is_err());
    }
}
