//! The pointing hand over the clickable parts of Sokki's floating pills (the
//! meeting pill, the dictation pill and the dictionary pill).
//!
//! CSS `cursor: pointer` alone never shows there, for two reasons measured on
//! 2026-11-30 with a probe app in the background (`docs/research/
//! pill-pointer-2026-11.md`):
//!
//! - WKWebView tracks the mouse only in the key window, and the pills never
//!   become key, so the page gets no mouse moves and sets no cursor.
//! - macOS ignores `NSCursor::set` from an app that isn't in front: the
//!   cursor stayed the arrow. With the connection property
//!   `SetsCursorInBackground` on, the same call showed the pointing hand.
//!
//! So Sokki turns that property on at start ([`allow_in_background`]) and
//! each pill checks the mouse against its clickable areas natively,
//! about 30 times a second while it shows ([`Tracker`]).

/// A rectangle in a pill window's page, in CSS pixels from its top left,
/// as `getBoundingClientRect` gives it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, specta::Type)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn contains(&self, (x, y): (f64, f64)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// The mouse (screen points, origin bottom left, as AppKit gives them) in
/// the page of a borderless window with this frame (`x, y, w, h`, same
/// coordinates): CSS pixels from the page's top left.
pub fn page_point(frame: (f64, f64, f64, f64), mouse: (f64, f64)) -> (f64, f64) {
    let (fx, fy, _, fh) = frame;
    (mouse.0 - fx, fy + fh - mouse.1)
}

/// Lets Sokki set the cursor while another app is in front. Once, at start.
#[cfg(target_os = "macos")]
pub fn allow_in_background() {
    use objc2_foundation::{NSNumber, NSString};
    use std::ffi::c_void;

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn _CGSDefaultConnection() -> i32;
        fn CGSSetConnectionProperty(
            cid: i32,
            target: i32,
            key: *const c_void,
            value: *const c_void,
        ) -> i32;
    }
    let key = NSString::from_str("SetsCursorInBackground");
    let yes = NSNumber::new_bool(true);
    // SAFETY: NSString and NSNumber(bool) are toll-free bridged to CFString
    // and CFBoolean; both outlive the call, which copies what it keeps.
    let err = unsafe {
        let cid = _CGSDefaultConnection();
        CGSSetConnectionProperty(
            cid,
            cid,
            &*key as *const NSString as *const c_void,
            &*yes as *const NSNumber as *const c_void,
        )
    };
    if err == 0 {
        log::info!("Pointer: Sokki may set the cursor while in the background");
    } else {
        log::warn!("Pointer: SetsCursorInBackground failed ({err}); pills show no pointing hand");
    }
}

/// One pill's pointer state. Main thread only.
pub struct Tracker {
    over: bool,
    ticks: u32,
}

impl Tracker {
    pub const fn new() -> Self {
        Self {
            over: false,
            ticks: 0,
        }
    }

    /// Shows the pointing hand while `over` (the mouse is on something
    /// clickable) and the arrow once it leaves. Called every tick; sets the
    /// hand again each time, since the app in front may change the cursor.
    /// A few ticks after the mouse came over, logs which cursor macOS shows,
    /// so the log proves it.
    #[cfg(target_os = "macos")]
    pub fn update(&mut self, pill: &str, over: bool) {
        use objc2_app_kit::NSCursor;
        if over {
            NSCursor::pointingHandCursor().set();
            self.ticks = self.ticks.saturating_add(1);
            if self.ticks == 4 {
                log::info!(
                    "Pointer: over the {pill} pill, macOS shows {}",
                    system_cursor()
                );
            }
        } else if self.over {
            NSCursor::arrowCursor().set();
            self.ticks = 0;
        }
        self.over = over;
    }
}

#[cfg(not(target_os = "macos"))]
impl Tracker {
    /// Windows shows CSS `cursor: pointer` itself: the window under the
    /// mouse sets the cursor whether it is active or not.
    pub fn update(&mut self, _pill: &str, over: bool) {
        self.over = over;
        self.ticks = 0;
    }
}

/// The cursor macOS shows right now: "the pointing hand", "the arrow" or
/// "another cursor". `currentSystemCursor` is deprecated for screen
/// capture, but it is the one call that reads the cursor macOS shows.
#[cfg(target_os = "macos")]
#[allow(deprecated)]
fn system_cursor() -> &'static str {
    use objc2_app_kit::NSCursor;
    let image = |c: &NSCursor| c.image().TIFFRepresentation();
    let Some(now) = NSCursor::currentSystemCursor().and_then(|c| image(&c)) else {
        return "no cursor";
    };
    if image(&NSCursor::pointingHandCursor()).is_some_and(|d| d == now) {
        "the pointing hand"
    } else if image(&NSCursor::arrowCursor()).is_some_and(|d| d == now) {
        "the arrow"
    } else {
        "another cursor"
    }
}

/// The mouse in the page of `window` (see [`page_point`]). Main thread.
#[cfg(target_os = "macos")]
pub fn mouse_in_page(window: &tauri::WebviewWindow) -> Option<(f64, f64)> {
    use objc2_app_kit::{NSEvent, NSWindow};
    let ptr = window.ns_window().ok()?;
    // SAFETY: `ns_window` is the live NSWindow behind `window`; callers run
    // on the main thread.
    let ns_window = unsafe { &*(ptr as *const NSWindow) };
    let f = ns_window.frame();
    let m = NSEvent::mouseLocation();
    Some(page_point(
        (f.origin.x, f.origin.y, f.size.width, f.size.height),
        (m.x, m.y),
    ))
}

