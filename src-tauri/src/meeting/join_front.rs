//! "Join" ends with the call in front, not Sokki (Robin, 2026-12-10: "wenn
//! ich den klicke auf 'join google meets' und meeting aufnahme startet: Dann
//! komme ich auf sokki, statt auf den neuen Google meets tab in chrome").
//!
//! What the system log showed for that click (macOS 26, 0.2.143): Sokki
//! became the front app while the recording started (13:58:16.881, Chrome
//! was in front before), `/usr/bin/open` then brought Chrome forward
//! (17.006), and 330 ms later macOS switched to the desktop that holds
//! Sokki's main window and made Sokki the front app again
//! (`SetManagedDisplayCurrentSpace`, 17.331). The person landed on Sokki.
//! docs/research/join-focus-2026-12.md.
//!
//! So the link opens from inside Sokki (`NSWorkspace`, which hands the
//! activation over when Sokki is the active app; `/usr/bin/open` is a
//! separate process that can't), and for a few seconds after, whenever Sokki
//! is the front app, Sokki hands the front to the app that opened the link
//! (only the active app may, macOS 14's cooperative activation). That works
//! whatever made Sokki active. The browser itself may pass the front on to
//! Zoom or Teams; any app but Sokki in front counts as done.
//!
//! Windows: the link opens through the shell (`ShellExecuteExW`, the
//! opener plugin). Windows lets the process the person last clicked hand
//! the foreground on (`AllowSetForegroundWindow`), and never brings a
//! hidden Sokki window forward by itself, so the watcher isn't needed.

#[cfg(target_os = "macos")]
use std::time::Duration;
use std::time::Instant;

use tauri::AppHandle;

#[cfg(target_os = "macos")]
/// How long after the open Sokki watches the front app. The desktop switch
/// above came 450 ms after the click; a browser that has to start takes
/// longer.
const WATCH: Duration = Duration::from_secs(4);
#[cfg(target_os = "macos")]
const EVERY: Duration = Duration::from_millis(150);
#[cfg(target_os = "macos")]
/// Hand-overs at most; if macOS keeps bringing Sokki back, it stays.
const MAX_HANDOVERS: u32 = 3;

/// What the watcher does on one look at the front app.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Sokki is in front: hand the front to the app that opened the link.
    HandOver,
    /// Another app is in front (the browser, or the call app it opened).
    Wait,
    /// Sokki is in front on purpose: its window asks to allow Screen
    /// Recording ("Join with screen" without the permission; Robin's pick B,
    /// 2026-12-08, `meeting-events.md`). The watcher stops.
    Stop,
}

/// One look: `front_pid` is the front app's process, `own_pid` Sokki's,
/// `asking` whether Sokki's window asks for Screen Recording.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn step(front_pid: Option<i32>, own_pid: i32, asking: bool) -> Step {
    if asking {
        Step::Stop
    } else if front_pid == Some(own_pid) {
        Step::HandOver
    } else {
        Step::Wait
    }
}

/// Windows: opens `link` in the app that handles it and lets that app take
/// the foreground.
#[cfg(target_os = "windows")]
pub fn open(app: &AppHandle, link: &str, host: &str) {
    use tauri_plugin_opener::OpenerExt;
    let begun = Instant::now();
    // SAFETY: plain Win32 call, no pointers.
    let _ = unsafe {
        windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(
            windows::Win32::UI::WindowsAndMessaging::ASFW_ANY,
        )
    };
    match app.opener().open_url(link, None::<&str>) {
        Ok(()) => log::info!(
            "Join: call opened ({host}) in {} ms",
            begun.elapsed().as_millis()
        ),
        Err(e) => log::warn!("Join: opening the call ({host}) failed: {e}"),
    }
}

/// Opens `link` in the app that handles it and keeps that app in front for
/// [`WATCH`]. Returns at once; the watching runs on its own thread.
#[cfg(target_os = "macos")]
pub fn open(app: &AppHandle, link: &str, host: &str) {
    let begun = Instant::now();
    let own_pid = std::process::id() as i32;
    let before = crate::autocorrect::front_app().map(|(_, id)| id);
    let (tx, rx) = std::sync::mpsc::channel();
    let url = link.to_string();
    let sent = app.run_on_main_thread(move || {
        let _ = tx.send(open_on_main(&url));
    });
    let opened = match sent {
        Ok(()) => rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|_| Err("the main thread took over 5 s".to_string())),
        Err(e) => Err(format!("can't reach the main thread: {e}")),
    };
    let (handler, sokki_active) = match opened {
        Ok(o) => o,
        Err(e) => {
            log::warn!("Join: opening the call ({host}) failed: {e}");
            return;
        }
    };
    log::info!(
        "Join: call opened ({host}) in {} in {} ms; in front before the click: {}; Sokki active: {sokki_active}",
        handler.as_deref().unwrap_or("the default app"),
        begun.elapsed().as_millis(),
        before.as_deref().unwrap_or("unknown"),
    );
    let app = app.clone();
    std::thread::spawn(move || watch(&app, own_pid, handler.as_deref(), begun));
}

