//! Search by meaning: keeps every search window's vector up to date in the
//! background (`sokki_index::windows`, `sokki_engine::embed`).
//!
//! After the index changes, [`kick`] cuts the new windows and embeds the
//! ones without a vector, newest meetings first, a small batch at a time.
//! It downloads the embedding model (334 MB) once if it is missing (Robin,
//! 30.11.2026: yes to the download). It pauses while a meeting records or
//! is processed, and stops when nothing is left.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

use sokki_engine::embed;
use sokki_index::windows;

static RUNNING: AtomicBool = AtomicBool::new(false);
static AGAIN: AtomicBool = AtomicBool::new(false);

/// Windows per request: ~0.15 s each batch, so a question never waits long
/// behind one.
const BATCH: usize = 8;

fn meeting_busy(app: &AppHandle) -> bool {
    crate::meeting::process::busy()
        || app
            .try_state::<Arc<crate::meeting::MeetingManager>>()
            .is_some_and(|m| m.is_recording())
}

/// Brings the windows and their vectors up to date in the background.
/// Calls while one runs fold into one more run.
pub fn kick(app: &AppHandle) {
    if !embed::available() {
        return;
    }
    AGAIN.store(true, Ordering::SeqCst);
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    struct Running;
    impl Drop for Running {
        fn drop(&mut self) {
            RUNNING.store(false, Ordering::SeqCst);
        }
    }
    let spawned = std::thread::Builder::new()
        .name("meaning-index".into())
        .spawn(move || {
            let running = Running;
            while AGAIN.swap(false, Ordering::SeqCst) {
                if let Err(e) = run(&app) {
                    log::warn!("Search by meaning: {e:#}");
                    break;
                }
            }
            drop(running);
            if AGAIN.load(Ordering::SeqCst) {
                kick(&app);
            }
        });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::SeqCst);
    }
}

fn run(app: &AppHandle) -> anyhow::Result<()> {
    if !embed::present() {
        let t = Instant::now();
        log::info!("Search by meaning: downloading the embedding model");
        embed::download(|_| {})?;
        log::info!(
            "Search by meaning: embedding model downloaded in {} s",
            t.elapsed().as_secs()
        );
    }
    let Some(p) = crate::local_index::paths(app) else {
        return Ok(());
    };
    let t = Instant::now();
    let mut done = 0usize;
    loop {
        while meeting_busy(app) {
            std::thread::sleep(Duration::from_secs(10));
        }
        let batch = {
            let ix = sokki_index::Index::open(&p.index)?;
            if done == 0 {
                let r = windows::refresh(&ix)?;
                if r.sources > 0 {
                    log::info!(
                        "Search by meaning: {} windows cut from {} sources",
                        r.windows,
                        r.sources
                    );
                }
            }
            windows::pending(&ix, embed::MODEL_ID, BATCH)?
        };
        if batch.is_empty() {
            break;
        }
        let docs: Vec<String> = batch.iter().map(|b| b.doc.clone()).collect();
        let vecs = embed::embed(&docs)?;
        let ix = sokki_index::Index::open(&p.index)?;
        let items: Vec<(String, Vec<f32>)> = batch.into_iter().map(|b| b.hash).zip(vecs).collect();
        windows::store(&ix, embed::MODEL_ID, &items)?;
        done += items.len();
    }
    if done > 0 {
        let ix = sokki_index::Index::open(&p.index)?;
        let (total, with) = windows::coverage(&ix, embed::MODEL_ID)?;
        log::info!(
            "Search by meaning: {done} windows embedded in {:.1} s ({with} of {total} have a vector)",
            t.elapsed().as_secs_f64()
        );
    }
    Ok(())
}
