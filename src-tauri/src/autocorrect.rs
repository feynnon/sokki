//! Fixes typos as you type, in the apps where macOS doesn't (`crates/sokki-autocorrect`); on
//! Windows through UI Automation, in every app but Office's, which fixes on its own.
//!
//! On by default since schema 13 (`autocorrect_enabled`). No new keyboard hook: the
//! existing one only counts key presses (`sokki_keys::key_downs`), and the autocorrect thread
//! reads the focused field on its own, so typing never waits for it. The thread does nothing
//! while Accessibility isn't granted, and the hook itself stays in step with that permission
//! (`accessibility.rs`). The model's tables load only when the switch is first turned on.
//! Sokki's log never holds what was typed: only the app, what happened and how long it took.
//! The words of each fix go only into the list of fixes on this Mac,
//! `autocorrect_fixes.jsonl` in the app data folder (`sokki_autocorrect::fixlog`).

use tauri::AppHandle;
#[cfg(any(target_os = "macos", windows))]
use tauri::Manager;

/// The model's files, bundled as resources (paths relative to src-tauri, as in tauri.conf.json).
#[cfg(any(target_os = "macos", windows))]
const TABLES: &str = "../mobile/keyboard/src/main/assets/sokki";
#[cfg(any(target_os = "macos", windows))]
const LEXICON: &str = "../crates/sokki-typos/data";

/// Test mode with `SOKKI_TEST_AUTOCORRECT=1`: autocorrect on, whatever the setting, with the
/// keyboard hook it needs (Windows only: `scripts/windows/e2e.ps1` types into Notepad and
/// Edge on a GitHub runner; on the Mac test mode never gets a hook).
pub(crate) fn test_on() -> bool {
    cfg!(windows)
        && crate::test_mic::active()
        && std::env::var_os("SOKKI_TEST_AUTOCORRECT").is_some_and(|v| !v.is_empty())
}

/// The app in front: (pid, bundle id), from NSWorkspace (no Accessibility call).
#[cfg(target_os = "macos")]
pub(crate) fn front_app() -> Option<(i32, String)> {
    // Polled from the autocorrect thread: the pool frees what NSWorkspace
    // autoreleases (`sokki_journal::mac::with_pool`).
    sokki_journal::mac::with_pool(|| {
        let app = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication()?;
        let id = app.bundleIdentifier()?.to_string();
        Some((app.processIdentifier(), id))
    })
}

/// The name of the app in front ("Notes", "Mail"), for the dictation
/// history.
#[cfg(target_os = "macos")]
pub(crate) fn front_app_name() -> Option<String> {
    sokki_journal::mac::with_pool(|| {
        let app = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication()?;
        Some(app.localizedName()?.to_string())
    })
}

/// The app in front: (pid, file name), from the foreground window (no UI Automation call).
#[cfg(windows)]
pub(crate) fn front_app() -> Option<(i32, String)> {
    sokki_autocorrect::windows::front()
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn front_app_name() -> Option<String> {
    None
}

/// The letter keys of the layout in use (`input::keyboard_letter_rows`), read on the main thread
/// as TIS requires; None when the main thread doesn't answer within 200 ms.
#[cfg(target_os = "macos")]
pub(crate) fn keyboard_rows(app: &AppHandle) -> Option<[String; 3]> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(crate::input::keyboard_letter_rows());
    })
    .ok()?;
    rx.recv_timeout(std::time::Duration::from_millis(200))
        .ok()
        .flatten()
}

/// The letter keys of the layout in use in the app in front (any thread on Windows).
#[cfg(windows)]
pub(crate) fn keyboard_rows(_app: &AppHandle) -> Option<[String; 3]> {
    sokki_autocorrect::windows::keyboard_rows()
}

/// The words the user kept by undoing a fix, one per line (`sokki_autocorrect`).
pub fn kept_file(app: &AppHandle) -> Option<std::path::PathBuf> {
    use tauri::Manager;
    Some(
        app.path()
            .app_data_dir()
            .ok()?
            .join("autocorrect_kept_words.txt"),
    )
}

/// How often a word must have been typed key by key to be a candidate own word.
#[cfg(any(target_os = "macos", windows))]
const OWN_WORD_TIMES: usize = 3;

/// Words the user typed key by key at least [`OWN_WORD_TIMES`] times in the journal (the last
/// 60 days), as typed. Autocorrect keeps those that are theirs (`set_own_words`): on Robin's
/// typing (3 Dec 2026) 818 right words kept, 24 typos kept, and 9 of the model's 80 wrong
/// changes avoided (docs/research/typing-truth-2026-12.md).
#[cfg(any(target_os = "macos", windows))]
fn typed_often(app: &AppHandle) -> Vec<String> {
    let Some(dir) = crate::portable::app_data_dir(app)
        .ok()
        .map(|d| d.join("typing_log"))
    else {
        return Vec::new();
    };
    let since = sokki_journal::now_ms().saturating_sub(60 * 24 * 3600 * 1000);
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for e in sokki_journal::store::read_since(&dir, since) {
        if let Some(words) = sokki_journal::learn::typed_words(&e) {
            for w in words {
                *counts.entry(w.to_string()).or_default() += 1;
            }
        }
    }
    let mut out: Vec<String> = counts
        .into_iter()
        .filter(|(_, n)| *n >= OWN_WORD_TIMES)
        .map(|(w, _)| w)
        .collect();
    out.sort();
    out
}

