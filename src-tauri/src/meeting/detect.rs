//! Meeting detection in the app: when a call app starts using the microphone,
//! ask whether to record; when it stops, offer to stop (and stop on its own
//! after a while, so a recording never runs on after the call). Never starts
//! recording without the user saying yes.
//!
//! Detection itself is the `meeting-detect` crate (approach from Lark, MIT).

use meeting_detect::{MeetingEvent, Watcher, WatcherConfig};
#[cfg(not(target_os = "windows"))]
use std::process::Command;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

use super::MeetingManager;

/// Keeps the watcher alive and remembers which meeting detection started.
#[derive(Default)]
pub struct DetectState {
    watcher: Mutex<Option<Watcher>>,
    /// (app id, meeting id) of a recording started from a detection prompt.
    started: Mutex<Option<(String, String)>>,
    /// App id of the call running now, however the recording was started.
    current: Mutex<Option<String>>,
    /// App id of the call whose end Sokki is asking about now.
    asking: Mutex<Option<String>>,
    /// App id of the call whose recording Sokki stopped when it let go of
    /// the mic, until `Ended`: if it takes the mic back, Sokki asks again.
    stopped: Mutex<Option<String>>,
}

impl DetectState {
    /// App id of the call running now, if call detection saw one.
    pub fn current_call(&self) -> Option<String> {
        self.current
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

/// A recording started (from the prompt, a shortcut or the window): if a
/// call is running, Sokki says so in its chat (`chat_notice`), and the
/// recording belongs to that call: when the call ends, Sokki offers to stop
/// and stops by itself (see `MeetingEvent::Ended` in [`on_event`]). Before
/// 2026-11-27 only a recording started from the prompt did; one started by
/// hand during a call ran on after it (KNOWN_ISSUES.md X18).
pub fn recording_started(app: &AppHandle, meeting_id: &str) {
    let Some(state) = app.try_state::<Arc<DetectState>>() else {
        return;
    };
    let detected = state
        .current
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if let Some(call) = detected {
        log::info!("Meeting {meeting_id} records the {call} call; it stops when the call ends");
        *state.started.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((call, meeting_id.to_string()));
    }
    let call = state
        .current
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .or_else(crate::test_mic::call);
    if let Some(call) = call {
        #[cfg(target_os = "macos")]
        super::call_speakers::recording_started(app, meeting_id, &call);
        super::chat_notice::recording_started(app, meeting_id, &call);
        super::slack::recording_started(app, meeting_id, &call);
    }
}

/// Starts or stops the watcher to match the setting. Safe to call repeatedly.
pub fn sync_with_settings(app: &AppHandle) {
    let enabled = crate::settings::get_settings(app)
        .meetings
        .detection_enabled;
    let state = app.state::<Arc<DetectState>>();
    let mut watcher = state.watcher.lock().unwrap_or_else(|e| e.into_inner());
    match (enabled, watcher.is_some()) {
        (true, false) => {
            let handle = app.clone();
            match Watcher::spawn(WatcherConfig::default(), std::process::id(), move |event| {
                on_event(&handle, event)
            }) {
                Ok(w) => *watcher = Some(w),
                Err(e) => log::warn!("Meeting detection could not start: {e}"),
            }
        }
        (false, true) => {
            if let Some(w) = watcher.take() {
                w.stop();
            }
        }
        _ => {}
    }
}

/// Test mode (`SOKKI_TEST_CALL_ENDS`): a call event as the watcher would
/// send it, without a real call.
pub fn simulate(app: &AppHandle, event: MeetingEvent) {
    if crate::test_mic::active() {
        on_event(app, event);
    }
}

fn on_event(app: &AppHandle, event: MeetingEvent) {
    match event {
        MeetingEvent::Started { app: meeting } => {
            *app.state::<Arc<DetectState>>()
                .current
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(meeting.id.to_string());
            // The person is in a call: the reminder rows go.
            #[cfg(meetings)]
            super::reminder::call_started(app);
            if let Some(recording) = app.state::<Arc<MeetingManager>>().active_id() {
                // Started by the reminder's "join" for this call: the call's
                // end asks as for a recording from the call prompt.
                #[cfg(meetings)]
                if super::reminder::take_joined(&recording) {
                    *app.state::<Arc<DetectState>>()
                        .started
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) =
                        Some((meeting.id.to_string(), recording.clone()));
                }
                // Recording already runs (started before the call): the
                // call still gets its line.
                #[cfg(target_os = "macos")]
                super::call_speakers::recording_started(app, &recording, meeting.id);
                super::chat_notice::recording_started(app, &recording, meeting.id);
                // And its huddle thread, as for a recording started with it.
                super::slack::recording_started(app, &recording, meeting.id);
                return;
            }
            let handle = app.clone();
            let (id, name) = (meeting.id.to_string(), meeting.label().to_string());
            std::thread::spawn(move || {
                // Test mode: answered a second after it shows, as a person
                // would (`SOKKI_TEST_CALL_ANSWER`).
                if let Some(a) = crate::test_mic::call_answer() {
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_secs(1));
                        log::info!("Test mode: call row answered {a:?}");
                        super::prompt::answer(a);
                    });
                }
                // The screen can be recorded too (macOS only).
                let answer = super::prompt::ask(
                    &handle,
                    super::prompt::Kind::Started {
                        screen: cfg!(target_os = "macos"),
                    },
                    &name,
                    std::time::Duration::from_secs(45),
                );
                let started = match answer.as_deref() {
                    Some("record") => {
                        log::info!("Meeting start via call detection ({name})");
                        Some(super::start_meeting(&handle, Some(name)))
                    }
                    #[cfg(meetings)]
                    Some("record_screen") => {
                        log::info!("Meeting start with screen via call detection ({name})");
                        // The meeting records even if the screen can't
                        // (`video::add_to_meeting` says why).
                        Some(crate::video::start(&handle, Some(name.clone())))
                    }
                    // The row's gear: no recording, Settings at the switch.
                    #[cfg(meetings)]
                    Some("settings") => {
                        super::reminder::open_call_settings(&handle);
                        None
                    }
                    _ => None,
                };
                if started.is_some() {
                    crate::usage::count(&handle, crate::usage::Count::MeetingStartedFromCall);
                }
                if let Some(started) = started {
                    match started {
                        Ok(meeting_id) => {
                            let state = handle.state::<Arc<DetectState>>();
                            *state.started.lock().unwrap_or_else(|e| e.into_inner()) =
                                Some((id, meeting_id));
                        }
                        Err(e) => log::warn!("Starting the detected meeting failed: {e}"),
                    }
                }
            });
        }
        MeetingEvent::Released { app: meeting } => {
            log::info!("Call detection: {} let go of the microphone", meeting.name);
            // A recording started from now on doesn't belong to this call.
            {
                let state = app.state::<Arc<DetectState>>();
                let mut current = state.current.lock().unwrap_or_else(|e| e.into_inner());
                if current.as_deref() == Some(meeting.id) {
                    *current = None;
                }
            }
            ask_to_stop(app, &meeting.name, meeting.id, "let go of the microphone");
        }
        MeetingEvent::Resumed { app: meeting } => {
            let state = app.state::<Arc<DetectState>>();
            {
                let mut current = state.current.lock().unwrap_or_else(|e| e.into_inner());
                if current.is_none() {
                    *current = Some(meeting.id.to_string());
                }
            }
            let asking = state
                .asking
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            if asking.as_deref() == Some(meeting.id) {
                // A reconnect: the question goes, the recording goes on.
                log::info!(
                    "Call detection: {} took the microphone back; the call goes on, recording on",
                    meeting.name
                );
                super::prompt::answer(RESUMED.to_string());
                return;
            }
            let stopped = state
                .stopped
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            if stopped.as_deref() == Some(meeting.id) {
                // Stopped for its end, but the call went on: ask again, as
                // for a new call.
                log::info!(
                    "Call detection: {} took the microphone back after Sokki stopped; asking again",
                    meeting.name
                );
                on_event(app, MeetingEvent::Started { app: meeting });
            } else {
                log::info!("Call detection: {} took the microphone back", meeting.name);
            }
        }
        MeetingEvent::Ended { app: meeting, .. } => {
            let state = app.state::<Arc<DetectState>>();
            {
                let mut current = state.current.lock().unwrap_or_else(|e| e.into_inner());
                if current.as_deref() == Some(meeting.id) {
                    *current = None;
                }
            }
            {
                let mut stopped = state.stopped.lock().unwrap_or_else(|e| e.into_inner());
                if stopped.as_deref() == Some(meeting.id) {
                    *stopped = None;
                }
            }
            super::chat_notice::call_ended(app, meeting.id);
            // Normally `Released` asked already; this is the fallback.
            ask_to_stop(app, &meeting.name, meeting.id, "ended");
        }
    }
}

