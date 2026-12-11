//! Runs one hook: `/bin/sh -c <run>` in the hooks folder, the event JSON on
//! stdin, `SOKKI_EVENT` and `SOKKI_ID` in the environment, stdout and
//! stderr into the run's log file.
//!
//! - A meeting outranks a hook: while one records or is processed the
//!   hook's processes are paused (SIGSTOP) and continue after it; paused
//!   time does not count towards the timeout. Windows has no SIGSTOP: there
//!   every thread of the hook's process tree is suspended and resumed
//!   (`SuspendThread`, as Sysinternals' PsSuspend does).
//! - At the timeout the hook's whole process group gets SIGTERM, then
//!   SIGKILL after a grace period (Windows: `taskkill /T /F`, its tree).
//! - On macOS it runs apart from Sokki, without Sokki's privacy grants
//!   ([`super::spawn`]).
//! - On Windows the shell is Git for Windows' `sh.exe` (Claude Code needs
//!   Git for Windows too), so the same `hooks.toml` and scripts work;
//!   without Git, `cmd.exe /C`.

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::config::Hook;
use super::event::HookEvent;
use super::Gate;

const POLL: Duration = Duration::from_millis(100);
const GRACE: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Ok,
    /// The exit code, or `None` when a signal ended it.
    Failed(Option<i32>),
    TimedOut,
    /// It could not start.
    Error(String),
}

impl Outcome {
    pub fn is_ok(&self) -> bool {
        *self == Outcome::Ok
    }

    pub fn status(&self) -> &'static str {
        match self {
            Outcome::Ok => "ok",
            Outcome::Failed(_) => "failed",
            Outcome::TimedOut => "timeout",
            Outcome::Error(_) => "error",
        }
    }

    pub fn exit_code(&self) -> Option<i32> {
        match self {
            Outcome::Ok => Some(0),
            Outcome::Failed(c) => *c,
            _ => None,
        }
    }

    /// For the notice and the log, in a few words.
    pub fn describe(&self, timeout: Duration) -> String {
        match self {
            Outcome::Ok => "done".into(),
            Outcome::Failed(Some(c)) => format!("exited with {c}"),
            Outcome::Failed(None) => "was stopped by a signal".into(),
            Outcome::TimedOut => format!("took longer than {} and was stopped", human(timeout)),
            Outcome::Error(e) => format!("could not start: {e}"),
        }
    }
}

pub fn human(d: Duration) -> String {
    let s = d.as_secs();
    match s {
        s if s >= 3600 && s % 3600 == 0 => format!("{} h", s / 3600),
        s if s >= 60 && s % 60 == 0 => format!("{} min", s / 60),
        s => format!("{s} s"),
    }
}

/// The shell a hook's `run` goes to, and its "run this" flag.
#[cfg(not(windows))]
pub fn shell() -> (String, &'static str) {
    ("/bin/sh".into(), "-c")
}

/// Windows: Git for Windows' `sh.exe`, else `cmd.exe /C`.
#[cfg(windows)]
pub fn shell() -> (String, &'static str) {
    match git_sh() {
        Some(sh) => (sh.to_string_lossy().into_owned(), "-c"),
        None => ("cmd.exe".into(), "/C"),
    }
}

