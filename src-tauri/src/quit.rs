//! How the app process ends.
//!
//! Every quit (the menu's Quit, the tray's Quit, an update restart, the Dock)
//! ends in `RunEvent::Exit`. Before 4 Dec 2026 the process then left through
//! `exit()`: AppKit's `-[NSApplication terminate:]` calls it after
//! `applicationWillTerminate:`, and Tauri's `app.exit` through tao. `exit()`
//! runs the C++ static destructors (ggml, whisper, the speaker model) on the
//! main thread while background threads such as `auto-meeting` are still
//! inside that C++ code. A destroyed `std::mutex` then makes them call
//! `std::terminate`, and macOS shows "Sokki quit unexpectedly" after a quit
//! or update (KNOWN_ISSUES X25; report of 3 Dec 2026 16:14: main thread in
//! `~mutex` under `__cxa_finalize_ranges`, `auto-meeting` in `std::terminate`).
//!
//! So once everything that matters is saved, the process leaves with
//! `_exit`, which runs no destructors. What `exit()` did that still matters
//! is done here first: the stores are saved (the store plugin's own `Exit`
//! handler ran before ours, and `cleanup_before_exit` drops them, which
//! writes any pending auto-save), and the log is flushed. Rust runs no
//! destructors at `exit()` either, so nothing Rust-side is skipped.

use std::sync::atomic::{AtomicI32, Ordering};
use tauri::AppHandle;

/// No code seen yet: a quit from AppKit (menu, Dock, AppleEvent) has none.
const NO_CODE: i32 = i32::MIN;

/// The code of the last `RunEvent::ExitRequested`.
static REQUESTED_CODE: AtomicI32 = AtomicI32::new(NO_CODE);

/// Remembers the exit code `app.exit(code)` or `app.restart()` asked for.
pub fn note_requested(code: Option<i32>) {
    if let Some(code) = code {
        REQUESTED_CODE.store(code, Ordering::SeqCst);
    }
}

/// What to do once the app's own exit work is done.
#[derive(Debug, PartialEq, Eq)]
pub enum Leave {
    /// Leave at once with this code, without running destructors.
    Now(i32),
    /// `app.restart()`: Tauri starts the new process after this returns and
    /// then calls `exit()` itself.
    TauriRestart,
}

/// Decides how to leave, from the code the app asked for (if any).
pub fn decide(requested: Option<i32>) -> Leave {
    match requested {
        Some(code) if code == tauri::RESTART_EXIT_CODE => Leave::TauriRestart,
        Some(code) => Leave::Now(code),
        None => Leave::Now(0),
    }
}

fn requested() -> Option<i32> {
    match REQUESTED_CODE.load(Ordering::SeqCst) {
        NO_CODE => None,
        code => Some(code),
    }
}

/// Ends the process. Call it last in the `RunEvent::Exit` handler, after
/// everything that must reach the disk has been written.
pub fn finish(app: &AppHandle) {
    let code = match decide(requested()) {
        Leave::TauriRestart => {
            log::info!("Quit: restarting through Tauri");
            return;
        }
        Leave::Now(code) => code,
    };
    // Test mode only: the old way out, so the quit test can show the abort
    // it guards against (`scripts/test-quit.sh`).
    if crate::test_mic::active() && std::env::var_os("SOKKI_TEST_PLAIN_EXIT").is_some() {
        log::info!("Quit: test mode, leaving through exit() as before");
        return;
    }
    // The stores are dropped here, which writes a pending auto-save.
    app.cleanup_before_exit();
    log::info!("Quit: everything saved; leaving without C++ destructors (code {code})");
    log::logger().flush();
    {
        use std::io::Write;
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().flush();
    }
    // SAFETY: `_exit` only ends the process; nothing is read or written.
    unsafe { libc::_exit(code) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quit_from_appkit_leaves_with_zero() {
        assert_eq!(decide(None), Leave::Now(0));
    }

    #[test]
    fn app_exit_keeps_its_code() {
        assert_eq!(decide(Some(3)), Leave::Now(3));
    }

    #[test]
    fn a_tauri_restart_is_left_to_tauri() {
        assert_eq!(decide(Some(tauri::RESTART_EXIT_CODE)), Leave::TauriRestart);
    }
}
