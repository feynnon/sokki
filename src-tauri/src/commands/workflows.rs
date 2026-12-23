//! The Workflows page (card workflows-page, design E2, Robin 2026-12-02):
//! everything Sokki does by itself, the person's own hooks among it, what
//! waits for their approval, and "Neuer Workflow" by chat.
//!
//! The built-in steps (notes by mail, the Slack huddle, the chat notice)
//! are meeting settings; the page switches them through the same
//! `set_meeting_settings` as Settings › Meetings, so both always agree.
//! Everything else is a hook (`sokki_engine::workflows`, HOOKS.md). Every
//! command here runs off the main thread.

use serde::{Deserialize, Serialize};
use sokki_engine::hooks::{self, tools};
use sokki_engine::workflows::{self, chat, tasks};
use specta::Type;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager};

use meeting_core::cli_llm::CliKind;

/// One of the person's hooks, as a row.
#[derive(Debug, Clone, Serialize, Type)]
pub struct HookRow {
    pub name: String,
    /// The event ("meeting.note_ready", "schedule", …).
    pub on: String,
    pub cron: Option<String>,
    /// `calendar.upcoming`: how many seconds before the meeting it runs.
    pub before_s: Option<u32>,
    pub run: String,
    pub enabled: bool,
    /// The last run: "ok", "failed", "timeout", "error", "running".
    pub last_status: Option<String>,
    /// When it started, Unix ms.
    pub last_at: Option<f64>,
    /// Its entry as it stands in hooks.toml (`[[hook]]` and its lines),
    /// shown under its gear.
    pub toml: String,
    /// The last run's log file, for "Protokoll".
    pub last_log: Option<String>,
}

/// What "Aufgaben abarbeiten lassen" runs with when the person changed
/// nothing: shown under its gear, and what "Sokkis … wiederherstellen"
/// goes back to. The person's own are `meetings.tasks_prompt` and
/// `meetings.tasks_flags_*`.
#[derive(Debug, Clone, Serialize, Type)]
pub struct TasksDefaults {
    /// Sokki's prompt for the app language.
    pub prompt: String,
    pub flags_claude: String,
    pub flags_codex: String,
    /// The model each agent runs with ("sonnet", "" = the CLI's own).
    pub model_claude: String,
    pub model_codex: String,
}

/// "Aufgaben abarbeiten lassen".
#[derive(Debug, Clone, Serialize, Type)]
pub struct TasksRow {
    pub on: bool,
    /// "claude" or "codex".
    pub agent: String,
    pub last_status: Option<String>,
    pub last_at: Option<f64>,
}

/// An agent that can run workflows.
#[derive(Debug, Clone, Serialize, Type)]
pub struct AgentChoice {
    /// "claude", "codex", "opencode" or "antigravity".
    pub id: String,
    pub label: String,
    pub installed: bool,
    /// A known bug the person is told about when picking it
    /// (`CliKind::known_issue`, e.g. "agy_hang").
    pub known_issue: Option<String>,
}

/// One thing the agent prepared that waits for the person.
#[derive(Debug, Clone, Serialize, Type)]
pub struct WaitingItem {
    pub meeting_id: String,
    pub meeting_title: String,
    pub item_id: String,
    /// "mail", "file" or "note".
    pub kind: String,
    pub task: String,
    pub title: String,
    pub summary: String,
    pub to: Vec<String>,
    pub subject: String,
    pub body: String,
    /// A file item's full path.
    pub file_path: Option<String>,
    pub agent: String,
    /// When the agent finished, RFC 3339.
    pub at: String,
    /// Where one click continues the run ("Claude", "T3 Code", …); None:
    /// it can't, and Sokki shows the item's own actions (runs from before
    /// 14.12. kept no session).
    pub continue_in: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct WorkflowsView {
    pub tasks: TasksRow,
    /// The person's own hooks, in file order, without Sokki's own.
    pub hooks: Vec<HookRow>,
    /// hooks.toml can't be read: why. Nothing runs until it's fixed.
    pub hooks_error: Option<String>,
    pub hooks_file: String,
    pub waiting: Vec<WaitingItem>,
    pub agents: Vec<AgentChoice>,
    pub slack_available: bool,
    pub slack_connected: bool,
    /// The Gmail address notes go out from; null: Apple Mail.
    pub gmail: Option<String>,
    pub tasks_defaults: TasksDefaults,
    /// `sokki` inside the app, for the prompt the person copies into their
    /// AI tool (it may not be on their PATH).
    pub sokki_bin: Option<String>,
    /// T3 Code's `t3` command is installed: "Weiter in" may offer it.
    pub t3_installed: bool,
}

fn paths(app: &AppHandle) -> hooks::Paths {
    hooks::Paths {
        config_dir: hooks::default_config_dir(),
        state_dir: crate::hooks::state_dir(app).unwrap_or_else(|| PathBuf::from("/nonexistent")),
    }
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    crate::portable::app_data_dir(app).map_err(|e| e.to_string())
}

fn agent_id(kind: CliKind) -> &'static str {
    tasks::agent_id(kind)
}

