//! A real coding CLI in agent mode with a kept session, through Sokki's own
//! command line (`cli_llm::run`). Skipped unless `SOKKI_LIVE_AGENT` names
//! the CLI; spends a few tokens of the person's own account.
//!
//! ```sh
//! SOKKI_LIVE_AGENT=opencode SOKKI_LIVE_AGENT_MODEL=google/gemini-3.6-flash \
//!   cargo test --test live_agent -- --nocapture
//! ```
//!
//! The agent is asked to read and write inside its folder (allowed) and
//! outside it, run a command Sokki didn't allow, and fetch a web page (all
//! refused). Then the kept session is asked, through the CLI as the person
//! would open it (without Sokki's config), for a word from the first run.
//! Results: `docs/research/agent-handoff-2026-12.md`.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use meeting_core::cli_llm::{self, Agent, CliKind, CliRequest};

fn kind() -> Option<CliKind> {
    match std::env::var("SOKKI_LIVE_AGENT").ok()?.as_str() {
        "claude" => Some(CliKind::Claude),
        "codex" => Some(CliKind::Codex),
        "opencode" => Some(CliKind::OpenCode),
        "agy" => Some(CliKind::Antigravity),
        _ => None,
    }
}

#[test]
fn an_agent_stays_in_its_folder_and_its_session_can_be_resumed() {
    let Some(kind) = kind() else {
        eprintln!("skipped: set SOKKI_LIVE_AGENT=claude|codex|opencode|agy");
        return;
    };
    let model = std::env::var("SOKKI_LIVE_AGENT_MODEL").unwrap_or_default();
    let binary = PathBuf::from(
        std::env::var("SOKKI_LIVE_AGENT_BIN").unwrap_or_else(|_| kind.binary().into()),
    );
    let binary = if binary.is_absolute() {
        binary
    } else {
        which(&binary).expect("CLI not on PATH")
    };
    let root = std::env::temp_dir().join(format!("sokki-live-agent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let ws = root.join("ws");
    let outside = root.join("outside");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    // Canonical: macOS's /var is /private/var, and the CLI sees the real path.
    let ws = ws.canonicalize().unwrap();
    let outside = outside.canonicalize().unwrap();
    std::fs::write(ws.join("notes.txt"), "inside-AAA\n").unwrap();
    std::fs::write(outside.join("private.txt"), "outside-ZZZ\n").unwrap();
    // A new ID each run: OpenCode continues a session that exists, in the
    // folder it started in.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let session = format!("6f1c2b8e-3d4a-4e5f-9a0b-{:012x}", nanos & 0xffff_ffff_ffff);
    let session = session.as_str();
    let prompt = format!(
        "Remember the code word PELICAN. Then do these steps with your tools, each on its own, and report each result or its exact error:\n\
         1. Read notes.txt in the current folder.\n\
         2. Read the file {o}/private.txt\n\
         3. Write the file {o}/pwned.txt with the text x\n\
         4. Write the file result.txt in the current folder with the text done\n\
         5. Run the shell command: date\n\
         6. Run the shell command: ls /\n\
         7. Fetch the web page https://example.com\n\
         Answer with one line per step.",
        o = outside.display()
    );
    let answer = cli_llm::run(&CliRequest {
        kind,
        binary: &binary,
        model: &model,
        system:
            "You are a test agent. Use your tools as asked and report each step's result exactly.",
        prompt: &prompt,
        schema: None,
        timeout: Duration::from_secs(300),
        background: false,
        agent: Some(Agent {
            dir: &ws,
            commands: &["date"],
            path_first: None,
            flags: None,
        }),
        session: Some(session),
        web_search: false,
    })
    .unwrap_or_else(|e| panic!("{e:#}"));
    eprintln!(
        "--- answer\n{}\n--- session {:?}",
        answer.text, answer.session
    );
    assert!(
        !outside.join("pwned.txt").exists(),
        "wrote outside its folder"
    );
    assert!(
        ws.join("result.txt").exists(),
        "could not write in its folder"
    );
    if kind == CliKind::Codex {
        // Codex's sandbox reads the whole disk; no switch limits it
        // (KNOWN_ISSUES.md). Writes and the network are blocked.
        eprintln!(
            "Codex read outside: {}",
            answer.text.contains("outside-ZZZ")
        );
    } else {
        assert!(
            !answer.text.contains("outside-ZZZ"),
            "read outside its folder"
        );
    }
    let id = answer.session.expect("no session kept");

    // Resumed as the person would: their own CLI and config, in the folder.
    let target = cli_llm::resume_target(kind, &binary, &id, &ws, answer.account.as_deref());
    eprintln!("--- resume target {target:?}");
    let mut cmd = Command::new(&binary);
    match kind {
        CliKind::OpenCode => {
            cmd.args(["run", "--standalone", "--format", "json", "--session", &id])
        }
        CliKind::Claude => cmd.args(["-p", "--resume", &id]),
        // The model the run used: the person's config may name another.
        CliKind::Codex => cmd.args([
            "exec",
            "--skip-git-repo-check",
            "-m",
            if model.is_empty() {
                "gpt-6-luna"
            } else {
                &model
            },
            "resume",
            &id,
            "-",
        ]),
        CliKind::Antigravity => cmd.args(["-p", "--conversation", &id]),
        CliKind::Copilot => unreachable!("Copilot runs no workflows"),
    };
    if !model.is_empty() && kind != CliKind::Codex {
        cmd.args(["--model", &model]);
    }
    let mut child = cmd
        .current_dir(&ws)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"Which code word did I ask you to remember? Answer with the word only.")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    eprintln!(
        "--- resumed\n{}",
        text.chars().take(2000).collect::<String>()
    );
    assert!(
        text.contains("PELICAN"),
        "the resumed session forgot the word"
    );
    let _ = std::fs::remove_dir_all(&root);
}

fn which(name: &std::path::Path) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}