/// Git for Windows' `sh.exe`: where Claude Code is told Git Bash is
/// (`CLAUDE_CODE_GIT_BASH_PATH`), the installer's folders, or next to a
/// `git.exe` on `PATH` (`<Git>\cmd\git.exe` → `<Git>\bin\sh.exe`).
#[cfg(windows)]
pub fn git_sh() -> Option<PathBuf> {
    let env_dir = |v: &str| {
        std::env::var_os(v)
            .filter(|x| !x.is_empty())
            .map(PathBuf::from)
    };
    let mut candidates = Vec::new();
    if let Some(dir) = env_dir("CLAUDE_CODE_GIT_BASH_PATH")
        .as_deref()
        .and_then(Path::parent)
    {
        candidates.push(dir.join("sh.exe"));
    }
    for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Some(pf) = env_dir(var) {
            candidates.push(pf.join("Git").join("bin").join("sh.exe"));
        }
    }
    if let Some(local) = env_dir("LOCALAPPDATA") {
        candidates.push(
            local
                .join("Programs")
                .join("Git")
                .join("bin")
                .join("sh.exe"),
        );
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            if dir.join("git.exe").is_file() {
                if let Some(root) = dir.parent() {
                    candidates.push(root.join("bin").join("sh.exe"));
                }
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Windows: the hook's whole tree, as a process group is on Unix.
#[cfg(windows)]
fn kill_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

/// Windows: pauses (or continues) the hook's process `root` and every
/// process it started, thread by thread. A child counts only if it started
/// after its parent, so a process id Windows reused for something else is
/// never paused. Returns how many threads it changed.
#[cfg(windows)]
fn pause_tree(root: u32, pause: bool) -> usize {
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, Thread32First, Thread32Next,
        PROCESSENTRY32W, TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD, THREADENTRY32,
    };
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, OpenThread, ResumeThread, SuspendThread,
        PROCESS_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME,
    };
    fn started(pid: u32) -> Option<u64> {
        // SAFETY: the handle is closed below; the out values are local.
        unsafe {
            let h: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let (mut c, mut e, mut k, mut u) = (
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
            );
            let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u);
            let _ = CloseHandle(h);
            ok.ok()?;
            Some(((c.dwHighDateTime as u64) << 32) | c.dwLowDateTime as u64)
        }
    }
    // SAFETY: snapshots are closed below; the entries are local and sized.
    unsafe {
        let mut tree = vec![(root, started(root).unwrap_or(0))];
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut pairs = Vec::new();
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snap, &mut e).is_ok();
            while more {
                pairs.push((e.th32ProcessID, e.th32ParentProcessID));
                more = Process32NextW(snap, &mut e).is_ok();
            }
            let _ = CloseHandle(snap);
            let mut i = 0;
            while i < tree.len() {
                let (parent, parent_started) = tree[i];
                for &(pid, ppid) in &pairs {
                    if ppid != parent || pid == parent || tree.iter().any(|t| t.0 == pid) {
                        continue;
                    }
                    if let Some(at) = started(pid).filter(|&at| at >= parent_started) {
                        tree.push((pid, at));
                    }
                }
                i += 1;
            }
        }
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) else {
            return 0;
        };
        let mut n = 0;
        let mut t = THREADENTRY32 {
            dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        let mut more = Thread32First(snap, &mut t).is_ok();
        while more {
            if tree.iter().any(|p| p.0 == t.th32OwnerProcessID) {
                if let Ok(h) = OpenThread(THREAD_SUSPEND_RESUME, false, t.th32ThreadID) {
                    let r = if pause {
                        SuspendThread(h)
                    } else {
                        ResumeThread(h)
                    };
                    if r != u32::MAX {
                        n += 1;
                    }
                    let _ = CloseHandle(h);
                }
            }
            more = Thread32Next(snap, &mut t).is_ok();
        }
        let _ = CloseHandle(snap);
        n
    }
}

/// Windows: `PATH` plus where the vendors' installers put CLIs, and the
/// folder of the app's own `sokki` (`SOKKI_BIN` from the host): the app may
/// have put it on the person's PATH only after it started.
#[cfg(windows)]
fn path_env(extra_env: &[(String, String)]) -> OsString {
    let home = meeting_core::cli_llm::home_dir();
    let mut parts: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    let sokki_dir = extra_env
        .iter()
        .find(|(k, _)| k == "SOKKI_BIN")
        .and_then(|(_, v)| Path::new(v).parent().map(Path::to_path_buf))
        .filter(|d| d.is_dir());
    for extra in meeting_core::cli_llm::extra_dirs(&home)
        .into_iter()
        .chain(sokki_dir)
    {
        if !parts.contains(&extra) {
            parts.push(extra);
        }
    }
    std::env::join_paths(parts).unwrap_or_default()
}

/// Folders added to `PATH`: an app started from the Finder gets only the
/// system folders, and hooks call `git`, `claude`, `sokki` and friends.
#[cfg(not(windows))]
fn path_env(_extra_env: &[(String, String)]) -> String {
    let mut parts: Vec<String> = std::env::var("PATH")
        .unwrap_or_else(|_| "/usr/bin:/bin:/usr/sbin:/sbin".into())
        .split(':')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    let home = std::env::var("HOME").unwrap_or_default();
    for extra in [
        format!("{home}/.local/bin"),
        "/opt/homebrew/bin".to_string(),
        "/usr/local/bin".to_string(),
    ] {
        if !parts.contains(&extra) {
            parts.push(extra);
        }
    }
    parts.join(":")
}

#[cfg(unix)]
fn signal_group(pgid: u32, sig: i32) {
    unsafe {
        libc::kill(-(pgid as i32), sig);
    }
}

