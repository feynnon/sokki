//! Two Claude subscriptions, found the way the Mac app finds them: the
//! default login plus a T3 Code provider instance whose `homePath` is a
//! second config folder. The built-in model takes over only once both are
//! at their limit, and the host hears about it once. Against
//! `scripts/fake-llm-cli`; own test binary (the host's events and the
//! built-in model's paths are set once per process).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use sokki_engine::llm::{self, ClaudeDirSource, CliEvents, LlmSettings};

static FAILED: AtomicUsize = AtomicUsize::new(0);

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sokki-two-subs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn gemma_writes_only_when_every_subscription_is_at_its_limit() {
    // The built-in model is "downloaded" but has no server: when it takes
    // over, its own error comes back (in the app it writes the note).
    let models = temp("models");
    std::fs::create_dir_all(models.join("llm")).unwrap();
    for f in llm::BUILTIN_MODEL.files() {
        std::fs::File::create(models.join("llm").join(f.file))
            .unwrap()
            .set_len(f.size)
            .unwrap();
    }
    llm::set_builtin_paths(llm::BuiltinPaths {
        server: Some("/nonexistent/llama-server".into()),
        models_dir: Some(models.clone()),
    });

    let root = temp("root");
    let bin = root.join("bin");
    let second = root.join("claude-second");
    let unused = root.join("claude-off");
    for d in [&bin, &second, &unused] {
        std::fs::create_dir_all(d).unwrap();
    }
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fake-llm-cli");
    std::fs::copy(script, bin.join("claude")).unwrap();
    std::fs::write(bin.join("fake-cli-mode"), "limit").unwrap();
    std::fs::write(second.join("fake-cli-mode"), "ok").unwrap();
    std::fs::write(second.join("fake-email"), "second@example.com").unwrap();
    // T3 Code's settings, as on a Mac with two Claude subscriptions: the
    // default instance (no homePath), a second one, a disabled one, and a
    // Codex instance (not Claude).
    let t3 = root.join("t3-settings.json");
    std::fs::write(
        &t3,
        serde_json::json!({
            "providerInstances": {
                "claudeAgent": {"driver": "claudeAgent", "config": {"launchArgs": "--chrome"}},
                "claudeSecond": {"driver": "claudeAgent", "displayName": "Second",
                    "config": {"homePath": second.to_string_lossy()}},
                "claudeOff": {"driver": "claudeAgent", "enabled": false,
                    "config": {"homePath": unused.to_string_lossy()}},
                "codex": {"driver": "codex", "config": {"homePath": unused.to_string_lossy()}},
            }
        })
        .to_string(),
    )
    .unwrap();
    std::env::set_var("SOKKI_CLI_DIRS", &bin);
    std::env::set_var("SOKKI_T3_SETTINGS", &t3);

    let s = LlmSettings {
        provider: "claude_cli".into(),
        cli_path: bin.join("claude").to_string_lossy().into(),
        ..Default::default()
    };
    assert_eq!(
        llm::claude_dirs(&s),
        [(second.clone(), ClaudeDirSource::T3)],
        "only the enabled Claude instance with its own folder"
    );

    llm::set_cli_events(CliEvents {
        failed: |e, fell_back| {
            assert_eq!(e.failure, meeting_core::cli_llm::CliFailure::Limit);
            assert!(!e.held);
            assert!(fell_back);
            FAILED.fetch_add(1, Ordering::SeqCst);
        },
        succeeded: |_| {},
    });
    let job = |m: &llm::Llm| {
        meeting_core::summary::LlmSummarizer::new(m.config())
            .provisional_title("[00:01] Anna: Hallo.")
    };

    // The default subscription is used up: the second one writes, and
    // nobody is told anything went wrong.
    let (title, fell_back) = llm::run_job(&s, "Ich", false, job).unwrap();
    assert_eq!(title, "Fake meeting about the test");
    assert!(!fell_back);
    assert_eq!(FAILED.load(Ordering::SeqCst), 0);
    assert_eq!(llm::check(&s, "Ich", false).state, "ready");

    // The settings page: both logins, which one writes, which one rests.
    let accounts = llm::claude_accounts(&s);
    assert_eq!(accounts.len(), 2, "{accounts:?}");
    assert_eq!(accounts[0].source, ClaudeDirSource::Default);
    assert!(accounts[0].limited_until.is_some() && !accounts[0].writing);
    assert_eq!(accounts[1].email.as_deref(), Some("second@example.com"));
    assert_eq!(accounts[1].plan.as_deref(), Some("max"));
    assert!(accounts[1].writing && accounts[1].limited_until.is_none());

    // Now the second one is used up too: the built-in model takes over and
    // the host hears it once; then nothing is started until a reset.
    std::fs::write(second.join("fake-cli-mode"), "limit").unwrap();
    let e = llm::run_job(&s, "Ich", false, job).unwrap_err();
    assert!(
        e.chain().all(|c| c
            .downcast_ref::<meeting_core::cli_llm::CliError>()
            .is_none()),
        "the built-in model should have done the job: {e:#}"
    );
    assert_eq!(FAILED.load(Ordering::SeqCst), 1);
    assert_eq!(llm::check(&s, "Ich", false).state, "limited");
    let calls = || std::fs::read_to_string(bin.join("calls.log")).unwrap_or_default();
    let before = calls().lines().filter(|l| l.contains(" -p ")).count();
    let _ = llm::run_job(&s, "Ich", false, job);
    assert_eq!(FAILED.load(Ordering::SeqCst), 1, "told once");
    assert_eq!(
        calls().lines().filter(|l| l.contains(" -p ")).count(),
        before,
        "no subscription asked while both rest"
    );
    let accounts = llm::claude_accounts(&s);
    assert!(accounts
        .iter()
        .all(|a| a.limited_until.is_some() && !a.writing));

    // "Try now" asks again; the default one answers.
    std::fs::write(bin.join("fake-cli-mode"), "ok").unwrap();
    assert!(llm::retry_cli_now(&s));
    assert!(!llm::run_job(&s, "Ich", false, job).unwrap().1);

    let _ = std::fs::remove_dir_all(models);
    let _ = std::fs::remove_dir_all(root);
}
