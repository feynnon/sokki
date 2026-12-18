//! Continuing what "Aufgaben abarbeiten lassen" prepared, in the person's
//! own agent app. Robin (2026-12-14): "das was Claude vorbereitet sollte
//! dann doch in Claude, oder t3code oder whatever nachbearbeitet werden...
//! nicht bei uns. Wir sind nur das Gateway!"
//!
//! Two places (`meetings.tasks_continue_in`):
//! - "" (default): the agent's own app, resuming the run's session
//!   (`meeting_core::cli_llm::resume_target`).
//! - "t3": a new thread in T3 Code, in the meeting's workflow folder, that
//!   starts from what the agent left there. T3 Code has no link to an
//!   existing thread (its `t3code://` scheme only pairs and signs in), so
//!   the thread is started at the click, with the person's T3 rights.
//!
//! Research: docs/research/agent-handoff-2026-12.md.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::tasks::{self, Prepared};
use meeting_core::cli_llm::CliKind;

/// Where the person continues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The agent's own app, with the run's session.
    Agent,
    /// A new thread in T3 Code.
    T3,
}

impl Place {
    /// The place `meetings.tasks_continue_in` names ("t3"; anything else:
    /// the agent's own app).
    pub fn from_setting(s: &str) -> Place {
        match s.trim() {
            "t3" => Place::T3,
            _ => Place::Agent,
        }
    }
}

/// The agent a run was made with, from `Prepared::agent_id`; runs from
/// before 14.12. name only the label.
pub fn kind_of(p: &Prepared) -> Option<CliKind> {
    if !p.agent_id.is_empty() {
        return tasks::agent_kind(&p.agent_id);
    }
    match p.agent.as_str() {
        "Codex" => Some(CliKind::Codex),
        "Claude Code" => Some(CliKind::Claude),
        _ => None,
    }
}

/// The `t3` command: T3 Code writes it to `~/.t3/bin/t3` (and links it
/// into `~/.local/bin`). Tests: only `SOKKI_CLI_DIRS`.
pub fn find_t3() -> Option<PathBuf> {
    let ok = |p: &Path| p.is_file();
    if let Some(dirs) = std::env::var_os("SOKKI_CLI_DIRS").filter(|d| !d.is_empty()) {
        return std::env::split_paths(&dirs)
            .map(|d| d.join("t3"))
            .find(|p| ok(p));
    }
    let home = meeting_core::cli_llm::home_dir();
    let mut dirs = vec![home.join(".t3/bin"), home.join(".local/bin")];
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    dirs.push("/opt/homebrew/bin".into());
    dirs.push("/usr/local/bin".into());
    dirs.into_iter().map(|d| d.join("t3")).find(|p| ok(p))
}

/// What T3 Code's new thread starts with: where the prepared work is and
/// what to do with it. In the app's language (German or English).
pub fn t3_message(dir: &Path, p: &Prepared, lang: &str) -> String {
    let dir = dir.display();
    let de = lang.to_lowercase().starts_with("de");
    let waiting = p
        .items
        .iter()
        .filter(|i| i.status == tasks::Status::Waiting)
        .count();
    if de {
        format!(
            "Nach dem Meeting „{title}“ hat {agent} im Hintergrund Aufgaben \
             vorbereitet ({waiting} offen). Alles liegt in {dir}: \
             {file} beschreibt jede Aufgabe, die Dateien daneben sind die \
             Entwürfe. Lies es, zeig mir kurz, was offen ist, und mach mit mir \
             weiter. Schick nichts ohne mein OK.",
            title = p.title,
            agent = p.agent,
            file = tasks::PREPARED,
        )
    } else {
        format!(
            "After the meeting \"{title}\", {agent} prepared tasks in the \
             background ({waiting} open). Everything is in {dir}: {file} \
             describes each task, the files next to it are the drafts. Read \
             it, show me briefly what's open, and let's continue. Send nothing \
             without my OK.",
            title = p.title,
            agent = p.agent,
            file = tasks::PREPARED,
        )
    }
}