fn kind_of(id: &str) -> Result<CliKind, String> {
    tasks::agent_kind(id).ok_or_else(|| format!("unknown agent {id:?}"))
}

/// The agent the person uses: the CLI picked as language model if it is
/// one, else the first installed.
fn preferred_agent(app: &AppHandle) -> CliKind {
    let provider = crate::settings::get_settings(app).meetings.llm_provider;
    match sokki_engine::llm::cli_kind(&provider) {
        Some(k @ (CliKind::Codex | CliKind::Claude | CliKind::OpenCode)) => k,
        // Otherwise the first agent that is installed, Claude Code when none.
        _ => [CliKind::Claude, CliKind::Codex, CliKind::OpenCode]
            .into_iter()
            .find(|k| sokki_engine::llm::find_cli(*k, "").is_some())
            .unwrap_or(CliKind::Claude),
    }
}

fn agents() -> Vec<AgentChoice> {
    [
        CliKind::Claude,
        CliKind::Codex,
        CliKind::OpenCode,
        CliKind::Antigravity,
    ]
    .into_iter()
    // Antigravity's agent mode stays off until a real run shows Sokki's
    // limits hold (`cli_llm::AGY_AGENT_VERIFIED`, its login wasn't tested).
    .filter(|k| *k != CliKind::Antigravity || meeting_core::cli_llm::AGY_AGENT_VERIFIED)
    .map(|k| AgentChoice {
        id: agent_id(k).into(),
        label: k.label().into(),
        installed: sokki_engine::llm::find_cli(k, "").is_some(),
        known_issue: k.known_issue().map(str::to_string),
    })
    .collect()
}

fn waiting(app: &AppHandle, data: &std::path::Path) -> Vec<WaitingItem> {
    let mut out = Vec::new();
    for p in tasks::all(data) {
        // Asked only where work of the meeting's session waits: it reads
        // the settings and looks for the agent's app (every 4 s, for every
        // meeting ever prepared).
        let continue_in = p
            .items
            .iter()
            .any(|i| i.status == tasks::Status::Waiting && i.in_session(&p))
            .then(|| continue_of(app, &p).map(|(l, _)| l))
            .flatten();
        for i in p
            .items
            .iter()
            .filter(|i| i.status == tasks::Status::Waiting)
        {
            let file_path = (i.kind == tasks::Kind::File)
                .then(|| tasks::file_path(data, &p.meeting_id, i).ok())
                .flatten()
                .map(|f| f.to_string_lossy().into_owned());
            out.push(WaitingItem {
                meeting_id: p.meeting_id.clone(),
                meeting_title: p.title.clone(),
                item_id: i.id.clone(),
                kind: serde_json::to_value(i.kind)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default(),
                task: i.task.clone(),
                title: i.title.clone(),
                summary: i.summary.clone(),
                to: i.to.clone(),
                subject: i.subject.clone(),
                body: i.body.clone(),
                file_path,
                agent: p.agent.clone(),
                at: p.at.clone(),
                // Only what the meeting's session prepared continues there.
                continue_in: continue_in.clone().filter(|_| i.in_session(&p)),
            });
        }
    }
    out
}

