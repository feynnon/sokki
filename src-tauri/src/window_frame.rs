//! The main window's size and position: remembered across restarts and
//! updates, and a first-run default that gives a meeting room to read.
//!
//! The frame lives in `window-frame.json` in the app's data folder, in
//! logical points (macOS's own coordinates). It is saved half a second after
//! the user stops moving or resizing the window, and restored at startup only
//! when it still fits on a connected screen; otherwise the window opens at the
//! default size, centred.
//!
//! Default (Robin, 2026-11-30: "Meetings aren't large enough"): 80 % of the
//! screen's visible area, at most 1600 × 1000, never below the minimum size.
//! 14" MacBook Pro (1512 × 945 visible) → 1210 × 756; 13" Air → about
//! 1176 × 735; 16" → 1382 × 868; a 27" display → 1600 × 1000. Larger than
//! that, a meeting's text lines get too long to read. See
//! `docs/research/main-window-size-2026-11.md`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewWindow};

const FILE: &str = "window-frame.json";
/// Share of the visible screen the first window takes.
const DEFAULT_SHARE: f64 = 0.8;
/// Largest first-run size, in points.
const DEFAULT_MAX: (f64, f64) = (1600.0, 1000.0);
/// How far a saved frame may stick out of a screen (rounding, shadows).
const SLACK: f64 = 2.0;

/// A rectangle in logical points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Frame {
    fn contains(&self, inner: &Frame) -> bool {
        inner.x >= self.x - SLACK
            && inner.y >= self.y - SLACK
            && inner.x + inner.width <= self.x + self.width + SLACK
            && inner.y + inner.height <= self.y + self.height + SLACK
    }
}

/// The saved frame when it fits on one of `screens` (their visible areas)
/// and isn't below `min`; `None` means: open at the default.
pub fn restorable(saved: Option<Frame>, screens: &[Frame], min: (f64, f64)) -> Option<Frame> {
    let f = saved?;
    if f.width + SLACK < min.0 || f.height + SLACK < min.1 {
        return None;
    }
    screens.iter().any(|s| s.contains(&f)).then_some(f)
}

/// The first-run size on a screen whose visible area is `screen`.
pub fn default_size(screen: Option<Frame>, min: (f64, f64)) -> (f64, f64) {
    let Some(s) = screen else { return min };
    let w = (s.width * DEFAULT_SHARE).min(DEFAULT_MAX.0).max(min.0);
    let h = (s.height * DEFAULT_SHARE).min(DEFAULT_MAX.1).max(min.1);
    (w.round(), h.round())
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    crate::portable::resolve_app_data(app, FILE).ok()
}

fn load(app: &AppHandle) -> Option<Frame> {
    let text = std::fs::read_to_string(path(app)?).ok()?;
    serde_json::from_str(&text).ok()
}

fn visible_area(m: &tauri::Monitor) -> Frame {
    let s = m.scale_factor();
    let a = m.work_area();
    Frame {
        x: a.position.x as f64 / s,
        y: a.position.y as f64 / s,
        width: a.size.width as f64 / s,
        height: a.size.height as f64 / s,
    }
}

/// Every connected screen's visible area. Falls back to the window's own
/// screen, then the primary one, when the list comes back empty.
fn screens(window: &WebviewWindow) -> Vec<Frame> {
    let mut all: Vec<Frame> = window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(visible_area)
        .collect();
    if all.is_empty() {
        all.extend(
            window
                .current_monitor()
                .ok()
                .flatten()
                .or_else(|| window.primary_monitor().ok().flatten())
                .map(|m| visible_area(&m)),
        );
    }
    all
}

/// The window's current frame in points, or `None` while it is maximized,
/// full screen or minimized (that size isn't the one to come back to).
fn current(window: &WebviewWindow) -> Option<Frame> {
    if window.is_maximized().unwrap_or(false)
        || window.is_fullscreen().unwrap_or(false)
        || window.is_minimized().unwrap_or(false)
    {
        return None;
    }
    let s = window.scale_factor().ok()?;
    let pos = window.outer_position().ok()?.to_logical::<f64>(s);
    let size = window.inner_size().ok()?.to_logical::<f64>(s);
    Some(Frame {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
    })
}

