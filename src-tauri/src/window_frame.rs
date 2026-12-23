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
//!
//! An update (the app's own, or a release install) quits Sokki and starts the
//! new version. That start is not the person opening Sokki, so the window
//! comes back only as it was ([`Comeback`]): until 2026-12-05 it opened after
//! every update, also for someone who had it closed.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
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

const AT_QUIT_FILE: &str = "window-at-quit.json";
/// A new version starting this soon after the old one quit is an update
/// restarting Sokki (the install itself takes seconds on the Mac).
const RESTART_WITHIN_S: u64 = 120;
/// The same after a quit for Sokki's own update on Windows
/// ([`AtQuit::for_update`]): the installer runs in between, ends Sokki's
/// processes, copies the files and a virus scanner reads them.
/// Longer than the watchdog's longest path (`auto_update::WATCHDOG`: 3
/// minutes for the installer to start, 45 for it to end).
const UPDATE_RESTART_WITHIN_S: u64 = 55 * 60;

/// What the main window was like when Sokki last quit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AtQuit {
    pub version: String,
    /// Unix seconds.
    pub at: u64,
    /// The window was on screen (not closed, hidden or minimized).
    pub open: bool,
    /// Sokki was the app in front.
    pub front: bool,
    /// Sokki quit to let its own update's installer run (Windows).
    #[serde(default)]
    pub for_update: bool,
    /// The version that installer was to put in place.
    #[serde(default)]
    pub updating_to: Option<String>,
}

/// How the main window comes up at this start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comeback {
    /// A normal start: the settings decide.
    Normal,
    /// Back after an update, and the window was closed: it stays closed.
    Closed,
    /// Back after an update, and the window was open behind other apps: it
    /// comes back behind them.
    Behind,
    /// Back after an update, and Sokki was in front: in front again.
    Front,
}

pub fn comeback_after(saved: Option<&AtQuit>, version: &str, now: u64) -> Comeback {
    match saved {
        Some(q)
            if q.version != version
                && now.saturating_sub(q.at)
                    <= if q.for_update {
                        UPDATE_RESTART_WITHIN_S
                    } else {
                        RESTART_WITHIN_S
                    } =>
        {
            match (q.open, q.front) {
                (false, _) => Comeback::Closed,
                (true, false) => Comeback::Behind,
                (true, true) => Comeback::Front,
            }
        }
        _ => Comeback::Normal,
    }
}

fn unix_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Whether Sokki is the app in front. Main thread.
fn in_front(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        objc2::MainThreadMarker::new()
            .is_some_and(|mtm| objc2_app_kit::NSApplication::sharedApplication(mtm).isActive())
    }
    // Windows has no app in front, only a window: Sokki's main window has
    // the focus (an "Update now" click, for one).
    #[cfg(target_os = "windows")]
    {
        app.get_webview_window("main")
            .is_some_and(|w| w.is_focused().unwrap_or(false))
    }
    // Linux: as before, never in front again after an update.
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = app;
        false
    }
}

/// Notes the window's state for the next start. Call at quit, on the main
/// thread.
pub fn note_at_quit(app: &AppHandle) {
    note_quit(app, None);
}

/// [`note_at_quit`] when Sokki quits for its own update's installer, which
/// is to install `to`.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn note_at_quit_for_update(app: &AppHandle, to: &str) {
    note_quit(app, Some(to));
}

/// The version an update failed to install, when this start is Sokki back
/// as the same version after quitting for it, however it was started (the
/// watchdog, the person, the installer). The installer's mark alone is no
/// success: a quiet NSIS run may skip a locked file and still finish, and
/// without a hold Sokki would quit for the same update every hour. Only
/// running the version it went for counts. Up to a day after the quit,
/// however late Sokki comes back (the same version proves the update didn't
/// land); older records are stale (a crash left one behind).
pub fn failed_update_after(saved: Option<&AtQuit>, version: &str, now: u64) -> Option<String> {
    let q = saved?;
    (q.for_update
        && q.version == version
        && q.updating_to.as_deref() != Some(version)
        && now.saturating_sub(q.at) <= FAILED_UPDATE_WITHIN_S)
        .then(|| q.updating_to.clone().unwrap_or_default())
}

