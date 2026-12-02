//! Context sentences for search by meaning through each CLI
//! (`window_context`), against `scripts/fake-llm-cli`: no model, no tokens.

use meeting_core::cli_llm::CliKind;
use sokki_engine::window_context::{model, Writer, PER_CALL};
use std::path::{Path, PathBuf};

fn fake(tag: &str, mode: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sokki-ctx-fake-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fake-llm-cli");
    for name in ["claude", "codex", "opencode"] {
        std::fs::copy(&script, dir.join(name)).unwrap();
    }
    std::fs::write(dir.join("fake-cli-mode"), mode).unwrap();
    dir
}

#[test]
fn every_cli_writes_one_sentence_per_window_with_its_own_model() {
    // More windows than one call takes: the answers of both calls land
    // on the right windows.
    let windows: Vec<String> = (1..=PER_CALL + 3)
        .map(|i| format!("Anna: Punkt {i} der Liste."))
        .collect();
    for kind in [CliKind::Claude, CliKind::Codex, CliKind::OpenCode] {
        let dir = fake(kind.binary(), "ok");
        let w = Writer {
            kind,
            binary: dir.join(kind.binary()),
        };
        let got = w.write("Planung · 2026-11-20", &windows).unwrap();
        assert_eq!(got.len(), windows.len(), "{kind:?}");
        assert_eq!(
            got[0].as_deref(),
            Some("Testkontext 1: Anna: Punkt 1 der"),
            "{kind:?}"
        );
        assert_eq!(
            got[PER_CALL + 2].as_deref(),
            Some(format!("Testkontext 3: Anna: Punkt {} der", PER_CALL + 3).as_str()),
            "{kind:?}"
        );
        let calls = std::fs::read_to_string(dir.join("calls.log")).unwrap();
        assert!(
            calls.contains(&format!("--model {}", model(kind))),
            "{calls}"
        );
        let runs = calls
            .lines()
            .filter(|l| l.starts_with(kind.binary()) && l.contains("--model"))
            .count();
        assert_eq!(runs, 2, "{calls}");
        if kind == CliKind::OpenCode {
            // Sokki's own config: every tool denied, its prompt as the agent's.
            assert!(calls.contains(r#""effect":"deny""#), "{calls}");
            assert!(
                calls.contains("You index meeting transcripts for search"),
                "{calls}"
            );
            assert!(calls.contains("--standalone"), "{calls}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_failing_cli_gives_an_error_not_empty_sentences() {
    for kind in [CliKind::Claude, CliKind::Codex, CliKind::OpenCode] {
        let dir = fake(&format!("{}-out", kind.binary()), "logged_out");
        let w = Writer {
            kind,
            binary: dir.join(kind.binary()),
        };
        assert!(
            w.write("X · 2026-11-20", &["Anna: Hallo.".into()]).is_err(),
            "{kind:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
    let w = Writer {
        kind: CliKind::OpenCode,
        binary: PathBuf::from("/nonexistent/opencode"),
    };
    assert!(w.write("X · 2026-11-20", &["Anna: Hallo.".into()]).is_err());
}