/// Runs `hook` on `event` (already limited to its scope) and waits for it.
/// `gate` says whether a meeting needs the computer; `extra_env` comes from
/// the host (e.g. `SOKKI_NOTES_DIR`).
pub fn run(
    hook: &Hook,
    dir: &Path,
    event: &HookEvent,
    extra_env: &[(String, String)],
    gate: &dyn Fn() -> Gate,
    log_path: &Path,
) -> Outcome {
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut log = match std::fs::File::create(log_path) {
        Ok(f) => f,
        Err(e) => return Outcome::Error(format!("log file {}: {e}", log_path.display())),
    };
    let _ = writeln!(
        log,
        "# sokki hook {:?} on {} {} at {}\n# run: {}\n",
        hook.name,
        event.event,
        event.id,
        super::event::now(),
        hook.run
    );
    let mut env: Vec<(OsString, OsString)> = vec![
        ("PATH".into(), path_env(extra_env).into()),
        ("SOKKI_EVENT".into(), event.event.clone().into()),
        ("SOKKI_ID".into(), event.id.clone().into()),
        ("SOKKI_HOOK".into(), hook.name.clone().into()),
        ("SOKKI_HOOKS_DIR".into(), dir.as_os_str().to_owned()),
    ];
    if let Some(p) = &event.note_path {
        env.push(("SOKKI_NOTE_PATH".into(), p.clone().into()));
    }
    for (k, v) in extra_env {
        env.push((k.into(), v.into()));
    }
    let (program, flag) = shell();
    let spawned = super::spawn::spawn(&super::spawn::Spec {
        program: &program,
        args: &[flag, &hook.run],
        env: &env,
        cwd: dir,
        stdout: &log,
        stderr: &log,
    });
    let (mut child, mut stdin) = match spawned {
        Ok(c) => c,
        Err(e) => {
            let _ = writeln!(log, "# sokki: could not start: {e}");
            return Outcome::Error(e.to_string());
        }
    };
    let pgid = child.id();
    // Written from a thread: a hook that never reads stdin must not block
    // the runner, and a big payload must not fill the pipe.
    let json = event.to_json();
    std::thread::spawn(move || {
        let _ = stdin.write_all(json.as_bytes());
        let _ = stdin.write_all(b"\n");
    });

    let mut ran = Duration::ZERO;
    let mut last = Instant::now();
    let mut paused = false;
    let mut killed_at: Option<Instant> = None;
    let outcome = loop {
        match child.try_wait() {
            Ok(Some(exit)) => {
                if killed_at.is_some() {
                    break Outcome::TimedOut;
                }
                break if exit.success() {
                    Outcome::Ok
                } else {
                    Outcome::Failed(exit.code)
                };
            }
            Ok(None) => {}
            Err(e) => break Outcome::Error(e.to_string()),
        }
        let now = Instant::now();
        if !paused {
            ran += now - last;
        }
        last = now;
        if let Some(at) = killed_at {
            if now - at > GRACE {
                #[cfg(unix)]
                signal_group(pgid, libc::SIGKILL);
                child.kill();
            }
        } else if ran > hook.timeout {
            let _ = writeln!(log, "\n# sokki: stopped after {}", human(hook.timeout));
            #[cfg(unix)]
            {
                signal_group(pgid, libc::SIGTERM);
                signal_group(pgid, libc::SIGCONT);
            }
            #[cfg(windows)]
            kill_tree(pgid);
            #[cfg(not(unix))]
            child.kill();
            paused = false;
            killed_at = Some(now);
        } else {
            let busy = gate() != Gate::Free;
            if busy != paused {
                #[cfg(unix)]
                signal_group(pgid, if busy { libc::SIGSTOP } else { libc::SIGCONT });
                #[cfg(windows)]
                pause_tree(pgid, busy);
                let _ = writeln!(
                    log,
                    "\n# sokki: {} at {}",
                    if busy {
                        "paused for a meeting"
                    } else {
                        "continued"
                    },
                    super::event::now()
                );
                paused = busy;
            }
        }
        std::thread::sleep(POLL);
    };
    // After a timeout, children the hook left in its group (a backgrounded
    // `&`) go too. After a clean exit they may keep running: a hook may
    // start something on purpose.
    #[cfg(unix)]
    if outcome == Outcome::TimedOut {
        signal_group(pgid, libc::SIGKILL);
    }
    let _ = writeln!(
        log,
        "\n# sokki: {} after {}",
        outcome.describe(hook.timeout),
        human(Duration::from_secs(ran.as_secs()))
    );
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::config::{Hook, Match};
    use crate::hooks::event::{HookEvent, Meta, MEETING_NOTE_READY};
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::sync::Arc;

    fn hook(run: &str, timeout_ms: u64) -> Hook {
        Hook {
            name: "t".into(),
            on: MEETING_NOTE_READY.into(),
            run: run.into(),
            cron: None,
            before: None,
            matches: Match::default(),
            scope: vec![],
            timeout: Duration::from_millis(timeout_ms),
            enabled: true,
        }
    }

    fn dir(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("sokki-hooks-exec-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn event() -> HookEvent {
        HookEvent::meeting(MEETING_NOTE_READY, "m1", None, Meta::default())
    }

    #[test]
    fn stdin_env_and_exit_codes() {
        let d = dir("basic");
        let log = d.join("run.log");
        let free = || Gate::Free;
        let ok = run(
            &hook(
                "cat > got.json; echo \"$SOKKI_EVENT $SOKKI_ID $EXTRA\"",
                5000,
            ),
            &d,
            &event(),
            &[("EXTRA".into(), "x".into())],
            &free,
            &log,
        );
        assert_eq!(ok, Outcome::Ok);
        let got: HookEvent =
            serde_json::from_str(&std::fs::read_to_string(d.join("got.json")).unwrap()).unwrap();
        assert_eq!(got.id, "m1");
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(text.contains("meeting.note_ready m1 x"), "{text}");
        assert!(text.contains("# sokki: done"), "{text}");
        let failed = run(
            &hook("echo broken >&2; exit 3", 5000),
            &d,
            &event(),
            &[],
            &free,
            &log,
        );
        assert_eq!(failed, Outcome::Failed(Some(3)));
        assert!(std::fs::read_to_string(&log).unwrap().contains("broken"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_hook_that_never_reads_stdin_still_finishes() {
        let d = dir("nostdin");
        let free = || Gate::Free;
        let mut e = event();
        e.content.transcript = Some("x".repeat(1 << 20));
        let r = run(&hook("exit 0", 5000), &d, &e, &[], &free, &d.join("l.log"));
        assert_eq!(r, Outcome::Ok);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn timeout_kills_the_whole_group() {
        let d = dir("timeout");
        let free = || Gate::Free;
        let begun = Instant::now();
        // A child in the background that would outlive its shell.
        let r = run(
            &hook("(sleep 30; touch survived) & sleep 30", 300),
            &d,
            &event(),
            &[],
            &free,
            &d.join("l.log"),
        );
        assert_eq!(r, Outcome::TimedOut);
        assert!(
            begun.elapsed() < Duration::from_secs(5),
            "{:?}",
            begun.elapsed()
        );
        std::thread::sleep(Duration::from_millis(300));
        let ps = std::process::Command::new("pgrep")
            .args(["-f", "sleep 30; touch survived"])
            .output()
            .unwrap();
        assert!(ps.stdout.is_empty(), "a child outlived the timeout");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn pauses_while_a_meeting_records_and_the_pause_does_not_count() {
        let d = dir("pause");
        let gate = Arc::new(AtomicU8::new(0));
        let g = gate.clone();
        let check = move || match g.load(Ordering::SeqCst) {
            0 => Gate::Free,
            _ => Gate::Recording,
        };
        let flip = gate.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            flip.store(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(1500));
            flip.store(0, Ordering::SeqCst);
        });
        let begun = Instant::now();
        // 0.8 s of work with a 1.2 s timeout: only the paused 1.5 s
        // would push it over.
        let r = run(
            &hook("sleep 0.8", 1200),
            &d,
            &event(),
            &[],
            &check,
            &d.join("l.log"),
        );
        assert_eq!(r, Outcome::Ok);
        assert!(
            begun.elapsed() >= Duration::from_millis(1500),
            "{:?}",
            begun.elapsed()
        );
        let log = std::fs::read_to_string(d.join("l.log")).unwrap();
        assert!(
            log.contains("paused for a meeting") && log.contains("continued"),
            "{log}"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_command_fails_with_its_exit_code() {
        let d = dir("missing");
        let free = || Gate::Free;
        let r = run(
            &hook("./does-not-exist.sh", 5000),
            &d,
            &event(),
            &[],
            &free,
            &d.join("l.log"),
        );
        assert_eq!(r, Outcome::Failed(Some(127)));
        let _ = std::fs::remove_dir_all(&d);
    }
}