/// The model T3 Code starts new threads with when a project has none
/// (`fallbackModelSelection` in its settings): `(provider instance, model)`.
/// A project added by `t3 project add` has no default, and `t3 thread
/// start` refuses without one (tested 14.12.2026).
pub fn t3_model(t3_home: &Path) -> Option<(String, String)> {
    let text = std::fs::read_to_string(t3_home.join("userdata/settings.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let m = v.get("fallbackModelSelection")?;
    let id = m.get("instanceId")?.as_str()?.trim();
    let model = m.get("model")?.as_str()?.trim();
    (!id.is_empty() && !model.is_empty()).then(|| (id.to_string(), model.to_string()))
}

/// T3 Code's data folder: `$T3CODE_HOME`, else `~/.t3`.
pub fn t3_home() -> PathBuf {
    std::env::var_os("T3CODE_HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| meeting_core::cli_llm::home_dir().join(".t3"))
}

/// The arguments of `t3 thread start` for the meeting's folder. The
/// thread opens in the project's root (the workflow folder), so the
/// message names the meeting's folder.
pub fn t3_start_args(
    dir: &Path,
    p: &Prepared,
    lang: &str,
    model: Option<&(String, String)>,
) -> Vec<String> {
    let mut a: Vec<String> = vec![
        "thread".into(),
        "start".into(),
        dir.to_string_lossy().into_owned(),
        t3_message(dir, p, lang),
        "--title".into(),
        p.title.clone(),
    ];
    if let Some((provider, model)) = model {
        a.extend([
            "--provider".into(),
            provider.clone(),
            "--model".into(),
            model.clone(),
        ]);
    }
    a.push("--json".into());
    a
}

/// The thread id in `t3 thread start --json`'s output.
pub fn t3_thread_id(stdout: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).ok()?;
    ["threadId", "thread_id", "id"]
        .iter()
        .find_map(|k| v.get(*k).and_then(|x| x.as_str()))
        .map(str::to_string)
}

/// Starts the T3 Code thread for meeting `meeting_id` and returns its id.
/// The first time, the workflow folder becomes a T3 project ("Sokki").
pub fn start_in_t3(t3: &Path, data_dir: &Path, meeting_id: &str, lang: &str) -> Result<String> {
    let p = tasks::load(data_dir, meeting_id)?;
    let dir = tasks::meeting_dir(data_dir, meeting_id)?;
    tasks::tidy(&dir);
    let model = t3_model(&t3_home());
    let args = t3_start_args(&dir, &p, lang, model.as_ref());
    let said = |o: &std::process::Output| {
        format!(
            "{} {}",
            String::from_utf8_lossy(&o.stderr).trim(),
            String::from_utf8_lossy(&o.stdout).trim()
        )
        .trim()
        .to_string()
    };
    let run = |args: &[String]| -> Result<std::process::Output> {
        let mut cmd = Command::new(t3);
        cmd.args(args).current_dir(&dir);
        output_within(&mut cmd, T3_PATIENCE).with_context(|| format!("starting {}", t3.display()))
    };
    let mut out = run(&args)?;
    if !out.status.success() && said(&out).contains("No T3 Code project matches") {
        // Not a T3 project yet: add the folder all meetings live in, once.
        let root = dir.parent().context("no workflow folder")?;
        let add = run(&[
            "project".into(),
            "add".into(),
            root.to_string_lossy().into_owned(),
            "--title".into(),
            "Sokki".into(),
        ])?;
        if !add.status.success() {
            bail!("t3 project add failed: {}", said(&add));
        }
        out = run(&args)?;
    }
    if !out.status.success() {
        bail!("t3 thread start failed: {}", said(&out));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    t3_thread_id(&stdout).with_context(|| format!("no thread id in {stdout:?}"))
}

/// How long `t3` may take for one call: it waits for its server, which
/// may not answer (T3 Code closed, a sign-in pending). The person's click
/// gets an error then, not a button that spins for good.
const T3_PATIENCE: std::time::Duration = std::time::Duration::from_secs(30);

/// `cmd`'s output, or an error once `patience` has passed (it is stopped).
pub fn output_within(
    cmd: &mut Command,
    patience: std::time::Duration,
) -> Result<std::process::Output> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // Read on threads that hand their bytes over a channel: a server `t3`
    // started may keep the pipes open after `t3` itself ended.
    let read = |mut r: Option<Box<dyn Read + Send>>| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut b = Vec::new();
            if let Some(r) = r.as_mut() {
                let _ = r.read_to_end(&mut b);
            }
            let _ = tx.send(b);
        });
        rx
    };
    let out = read(
        child
            .stdout
            .take()
            .map(|o| Box::new(o) as Box<dyn Read + Send>),
    );
    let err = read(
        child
            .stderr
            .take()
            .map(|o| Box::new(o) as Box<dyn Read + Send>),
    );
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break st;
        }
        if started.elapsed() >= patience {
            let _ = child.kill();
            let _ = child.wait();
            bail!("no answer after {} s", patience.as_secs());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    // `t3` ended: what it wrote is in the pipe; a server it left holding
    // the pipe doesn't make the click wait.
    let left = |rx: std::sync::mpsc::Receiver<Vec<u8>>| {
        rx.recv_timeout(std::time::Duration::from_millis(500))
            .unwrap_or_default()
    };
    Ok(std::process::Output {
        status,
        stdout: left(out),
        stderr: left(err),
    })
}