#[cfg(target_os = "macos")]
/// Main thread. The bundle id of the app that opens `link`, and whether
/// Sokki was the active app (then it yields to that app first).
fn open_on_main(link: &str) -> Result<(Option<String>, bool), String> {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration,
    };
    use objc2_foundation::{NSBundle, NSError, NSString, NSURL};

    let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
    let url = NSURL::URLWithString(&NSString::from_str(link)).ok_or("not a link")?;
    let workspace = NSWorkspace::sharedWorkspace();
    // Test mode: SOKKI_TEST_OPEN_WITH=<path to an .app> opens the link in that
    // app instead of the default browser, so the stage test
    // (`scripts/stage/test-join-focus.sh`) can use a stand-in on a hidden
    // display and never touch the person's browser.
    let with_app = crate::test_mic::active()
        .then(|| std::env::var("SOKKI_TEST_OPEN_WITH").ok())
        .flatten()
        .filter(|p| !p.is_empty())
        .map(|p| NSURL::fileURLWithPath(&NSString::from_str(&p)));
    let handler = with_app
        .clone()
        .or_else(|| workspace.URLForApplicationToOpenURL(&url))
        .and_then(|app_url| NSBundle::bundleWithURL(&app_url))
        .and_then(|bundle| bundle.bundleIdentifier())
        .map(|id| id.to_string());
    let ns_app = NSApplication::sharedApplication(mtm);
    let sokki_active = ns_app.isActive();
    if sokki_active {
        if let Some(id) = &handler {
            ns_app.yieldActivationToApplicationWithBundleIdentifier(&NSString::from_str(id));
        }
    }
    let config = NSWorkspaceOpenConfiguration::configuration();
    config.setActivates(true);
    let done = RcBlock::new(|_app: *mut NSRunningApplication, error: *mut NSError| {
        // SAFETY: NSWorkspace passes a valid NSError or nil.
        if let Some(error) = unsafe { error.as_ref() } {
            log::warn!(
                "Join: macOS couldn't open the call: {}",
                error.localizedDescription()
            );
        }
    });
    match &with_app {
        Some(app_url) => workspace.openURLs_withApplicationAtURL_configuration_completionHandler(
            &objc2_foundation::NSArray::from_retained_slice(&[url.clone()]),
            app_url,
            &config,
            Some(&done),
        ),
        None => workspace.openURL_configuration_completionHandler(&url, &config, Some(&done)),
    }
    Ok((handler, sokki_active))
}

#[cfg(target_os = "macos")]
/// Off the main thread: looks at the front app every [`EVERY`] for
/// [`WATCH`] and hands Sokki's front over to `handler` (see the module).
fn watch(app: &AppHandle, own_pid: i32, handler: Option<&str>, begun: Instant) {
    let Some(handler) = handler.map(str::to_string) else {
        return;
    };
    let mut handovers = 0;
    while begun.elapsed() < WATCH {
        std::thread::sleep(EVERY);
        let front = crate::autocorrect::front_app();
        let asking = crate::video::asking_now().is_some();
        match step(front.as_ref().map(|(pid, _)| *pid), own_pid, asking) {
            Step::Wait => continue,
            Step::Stop => {
                log::info!("Join: Sokki asks for Screen Recording; it stays in front");
                return;
            }
            Step::HandOver => {}
        }
        if handovers == MAX_HANDOVERS {
            log::warn!(
                "Join: Sokki still in front after {MAX_HANDOVERS} hand-overs to {handler}; left so"
            );
            return;
        }
        handovers += 1;
        let (tx, rx) = std::sync::mpsc::channel();
        let id = handler.clone();
        let _ = app.run_on_main_thread(move || {
            let _ = tx.send(hand_over(&id));
        });
        let result = rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap_or_else(|_| Err("the main thread took over 2 s".into()));
        match result {
            Ok(()) => log::info!(
                "Join: Sokki came to the front {} ms after the click; handed it to {handler}",
                begun.elapsed().as_millis()
            ),
            Err(e) => log::warn!("Join: handing the front to {handler} failed: {e}"),
        }
    }
    log::info!(
        "Join: in front {} ms after the click: {}",
        begun.elapsed().as_millis(),
        crate::autocorrect::front_app()
            .map(|(_, id)| id)
            .unwrap_or_else(|| "unknown".into())
    );
}

#[cfg(target_os = "macos")]
/// Main thread, Sokki active: yields to `bundle_id`'s running app and asks
/// it to come forward.
fn hand_over(bundle_id: &str) -> Result<(), String> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationOptions, NSRunningApplication};
    use objc2_foundation::NSString;

    let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(
        bundle_id,
    ));
    let target = apps.firstObject().ok_or("it isn't running")?;
    NSApplication::sharedApplication(mtm).yieldActivationToApplication(&target);
    if target.activateWithOptions(NSApplicationActivationOptions::empty()) {
        Ok(())
    } else {
        Err("macOS declined".into())
    }
}

#[cfg(test)]
mod tests {
    use super::{step, Step};

    #[test]
    fn sokki_in_front_hands_over() {
        assert_eq!(step(Some(42), 42, false), Step::HandOver);
    }

    #[test]
    fn the_screen_recording_dialog_keeps_sokki_in_front() {
        assert_eq!(step(Some(42), 42, true), Step::Stop);
    }

    #[test]
    fn another_app_in_front_is_left_alone() {
        // The browser, or Zoom it opened, or nothing known.
        assert_eq!(step(Some(7), 42, false), Step::Wait);
        assert_eq!(step(None, 42, false), Step::Wait);
    }
}
