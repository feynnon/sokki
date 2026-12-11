//! A signed-out CLI doesn't hold the summary back: Sokki runs the job, the
//! host hears why, and the built-in model takes over. Own test binary: the
//! built-in model's paths are set once per process.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use sokki_engine::llm::{self, CliEvents, LlmSettings};

static FELL_BACK: AtomicUsize = AtomicUsize::new(0);

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sokki-cli-fallback-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_signed_out_cli_falls_back_to_the_built_in_model() {
    // The built-in model's files, as empty sparse files of the right size.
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
    assert!(llm::model_present(&llm::BUILTIN_MODEL));

    let bin_dir = temp("bin");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fake-llm-cli");
    std::fs::copy(script, bin_dir.join("claude")).unwrap();
    std::fs::write(bin_dir.join("fake-cli-mode"), "logged_out").unwrap();
    // Only the fake: not this Mac's other Claude logins (T3 Code's).
    std::env::set_var("SOKKI_CLI_DIRS", &bin_dir);
    let s = LlmSettings {
        provider: "claude_cli".into(),
        cli_path: bin_dir.join("claude").to_string_lossy().into(),
        ..Default::default()
    };

    assert_eq!(llm::check(&s, "Ich", false).state, "logged_out");
    // Ready anyway: the built-in model is there to take over.
    assert!(llm::is_ready(&s, "Ich"));
    assert!(llm::builtin_fallback(&s).is_some());

    llm::set_cli_events(CliEvents {
        failed: |e, fell_back| {
            assert_eq!(e.failure, meeting_core::cli_llm::CliFailure::LoggedOut);
            assert!(fell_back);
            FELL_BACK.fetch_add(1, Ordering::SeqCst);
        },
        succeeded: |_| panic!("the CLI is signed out"),
    });
    let r = llm::run_job(&s, "Ich", false, |m| {
        meeting_core::summary::LlmSummarizer::new(m.config())
            .provisional_title("[00:01] Anna: Hallo.")
    });
    assert_eq!(FELL_BACK.load(Ordering::SeqCst), 1);
    // The fake built-in model has no server here, so the fallback fails too;
    // in the app it writes the summary.
    assert!(r.is_err());
    let _ = std::fs::remove_dir_all(models);
    let _ = std::fs::remove_dir_all(bin_dir);
}
