//! Search over meetings, own notes and dictations for the main window
//! (`sokki_index::passages`): passages with cites, a topic's thread across
//! meetings, and the people for the person filter. No language model.
//!
//! Reads `index.sqlite`, which `local_index` keeps current, on one cached
//! read connection, never on the main thread: typing stays instant.

use sokki_index::passages::{self, PassageQuery, Passages, PersonOption, Thread};
use std::sync::Mutex;
use tauri::AppHandle;

/// One read connection, opened on the first search. WAL lets it read while
/// `local_index` writes.
static READER: Mutex<Option<sokki_index::Index>> = Mutex::new(None);

pub(crate) fn with_index<T>(
    app: &AppHandle,
    f: impl FnOnce(&sokki_index::Index) -> anyhow::Result<T>,
) -> Result<T, String> {
    let paths = crate::local_index::paths(app).ok_or("No app data folder")?;
    let mut g = READER.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_ref().is_none_or(|ix| ix.path != paths.index) {
        if !paths.index.exists() {
            // First search before the first sync: build it now.
            crate::local_index::refresh(app);
        }
        *g = Some(sokki_index::Index::open(&paths.index).map_err(|e| format!("{e:#}"))?);
    }
    let ix = g.as_ref().ok_or("The index is not open")?;
    let r = f(ix);
    if r.is_err() {
        *g = None; // a broken connection opens again next time
    }
    r.map_err(|e| format!("{e:#}"))
}

fn query(
    query: String,
    kinds: Vec<String>,
    since_ms: Option<f64>,
    until_ms: Option<f64>,
    person: Option<String>,
    limit: Option<u32>,
) -> PassageQuery {
    PassageQuery {
        query,
        kinds,
        since_ms: since_ms.map(|v| v as i64),
        until_ms: until_ms.map(|v| v as i64),
        person: person.filter(|p| !p.trim().is_empty()),
        limit: limit.unwrap_or(50) as usize,
    }
}

/// Passages for what was typed, best first.
#[tauri::command]
#[specta::specta]
pub async fn search_passages(
    app: AppHandle,
    query_text: String,
    kinds: Vec<String>,
    since_ms: Option<f64>,
    until_ms: Option<f64>,
    person: Option<String>,
    limit: Option<u32>,
) -> Result<Passages, String> {
    let q = query(query_text, kinds, since_ms, until_ms, person, limit);
    tauri::async_runtime::spawn_blocking(move || {
        let r = with_index(&app, |ix| passages::search(ix, &q));
        if let Ok(p) = &r {
            log::debug!("Search: {} hits in {:.1} ms", p.total, p.took_ms);
        }
        r
    })
    .await
    .map_err(|e| e.to_string())?
}

/// One topic across meetings, oldest first.
#[tauri::command]
#[specta::specta]
pub async fn search_thread(
    app: AppHandle,
    query_text: String,
    since_ms: Option<f64>,
    until_ms: Option<f64>,
    person: Option<String>,
) -> Result<Thread, String> {
    let q = query(query_text, vec![], since_ms, until_ms, person, None);
    tauri::async_runtime::spawn_blocking(move || with_index(&app, |ix| passages::thread(ix, &q)))
        .await
        .map_err(|e| e.to_string())?
}

/// The people for the person filter.
#[tauri::command]
#[specta::specta]
pub async fn search_people(app: AppHandle) -> Result<Vec<PersonOption>, String> {
    tauri::async_runtime::spawn_blocking(move || with_index(&app, passages::people))
        .await
        .map_err(|e| e.to_string())?
}

/// Test mode (`scripts/test-cli.sh`): with `SOKKI_TEST_SEARCH="a|b|…"` the
/// app searches each query once its index is built, through the same
/// connection the window uses, typed one letter at a time as a person
/// would, and logs the hits and how long each keystroke's search took.
/// Then the thread of the last query. Nothing without the variable.
pub fn test_on_start(app: &AppHandle) {
    let Some(queries) = std::env::var("SOKKI_TEST_SEARCH")
        .ok()
        .filter(|q| !q.trim().is_empty())
    else {
        return;
    };
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("test-search".into())
        .spawn(move || {
            // Wait for the start's sync to fill the index.
            for _ in 0..80 {
                let n = with_index(&app, |ix| {
                    Ok(ix
                        .conn
                        .query_row("SELECT count(*) FROM segments", [], |r| r.get::<_, i64>(0))?)
                })
                .unwrap_or(0);
                if n > 0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            let mut last = String::new();
            for q in queries.split('|').map(str::trim).filter(|q| !q.is_empty()) {
                let chars: Vec<char> = q.chars().collect();
                let mut times = Vec::new();
                for n in 2..=chars.len() {
                    let typed: String = chars[..n].iter().collect();
                    let t = std::time::Instant::now();
                    let r = with_index(&app, |ix| passages::search(ix, &query(typed.clone(), vec![], None, None, None, None)));
                    times.push(t.elapsed().as_secs_f64() * 1000.0);
                    if n == chars.len() {
                        match r {
                            Ok(p) => log::info!(
                                "Test mode, search \"{q}\": {} passages in {} sources, first {}, hint {:?}",
                                p.total,
                                p.sources,
                                p.passages.first().map(|x| x.cite.as_str()).unwrap_or("-"),
                                p.hint
                            ),
                            Err(e) => log::warn!("Test mode, search \"{q}\" failed: {e}"),
                        }
                    }
                }
                let max = times.iter().cloned().fold(0.0, f64::max);
                log::info!(
                    "Test mode, search \"{q}\" per keystroke: {} ms (max {max:.1} ms)",
                    times.iter().map(|t| format!("{t:.1}")).collect::<Vec<_>>().join(", ")
                );
                last = q.to_string();
            }
            match with_index(&app, |ix| passages::thread(ix, &query(last.clone(), vec![], None, None, None, None))) {
                Ok(t) => log::info!(
                    "Test mode, thread \"{last}\": {} steps in {} meetings ({}), {:.1} ms",
                    t.steps.len(),
                    t.meetings,
                    t.steps.iter().map(|s| s.role.as_str()).collect::<Vec<_>>().join(" "),
                    t.took_ms
                ),
                Err(e) => log::warn!("Test mode, thread \"{last}\" failed: {e}"),
            }
            match with_index(&app, passages::people) {
                Ok(p) => log::info!("Test mode, people for the filter: {}", p.len()),
                Err(e) => log::warn!("Test mode, people failed: {e}"),
            }
        });
}
