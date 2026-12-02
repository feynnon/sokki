//! The German and English word lists (`crates/sokki-typos/data`, bundled as
//! resources) for the swap by sound and spelling
//! (`audio_toolkit::text::apply_custom_words`): a heard word they know is
//! never replaced by a vocabulary word, and an ordinary word is never a
//! replacement. Measured on 50 real meetings, 1 Dec 2026:
//! docs/research/vocabulary-auto-fix-2026-12.md.
//!
//! They load once in the background at start (163 ms, 2 Dec 2026). Until they are
//! there, and if they can't be read, transcripts skip the swap: an unguarded
//! swap overwrites real words.

use std::sync::OnceLock;

use sokki_typos::Lexicon;
use tauri::{AppHandle, Manager};

use crate::audio_toolkit::text::Dictionary;

/// Same folder autocorrect reads (`autocorrect.rs`).
const LISTS: &str = "../crates/sokki-typos/data";

static LISTS_LOADED: OnceLock<Lexicon> = OnceLock::new();

struct Lists(&'static Lexicon);

impl Dictionary for Lists {
    fn spellings(&self, word: &str) -> Vec<String> {
        self.0.spellings(word)
    }
}

/// Starts loading the word lists on their own thread.
pub fn start(app: &AppHandle) {
    let dir = match app
        .path()
        .resolve(LISTS, tauri::path::BaseDirectory::Resource)
    {
        Ok(dir) => dir,
        Err(e) => {
            log::error!("Word lists: not found ({e}); the vocabulary swap stays off");
            return;
        }
    };
    let spawned = std::thread::Builder::new()
        .name("word-lists".into())
        .spawn(move || {
            let started = std::time::Instant::now();
            match Lexicon::load(&dir) {
                Ok(lex) => {
                    let _ = LISTS_LOADED.set(lex);
                    log::info!("Word lists loaded in {:?}", started.elapsed());
                }
                Err(e) => {
                    log::error!(
                        "Word lists: can't read {}: {e}; the vocabulary swap stays off",
                        dir.display()
                    )
                }
            }
        });
    if let Err(e) = spawned {
        log::error!("Word lists: can't start loading: {e}");
    }
}

/// The word lists, once loaded.
pub fn get() -> Option<impl Dictionary> {
    #[cfg(test)]
    {
        test_lists();
    }
    LISTS_LOADED.get().map(Lists)
}

/// Tests read the lists straight from the repository.
#[cfg(test)]
fn test_lists() {
    LISTS_LOADED.get_or_init(|| {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(LISTS);
        Lexicon::load(&dir).expect("word lists in crates/sokki-typos/data")
    });
}
