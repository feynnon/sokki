//! The dictation cleanup with the person's own Claude Code (Robin,
//! 3.12.2026), against `scripts/fake-llm-cli`: the live steps and the last
//! step go to Claude Code; a signed-out Claude Code hands over to the
//! built-in model instead of holding the dictation. Own test binary: the
//! built-in model's paths are set once per process.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sokki_engine::cleanup::{CliCleanup, Engine, Finished, Live};
use sokki_engine::llm;

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sokki-cleanup-claude-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fake(tag: &str, mode: &str) -> CliCleanup {
    let dir = temp(tag);
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fake-llm-cli");
    std::fs::copy(script, dir.join("claude")).unwrap();
    std::fs::write(dir.join("fake-cli-mode"), mode).unwrap();
    CliCleanup {
        binary: dir.join("claude"),
        model: "sonnet".into(),
    }
}

fn no_builtin() {
    // No built-in server: a fallback finds no model and fails at once.
    llm::set_builtin_paths(llm::BuiltinPaths {
        server: Some("/nonexistent/llama-server".into()),
        models_dir: Some(temp("models")),
    });
}

#[test]
fn claude_code_cleans_the_live_pieces_and_the_rest() {
    no_builtin();
    let engine = Engine::new(llm::CLEANUP_MODEL, Duration::from_secs(60));
    let live = Live::new(&[]).with_piece_words(5);
    let session = engine.begin_cli(live, "a test", Some(fake("ok", "ok")), || {});
    session.text("Also äh das ist der erste Satz. Und äh hier kommt der zweite Satz.");
    let t0 = Instant::now();
    let done = session.finish_by(
        "Also äh das ist der erste Satz. Und äh hier kommt der zweite Satz. Und der dritte äh.",
        Duration::from_secs(30),
        &|| false,
        None,
    );
    let Finished::Cleaned(text) = done else {
        panic!("not cleaned: {done:?}");
    };
    assert!(text.contains("[cleaned]"), "{text}");
    assert!(!text.contains(" äh "), "{text}");
    assert!(text.contains("dritte"), "the rest was cleaned too: {text}");
    assert!(t0.elapsed() < Duration::from_secs(20));
}

#[test]
fn a_signed_out_claude_code_hands_over_instead_of_waiting() {
    no_builtin();
    let engine = Engine::new(llm::CLEANUP_MODEL, Duration::from_secs(60));
    let session = engine.begin_cli(
        Live::new(&[]),
        "a test",
        Some(fake("out", "logged_out")),
        || {},
    );
    let t0 = Instant::now();
    let done = session.finish_by("Hallo äh Welt.", Duration::from_secs(3), &|| false, None);
    // No built-in model here either: the dictation goes in as transcribed
    // (Failed or Late), within the deadline, never stuck.
    assert!(
        matches!(done, Finished::Failed(_) | Finished::Late(_)),
        "{done:?}"
    );
    assert!(t0.elapsed() < Duration::from_secs(5), "{:?}", t0.elapsed());
}
