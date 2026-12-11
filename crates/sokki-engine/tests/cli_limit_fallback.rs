//! A used-up subscription doesn't hold summaries back: the first job hits
//! the limit, the host hears it once (with the reset time), and the
//! built-in model takes over. Every job until the reset goes straight to
//! the built-in model without starting the CLI. Own test binary: the
//! built-in model's paths and the host's events are set once per process.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use sokki_engine::llm::{self, CliEvents, LlmSettings};

static FAILED: AtomicUsize = AtomicUsize::new(0);
static RESETS_AT: AtomicI64 = AtomicI64::new(0);

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sokki-cli-limit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_full_subscription_falls_back_until_it_resets() {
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

    let bin_dir = temp("bin");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fake-llm-cli");
    std::fs::copy(script, bin_dir.join("claude")).unwrap();
    std::fs::write(bin_dir.join("fake-cli-mode"), "limit").unwrap();
    let calls = || {
        std::fs::read_to_string(bin_dir.join("calls.log"))
            .unwrap_or_default()
            .lines()
            .filter(|l| l.contains(" -p "))
            .count()
    };
    // Only the fake: not this Mac's other Claude logins (T3 Code's).
    std::env::set_var("SOKKI_CLI_DIRS", &bin_dir);
    let s = LlmSettings {
        provider: "claude_cli".into(),
        cli_path: bin_dir.join("claude").to_string_lossy().into(),
        ..Default::default()
    };
    llm::set_cli_events(CliEvents {
        failed: |e, fell_back| {
            assert_eq!(e.failure, meeting_core::cli_llm::CliFailure::Limit);
            assert!(!e.held, "a held limit is not reported again");
            assert!(fell_back);
            RESETS_AT.store(e.resets_at.unwrap_or(0), Ordering::SeqCst);
            FAILED.fetch_add(1, Ordering::SeqCst);
        },
        succeeded: |_| {},
    });
    let job = |m: &llm::Llm| {
        meeting_core::summary::LlmSummarizer::new(m.config())
            .provisional_title("[00:01] Anna: Hallo.")
    };
    // Each job falls back; the built-in model has no server here, so the
    // fallback's own error comes back (in the app it writes the note).
    let not_the_cli = |r: anyhow::Result<(String, bool)>| {
        let e = r.unwrap_err();
        assert!(
            e.chain().all(|c| c
                .downcast_ref::<meeting_core::cli_llm::CliError>()
                .is_none()),
            "the built-in model should have done the job: {e:#}"
        );
    };
    not_the_cli(llm::run_job(&s, "Ich", false, job));
    assert_eq!(FAILED.load(Ordering::SeqCst), 1);
    assert_eq!(calls(), 1);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    assert!((RESETS_AT.load(Ordering::SeqCst) - now - 3600).abs() <= 90);
    assert_eq!(llm::check(&s, "Ich", false).state, "limited");

    for _ in 0..3 {
        not_the_cli(llm::run_job(&s, "Ich", false, job));
    }
    assert_eq!(FAILED.load(Ordering::SeqCst), 1, "reported once");
    assert_eq!(calls(), 1, "the CLI wasn't started again");

    let _ = std::fs::remove_dir_all(models);
    let _ = std::fs::remove_dir_all(bin_dir);
}