/// How long the "call ended" window counts down before Sokki stops. Robin
/// (2026-11-30): it took ~41 s (20 s `end_after`, then 20 s here), and he
/// stopped two calls by hand 14 s and 4 s after they ended; he wants the
/// end shown within a second (`active_poll_interval`) and "Sokki stoppt in
/// 4s", counting down, with time to keep it running.
const END_ASK: std::time::Duration = std::time::Duration::from_secs(4);

/// The answer [`MeetingEvent::Resumed`] gives the question for itself.
const RESUMED: &str = "resumed";

/// Whether the call `call` ending stops a recording: `Ok(meeting id)` when
/// it does, `Err(why not)` otherwise (logged, so a recording that runs on
/// says why).
fn stop_decision(
    owned: Option<&(String, String)>,
    asking: Option<&str>,
    recording: Option<&str>,
    call: &str,
) -> Result<String, String> {
    let Some(recording) = recording else {
        return Err("nothing records".into());
    };
    let Some((owner, meeting_id)) = owned else {
        return Err(format!(
            "recording {recording} belongs to no call (started before it, so maybe in person, or kept after it)"
        ));
    };
    if owner != call {
        return Err(format!("recording {recording} belongs to the {owner} call"));
    }
    if meeting_id != recording {
        return Err(format!(
            "recording {recording} is not the one the call started ({meeting_id})"
        ));
    }
    if asking == Some(call) {
        return Err("Sokki already asks".into());
    }
    Ok(meeting_id.clone())
}