/// Starts the autocorrect thread (idle while the switch is off).
pub fn start(app: &AppHandle) {
    #[cfg(any(target_os = "macos", windows))]
    {
        use sokki_autocorrect::{runner, sokki_typos, Outcome};
        if test_on() {
            log::info!("Test mode: autocorrect on (SOKKI_TEST_AUTOCORRECT)");
        } else if crate::test_mic::active() {
            log::info!("Test mode: autocorrect stays off (no keyboard hook)");
            return;
        }
        let resolve = {
            let app = app.clone();
            move |rel: &str| {
                app.path()
                    .resolve(rel, tauri::path::BaseDirectory::Resource)
                    .map_err(|e| format!("{rel}: {e}"))
            }
        };
        let (tables, lexicon) = match (resolve(TABLES), resolve(LEXICON)) {
            (Ok(t), Ok(l)) => (t, l),
            (Err(e), _) | (_, Err(e)) => {
                log::error!("autocorrect: no model files: {e}");
                return;
            }
        };
        let data_dir = app.path().app_data_dir().ok();
        let kept_file = kept_file(app);
        let fixes = data_dir
            .map(|d| sokki_autocorrect::fixlog::FixLog::new(d.join("autocorrect_fixes.jsonl")));
        let settings_app = app.clone();
        let keyboard_app = app.clone();
        let words_app = app.clone();
        let dict_app = app.clone();
        let abbr_app = app.clone();
        let own_app = app.clone();
        // (when counted, the words, a count running): counted in a thread of its own, so the
        // autocorrect thread never waits for the journal (a year of it took 2 s, 3 Dec 2026)
        let own_cache: std::sync::Arc<
            std::sync::Mutex<(Option<std::time::Instant>, Vec<String>, bool)>,
        > = Default::default();
        runner::start(runner::Options {
            keyboard: Box::new(move || keyboard_rows(&keyboard_app)),
            load: Box::new(move || sokki_typos::Typos::load(&tables, &lexicon)),
            kept_file,
            user_words: Box::new(move || {
                crate::settings::get_settings(&words_app).all_vocabulary()
            }),
            // words typed key by key 3+ times: counted from the journal at most once an hour
            own_words: Box::new(move || {
                let mut c = match own_cache.lock() {
                    Ok(c) => c,
                    Err(p) => p.into_inner(),
                };
                let due =
                    c.0.is_none_or(|at| at.elapsed() >= std::time::Duration::from_secs(3600));
                if due && !c.2 {
                    c.2 = true;
                    let (cache, app) = (own_cache.clone(), own_app.clone());
                    std::thread::spawn(move || {
                        let t = std::time::Instant::now();
                        let words = typed_often(&app);
                        log::info!(
                            "autocorrect: {} words typed 3+ times, counted in {} ms",
                            words.len(),
                            t.elapsed().as_millis()
                        );
                        if let Ok(mut c) = cache.lock() {
                            *c = (Some(std::time::Instant::now()), words, false);
                        }
                    });
                }
                c.1.clone()
            }),
            // the user's abbreviations, then their typo fixes and the other English spelling
            // (dictionary.rs), all written out the same way
            abbreviations: Box::new(move || {
                let s = crate::settings::get_settings(&abbr_app);
                let mut list: Vec<(String, String)> = s
                    .abbreviations
                    .iter()
                    .map(|a| (a.short.clone(), a.long.clone()))
                    .collect();
                list.extend(crate::dictionary::rewrites(&s));
                list
            }),
            keys: sokki_keys::key_downs,
            trusted: crate::accessibility::trusted,
            enabled: Box::new(move || {
                test_on() || crate::settings::get_settings(&settings_app).autocorrect_enabled
            }),
            front: front_app,
            report: Box::new(move |app, outcome, took| {
                // the dictionary pill (dictionary.rs), when its switch is on
                match outcome {
                    Outcome::Typed { word, context } => {
                        crate::dictionary::offer(&dict_app, word, context, app);
                        return;
                    }
                    Outcome::Undone { typed, .. } => crate::dictionary::kept(&dict_app, typed),
                    _ => {}
                }
                if let Some(fixes) = &fixes {
                    if let Err(e) = fixes.record(app, outcome, took) {
                        log::warn!("autocorrect: can't add to the list of fixes: {e}");
                    }
                }
                let what = match outcome {
                    Outcome::Fixed { exact: true, .. } => "fixed a word".to_string(),
                    Outcome::Fixed { exact: false, .. } => {
                        "fixed a word, but the field doesn't hold what was meant".to_string()
                    }
                    Outcome::Reverted { .. } => {
                        "fix undone with Backspace; word back, not kept yet".to_string()
                    }
                    Outcome::Undone { .. } => "word brought back ended as it is; kept".to_string(),
                    Outcome::Retyped { .. } => {
                        "word brought back was changed (own typo); nothing kept".to_string()
                    }
                    Outcome::Expanded { .. } => "wrote out an abbreviation".to_string(),
                    Outcome::Address { fix: Some(_), .. } => {
                        "fix taken back: part of an address or file name".to_string()
                    }
                    Outcome::Restored { .. } => {
                        "abbreviation undone with Backspace, this once".to_string()
                    }
                    Outcome::Skipped(why) | Outcome::Missed { why, .. } => {
                        format!("left a word: {why}")
                    }
                    Outcome::Nothing
                    | Outcome::Typed { .. }
                    | Outcome::Address { fix: None, .. } => return,
                };
                log::info!("autocorrect: {app}: {what} ({} ms)", took.as_millis());
            }),
        });
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = app;
}

#[tauri::command]
#[specta::specta]
pub fn change_autocorrect_setting(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut settings = crate::settings::get_settings(&app);
    settings.autocorrect_enabled = enabled;
    crate::settings::write_settings(&app, settings);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn change_autocorrect_add_words_setting(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut settings = crate::settings::get_settings(&app);
    settings.autocorrect_add_words = enabled;
    crate::settings::write_settings(&app, settings);
    Ok(())
}