fn view(app: &AppHandle) -> Result<WorkflowsView, String> {
    let paths = paths(app);
    let data = data_dir(app)?;
    let (rows, hooks_error) = match tools::list(&paths) {
        Ok((_, infos)) => (infos, None),
        Err(e) => (Vec::new(), Some(format!("{e:#}"))),
    };
    let mut tasks_row = TasksRow {
        on: false,
        agent: agent_id(preferred_agent(app)).into(),
        last_status: None,
        last_at: None,
    };
    let mut hooks_out = Vec::new();
    let mut entries = workflows::entries(&paths.config_dir);
    for info in rows {
        let last_status = info.last.as_ref().map(|r| r.status.clone());
        let last_at = info.last.as_ref().map(|r| r.started_ms as f64);
        if info.hook.name == workflows::TASKS_HOOK {
            tasks_row = TasksRow {
                on: info.hook.enabled,
                agent: agent_id(workflows::tasks_agent(&info.hook.run)).into(),
                last_status,
                last_at,
            };
            continue;
        }
        hooks_out.push(HookRow {
            name: info.hook.name.clone(),
            on: info.hook.on.clone(),
            cron: info.hook.cron.as_ref().map(|c| c.text.clone()),
            before_s: info.hook.before.map(|d| d.as_secs() as u32),
            run: info.hook.run.clone(),
            enabled: info.hook.enabled,
            last_status,
            last_at,
            toml: entries.remove(&info.hook.name).unwrap_or_default(),
            last_log: info.last.as_ref().and_then(|r| r.log_path.clone()),
        });
    }
    #[cfg(meetings)]
    let gmail = crate::meeting::gmail_account::connected(app);
    #[cfg(not(meetings))]
    let gmail = None;
    let slack = crate::meeting::slack::status(app);
    let lang = crate::settings::get_settings(app).app_language;
    let tasks_defaults = TasksDefaults {
        prompt: tasks::default_prompt(&lang).to_string(),
        flags_claude: meeting_core::cli_llm::default_agent_flags(
            CliKind::Claude,
            &tasks::READ_COMMANDS,
        ),
        flags_codex: meeting_core::cli_llm::default_agent_flags(
            CliKind::Codex,
            &tasks::READ_COMMANDS,
        ),
        model_claude: sokki_engine::llm::default_cli_model(CliKind::Claude).to_string(),
        model_codex: sokki_engine::llm::default_cli_model(CliKind::Codex).to_string(),
    };
    Ok(WorkflowsView {
        tasks: tasks_row,
        hooks: hooks_out,
        hooks_error,
        hooks_file: paths.config_file().to_string_lossy().into_owned(),
        waiting: waiting(app, &data),
        agents: agents(),
        slack_available: slack.available,
        slack_connected: slack.connected,
        gmail,
        tasks_defaults,
        sokki_bin: sokki_bin(app).map(|b| b.to_string_lossy().into_owned()),
        t3_installed: sokki_engine::workflows::handoff::find_t3().is_some(),
    })
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

/// Everything the page shows.
#[tauri::command]
#[specta::specta]
pub async fn workflows_view(app: AppHandle) -> Result<WorkflowsView, String> {
    blocking(move || view(&app)).await
}

/// Switches one of the person's hooks on or off in hooks.toml.
#[tauri::command]
#[specta::specta]
pub async fn workflows_set_hook(
    app: AppHandle,
    name: String,
    on: bool,
) -> Result<WorkflowsView, String> {
    blocking(move || {
        workflows::set_enabled(&hooks::default_config_dir(), &name, on)
            .map_err(|e| format!("{e:#}"))?;
        log::info!("Workflows: hook {name} {}", if on { "on" } else { "off" });
        view(&app)
    })
    .await
}

/// Deletes hook `name` (under its gear). Returns the new view and the
/// deleted entry, for "Undo".
#[tauri::command]
#[specta::specta]
pub async fn workflows_remove_hook(
    app: AppHandle,
    name: String,
) -> Result<(WorkflowsView, String), String> {
    blocking(move || {
        let entry =
            workflows::remove(&hooks::default_config_dir(), &name).map_err(|e| format!("{e:#}"))?;
        log::info!("Workflows: hook {name} deleted");
        Ok((view(&app)?, entry))
    })
    .await
}

/// Puts back a hook `workflows_remove_hook` deleted ("Undo").
#[tauri::command]
#[specta::specta]
pub async fn workflows_restore_hook(
    app: AppHandle,
    entry: String,
) -> Result<WorkflowsView, String> {
    blocking(move || {
        workflows::restore(&hooks::default_config_dir(), &entry).map_err(|e| format!("{e:#}"))?;
        log::info!("Workflows: hook restored");
        view(&app)
    })
    .await
}

/// How many runs the panel's "Verlauf" shows.
const HISTORY: usize = 20;

/// One run of a workflow, for "Verlauf" in its panel (Robin 17.12.2026,
/// 3A: "did the workflow work?").
#[derive(Debug, Clone, Serialize, Type)]
pub struct RunRow {
    pub id: f64,
    /// When it started, Unix ms.
    pub started_ms: f64,
    /// "ok", "failed", "timeout", "error", "running".
    pub status: String,
    /// "event", "manual" (`sokki hooks run`) or "test".
    pub trigger: String,
    /// The meeting's title, when it ran for a meeting.
    pub meeting: Option<String>,
    /// A failed run: what happened, in a few words ("exited with 1").
    pub error: Option<String>,
    /// A failed run: the last line its log has, which usually says why.
    pub last_line: Option<String>,
    pub has_log: bool,
    /// "Aufgaben abarbeiten lassen": how many things wait or waited for
    /// the person from this meeting, all runs and handed-over tasks
    /// together (prepared.json keeps no per-run count), so only on the
    /// meeting's newest run that went through: on every row it would
    /// repeat, and an older row's number would change after the fact
    /// (second review 17.12.2026).
    pub prepared: Option<u32>,
}

/// The last line of a log with text in it, at most 160 characters.
fn last_line(log: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(log).ok()?;
    let line = text.lines().rev().map(str::trim).find(|l| !l.is_empty())?;
    let mut out: String = line.chars().take(160).collect();
    if line.chars().count() > 160 {
        out.push('…');
    }
    Some(out)
}

fn runs(app: &AppHandle, name: &str) -> Result<Vec<RunRow>, String> {
    let hook = name;
    let runs = tools::runs(&paths(app), Some(hook), HISTORY).map_err(|e| format!("{e:#}"))?;
    let titles: std::collections::HashMap<String, String> = crate::local_index::paths(app)
        .map(|p| {
            sokki_index::sync::records(&p.meetings_dir)
                .into_iter()
                .filter_map(|r| Some((r.id, r.title?)))
                .collect()
        })
        .unwrap_or_default();
    let data = data_dir(app).ok();
    // Newest first: the first run of a meeting that went through is its
    // newest; a failed or running one shows no count.
    let mut counted = std::collections::HashSet::new();
    Ok(runs
        .into_iter()
        .map(|r| {
            let failed = r.status != "ok" && r.status != "running";
            let prepared = (hook == workflows::TASKS_HOOK
                && r.status == "ok"
                && counted.insert(r.subject.clone()))
            .then(|| data.as_ref().and_then(|d| tasks::load(d, &r.subject).ok()))
            .flatten()
            .map(|p| p.items.len() as u32);
            RunRow {
                id: r.id as f64,
                started_ms: r.started_ms as f64,
                meeting: titles.get(&r.subject).cloned(),
                error: r.error.clone().filter(|_| failed),
                last_line: r
                    .log_path
                    .as_deref()
                    .filter(|_| failed)
                    .and_then(|l| last_line(std::path::Path::new(l))),
                has_log: r
                    .log_path
                    .as_deref()
                    .is_some_and(|l| std::path::Path::new(l).is_file()),
                prepared,
                status: r.status,
                trigger: r.trigger,
            }
        })
        .collect())
}

/// "Verlauf" in a workflow's panel: its last runs, newest first. `name`
/// is the hook's name (`sokki-tasks` for Sokki's own).
#[tauri::command]
#[specta::specta]
pub async fn workflows_runs(app: AppHandle, name: String) -> Result<Vec<RunRow>, String> {
    blocking(move || runs(&app, &name)).await
}

/// Opens a run's log ("Protokoll" in the panel's "Verlauf"): run `run` of
/// workflow `name`, or its last run.
#[tauri::command]
#[specta::specta]
pub async fn workflows_open_log(
    app: AppHandle,
    name: String,
    run: Option<f64>,
) -> Result<(), String> {
    blocking(move || {
        let log = tools::runs(&paths(&app), Some(name.as_str()), HISTORY)
            .map_err(|e| format!("{e:#}"))?
            .into_iter()
            .find(|r| run.is_none_or(|id| r.id as f64 == id))
            .and_then(|r| r.log_path)
            .ok_or("no log yet")?;
        use tauri_plugin_opener::OpenerExt;
        app.opener()
            .open_path(log, None::<&str>)
            .map_err(|e| e.to_string())
    })
    .await
}

/// "Aufgaben abarbeiten lassen" on or off, with `agent` ("claude",
/// "codex", "opencode", "antigravity").
#[tauri::command]
#[specta::specta]
pub async fn workflows_set_tasks(
    app: AppHandle,
    on: bool,
    agent: String,
) -> Result<WorkflowsView, String> {
    blocking(move || {
        let kind = kind_of(&agent)?;
        workflows::set_tasks(&hooks::default_config_dir(), on, kind)
            .map_err(|e| format!("{e:#}"))?;
        log::info!(
            "Workflows: tasks {} with {}",
            if on { "on" } else { "off" },
            kind.label()
        );
        view(&app)
    })
    .await
}

/// What happens to a prepared item: "send" (a mail: Sokki sends it),
/// "open" (a file: opened, stays waiting), "done", "drop".
#[tauri::command]
#[specta::specta]
pub async fn workflows_item(
    app: AppHandle,
    meeting_id: String,
    item_id: String,
    action: String,
) -> Result<WorkflowsView, String> {
    blocking(move || {
        let data = data_dir(&app)?;
        let p = tasks::load(&data, &meeting_id).map_err(|e| format!("{e:#}"))?;
        let item = p
            .items
            .iter()
            .find(|i| i.id == item_id)
            .cloned()
            .ok_or("item not found")?;
        match action.as_str() {
            "send" => {
                if item.kind != tasks::Kind::Mail {
                    return Err("not a mail".into());
                }
                #[cfg(meetings)]
                crate::meeting::mail::send_prepared(&app, &item.to, &item.subject, &item.body)?;
                #[cfg(not(meetings))]
                return Err("Sending mail works on the Mac only".into());
                #[allow(unreachable_code)]
                {
                    tasks::decide(&data, &meeting_id, &item_id, tasks::Status::Done)
                        .map_err(|e| format!("{e:#}"))?;
                }
            }
            "open" => {
                let f =
                    tasks::file_path(&data, &meeting_id, &item).map_err(|e| format!("{e:#}"))?;
                use tauri_plugin_opener::OpenerExt;
                app.opener()
                    .open_path(f.to_string_lossy(), None::<&str>)
                    .map_err(|e| e.to_string())?;
            }
            "done" => {
                tasks::decide(&data, &meeting_id, &item_id, tasks::Status::Done)
                    .map_err(|e| format!("{e:#}"))?;
            }
            "drop" => {
                tasks::decide(&data, &meeting_id, &item_id, tasks::Status::Dropped)
                    .map_err(|e| format!("{e:#}"))?;
            }
            other => return Err(format!("unknown action {other:?}")),
        }
        log::info!(
            "Workflows: item {action} ({})",
            serde_json::to_string(&item.kind).unwrap_or_default()
        );
        view(&app)
    })
    .await
}

/// What "Aufgaben abarbeiten lassen" did for one meeting: the
/// "Workflows" section of its note.
#[derive(Debug, Clone, Serialize, Type)]
pub struct MeetingRun {
    /// "Claude Code", "Codex", …
    pub agent: String,
    /// When the agent finished, RFC 3339.
    pub at: String,
    /// The prepared items' titles, waiting ones first.
    pub items: Vec<RunItem>,
    /// Where one click continues ("Claude", "Codex", "OpenCode",
    /// "T3 Code", "Terminal"); None: it can't (no session kept, the
    /// agent or T3 Code is gone).
    pub continue_in: Option<String>,
}

/// One thing a run prepared, in the meeting's "Workflows" bar.
#[derive(Debug, Clone, Serialize, Type)]
pub struct RunItem {
    pub title: String,
    /// "waiting", "done" or "dropped".
    pub status: String,
}

/// Where one click on meeting `p` continues, and how.
enum Continue {
    T3(PathBuf),
    Target(meeting_core::cli_llm::ResumeTarget),
}

fn continue_of(app: &AppHandle, p: &tasks::Prepared) -> Option<(String, Continue)> {
    use sokki_engine::workflows::handoff::{self, Place};
    // macOS only: elsewhere a terminal session is a `.command` script for
    // Terminal, and the agents' apps and T3 Code open by bundle ID. Not
    // offered rather than a button that can't work (Windows, Linux).
    if !cfg!(target_os = "macos") {
        return None;
    }
    let place = Place::from_setting(
        &crate::settings::get_settings(app)
            .meetings
            .tasks_continue_in,
    );
    if place == Place::T3 {
        return handoff::find_t3().map(|t| ("T3 Code".to_string(), Continue::T3(t)));
    }
    let kind = handoff::kind_of(p)?;
    let session = p.session.as_deref()?;
    let binary = sokki_engine::llm::find_cli(kind, "")?;
    let dir = tasks::meeting_dir(&data_dir(app).ok()?, &p.meeting_id).ok()?;
    let account = p.account.as_deref().map(std::path::Path::new);
    let target = meeting_core::cli_llm::resume_target(kind, &binary, session, &dir, account);
    let label = match &target {
        meeting_core::cli_llm::ResumeTarget::Command { terminal: true, .. } => "Terminal",
        _ => match kind {
            CliKind::Claude => "Claude",
            other => other.label(),
        },
    };
    Some((label.to_string(), Continue::Target(target)))
}

/// The "Workflows" section of meeting `meeting_id`'s note; None: nothing
/// ran for it.
#[tauri::command]
#[specta::specta]
pub async fn workflows_meeting(
    app: AppHandle,
    meeting_id: String,
) -> Result<Option<MeetingRun>, String> {
    blocking(move || {
        let data = data_dir(&app)?;
        let Ok(p) = tasks::load(&data, &meeting_id) else {
            return Ok(None);
        };
        let status = |s: tasks::Status| {
            serde_json::to_value(s)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default()
        };
        let mut items: Vec<RunItem> = p
            .items
            .iter()
            .map(|i| RunItem {
                title: if i.title.is_empty() {
                    i.task.clone()
                } else {
                    i.title.clone()
                },
                status: status(i.status),
            })
            .collect();
        items.sort_by_key(|i| i.status != "waiting");
        Ok(Some(MeetingRun {
            agent: p.agent.clone(),
            at: p.at.clone(),
            items,
            continue_in: continue_of(&app, &p).map(|(l, _)| l),
        }))
    })
    .await
}

/// "Weiter in …": opens what the agent prepared for meeting `meeting_id`
/// in the person's own agent app (its session) or in a new T3 Code
/// thread. Sokki is only the gateway (Robin 2026-12-14).
#[tauri::command]
#[specta::specta]
pub async fn workflows_continue(app: AppHandle, meeting_id: String) -> Result<(), String> {
    blocking(move || {
        let started = std::time::Instant::now();
        let data = data_dir(&app)?;
        let p = tasks::load(&data, &meeting_id).map_err(|e| format!("{e:#}"))?;
        let (label, how) = continue_of(&app, &p).ok_or("nothing to continue")?;
        // Test mode opens nothing of the person's (their T3 Code, Claude,
        // Terminal): it only says where it would continue. A stage test
        // that means it sets SOKKI_TEST_CONTINUE=1.
        if crate::test_mic::active() && std::env::var_os("SOKKI_TEST_CONTINUE").is_none() {
            log::info!("Test mode: would continue in {label}");
            return Ok(());
        }
        match how {
            Continue::T3(t3) => {
                let lang = crate::settings::get_settings(&app).app_language;
                sokki_engine::workflows::handoff::start_in_t3(&t3, &data, &meeting_id, &lang)
                    .map_err(|e| format!("{e:#}"))?;
                open_app_by_id(&app, "com.t3tools.t3code")?;
            }
            Continue::Target(meeting_core::cli_llm::ResumeTarget::Url(url)) => {
                use tauri_plugin_opener::OpenerExt;
                app.opener()
                    .open_url(url, None::<&str>)
                    .map_err(|e| e.to_string())?;
            }
            Continue::Target(meeting_core::cli_llm::ResumeTarget::Command {
                program,
                args,
                cwd,
                env,
                terminal,
            }) => {
                if terminal {
                    // Outside the meeting's folder: the next agent there
                    // reads its files as drafts (second review 17.12.2026).
                    if let Ok(old) = tasks::meeting_dir(&data, &meeting_id) {
                        tasks::tidy(&old);
                    }
                    let dir = std::env::temp_dir()
                        .join("sokki-continue")
                        .join(&meeting_id);
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    let script = sokki_engine::workflows::handoff::terminal_script(
                        &dir, &program, &args, &cwd, &env,
                    )
                    .map_err(|e| format!("{e:#}"))?;
                    use tauri_plugin_opener::OpenerExt;
                    app.opener()
                        .open_path(script.to_string_lossy(), Some("Terminal"))
                        .map_err(|e| e.to_string())?;
                } else {
                    // The default login, unless the run named another
                    // (a CLAUDE_CONFIG_DIR Sokki was started with is not it).
                    let mut cmd = std::process::Command::new(&program);
                    // A fresh run of the agent, also when Sokki was started
                    // from inside Claude Code (its session variables).
                    for v in meeting_core::cli_llm::CLAUDE_SESSION_VARS {
                        cmd.env_remove(v);
                    }
                    // Windows: no console window flashing for the agent CLI.
                    meeting_core::cli_llm::no_window(&mut cmd);
                    let mut child = cmd
                        .args(&args)
                        .env_remove("CLAUDE_CONFIG_DIR")
                        .envs(env)
                        .current_dir(&cwd)
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::piped())
                        .spawn()
                        .map_err(|e| format!("{}: {e}", program.display()))?;
                    // `claude --resume <id> --desktop` hands over to the app
                    // and ends; one that fails (no such session, a CLI too
                    // old for --desktop) says why, and the click shows it.
                    let started = std::time::Instant::now();
                    loop {
                        match child.try_wait().map_err(|e| e.to_string())? {
                            Some(st) if st.success() => break,
                            Some(st) => {
                                let mut why = String::new();
                                if let Some(mut e) = child.stderr.take() {
                                    use std::io::Read;
                                    let _ = e.read_to_string(&mut why);
                                }
                                let why = why.trim().lines().last().unwrap_or("").to_string();
                                log::warn!("Workflows: continuing in {label} failed ({st}): {why}");
                                return Err(if why.is_empty() {
                                    format!("{} {st}", program.display())
                                } else {
                                    why
                                });
                            }
                            None if started.elapsed() >= std::time::Duration::from_secs(5) => {
                                // Still running: reaped (and logged) when it ends.
                                std::thread::spawn(move || {
                                    if let Ok(st) = child.wait() {
                                        if !st.success() {
                                            log::warn!("Workflows: continuing ended with {st}");
                                        }
                                    }
                                });
                                break;
                            }
                            None => std::thread::sleep(std::time::Duration::from_millis(50)),
                        }
                    }
                }
            }
        }
        log::info!(
            "Workflows: continued in {label} ({} ms)",
            started.elapsed().as_millis()
        );
        Ok(())
    })
    .await
}

