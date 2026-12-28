//! Installing and signing in a CLI (`sokki_engine::cli_install`) against
//! `scripts/fake-cli-install` and `scripts/fake-llm-cli`: nothing is
//! downloaded, no browser opens, the CLIs on this Mac stay out of it
//! (`SOKKI_CLI_DIRS`). One test: the environment is the whole process's.

use std::path::Path;
use std::sync::Mutex;

use meeting_core::cli_llm::{logged_in, CliKind};
use sokki_engine::{cli_install, llm};

#[test]
fn install_then_sign_in_then_summarise() {
    let dir = std::env::temp_dir().join(format!("sokki-cli-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts");
    // A login folder from the shell that runs the test (an agent session, the
    // night run) would be passed on to the fake CLIs and show up in calls.log.
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    std::env::set_var("SOKKI_CLI_DIRS", &dir);
    std::env::set_var("SOKKI_CLI_INSTALL_SCRIPT", scripts.join("fake-cli-install"));

    // Nothing here yet.
    llm::forget_found(CliKind::Codex);
    assert!(llm::find_cli(CliKind::Codex, "").is_none());

    // A broken download is an error that says what the installer said.
    std::env::set_var("FAKE_CLI_INSTALL", "fail");
    let e = cli_install::install(CliKind::Codex, &|_| {}).unwrap_err();
    assert!(format!("{e:#}").contains("Connection reset"), "{e:#}");
    std::env::remove_var("FAKE_CLI_INSTALL");

    // Installed: found where the installer put it, signed out.
    let lines = Mutex::new(Vec::<String>::new());
    let path =
        cli_install::install(CliKind::Codex, &|l| lines.lock().unwrap().push(l.into())).unwrap();
    assert_eq!(path, dir.join("codex"));
    assert!(lines
        .lock()
        .unwrap()
        .iter()
        .any(|l| l.contains("installed")));
    assert_eq!(llm::find_cli(CliKind::Codex, ""), Some(path.clone()));
    assert_eq!(logged_in(CliKind::Codex, &path), Some(false));

    // A cancelled sign-in is an error.
    std::env::set_var("FAKE_CLI_LOGIN", "fail");
    assert!(cli_install::sign_in(CliKind::Codex, &path, &|_| {}).is_err());
    std::env::remove_var("FAKE_CLI_LOGIN");
    assert_eq!(logged_in(CliKind::Codex, &path), Some(false));

    // Signed in: the address came through, without anything after it.
    let url = Mutex::new(String::new());
    cli_install::sign_in(CliKind::Codex, &path, &|u| *url.lock().unwrap() = u.into()).unwrap();
    assert!(url
        .lock()
        .unwrap()
        .starts_with("https://auth.example.invalid/oauth/authorize"));
    assert_eq!(logged_in(CliKind::Codex, &path), Some(true));

    // And the summary goes through it.
    let found = llm::found_clis();
    assert!(found
        .iter()
        .any(|c| c.provider == "codex_cli" && c.logged_in == Some(true)));

    // Claude Code the same way (`claude auth login`).
    let claude = cli_install::install(CliKind::Claude, &|_| {}).unwrap();
    std::fs::write(dir.join("fake-cli-mode"), "logged_out").unwrap();
    assert_eq!(logged_in(CliKind::Claude, &claude), Some(false));
    cli_install::sign_in(CliKind::Claude, &claude, &|_| {}).unwrap();
    assert_eq!(logged_in(CliKind::Claude, &claude), Some(true));
    let calls = std::fs::read_to_string(dir.join("calls.log")).unwrap();
    assert!(calls.contains("codex login\n"), "{calls}");
    assert!(calls.contains("claude auth login --claudeai\n"), "{calls}");

    let _ = std::fs::remove_dir_all(&dir);
}