/// A Terminal script in `dir` that continues the session: opening a
/// `.command` file runs it in Terminal without asking for control of
/// Terminal (an AppleScript `do script` would).
pub fn terminal_script(
    dir: &Path,
    program: &Path,
    args: &[String],
    cwd: &Path,
    env: &[(String, String)],
) -> Result<PathBuf> {
    let mut line = format!("cd {} && ", quote(&cwd.to_string_lossy()));
    for (k, v) in env {
        line.push_str(&format!("export {k}={} && ", quote(v)));
    }
    line.push_str(&format!("exec {}", quote(&program.to_string_lossy())));
    for a in args {
        line.push(' ');
        line.push_str(&quote(a));
    }
    let path = dir.join("continue.command");
    std::fs::write(&path, format!("#!/bin/sh\n{line}\n"))
        .with_context(|| path.display().to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(path)
}

/// `s` in single quotes for sh.
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prepared() -> Prepared {
        Prepared {
            v: 1,
            meeting_id: "m1".into(),
            title: "Projekt Kiefer".into(),
            at: "2026-12-14T10:00:00Z".into(),
            agent: "Claude Code".into(),
            model: String::new(),
            seconds: 1.0,
            items: Vec::new(),
            agent_id: "claude".into(),
            session: Some("abc".into()),
            account: None,
        }
    }

    #[test]
    fn the_place_comes_from_the_setting() {
        assert_eq!(Place::from_setting(""), Place::Agent);
        assert_eq!(Place::from_setting("t3"), Place::T3);
        assert_eq!(Place::from_setting("something"), Place::Agent);
    }

    #[test]
    fn the_agent_comes_from_its_id_or_old_label() {
        let mut p = prepared();
        assert_eq!(kind_of(&p), Some(CliKind::Claude));
        p.agent_id = "opencode".into();
        assert_eq!(kind_of(&p), Some(CliKind::OpenCode));
        p.agent_id = String::new();
        p.agent = "Codex".into();
        assert_eq!(kind_of(&p), Some(CliKind::Codex));
        p.agent = "Something".into();
        assert_eq!(kind_of(&p), None);
    }

    #[test]
    fn t3_starts_in_the_meetings_folder_with_its_title() {
        let p = prepared();
        let dir = Path::new("/d/workflows/m1");
        let a = t3_start_args(dir, &p, "de", None);
        assert_eq!(&a[..3], ["thread", "start", "/d/workflows/m1"]);
        assert!(a[3].contains("„Projekt Kiefer“"), "{}", a[3]);
        // The thread opens in the project's root: the message names the folder.
        assert!(a[3].contains("/d/workflows/m1"), "{}", a[3]);
        assert!(a[3].contains(tasks::PREPARED));
        assert_eq!(&a[4..], ["--title", "Projekt Kiefer", "--json"]);
        assert!(t3_message(dir, &p, "en").starts_with("After the meeting"));
        let m = ("claudeAgent".to_string(), "claude-sonnet-5-5".to_string());
        let a = t3_start_args(dir, &p, "en", Some(&m));
        assert_eq!(
            &a[6..],
            [
                "--provider",
                "claudeAgent",
                "--model",
                "claude-sonnet-5-5",
                "--json"
            ]
        );
    }

    #[test]
    fn t3s_model_comes_from_its_settings() {
        let d = std::env::temp_dir().join(format!("sokki-t3home-{}", std::process::id()));
        std::fs::create_dir_all(d.join("userdata")).unwrap();
        assert_eq!(t3_model(&d), None);
        std::fs::write(
            d.join("userdata/settings.json"),
            r#"{"fallbackModelSelection":{"instanceId":"codex","model":"gpt-5.5"}}"#,
        )
        .unwrap();
        assert_eq!(
            t3_model(&d),
            Some(("codex".to_string(), "gpt-5.5".to_string()))
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_call_that_hangs_is_stopped() {
        let started = std::time::Instant::now();
        let e = output_within(
            Command::new("/bin/sleep").arg("20"),
            std::time::Duration::from_millis(300),
        )
        .unwrap_err();
        assert!(e.to_string().contains("no answer"), "{e}");
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        let o = output_within(
            Command::new("/bin/echo").arg("hi"),
            std::time::Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout), "hi\n");
    }

    #[test]
    fn the_terminal_script_quotes_everything() {
        let d = std::env::temp_dir().join(format!("sokki-handoff-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = terminal_script(
            &d,
            Path::new("/bin/agy"),
            &["--conversation".into(), "it's".into()],
            Path::new("/a b"),
            &[],
        )
        .unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        assert_eq!(
            text,
            "#!/bin/sh\ncd '/a b' && exec '/bin/agy' '--conversation' 'it'\\''s'\n"
        );
        // A second Claude login: resumed under its folder.
        let f = terminal_script(
            &d,
            Path::new("/bin/claude"),
            &["--resume".into(), "abc".into()],
            Path::new("/m"),
            &[("CLAUDE_CONFIG_DIR".into(), "/h/.claude b".into())],
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&f).unwrap(),
            "#!/bin/sh\ncd '/m' && export CLAUDE_CONFIG_DIR='/h/.claude b' && exec '/bin/claude' '--resume' 'abc'\n"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_thread_id_is_read_from_json() {
        assert_eq!(
            t3_thread_id(r#"{"threadId":"t-1","projectId":"p"}"#).as_deref(),
            Some("t-1")
        );
        assert_eq!(t3_thread_id(r#"{"id":"t-2"}"#).as_deref(), Some("t-2"));
        assert_eq!(t3_thread_id("not json"), None);
    }
}