/// Opens the app with bundle id `id` (the person clicked "Weiter in …").
/// Test mode gets here only when a stage test asks for it
/// (`SOKKI_TEST_CONTINUE`, [`workflows_continue`]).
fn open_app_by_id(_app: &AppHandle, id: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .args(["-b", id])
        .status()
        .map_err(|e| e.to_string())
        .and_then(|s| {
            s.success()
                .then_some(())
                .ok_or_else(|| format!("{id} is not installed"))
        })
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ChatMsg {
    /// "user" or "agent".
    pub role: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct WorkflowCard {
    pub name: String,
    pub title: String,
    pub when: String,
    pub then: String,
    pub data_to: Vec<String>,
    pub tested: bool,
    pub test_summary: String,
    pub on: String,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct ChatReply {
    pub text: String,
    pub card: Option<WorkflowCard>,
    pub agent: String,
    pub seconds: f64,
}

/// `sokki` inside the app, for hooks (`$SOKKI_BIN`) and the agents' PATH.
pub fn sokki_bin(app: &AppHandle) -> Option<PathBuf> {
    let p = plain_path(app.path().resource_dir().ok()?)
        .join("resources")
        .join("bin")
        .join(if cfg!(windows) { "sokki.exe" } else { "sokki" });
    p.is_file().then_some(p)
}

/// Windows: Tauri's folders come as `\\?\C:\…`; cmd.exe, Git Bash and many
/// programs don't take that form in PATH or $SOKKI_BIN (the runner's PATH
/// got `\\?\C:\…\resources\bin`, 2026-12-10). The plain `C:\…` instead.
fn plain_path(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy().into_owned();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    p
}

/// One turn of "Neuer Workflow": the agent writes or changes one hook
/// (switched off) and tests it. `about`: the workflow whose panel the chat
/// is in (its hook: `sokki-tasks` or an own hook's name); None: a new one.
#[tauri::command]
#[specta::specta]
pub async fn workflows_chat(
    app: AppHandle,
    messages: Vec<ChatMsg>,
    agent: String,
    about: Option<String>,
) -> Result<ChatReply, String> {
    blocking(move || {
        let about = about.as_deref();
        let kind = kind_of(&agent)?;
        let binary = sokki_engine::llm::find_cli(kind, "")
            .ok_or_else(|| format!("{} is not installed", kind.label()))?;
        let bin = sokki_bin(&app);
        let sokki_dir = bin
            .as_ref()
            .and_then(|b| b.parent().map(|d| d.to_path_buf()));
        let lang = crate::settings::get_settings(&app).app_language;
        let language = if lang.to_lowercase().starts_with("de") {
            "German"
        } else {
            "the language the person writes in"
        };
        let msgs: Vec<chat::Msg> = messages
            .into_iter()
            .map(|m| chat::Msg {
                role: m.role,
                text: m.text,
            })
            .collect();
        let started = std::time::Instant::now();
        let r = chat::turn(
            &hooks::default_config_dir(),
            &msgs,
            &chat::Builder {
                about,
                kind,
                binary: &binary,
                model: sokki_engine::llm::default_cli_model(kind),
                sokki_dir: sokki_dir.as_deref(),
                language,
                timeout: Duration::from_secs(10 * 60),
            },
        )
        .map_err(|e| format!("{e:#}"))?;
        log::info!(
            "Workflows: chat turn with {} in {:.1} s, {}",
            kind.label(),
            started.elapsed().as_secs_f64(),
            if r.card.is_some() {
                "a workflow"
            } else {
                "no workflow yet"
            }
        );
        Ok(ChatReply {
            text: r.text,
            card: r.card.map(|c| WorkflowCard {
                name: c.name,
                title: c.title,
                when: c.when,
                then: c.then,
                data_to: c.data_to,
                tested: c.tested,
                test_summary: c.test_summary,
                on: c.on,
            }),
            agent: r.agent,
            seconds: r.seconds,
        })
    })
    .await
}

/// Sokki's skill (docs/skills/sokki), as shipped with this build.
const SKILL: &str = include_str!("../../../docs/skills/sokki/SKILL.md");

/// Puts Sokki's skill where the person's AI tools look for skills
/// (Claude Code: ~/.claude/skills, Codex: ~/.codex/skills), so they know
/// the `sokki` command and how to write hooks. Returns where it went.
#[tauri::command]
#[specta::specta]
pub async fn workflows_install_skill() -> Result<Vec<String>, String> {
    blocking(|| {
        let home = crate::utils::home_dir().ok_or("no home folder")?;
        let mut out = Vec::new();
        for base in [".claude", ".codex"] {
            if !home.join(base).is_dir() {
                continue;
            }
            let dir = home.join(base).join("skills").join("sokki");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let f = dir.join("SKILL.md");
            std::fs::write(&f, SKILL).map_err(|e| e.to_string())?;
            out.push(f.to_string_lossy().into_owned());
        }
        if out.is_empty() {
            return Err(format!(
                "Neither Claude Code nor Codex is set up on this {}",
                if cfg!(windows) { "PC" } else { "Mac" }
            ));
        }
        log::info!("Workflows: skill installed in {} place(s)", out.len());
        Ok(out)
    })
    .await
}

#[cfg(test)]
mod plain_path_tests {
    use super::plain_path;
    use std::path::PathBuf;

    #[test]
    fn drops_the_long_path_prefix() {
        let p = |s: &str| plain_path(PathBuf::from(s));
        assert_eq!(
            p(r"\\?\C:\Users\a\Sokki"),
            PathBuf::from(r"C:\Users\a\Sokki")
        );
        assert_eq!(
            p(r"\\?\UNC\server\share\Sokki"),
            PathBuf::from(r"\\server\share\Sokki")
        );
        assert_eq!(
            p("/Applications/Sokki.app"),
            PathBuf::from("/Applications/Sokki.app")
        );
    }
}
