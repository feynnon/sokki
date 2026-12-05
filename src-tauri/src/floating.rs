//! Sokki's floating windows: the meeting rows top right (calendar reminder,
//! call question, call ended, Auto-Start), the recording pill and the
//! dictation pill. A click on one must leave the person where they are.
//!
//! A click on an ordinary window of an app in the background activates that
//! app. So the X on a meeting row made Sokki the active app, its main window
//! came forward as soon as the row was gone, and the app the person was in
//! lost the keyboard (Robin, 2026-12-05: "wenn ein Meeting aufpoppt, ich das
//! x klicke … dann ist sokki danach offen"). macOS leaves the app in front
//! alone only for a window that carries the window server's "prevents
//! activation" tag, which AppKit sets for a panel *created* with the
//! non-activating style. Tauri creates plain windows, and setting the style
//! afterwards (as `tauri-nspanel` does for the dictation pill) doesn't set
//! the tag; Sokki sets it itself (measured 2026-12-05,
//! docs/research/floating-window-focus-2026-12.md).
//!
//! A button that should open Sokki (the gear, a click on the recording pill)
//! still does: it asks for the main window explicitly
//! (`crate::show_main_window`).
//!
//! A window that goes for good goes through [`destroy`], never
//! `WebviewWindow::destroy`: WebKit watches the window by key-value
//! observing, which lives in the window's class, so the class must be back
//! before the window is taken down. Without that the app aborted on the first
//! closed row ("Rust cannot catch foreign exceptions").

use tauri::WebviewWindow;

/// What a window was before [`keep_focus`] changed its class, by its address.
#[cfg(target_os = "macos")]
static BEFORE: std::sync::Mutex<Vec<(usize, &'static objc2::runtime::AnyClass)>> =
    std::sync::Mutex::new(Vec::new());

/// Makes clicks on `window` leave the app in front alone: it becomes a panel
/// with the non-activating style that never takes the keyboard, and the
/// window server is told so. Call on the main thread, right after the window
/// is built or shown (calling it again is fine), and take the window down with
/// [`destroy`]. The tag is then read
/// back, with a warning if it didn't stick (a macOS update could drop the
/// private call it needs).
#[cfg(target_os = "macos")]
pub fn keep_focus(window: &WebviewWindow) {
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{msg_send, ClassType, MainThreadMarker};
    use objc2_app_kit::{NSPanel, NSWindow, NSWindowStyleMask};

    let label = window.label();
    if MainThreadMarker::new().is_none() {
        log::warn!("Floating window {label}: not on the main thread; a click activates Sokki");
        return;
    }
    let Ok(ptr) = window.ns_window() else {
        log::warn!("Floating window {label}: no native window; a click activates Sokki");
        return;
    };
    // SAFETY: the live NSWindow behind `window`, on the main thread.
    let ns_window = unsafe { &*(ptr as *const NSWindow) };
    // SAFETY: `isKindOfClass:` on a live object with a registered class.
    let is_panel: Bool = unsafe { msg_send![ns_window, isKindOfClass: NSPanel::class()] };
    if !is_panel.as_bool() {
        let class = panel::FloatingPanel::class();
        // SAFETY: NSPanel adds no instance variables to NSWindow, and the
        // window's own class (tao's) adds only a flag read by the two methods
        // `FloatingPanel` overrides, so the object fits the new class. The
        // object stays alive and is released by its owner as before.
        let before = unsafe { AnyObject::set_class(&*(ptr as *const AnyObject), class) };
        let mut all = BEFORE.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|(p, _)| *p != ptr as usize);
        all.push((ptr as usize, before));
        // A panel would otherwise be free to hide while Sokki is inactive,
        // which is when these windows show.
        ns_window.setHidesOnDeactivate(false);
    }
    ns_window.setStyleMask(ns_window.styleMask() | NSWindowStyleMask::NonactivatingPanel);
    set_tag(ns_window);
    check_later(window.clone(), ns_window.windowNumber());
}

