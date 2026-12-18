//! Two Claude Code subscriptions on one Mac: the default login and a second
//! config folder (`CLAUDE_CONFIG_DIR`, as T3 Code runs a second Claude
//! instance). Against `scripts/fake-llm-cli`, whose mode file in each
//! folder makes that login answer or hit its limit. Own test binary: the
//! logins are set once per process.

use std::path::{Path, PathBuf};

use meeting_core::cli_llm::{
    self, account_limited_until, auth_status, clear_limit, limited_until, set_claude_dirs,
    writing_account, CliError, CliFailure, CliKind, CliRequest, Waiting,
};
use std::time::Duration;

struct Setup {
    root: PathBuf,
}

impl Setup {
    /// `default_mode` for the default login (the mode file next to the
    /// fake), `second_mode` for the second config folder.
    fn new(tag: &str, default_mode: &str, second_mode: &str) -> Setup {
        let root =
            std::env::temp_dir().join(format!("sokki-two-logins-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::create_dir_all(root.join("second")).unwrap();
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fake-llm-cli");
        std::fs::copy(&script, root.join("bin/claude")).unwrap();
        std::fs::write(root.join("bin/fake-cli-mode"), default_mode).unwrap();
        std::fs::write(root.join("second/fake-cli-mode"), second_mode).unwrap();
        std::fs::write(root.join("second/fake-email"), "second@example.com").unwrap();
        Setup { root }
    }
    fn bin(&self) -> PathBuf {
        self.root.join("bin/claude")
    }
    fn second(&self) -> PathBuf {
        self.root.join("second")
    }
    fn set_mode(&self, which: &str, mode: &str) {
        let f = match which {
            "default" => self.root.join("bin/fake-cli-mode"),
            _ => self.root.join("second/fake-cli-mode"),
        };
        std::fs::write(f, mode).unwrap();
    }
    /// The logins the prompts ran under, in order ("default" or the folder).
    fn asked(&self) -> Vec<String> {
        std::fs::read_to_string(self.root.join("bin/calls.log"))
            .unwrap_or_default()
            .lines()
            .filter(|l| l.contains(" -p "))
            .map(|l| {
                if l.contains(" @login=") {
                    "second".into()
                } else {
                    "default".into()
                }
            })
            .collect()
    }
    fn ask(&self) -> anyhow::Result<cli_llm::CliAnswer> {
        cli_llm::run(&CliRequest {
            session: None,
            kind: CliKind::Claude,
            binary: &self.bin(),
            model: "sonnet",
            system: "Answer briefly.",
            prompt: "A made-up test question.",
            schema: None,
            timeout: Duration::from_secs(30),
            background: false,
            agent: None,
            web_search: false,
        })
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn cli_error(e: &anyhow::Error) -> CliError {
    e.chain()
        .find_map(|c| c.downcast_ref::<CliError>())
        .cloned()
        .unwrap_or_else(|| panic!("not a CLI error: {e:#}"))
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

// One test: the logins are global to the process.
#[test]
fn the_second_subscription_writes_while_the_first_is_at_its_limit() {
    let s = Setup::new("switch", "limit", "ok");
    let bin = s.bin();
    set_claude_dirs(vec![s.second()]);

    // Each login is asked about itself, with its own address.
    let second = auth_status(CliKind::Claude, &bin, Some(&s.second())).unwrap();
    assert!(second.logged_in);
    assert_eq!(second.email.as_deref(), Some("second@example.com"));
    assert_eq!(
        auth_status(CliKind::Claude, &bin, None)
            .unwrap()
            .email
            .as_deref(),
        Some("you@example.com")
    );

    // 1. The default login hits its limit; the same request goes to the
    //    second one, which answers. No error reaches the host.
    let a = s.ask().expect("the second login answers");
    assert_eq!(a.text, "Fake meeting about the test");
    assert_eq!(s.asked(), ["default", "second"]);
    let until = account_limited_until(&bin, None).expect("the default login rests");
    assert!((until - now() - 3600).abs() <= 90, "its own reset: {until}");
    assert_eq!(account_limited_until(&bin, Some(&s.second())), None);
    assert_eq!(
        limited_until(CliKind::Claude, &bin),
        None,
        "the CLI doesn't rest"
    );
    assert_eq!(
        writing_account(CliKind::Claude, &bin),
        Some(Some(s.second()))
    );

    // 2. The next requests go straight to the second login: the first one
    //    isn't started while its limit holds.
    for _ in 0..2 {
        s.ask().unwrap();
    }
    assert_eq!(s.asked(), ["default", "second", "second", "second"]);

    // 3. Dictation cleanup's process started ahead runs under the second
    //    login too.
    let req = CliRequest {
        session: None,
        kind: CliKind::Claude,
        binary: &bin,
        model: "sonnet",
        system: "Clean up.",
        prompt: "",
        schema: None,
        timeout: Duration::from_secs(30),
        background: false,
        agent: None,
        web_search: false,
    };
    let w = Waiting::start(&req).unwrap();
    assert!(w.ask("made-up words", Duration::from_secs(30)).is_ok());
    let log = std::fs::read_to_string(s.root.join("bin/calls.log")).unwrap();
    let started_ahead = log.lines().rfind(|l| l.contains("--input-format")).unwrap();
    assert!(started_ahead.contains(" @login="), "{started_ahead}");

    // 4. The second login hits its limit as well: now the CLI rests, until
    //    the first of the two resets, and the host hears it once (not held).
    s.set_mode("second", "limit_vague");
    let e = cli_error(&s.ask().unwrap_err());
    assert_eq!(e.failure, CliFailure::Limit);
    assert!(!e.held, "hit now, so the host is told: {e}");
    let second_until = account_limited_until(&bin, Some(&s.second())).unwrap();
    // No reset named: 30 min, earlier than the default login's hour.
    assert!((second_until - now() - 30 * 60).abs() <= 90);
    assert_eq!(e.resets_at, Some(second_until.min(until)));
    assert_eq!(limited_until(CliKind::Claude, &bin), Some(second_until));
    assert_eq!(writing_account(CliKind::Claude, &bin), None);

    // 5. While both rest nothing is started; every job gets the held limit
    //    at once (the host's built-in model writes).
    let before = s.asked().len();
    let e = cli_error(&s.ask().unwrap_err());
    assert!(e.held);
    assert_eq!(e.failure, CliFailure::Limit);
    assert_eq!(s.asked().len(), before);
    assert!(Waiting::start(&req).is_err_and(|e| cli_error(&e).held));

    // 6. "Try now" clears both; an answer from a login clears only its own.
    s.set_mode("default", "ok");
    assert!(clear_limit(&bin));
    s.ask().unwrap();
    assert_eq!(s.asked().last().map(String::as_str), Some("default"));
    assert_eq!(writing_account(CliKind::Claude, &bin), Some(None));

    // 7. A started-ahead process whose login hits its limit while it waits
    //    hands its request to the other login.
    s.set_mode("second", "ok");
    s.set_mode("default", "limit");
    let w = Waiting::start(&req).unwrap();
    let a = w.ask("made-up words", Duration::from_secs(30)).unwrap();
    assert_eq!(a.text, "Fake meeting about the test");
    let tail: Vec<String> = s.asked().into_iter().rev().take(2).collect();
    assert_eq!(tail, ["second", "default"]);

    // 8. A signed-out second login is skipped like a full one, but nothing
    //    rests: the default answers once it can.
    clear_limit(&bin);
    s.set_mode("default", "ok");
    s.set_mode("second", "logged_out");
    s.ask().unwrap();
    assert_eq!(s.asked().last().map(String::as_str), Some("default"));

    set_claude_dirs(Vec::new());
}