/// How long after a quit for an update a same-version start still counts
/// as the update having failed.
const FAILED_UPDATE_WITHIN_S: u64 = 24 * 60 * 60;

/// How this start brings the window up, and the version an update failed
/// to install, if one did. After a quit for an update, only a start by the
/// update itself (the installer, which left its mark: `installed`; the
/// watchdog, whose environment Sokki inherits: `by_watchdog`) brings the
/// window back as it was. A start by the person in between shows it as
/// usual: they clicked, so something must appear.
pub fn comeback_for(
    saved: Option<&AtQuit>,
    version: &str,
    now: u64,
    installed: bool,
    by_watchdog: bool,
) -> (Comeback, Option<String>) {
    let failed_to = failed_update_after(saved, version, now);
    let back = match saved {
        // Neither the installer's mark nor the watchdog: the person
        // started it, so the window shows as usual.
        Some(q) if q.for_update && !installed && !by_watchdog => Comeback::Normal,
        // The update's own start soon after the quit stays out of the way;
        // a late one (the failure still counts for a day) shows as usual.
        Some(q) if failed_to.is_some() && now.saturating_sub(q.at) <= UPDATE_RESTART_WITHIN_S => {
            comeback_after_failed(q)
        }
        Some(_) if failed_to.is_some() => Comeback::Normal,
        _ => comeback_after(saved, version, now),
    };
    (back, failed_to)
}

/// How the window comes back after a failed update: never in front, since
/// nobody asked for this start either.
pub fn comeback_after_failed(q: &AtQuit) -> Comeback {
    if q.open {
        Comeback::Behind
    } else {
        Comeback::Closed
    }
}

/// The failed update this start found (its version and when Sokki quit for
/// it), until the update loop settles it ([`settle_verdict`]); the quit
/// record stays until then.
fn pending() -> &'static Mutex<Option<(String, u64)>> {
    static PENDING: OnceLock<Mutex<Option<(String, u64)>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(None))
}

fn lock_pending() -> std::sync::MutexGuard<'static, Option<(String, u64)>> {
    pending().lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether a failed update's verdict still waits.
pub fn verdict_pending() -> bool {
    lock_pending().is_some()
}

/// How long after the quit a failed-update verdict waits at least: the
/// installer may start late (the watchdog waits up to 3 minutes for it).
const VERDICT_AFTER_S: u64 = 4 * 60;

/// Whether a failed-update verdict can fall: no installer of Sokki runs and
/// the installer had time to start.
pub fn verdict_due(quit_at: u64, now: u64, installing: bool) -> bool {
    !installing && now.saturating_sub(quit_at) >= VERDICT_AFTER_S
}

/// Called by the update loop each minute, off the main thread, with whether
/// an installer of Sokki runs. When the verdict is due, this Sokki, the old
/// version, still runs: the update failed. Returns its version, once, and
/// uses up the record.
pub fn settle_verdict(app: &AppHandle, installing: bool) -> Option<String> {
    let mut pending = lock_pending();
    let (_, at) = pending.as_ref()?;
    if !verdict_due(*at, unix_s(), installing) {
        return None;
    }
    let (version, _) = pending.take()?;
    if let Ok(p) = crate::portable::resolve_app_data(app, AT_QUIT_FILE) {
        let _ = std::fs::remove_file(p);
    }
    Some(version)
}