/// The mouse in the page of `window`, in CSS pixels from its top left.
/// Windows hands a window that isn't active its mouse moves too, but the
/// floating windows' timers and hover answers run here, as on the Mac.
#[cfg(target_os = "windows")]
pub fn mouse_in_page(window: &tauri::WebviewWindow) -> Option<(f64, f64)> {
    let cursor = window.cursor_position().ok()?;
    let at = window.inner_position().ok()?;
    let scale = window.scale_factor().ok()?;
    Some((
        (cursor.x - at.x as f64) / scale,
        (cursor.y - at.y as f64) / scale,
    ))
}

/// What a floating window's page can be clicked on (its buttons) and where
/// its rows are, in page pixels, as the page last sent them
/// ([`pointer_areas`]). For the windows that aren't pills: the meeting
/// reminder and the call question (`meeting/reminder.rs`,
/// `meeting/prompt.rs`), whose X and pointing hand need the mouse from here
/// too (Robin 2026-12-01: "The X does not appear on hover, because it's not
/// selected").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Areas {
    pub click: Vec<Rect>,
    pub rows: Vec<Rect>,
}

impl Areas {
    /// The button `p` is on (its index in `click`, the order the page
    /// sent them in), and the row it is on.
    pub fn hit(&self, p: (f64, f64)) -> (Option<usize>, Option<usize>) {
        (
            self.click.iter().position(|c| c.contains(p)),
            self.rows.iter().position(|r| r.contains(p)),
        )
    }
}

/// The event that tells a floating window's page which of its buttons the
/// mouse is on: the button's index in the order the page sent them, or
/// `null`. The page draws that button's hover from it (`is-hover`), since
/// CSS `:hover` never fires in a window that isn't key (Robin 2026-12-08:
/// "when I hover over the settings button there, I see no button
/// highlighting … that makes the banner seem broken to me").
pub const BUTTON_EVENT: &str = "pointer-button";

static AREAS: std::sync::Mutex<Vec<(String, Areas)>> = std::sync::Mutex::new(Vec::new());

/// The page of a floating window sends its buttons and rows whenever they
/// change (`src/meeting-prompt/main.tsx`).
#[tauri::command]
#[specta::specta]
pub fn pointer_areas(window: tauri::WebviewWindow, click: Vec<Rect>, rows: Vec<Rect>) {
    let label = window.label().to_string();
    if crate::test_mic::active() {
        log::info!(
            "Test mode: {label} sent {} button(s), {} row(s)",
            click.len(),
            rows.len()
        );
    }
    let mut all = AREAS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|(l, _)| *l != label);
    all.push((label, Areas { click, rows }));
}

/// What `label`'s page last sent; empty before it sent anything.
pub fn areas(label: &str) -> Areas {
    AREAS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|(l, _)| l == label)
        .map(|(_, a)| a.clone())
        .unwrap_or_default()
}

/// Forgets `label`'s areas, when its window goes.
pub fn forget_areas(label: &str) {
    AREAS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|(l, _)| l != label);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouse_lands_in_page_pixels_from_the_top_left() {
        // A 200×50 window whose bottom left is at (100, 800) on screen.
        let frame = (100.0, 800.0, 200.0, 50.0);
        assert_eq!(page_point(frame, (100.0, 850.0)), (0.0, 0.0));
        assert_eq!(page_point(frame, (150.0, 840.0)), (50.0, 10.0));
        assert_eq!(page_point(frame, (300.0, 800.0)), (200.0, 50.0));
    }

    #[test]
    fn a_rect_holds_its_top_left_edge_but_not_its_bottom_right() {
        let stop = Rect {
            x: 10.0,
            y: 6.0,
            w: 28.0,
            h: 28.0,
        };
        assert!(stop.contains((10.0, 6.0)));
        assert!(stop.contains((37.9, 33.9)));
        assert!(!stop.contains((38.0, 20.0)));
        assert!(!stop.contains((20.0, 34.0)));
        assert!(!stop.contains((9.9, 20.0)));
    }

    #[test]
    fn the_mouse_finds_its_row_and_whether_a_button_is_under_it() {
        let rect = |x, y, w, h| Rect { x, y, w, h };
        // Two reminder rows (14 px in, 56 high, 8 apart) and a button in
        // the second.
        let areas = Areas {
            click: vec![rect(380.0, 90.0, 80.0, 32.0)],
            rows: vec![rect(14.0, 14.0, 460.0, 56.0), rect(14.0, 78.0, 460.0, 56.0)],
        };
        assert_eq!(areas.hit((100.0, 30.0)), (None, Some(0)));
        assert_eq!(areas.hit((100.0, 100.0)), (None, Some(1)));
        assert_eq!(areas.hit((400.0, 100.0)), (Some(0), Some(1)));
        // Between the rows, and in the margin: no row.
        assert_eq!(areas.hit((100.0, 74.0)), (None, None));
        assert_eq!(areas.hit((5.0, 30.0)), (None, None));
        assert_eq!(Areas::default().hit((100.0, 30.0)), (None, None));
    }
}
