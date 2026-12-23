//! The Aufgaben page (design 1 "Liste + Erledigen lassen", standard A,
//! Robin 2026-12-10): every task from every meeting, ticked off where it
//! stands (the meeting's note), and one task at a time handed to the
//! person's Claude Code or Codex. What the agent prepares waits at the
//! task itself (`workflows_view().waiting`, decided with `workflows_item`).
//! Every command here runs off the main thread.

use serde::Serialize;
use sokki_engine::hooks::{HookEvent, Meta};
use specta::Type;
use std::io::Write;
use std::process::{Command, Stdio};
use tauri::{AppHandle, Emitter};

/// One task from one meeting's note, as the index has it.
#[derive(Debug, Clone, Serialize, Type)]
pub struct TaskRow {
    pub meeting_id: String,
    pub meeting_title: String,
    /// When the meeting started, RFC 3339.
    pub date: String,
    pub text: String,
    pub owner: Option<String>,
    /// Owned by the person (person id "me").
    pub mine: bool,
    pub done: bool,
    /// Where the transcript says it, ms into the meeting.
    pub at_ms: Option<f64>,
    /// What was said there.
    pub quote: Option<String>,
    /// "bis Freitag" as said.
    pub due_text: Option<String>,
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

fn rows(app: &AppHandle) -> Result<Vec<TaskRow>, String> {
    let p = crate::local_index::paths(app).ok_or("no app data folder")?;
    let ix = sokki_index::Index::open(&p.index).map_err(|e| format!("{e:#}"))?;
    let o = sokki_index::ListOpts {
        n: 5_000,
        max_tokens: 50_000_000,
        ..Default::default()
    };
    let v = sokki_index::query::items(&ix, "task", None, None, None, None, &o)
        .map_err(|e| format!("{e:#}"))?;
    let s = |v: &serde_json::Value, k: &str| v[k].as_str().map(str::to_string);
    Ok(v["results"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|r| TaskRow {
            meeting_id: s(r, "meeting").unwrap_or_default(),
            meeting_title: s(r, "title").unwrap_or_default(),
            date: s(r, "date").unwrap_or_default(),
            text: s(r, "text").unwrap_or_default(),
            owner: s(r, "owner"),
            mine: r["owner_person_id"].as_str() == Some("me"),
            done: r["status"].as_str() == Some("done"),
            at_ms: cite_ms(r),
            quote: r["evidence"]["quote"].as_str().map(str::to_string),
            due_text: s(r, "due_text"),
        })
        .collect())
}

/// The evidence's place in ms, from its cite ("m:<id>@mm:ss").
fn cite_ms(r: &serde_json::Value) -> Option<f64> {
    let c = r["evidence"]["cite"].as_str()?;
    let (_, t) = c.rsplit_once('@')?;
    let mut ms = 0f64;
    for part in t.split(':') {
        ms = ms * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(ms * 1000.0)
}

/// Every task from every meeting, newest meeting first.
#[tauri::command]
#[specta::specta]
pub async fn tasks_list(app: AppHandle) -> Result<Vec<TaskRow>, String> {
    blocking(move || rows(&app)).await
}

/// Ticks (`done`) or unticks a task in its meeting's note (exactly `line`,
/// when given). Blocking. Returns the line it changed, `None` when the box
/// already was so.
fn set_done(
    app: &AppHandle,
    meeting_id: &str,
    text: &str,
    done: bool,
    line: Option<usize>,
) -> Result<Option<usize>, String> {
    let p = crate::local_index::paths(app).ok_or("no app data folder")?;
    let _g = crate::local_index::LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let ix = sokki_index::Index::open(&p.index).map_err(|e| format!("{e:#}"))?;
    let changed = sokki_index::write::task_set_done(&ix, &p, meeting_id, text, done, line)
        .map_err(|e| format!("{e:#}"))?;
    log::info!(
        "Tasks: a task {}{}",
        if changed.is_none() { "already " } else { "" },
        if done { "ticked" } else { "unticked" }
    );
    Ok(changed)
}

/// Ticks (`done`) or unticks a task in its meeting's note.
#[tauri::command]
#[specta::specta]
pub async fn task_set_done(
    app: AppHandle,
    meeting_id: String,
    text: String,
    done: bool,
) -> Result<(), String> {
    blocking(move || {
        // Counted only when the box changed: a repeated click is no new tick.
        if set_done(&app, &meeting_id, &text, done, None)?.is_some() && done {
            crate::usage::count(&app, crate::usage::Count::TaskTicked);
        }
        Ok(())
    })
    .await
}

/// Counts a use of the Aufgaben page for "Help improve Sokki"
/// (`crate::usage`): "opened", "clean_slate", "turned_off", "new_nothing",
/// "new_claude", "new_codex". Other names are ignored. Ticking and handing
/// over are counted where they happen. Off the main thread: counting loads
/// and saves the usage file.
#[tauri::command]
#[specta::specta]
pub async fn tasks_count(app: AppHandle, what: String) -> Result<(), String> {
    use crate::usage::Count;
    let c = match what.as_str() {
        "opened" => Count::TasksOpened,
        "clean_slate" => Count::TasksCleanSlate,
        "turned_off" => Count::TasksTurnedOff,
        "new_nothing" => Count::TasksNewNothing,
        "new_claude" => Count::TasksNewClaude,
        "new_codex" => Count::TasksNewCodex,
        _ => return Ok(()),
    };
    blocking(move || {
        crate::usage::count(&app, c);
        Ok(())
    })
    .await
}

/// How a hand-over ended, for the row that shows it running.
#[derive(Debug, Clone, Serialize)]
pub struct TaskHandOffDone {
    pub meeting_id: String,
    pub text: String,
    pub ok: bool,
    /// The last lines of the agent's output when it failed.
    pub error: Option<String>,
}

/// "Erledigen lassen": hands this one task to the person's agent
/// (`agent`: "claude", "codex", "opencode", "antigravity"), the same run as "Neue Aufgaben" after a meeting
/// (`sokki workflow tasks`), and returns at once. What it prepares joins
/// what already waits for the meeting; [`TaskHandOffDone`] says when it
/// ended.
///
/// Handed over counts as done for the list: the task is ticked in its note
/// first, and unticked again only if the run fails and the tick was Sokki's
/// (a task already done stays done). The agent is told which task is its
/// own through the event's task list (`done: false`), so the box in the
/// note doesn't hide it. Sokki can't see when the
/// person finishes it in their agent (no hook into Claude Code, Codex or
/// T3), so its own part ends with the hand-over (Robin, 14.12.2026).
#[tauri::command]
#[specta::specta]
pub async fn task_hand_off(
    app: AppHandle,
    meeting_id: String,
    text: String,
    agent: String,
) -> Result<(), String> {
    if sokki_engine::workflows::tasks::agent_kind(&agent).is_none() {
        return Err(format!("unknown agent {agent:?}"));
    }
    let p = crate::local_index::paths(&app).ok_or("no app data folder")?;
    let rec = sokki_index::sync::records(&p.meetings_dir)
        .into_iter()
        .find(|r| r.id == meeting_id)
        .ok_or("meeting not found")?;
    let bin = crate::commands::workflows::sokki_bin(&app)
        .map(|b| b.to_string_lossy().into_owned())
        .unwrap_or_else(|| "sokki".into());
    let mut event = HookEvent::meeting(
        "meeting.note_ready",
        &meeting_id,
        rec.note_path.as_deref().map(std::path::Path::new),
        Meta {
            title: rec.title.clone(),
            started_at: Some(rec.started_at.clone()),
            app: rec.source_app.clone(),
            ..Default::default()
        },
    );
    // The person handed it over, so it is theirs to do, whoever was named.
    event.content.tasks = Some(vec![sokki_engine::hooks::event::Task {
        text: text.clone(),
        owner: Some("Ich".into()),
        done: false,
    }]);
    let input = serde_json::to_string(&event).map_err(|e| e.to_string())?;
    let env = crate::hooks::env(&app);
    // Ticked before the command returns, so the page's next poll already
    // reads it done. Best effort: a note that can't be written (edited
    // since indexing, being written) doesn't stop the hand-over. `ticked`
    // holds the line only when this hand-over changed the box, so a failed
    // run never unticks a task that was done before.
    let ticked = {
        let (app, meeting_id, text) = (app.clone(), meeting_id.clone(), text.clone());
        blocking(move || set_done(&app, &meeting_id, &text, true, None)).await
    };
    if let Err(e) = &ticked {
        log::warn!("Tasks: couldn't tick the handed-over task: {e}");
    }
    let ticked = ticked.ok().flatten();
    log::info!("Tasks: one task handed to {agent}");
    let running = HandOff::start();
    std::thread::spawn(move || {
        let _running = running;
        let result = (|| -> Result<(), String> {
            let mut command = Command::new(&bin);
            command
                .args(["workflow", "tasks", "--agent", &agent])
                .envs(env)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            meeting_core::cli_llm::no_window(&mut command);
            let mut child = command.spawn().map_err(|e| format!("{bin}: {e}"))?;
            if let Some(mut s) = child.stdin.take() {
                let _ = s.write_all(input.as_bytes());
            }
            let out = child.wait_with_output().map_err(|e| e.to_string())?;
            if out.status.success() {
                Ok(())
            } else {
                let err = String::from_utf8_lossy(&out.stderr);
                let tail: Vec<&str> = err.lines().rev().take(3).collect();
                Err(tail.into_iter().rev().collect::<Vec<_>>().join("\n"))
            }
        })();
        match &result {
            // Counted once the run went through, not per attempt.
            Ok(()) => crate::usage::count(
                &app,
                if agent == "codex" {
                    crate::usage::Count::TaskHandedOffCodex
                } else {
                    crate::usage::Count::TaskHandedOffClaude
                },
            ),
            Err(e) => {
                log::warn!("Tasks: hand-over failed: {e}");
                // Not handed over after all: open again, if Sokki ticked
                // it, exactly the line it ticked (a twin task stays).
                if let Some(line) = ticked {
                    if let Err(e) = set_done(&app, &meeting_id, &text, false, Some(line)) {
                        log::warn!("Tasks: couldn't untick the task: {e}");
                    }
                }
            }
        }
        let _ = app.emit(
            "task-hand-off-done",
            TaskHandOffDone {
                meeting_id,
                text,
                ok: result.is_ok(),
                error: result.err(),
            },
        );
    });
    Ok(())
}

/// Hand-offs whose `sokki workflow tasks` still runs: an update waits for
/// them (`auto_update::held_by_running_work`).
static HANDING_OFF: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Whether a task hand-off's `sokki workflow tasks` still runs.
pub fn handing_off() -> bool {
    HANDING_OFF.load(std::sync::atomic::Ordering::SeqCst) > 0
}

/// Counts one running hand-off until dropped.
struct HandOff;

impl HandOff {
    fn start() -> Self {
        HANDING_OFF.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        HandOff
    }
}

impl Drop for HandOff {
    fn drop(&mut self) {
        HANDING_OFF.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}