/// Tells the window server that a click on `ns_window` activates nothing.
/// AppKit does this only when a panel is created with the non-activating
/// style; this private call is what it uses then. Switched off first, since a
/// second "on" alone would be a no-op if AppKit believes it already is.
#[cfg(target_os = "macos")]
fn set_tag(ns_window: &objc2_app_kit::NSWindow) {
    use objc2::runtime::Bool;
    use objc2::{msg_send, sel};

    let tag = sel!(_setPreventsActivation:);
    // SAFETY: `respondsToSelector:` on a live object.
    let responds: Bool = unsafe { msg_send![ns_window, respondsToSelector: tag] };
    if responds.as_bool() {
        // SAFETY: the method takes one BOOL and returns nothing (checked on
        // macOS 26; it exists since the style does).
        unsafe {
            let _: () = msg_send![ns_window, _setPreventsActivation: Bool::NO];
            let _: () = msg_send![ns_window, _setPreventsActivation: Bool::YES];
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn keep_focus(_window: &WebviewWindow) {}

/// Takes a floating window down for good, giving it its own class back first
/// (see the module's docs). Main thread. Not `close()`, which the app turns
/// into a hide.
pub fn destroy(window: &WebviewWindow) {
    #[cfg(target_os = "macos")]
    if let Ok(ptr) = window.ns_window() {
        let before = {
            let mut all = BEFORE.lock().unwrap_or_else(|e| e.into_inner());
            all.iter()
                .position(|(p, _)| *p == ptr as usize)
                .map(|i| all.swap_remove(i).1)
        };
        if let Some(class) = before {
            // SAFETY: the same live object, back in the class it was created
            // with (and observed in).
            unsafe {
                objc2::runtime::AnyObject::set_class(
                    &*(ptr as *const objc2::runtime::AnyObject),
                    class,
                );
            }
        }
    }
    if let Err(e) = window.destroy() {
        log::warn!(
            "Floating window {}: could not remove it: {e}",
            window.label()
        );
    }
}

/// Reads the window server's tag back and sets it again while it is missing.
/// It only arrives once the main thread's run loop committed the change, and
/// during startup the dictation pill's sometimes doesn't arrive at all
/// (docs/research/floating-window-focus-2026-12.md).
#[cfg(target_os = "macos")]
fn check_later(window: WebviewWindow, window_number: isize) {
    std::thread::spawn(move || {
        let label = window.label().to_string();
        let mut last = None;
        let mut again = 0;
        for check in 1..=CHECKS {
            std::thread::sleep(CHECK_EVERY);
            last = prevents_activation(window_number);
            if last != Some(false) {
                break;
            }
            if check % CHECKS_PER_RETRY == 0 {
                again += 1;
                set_tag_again(&window, window_number);
            }
        }
        match last {
            Some(true) => {
                if crate::test_mic::active() {
                    log::info!("Floating window {label}: a click leaves the app in front alone");
                }
                if again > 0 {
                    log::info!("Floating window {label}: the tag needed setting again ({again}x)");
                }
            }
            Some(false) => {
                log::warn!(
                    "Floating window {label}: a click activates Sokki (the tag didn't stick)"
                )
            }
            None => log::debug!("Floating window {label}: gone before the check"),
        }
    });
}

#[cfg(target_os = "macos")]
fn set_tag_again(window: &WebviewWindow, window_number: isize) {
    use tauri::Manager;

    let app = window.app_handle().clone();
    let label = window.label().to_string();
    let _ = window.app_handle().run_on_main_thread(move || {
        // Looked up again: the window may be gone by now.
        let Some(ptr) = app
            .get_webview_window(&label)
            .and_then(|w| w.ns_window().ok())
        else {
            return;
        };
        // SAFETY: the live NSWindow behind that label, on the main thread.
        let ns_window = unsafe { &*(ptr as *const objc2_app_kit::NSWindow) };
        if ns_window.windowNumber() == window_number {
            set_tag(ns_window);
        }
    });
}

#[cfg(target_os = "macos")]
const CHECK_EVERY: std::time::Duration = std::time::Duration::from_millis(500);
/// Every 2 s.
#[cfg(target_os = "macos")]
const CHECKS_PER_RETRY: u32 = 4;
/// 30 s in all.
#[cfg(target_os = "macos")]
const CHECKS: u32 = 60;

/// Whether the window server will leave the app in front alone on a click.
/// `None`: the window server doesn't know the window (any more).
#[cfg(target_os = "macos")]
fn prevents_activation(window_number: isize) -> Option<bool> {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn _CGSDefaultConnection() -> i32;
        fn CGSGetWindowTags(cid: i32, wid: u32, tags: *mut u32, bits: i32) -> i32;
    }
    /// `kCGSPreventsActivationTagBit`.
    const PREVENTS_ACTIVATION: u32 = 1 << 16;
    let number = u32::try_from(window_number).ok().filter(|n| *n > 0)?;
    let mut tags = [0u32; 2];
    // SAFETY: room for the 64 tag bits asked for.
    let err = unsafe { CGSGetWindowTags(_CGSDefaultConnection(), number, tags.as_mut_ptr(), 64) };
    (err == 0).then_some(tags[0] & PREVENTS_ACTIVATION != 0)
}

/// Test mode with `SOKKI_TEST_WINDOW=1`: the window shows, but far off every
/// screen, fully transparent and letting clicks through, so its page runs as
/// on screen while nothing shows. Call on the main thread.
pub fn park_off_screen(window: &WebviewWindow) {
    // macOS keeps 40 px of a window on screen, hence transparent too.
    let _ = window.set_position(tauri::PhysicalPosition::new(-30_000, -30_000));
    let _ = window.set_ignore_cursor_events(true);
    #[cfg(target_os = "macos")]
    if let Ok(ptr) = window.ns_window() {
        // SAFETY: the live NSWindow behind `window`, on the main thread.
        unsafe { &*(ptr as *const objc2_app_kit::NSWindow) }.setAlphaValue(0.0);
    }
}

#[cfg(target_os = "macos")]
mod panel {
    use objc2::{define_class, MainThreadOnly};
    use objc2_app_kit::NSPanel;

    define_class!(
        // SAFETY: NSPanel may be subclassed; no ivars, and the two methods
        // only answer a question.
        #[unsafe(super(NSPanel))]
        #[thread_kind = MainThreadOnly]
        #[name = "SokkiFloatingPanel"]
        pub struct FloatingPanel;

        impl FloatingPanel {
            // Never the key window: what is typed stays where it was.
            #[unsafe(method(canBecomeKeyWindow))]
            fn can_become_key(&self) -> bool {
                false
            }

            #[unsafe(method(canBecomeMainWindow))]
            fn can_become_main(&self) -> bool {
                false
            }
        }
    );
}
