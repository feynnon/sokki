//! The speech model for `keyboard_voice.rs`: what `mobile/src-tauri`'s
//! `dictation.rs` gives it on Android, without the app around it.

use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::speech::{Model, ModelOptions, RunOptions, Session, SessionOptions};

pub struct Engine(Model);

static ENGINE: Mutex<Option<Arc<Engine>>> = Mutex::new(None);

impl Engine {
    pub fn new_session(&self, n_threads: i32) -> Result<Session, String> {
        self.0.session_with(&SessionOptions { n_threads })
    }
}

/// Core ML decides by itself.
pub fn threads() -> i32 {
    0
}

/// Loads the model at `path` once.
pub fn engine_at(path: &Path) -> Result<Arc<Engine>, String> {
    let mut slot = ENGINE.lock().unwrap();
    if let Some(e) = slot.as_ref() {
        return Ok(e.clone());
    }
    if !path.exists() {
        return Err(
            "Your Mac isn't reachable. To dictate without it, download the speech model in Sokki."
                .into(),
        );
    }
    let e = Arc::new(Engine(Model::load_with(path, &ModelOptions::default())?));
    *slot = Some(e.clone());
    Ok(e)
}

/// One second of silence, so the first dictation doesn't wait for Core ML.
pub fn warm(session: &mut Session) {
    let _ = session.run(&vec![0.0; 16_000], &RunOptions::default());
}