/// Sizes and places the main window at startup: the saved frame if it still
/// fits on a screen, else the default, centred. `min` is the window's minimum
/// size (title bar included). Call on the main thread, before it shows.
pub fn restore(app: &AppHandle, window: &WebviewWindow, min: (f64, f64)) {
    let screens = screens(window);
    let saved = load(app);
    if let Some(f) = restorable(saved, &screens, min) {
        let _ = window.set_size(LogicalSize::new(f.width, f.height));
        let _ = window.set_position(LogicalPosition::new(f.x, f.y));
        log::info!(
            "Main window: restored {}x{} at {},{}",
            f.width,
            f.height,
            f.x,
            f.y
        );
        return;
    }
    let screen = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())
        .map(|m| visible_area(&m));
    let (w, h) = default_size(screen, min);
    let _ = window.set_size(LogicalSize::new(w, h));
    let _ = window.center();
    log::info!(
        "Main window: default {w}x{h} ({})",
        if saved.is_some() {
            "the saved frame fits on no connected screen"
        } else {
            "no saved frame"
        }
    );
    if let Some(f) = saved {
        log::info!("Main window: saved frame {f:?}, screens {screens:?}");
    }
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Call on every move or resize of the main window: saves its frame once it
/// has stood still for half a second.
pub fn changed(window: &WebviewWindow) {
    let gen = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let window = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        if GENERATION.load(Ordering::SeqCst) != gen {
            return;
        }
        // Window queries run on the main thread.
        let w = window.clone();
        let _ = window.run_on_main_thread(move || save(&w));
    });
}

fn save(window: &WebviewWindow) {
    let Some(mut f) = current(window) else { return };
    let app = window.app_handle();
    // Off every screen (the test app parks its window far away): keep the
    // size, not the position.
    if !screens(window).iter().any(|s| s.contains(&f)) {
        match load(app) {
            Some(old) => {
                f.x = old.x;
                f.y = old.y;
            }
            None => return,
        }
    }
    let Some(p) = path(app) else { return };
    if load(app) == Some(f) {
        return;
    }
    match serde_json::to_string(&f) {
        Ok(json) => {
            if let Err(e) = std::fs::write(&p, json) {
                log::warn!("Main window: could not save its frame: {e}");
            } else {
                log::debug!(
                    "Main window: saved {}x{} at {},{}",
                    f.width,
                    f.height,
                    f.x,
                    f.y
                );
            }
        }
        Err(e) => log::warn!("Main window: could not save its frame: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: (f64, f64) = (820.0, 628.0);
    const LAPTOP: Frame = Frame {
        x: 0.0,
        y: 37.0,
        width: 1512.0,
        height: 945.0,
    };
    const EXTERNAL: Frame = Frame {
        x: 1512.0,
        y: -300.0,
        width: 2560.0,
        height: 1415.0,
    };

    fn frame(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_saved_frame_on_a_screen_comes_back() {
        let f = frame(100.0, 80.0, 1200.0, 800.0);
        assert_eq!(restorable(Some(f), &[LAPTOP], MIN), Some(f));
    }

    #[test]
    fn a_frame_on_the_second_screen_comes_back_while_it_is_connected() {
        let f = frame(1800.0, 0.0, 1600.0, 1000.0);
        assert_eq!(restorable(Some(f), &[LAPTOP, EXTERNAL], MIN), Some(f));
        // The display is unplugged: default instead.
        assert_eq!(restorable(Some(f), &[LAPTOP], MIN), None);
    }

    #[test]
    fn a_frame_too_big_for_every_screen_falls_back() {
        let f = frame(0.0, 37.0, 1600.0, 1000.0);
        assert_eq!(restorable(Some(f), &[LAPTOP], MIN), None);
    }

    #[test]
    fn a_frame_below_the_minimum_falls_back() {
        let f = frame(100.0, 100.0, 600.0, 400.0);
        assert_eq!(restorable(Some(f), &[LAPTOP], MIN), None);
    }

    #[test]
    fn nothing_saved_means_default() {
        assert_eq!(restorable(None, &[LAPTOP], MIN), None);
    }

    #[test]
    fn the_default_is_most_of_the_screen_capped_and_never_below_the_minimum() {
        assert_eq!(default_size(Some(LAPTOP), MIN), (1210.0, 756.0));
        assert_eq!(default_size(Some(EXTERNAL), MIN), (1600.0, 1000.0));
        let tiny = frame(0.0, 0.0, 900.0, 600.0);
        assert_eq!(default_size(Some(tiny), MIN), (820.0, 628.0));
        assert_eq!(default_size(None, MIN), MIN);
    }

    #[test]
    fn a_frame_survives_its_file() {
        let f = frame(12.5, 40.0, 1300.0, 850.0);
        let json = serde_json::to_string(&f).unwrap();
        assert_eq!(serde_json::from_str::<Frame>(&json).unwrap(), f);
    }
}