fn note_quit(app: &AppHandle, updating_to: Option<&str>) {
    let for_update = updating_to.is_some();
    let Ok(p) = crate::portable::resolve_app_data(app, AT_QUIT_FILE) else {
        return;
    };
    let open = app
        .get_webview_window("main")
        .is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false));
    // A verdict still waits (no update can start meanwhile): the record of
    // the quit for that update stays, only the window's state is new, so
    // the next start can still call it failed.
    // Held to the end, so settle_verdict can't remove the file between
    // this read and the write.
    let pending = lock_pending();
    let kept = pending.is_some().then(|| {
        std::fs::read_to_string(&p)
            .ok()
            .and_then(|text| serde_json::from_str::<AtQuit>(&text).ok())
    });
    let state = if let Some(Some(q)) = kept {
        AtQuit {
            open,
            front: open && in_front(app),
            ..q
        }
    } else {
        AtQuit {
            version: app.package_info().version.to_string(),
            at: unix_s(),
            open,
            front: open && in_front(app),
            for_update,
            updating_to: updating_to.map(str::to_string),
        }
    };
    log::info!(
        "Main window at quit: open {}, in front {}",
        state.open,
        state.front
    );
    if let Err(e) = serde_json::to_string(&state)
        .map_err(std::io::Error::from)
        .and_then(|json| std::fs::write(p, json))
    {
        log::warn!("Main window: could not note its state at quit: {e}");
    }
}

/// How this start brings the window up. Reads the note from the last quit
/// once and removes it, so it counts for one start only; a note that names
/// a failed update stays until the update loop has settled it
/// ([`settle_verdict`]): no process scan here, on the main thread.
pub fn comeback(app: &AppHandle) -> Comeback {
    static THIS_START: OnceLock<Comeback> = OnceLock::new();
    *THIS_START.get_or_init(|| {
        let Ok(p) = crate::portable::resolve_app_data(app, AT_QUIT_FILE) else {
            return Comeback::Normal;
        };
        let saved: Option<AtQuit> = std::fs::read_to_string(&p)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let version = app.package_info().version.to_string();
        let now = unix_s();
        let installed = take_installed_mark();
        let by_watchdog = std::env::var_os("SOKKI_WATCHDOG_VERSION").is_some();
        // Read once: Sokki's own children (hooks, the sokki command, a later
        // restart) must not look started by the watchdog.
        #[cfg(target_os = "windows")]
        for var in [
            "SOKKI_WATCHDOG_EXE",
            "SOKKI_WATCHDOG_ARGS",
            "SOKKI_WATCHDOG_VERSION",
        ] {
            std::env::remove_var(var);
        }
        let (back, failed_to) = comeback_for(saved.as_ref(), &version, now, installed, by_watchdog);
        match (failed_to, saved.as_ref()) {
            (Some(v), Some(q)) => *lock_pending() = Some((v, q.at)),
            _ => {
                let _ = std::fs::remove_file(&p);
            }
        }
        back
    })
}