/// The call `call` let go of the microphone or ended: if the recording
/// belongs to it, ask "Stop recording?" and stop after [`END_ASK`] without
/// an answer. `Resumed` withdraws the question.
fn ask_to_stop(app: &AppHandle, name: &str, call: &'static str, what: &str) {
    let state = app.state::<Arc<DetectState>>();
    let owned = state
        .started
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let recording = app.state::<Arc<MeetingManager>>().active_id();
    let mut asking = state.asking.lock().unwrap_or_else(|e| e.into_inner());
    let meeting_id = match stop_decision(
        owned.as_ref(),
        asking.as_deref(),
        recording.as_deref(),
        call,
    ) {
        Ok(id) => id,
        Err(why) => {
            log::info!("Call detection: the {name} call {what}; no stop: {why}");
            return;
        }
    };
    *asking = Some(call.to_string());
    drop(asking);
    log::info!(
        "Meeting {meeting_id}: the {name} call {what}; asking, stopping in {} s without an answer",
        END_ASK.as_secs()
    );
    let handle = app.clone();
    let name = name.to_string();
    std::thread::spawn(move || {
        let asked = std::time::Instant::now();
        let answer = super::prompt::ask(&handle, super::prompt::Kind::Ended, &name, END_ASK);
        let state = handle.state::<Arc<DetectState>>();
        *state.asking.lock().unwrap_or_else(|e| e.into_inner()) = None;
        match answer.as_deref() {
            Some("keep") => {
                log::info!("Meeting {meeting_id}: kept recording after the {name} call");
                *state.started.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
            Some(RESUMED) => {}
            _ => {
                let still_ours = handle.state::<Arc<MeetingManager>>().active_id().as_deref()
                    == Some(meeting_id.as_str());
                if still_ours {
                    log::info!(
                        "Meeting stop via call detection: the {name} call ended ({:.1} s after Sokki asked, answer {answer:?})",
                        asked.elapsed().as_secs_f64()
                    );
                    *state.stopped.lock().unwrap_or_else(|e| e.into_inner()) =
                        Some(call.to_string());
                    if let Err(e) = super::stop_meeting(&handle) {
                        log::warn!("Stopping the detected meeting failed: {e}");
                    }
                } else {
                    log::info!(
                        "Call detection: meeting {meeting_id} was already stopped when the {name} call ended"
                    );
                }
                *state.started.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
        }
    });
}

/// A notification banner, as Sokki: macOS's notification centre (Script
/// Editor via osascript only when the app can't use it), a toast on Windows.
pub fn notify(title: &str, body: &str) {
    #[cfg(target_os = "macos")]
    if super::notify_macos::notify(title, body, notify_osascript) {
        return;
    }
    #[cfg(target_os = "windows")]
    super::notify_windows::notify(title, body);
    #[cfg(not(target_os = "windows"))]
    notify_osascript(title, body);
}

#[cfg(not(target_os = "windows"))]
fn notify_osascript(title: &str, body: &str) {
    let script = format!(
        "display notification {} with title {}",
        applescript_string(body),
        applescript_string(title)
    );
    let _ = Command::new("osascript").args(["-e", &script]).spawn();
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
fn applescript_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::{applescript_string, stop_decision};

    fn owned(call: &str, id: &str) -> Option<(String, String)> {
        Some((call.to_string(), id.to_string()))
    }

    #[test]
    fn the_call_s_own_recording_stops() {
        let o = owned("slack", "m1");
        assert_eq!(
            stop_decision(o.as_ref(), None, Some("m1"), "slack"),
            Ok("m1".to_string())
        );
    }

    #[test]
    fn other_recordings_run_on_and_say_why() {
        let o = owned("slack", "m1");
        let why = |owned: Option<&(String, String)>, asking, rec, call| {
            stop_decision(owned, asking, rec, call).unwrap_err()
        };
        assert_eq!(why(o.as_ref(), None, None, "slack"), "nothing records");
        assert!(why(None, None, Some("m1"), "slack").contains("belongs to no call"));
        assert!(why(o.as_ref(), None, Some("m1"), "chrome").contains("belongs to the slack call"));
        assert!(why(o.as_ref(), None, Some("m2"), "slack").contains("not the one"));
        // Released asked; Ended 20 s later doesn't ask a second time.
        assert_eq!(
            why(o.as_ref(), Some("slack"), Some("m1"), "slack"),
            "Sokki already asks"
        );
    }

    #[test]
    fn quotes_are_escaped() {
        assert_eq!(applescript_string(r#"a "b" \c"#), r#""a \"b\" \\c""#);
    }
}
