//! Fixes typos as you type, in the apps where macOS doesn't (`crates/sokki-autocorrect`).
//!
//! Off until the user switches it on (`autocorrect_enabled`). No new keyboard hook: the
//! existing one only counts key presses (`sokki_keys::key_downs`), and the autocorrect thread
//! reads the focused field on its own, so typing never waits for it. The thread does nothing
//! while Accessibility isn't granted, and the hook itself stays in step with that permission
//! (`accessibility.rs`). The model's tables load only when the switch is first turned on.
//! Sokki's log never holds what was typed: only the app, what happened and how long it took.
//! The words of each fix go only into the list of fixes on this Mac,
//! `autocorrect_fixes.jsonl` in the app data folder (`sokki_autocorrect::fixlog`).

use tauri::AppHandle;
#[cfg(target_os = "macos")]
use tauri::Manager;

/// The model's files, bundled as resources (paths relative to src-tauri, as in tauri.conf.json).
#[cfg(target_os = "macos")]
const TABLES: &str = "../mobile/keyboard/src/main/assets/sokki";
#[cfg(target_os = "macos")]
const LEXICON: &str = "../crates/sokki-typos/data";

/// The app in front: (pid, bundle id), from NSWorkspace (no Accessibility call).
#[cfg(target_os = "macos")]
pub(crate) fn front_app() -> Option<(i32, String)> {
    let app = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let id = app.bundleIdentifier()?.to_string();
    Some((app.processIdentifier(), id))
}

/// The name of the app in front ("Notes", "Mail"), for the dictation
/// history.
#[cfg(target_os = "macos")]
pub(crate) fn front_app_name() -> Option<String> {
    let app = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some(app.localizedName()?.to_string())
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn front_app_name() -> Option<String> {
    None
}

/// The letter keys of the layout in use (`input::keyboard_letter_rows`), read on the main thread
/// as TIS requires; None when the main thread doesn't answer within 200 ms.
#[cfg(target_os = "macos")]
fn keyboard_rows(app: &AppHandle) -> Option<[String; 3]> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(crate::input::keyboard_letter_rows());
    })
    .ok()?;
    rx.recv_timeout(std::time::Duration::from_millis(200))
        .ok()
        .flatten()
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

/// Starts the autocorrect thread (idle while the switch is off).
pub fn start(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        use sokki_autocorrect::{runner, sokki_typos, Outcome};
        if crate::test_mic::active() {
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
        runner::start(runner::Options {
            keyboard: Box::new(move || keyboard_rows(&keyboard_app)),
            load: Box::new(move || sokki_typos::Typos::load(&tables, &lexicon)),
            kept_file,
            user_words: Box::new(move || {
                crate::settings::get_settings(&words_app).all_vocabulary()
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
                crate::settings::get_settings(&settings_app).autocorrect_enabled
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
                    Outcome::Nothing | Outcome::Typed { .. } | Outcome::Address { fix: None, .. } => {
                        return
                    }
                };
                log::info!("autocorrect: {app}: {what} ({} ms)", took.as_millis());
            }),
        });
    }
    #[cfg(not(target_os = "macos"))]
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