/// Whether an update's installer finished since the last start: it leaves
/// `update-installed` next to sokki.exe (src-tauri/nsis/installer.nsi,
/// `.onInstSuccess`). Taken away here, so it counts once.
fn take_installed_mark() -> bool {
    let Some(mark) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("update-installed")))
    else {
        return false;
    };
    let found = mark.exists();
    if found {
        let _ = std::fs::remove_file(&mark);
    }
    found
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

    fn quit(open: bool, front: bool) -> AtQuit {
        AtQuit {
            version: "0.2.1".into(),
            at: 1_000,
            open,
            front,
            for_update: false,
            updating_to: None,
        }
    }

    #[test]
    fn a_failed_update_comes_back_behind_and_names_the_version() {
        let open_front = AtQuit {
            for_update: true,
            updating_to: Some("0.2.2".into()),
            ..quit(true, true)
        };
        // Back as 0.2.1, the version that quit, without the installer's mark:
        // started by the watchdog or by hand.
        assert_eq!(
            failed_update_after(Some(&open_front), "0.2.1", 1_060).as_deref(),
            Some("0.2.2")
        );
        assert_eq!(comeback_after_failed(&open_front), Comeback::Behind);
        let closed = AtQuit {
            open: false,
            front: false,
            ..open_front.clone()
        };
        assert_eq!(comeback_after_failed(&closed), Comeback::Closed);
        // However late it comes back (a day), it still counts.
        assert_eq!(
            comeback_for(Some(&open_front), "0.2.1", 1_000 + 86_400, false, true),
            (Comeback::Normal, Some("0.2.2".into()))
        );
        // Two days later the record is stale (a crash left it): no failure.
        assert_eq!(
            comeback_for(Some(&open_front), "0.2.1", 1_000 + 2 * 86_400, false, true).1,
            None
        );
        // Updated: no failure.
        assert_eq!(failed_update_after(Some(&open_front), "0.2.2", 1_060), None);
        // Still 0.2.1 although the installer finished (a skipped locked
        // file): failed all the same, so the version is held back.
        assert_eq!(
            failed_update_after(Some(&open_front), "0.2.1", 1_060).as_deref(),
            Some("0.2.2")
        );
        assert_eq!(
            comeback_for(Some(&open_front), "0.2.1", 1_060, true, false),
            (Comeback::Behind, Some("0.2.2".into()))
        );
        // A quit that wasn't for an update, opened again: no failure.
        assert_eq!(
            failed_update_after(Some(&quit(true, true)), "0.2.1", 1_060),
            None
        );
    }

    #[test]
    fn only_the_update_itself_brings_the_window_back_as_it_was() {
        let closed = AtQuit {
            for_update: true,
            updating_to: Some("0.2.2".into()),
            ..quit(false, false)
        };
        // The installer restarted the new version: closed stays closed.
        assert_eq!(
            comeback_for(Some(&closed), "0.2.2", 1_060, true, false),
            (Comeback::Closed, None)
        );
        // The watchdog brought the old version back: closed, failure named.
        assert_eq!(
            comeback_for(Some(&closed), "0.2.1", 1_060, false, true),
            (Comeback::Closed, Some("0.2.2".into()))
        );
        // The new version, neither mark nor watchdog: a start by hand (or
        // an installer that couldn't write its mark): shown as usual.
        assert_eq!(
            comeback_for(Some(&closed), "0.2.2", 1_060, false, false),
            (Comeback::Normal, None)
        );
        // The person started it by hand meanwhile: the window shows, and
        // the failure is still named.
        assert_eq!(
            comeback_for(Some(&closed), "0.2.1", 1_060, false, false),
            (Comeback::Normal, Some("0.2.2".into()))
        );
    }

    #[test]
    fn a_failed_update_is_called_once_no_installer_runs_and_it_had_time() {
        // Right after the quit: the installer may still be starting.
        assert!(!verdict_due(1_000, 1_060, false));
        // An installer runs: never, however long.
        assert!(!verdict_due(1_000, 1_000 + 86_400, true));
        // Later, none running: now.
        assert!(verdict_due(1_000, 1_000 + 4 * 60, false));
    }

    #[test]
    fn a_windows_install_may_take_minutes_only_when_sokki_quit_for_it() {
        let closed = quit(false, false);
        // 5 minutes: a person installed by hand.
        assert_eq!(
            comeback_after(Some(&closed), "0.2.2", 1_300),
            Comeback::Normal
        );
        let by_update = AtQuit {
            for_update: true,
            ..closed
        };
        assert_eq!(
            comeback_after(Some(&by_update), "0.2.2", 1_300),
            Comeback::Closed
        );
        assert_eq!(
            comeback_after(Some(&by_update), "0.2.2", 1_000 + 56 * 60),
            Comeback::Normal
        );
    }

    #[test]
    fn after_an_update_the_window_comes_back_as_it_was() {
        let back = |q: AtQuit| comeback_after(Some(&q), "0.2.2", 1_008);
        assert_eq!(back(quit(false, false)), Comeback::Closed);
        assert_eq!(back(quit(true, false)), Comeback::Behind);
        assert_eq!(back(quit(true, true)), Comeback::Front);
    }

    #[test]
    fn a_person_opening_sokki_gets_a_normal_start() {
        let closed = quit(false, false);
        // The same version: quit and opened again, not an update.
        assert_eq!(
            comeback_after(Some(&closed), "0.2.1", 1_008),
            Comeback::Normal
        );
        // Long after the quit.
        assert_eq!(
            comeback_after(Some(&closed), "0.2.2", 5_000),
            Comeback::Normal
        );
        // No note (first start, or Sokki didn't quit properly).
        assert_eq!(comeback_after(None, "0.2.2", 1_008), Comeback::Normal);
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
