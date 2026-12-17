//! The line Sokki posts into the meeting chat when it starts recording a
//! call, so everyone in the call knows, and can say no.
//!
//! - Once per call, from the person's own account, through the meeting
//!   app's chat field (`meeting-chat` crate, macOS Accessibility). Zoom and
//!   Teams apps, Google Meet in Chrome, Arc, Edge and Brave.
//! - Then Sokki watches that chat. When someone writes "stop" (or "stopp")
//!   as a message of its own, Sokki ends the recording, deletes it, and
//!   answers in the chat. GDPR Art. 21 wants an objection to work in
//!   practice (BayLDA report 2025, 13.1); Sokki can't take one voice out
//!   of the mixed call audio, so it deletes the whole recording.
//! - If the line can't be posted, a small banner says so at once, and a
//!   notice (`ChatNoticeNotPosted`) stays in the window and the menu bar.
//! - `meetings.chat_notice` (Robin, 2026-12-06/07, docs/research/
//!   chat-notice-2026-12.md): `ask` (default) shows a row top right on every
//!   recorded call, "Du nimmst auf" with one button, "Im Zoom-Chat
//!   mitteilen"; the X or 20 s without a click post nothing, the gear opens
//!   the choice in Settings. `always` posts without asking, `never` doesn't.
//! - The line is the user's own (`meetings.chat_notice_text`) or Sokki's,
//!   which speaks to nobody in particular, so it suits "du" and "Sie" calls
//!   alike (Robin, 2026-12-07).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use meeting_chat::{PostError, Target};
use tauri::{AppHandle, Manager};

use super::MeetingManager;
use crate::settings::ChatNoticeMode;

/// How long the row waits for a click; then nothing is posted.
const ASK_FOR: Duration = Duration::from_secs(20);
/// The longest line Sokki types into a chat.
const MAX_CHARS: usize = 300;
/// How long Sokki keeps trying while the meeting isn't on screen yet
/// (still joining, Meet in a background tab, someone typing a draft).
const TRY_FOR: Duration = Duration::from_secs(120);
const RETRY_EVERY: Duration = Duration::from_secs(5);
const WATCH_EVERY: Duration = Duration::from_secs(3);
/// How often a line that didn't arrive in the field is typed again.
const MAX_NOT_TYPED: u32 = 2;

/// The texts, in the language of Sokki's interface (German or English).
pub struct Texts {
    /// Sokki's own line, when the user wrote none.
    pub notice: &'static str,
    pub stopped_reply: &'static str,
    /// Banners for the person; `{app}` is "Zoom", "Teams" or "Google Meet".
    pub stopped_banner: &'static str,
    pub failed_banner: &'static str,
    pub needs_accessibility: &'static str,
}

pub fn texts(app_language: &str) -> Texts {
    if app_language.to_lowercase().starts_with("de") {
        Texts {
            // Neither "du" nor "Sie" (Robin, 2026-12-07). Before: "Ich nehme
            // lokal mit Sokki auf. Nicht okay? Schreib „stopp“." (3.12.),
            // "Ich schreibe lokal mit Sokki mit, … sokki.org" (24.11.).
            notice: "Ich nehme lokal mit Sokki auf. Wer das nicht m\u{f6}chte, schreibt \u{201E}stopp\u{201C}.",
            stopped_reply: "Gestoppt und gelöscht.",
            stopped_banner: "Jemand hat \u{201E}stopp\u{201C} in den {app}-Chat geschrieben. Die Aufnahme ist gestoppt und gelöscht.",
            failed_banner: "Der Hinweis im {app}-Chat ging nicht. Sag den anderen, dass du aufnimmst.",
            needs_accessibility: " Sokki braucht dafür die Bedienungshilfen.",
        }
    } else {
        Texts {
            // The English counterpart; English addresses nobody in a
            // particular register anyway.
            notice: "I'm recording locally with Sokki. If that's not okay, type \u{201C}stop\u{201D}.",
            stopped_reply: "Stopped and deleted.",
            stopped_banner: "Someone wrote \u{201C}stop\u{201D} in the {app} chat. The recording is stopped and deleted.",
            failed_banner: "Couldn't post the notice in the {app} chat. Let the others know you're recording.",
            needs_accessibility: " Sokki needs Accessibility for it.",
        }
    }
}

/// Which call already got its line: once per call, also when the recording
/// is stopped and started again during it.
#[derive(Default)]
pub struct ChatNoticeState {
    noticed: Mutex<Option<String>>,
}

/// The call (a `meeting-detect` app id) has ended.
pub fn call_ended(app: &AppHandle, call_app: &str) {
    let state = app.state::<Arc<ChatNoticeState>>();
    let mut noticed = state.noticed.lock().unwrap_or_else(|e| e.into_inner());
    if noticed.as_deref() == Some(call_app) {
        *noticed = None;
    }
}

/// The line that goes into the chat: the user's own, on one line and at
/// most [`MAX_CHARS`], or Sokki's. A line that is itself "stop" would end
/// the recording it announces, so Sokki's goes instead.
pub fn line(custom: &str, app_language: &str) -> String {
    let own = custom.split_whitespace().collect::<Vec<_>>().join(" ");
    if own.is_empty() || meeting_chat::is_stop(&own) {
        return texts(app_language).notice.to_string();
    }
    own.chars().take(MAX_CHARS).collect()
}

/// The app's short name on the row's button: "Im Meet-Chat mitteilen".
fn short_name(target: Target) -> &'static str {
    match target {
        Target::Meet { .. } => "Meet",
        _ => target.name(),
    }
}

/// Sokki started recording `meeting_id` while the call in `call_app` runs.
pub fn recording_started(app: &AppHandle, meeting_id: &str, call_app: &str) {
    let settings = crate::settings::get_settings(app);
    let mode = settings.meetings.chat_notice;
    if mode == ChatNoticeMode::Never {
        return;
    }
    let Some(target) = Target::for_app(call_app) else {
        log::info!("Chat notice: {call_app} has no chat Sokki can write in");
        return;
    };
    {
        let state = app.state::<Arc<ChatNoticeState>>();
        let mut noticed = state.noticed.lock().unwrap_or_else(|e| e.into_inner());
        if noticed.as_deref() == Some(call_app) {
            log::info!(
                "Chat notice: already posted or asked in this {} call",
                target.name()
            );
            return;
        }
        *noticed = Some(call_app.to_string());
    }
    // A new call: an earlier call's failed notice is old news.
    crate::notices::clear(app, crate::notices::NoticeSource::Chat);
    let texts = texts(&settings.app_language);
    let line = line(&settings.meetings.chat_notice_text, &settings.app_language);
    let (app, meeting_id) = (app.clone(), meeting_id.to_string());
    let spawned = std::thread::Builder::new()
        .name("chat-notice".into())
        .spawn(move || {
            if mode == ChatNoticeMode::Ask && !ask(&app, &meeting_id, target) {
                return;
            }
            run(&app, &meeting_id, target, &line, texts)
        });
    if let Err(e) = spawned {
        log::warn!("Chat notice: could not start: {e}");
    }
}

/// The row top right: "Du nimmst auf", "Im Zoom-Chat mitteilen". True when
/// clicked. The gear opens the choice in Settings and posts nothing; the
/// row goes when the recording ends before an answer.
fn ask(app: &AppHandle, meeting_id: &str, target: Target) -> bool {
    use super::prompt::{self, Kind};
    let answer = match test_answer() {
        Some(a) => (a != "none").then_some(a),
        None => {
            let watch = withdraw_when_stopped(app, meeting_id);
            let (shown, answer) =
                prompt::ask_checked(app, Kind::ChatNotice, short_name(target), ASK_FOR);
            drop(watch);
            if !shown {
                log::info!("Chat notice question could not be shown; nothing posted");
                return false;
            }
            answer
        }
    };
    log::info!(
        "Chat notice question in {}: {}",
        target.name(),
        answer.as_deref().unwrap_or("no answer, nothing posted")
    );
    match answer.as_deref() {
        Some("post") => still_recording(app, meeting_id),
        Some("settings") => {
            #[cfg(meetings)]
            super::reminder::open_chat_settings(app);
            false
        }
        _ => false,
    }
}

/// While the row is up: when the recording ends, the row goes. Dropping
/// the guard ends the watch.
fn withdraw_when_stopped(app: &AppHandle, meeting_id: &str) -> WatchGuard {
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (app, id, flag) = (app.clone(), meeting_id.to_string(), done.clone());
    let _ = std::thread::Builder::new()
        .name("chat-notice-watch".into())
        .spawn(move || {
            use std::sync::atomic::Ordering;
            // Give the row a moment to come up before watching.
            std::thread::sleep(Duration::from_millis(500));
            while !flag.load(Ordering::Relaxed) {
                if !still_recording(&app, &id) {
                    super::prompt::withdraw(super::prompt::Kind::ChatNotice);
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
    WatchGuard(done)
}

struct WatchGuard(Arc<std::sync::atomic::AtomicBool>);

impl Drop for WatchGuard {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Test mode (`SOKKI_TEST_CHAT_ANSWER=post|no|settings|none`): the row's
/// answer, after a second, without a window.
fn test_answer() -> Option<String> {
    if !crate::test_mic::active() {
        return None;
    }
    let a = std::env::var("SOKKI_TEST_CHAT_ANSWER").ok()?;
    std::thread::sleep(Duration::from_secs(1));
    Some(a)
}

fn still_recording(app: &AppHandle, meeting_id: &str) -> bool {
    app.state::<Arc<MeetingManager>>().active_id().as_deref() == Some(meeting_id)
}

fn run(app: &AppHandle, meeting_id: &str, target: Target, line: &str, texts: Texts) {
    // Let the call window settle (the start prompt was just answered).
    std::thread::sleep(Duration::from_secs(2));
    let start = Instant::now();
    // Each try brings the call app forward: a line that didn't arrive is
    // tried again only so often (the person may be working elsewhere).
    let mut not_typed = 0;
    let mut chat = loop {
        if !still_recording(app, meeting_id) {
            return;
        }
        match meeting_chat::post(target, line) {
            Ok(chat) => {
                log::info!("Chat notice posted in {} for {meeting_id}", target.name());
                crate::notices::clear(app, crate::notices::NoticeSource::Chat);
                break chat;
            }
            Err(PostError::NotTyped) if not_typed < MAX_NOT_TYPED && start.elapsed() < TRY_FOR => {
                not_typed += 1;
                log::info!("Chat notice: the line didn't arrive in the field; trying again");
                std::thread::sleep(RETRY_EVERY);
            }
            Err(e) if e.retryable() && e != PostError::NotTyped && start.elapsed() < TRY_FOR => {
                log::info!("Chat notice: {e}; trying again");
                std::thread::sleep(RETRY_EVERY);
            }
            Err(e) => {
                log::warn!("Chat notice not posted in {}: {e}", target.name());
                // A call that ended meanwhile needs no warning any more.
                if still_recording(app, meeting_id) {
                    failed(app, target, &e, &texts);
                }
                return;
            }
        }
    };
    while still_recording(app, meeting_id) {
        std::thread::sleep(WATCH_EVERY);
        match chat.stop_requested() {
            Some(true) => {
                log::info!(
                    "Chat notice: someone wrote stop in the {} chat",
                    target.name()
                );
                if !still_recording(app, meeting_id) {
                    return;
                }
                match super::discard_meeting(app) {
                    Ok(id) => {
                        log::info!("Meeting {id} stopped and deleted after a stop in the chat")
                    }
                    Err(e) => log::warn!("Stopping after a stop in the chat failed: {e}"),
                }
                if let Err(e) = chat.reply(texts.stopped_reply) {
                    log::warn!("Chat notice: reply not posted: {e}");
                }
                banner(&texts.stopped_banner.replace("{app}", target.name()));
                return;
            }
            Some(false) => {}
            None => {
                log::info!(
                    "Chat notice: the {} chat can't be read any more; not watching it",
                    target.name()
                );
                return;
            }
        }
    }
}

/// A banner for the person; in test mode only logged.
fn banner(body: &str) {
    if crate::test_mic::active() {
        log::info!("Chat notice: test mode, banner not shown: {body}");
    } else {
        super::detect::notify(crate::brand::app_name(), body);
    }
}

/// The banner now (the person is in the call and should tell the others),
/// and a notice that stays until the next post goes through: on 17 Dec 2026
/// a failed post in Meet went unnoticed.
fn failed(app: &AppHandle, target: Target, error: &PostError, texts: &Texts) {
    use crate::notices::{Notice, NoticeCode, NoticeSource};
    let mut body = texts.failed_banner.replace("{app}", target.name());
    let fix = (*error == PostError::NotTrusted).then_some(crate::fix::Fix::SystemSettings {
        pane: crate::fix::SystemPane::Accessibility,
    });
    if fix.is_some() {
        body.push_str(texts.needs_accessibility);
    }
    banner(&body);
    crate::notices::raise(
        app,
        Notice::new(NoticeCode::ChatNoticeNotPosted, NoticeSource::Chat)
            .with_detail(target.name().to_string())
            .with_fix(app, fix),
    );
}

#[cfg(test)]
mod tests {
    use super::texts;

    #[test]
    fn language() {
        assert!(texts("de-DE").notice.starts_with("Ich nehme"));
        assert!(texts("en").notice.starts_with("I'm recording"));
        assert!(texts("fr").notice.starts_with("I'm recording"));
    }

    /// Sokki's German line addresses nobody as "du" or "Sie" (Robin,
    /// 2026-12-07): it goes into calls of both kinds.
    #[test]
    fn german_line_is_neither_du_nor_sie() {
        let words: Vec<String> = texts("de")
            .notice
            .split(|c: char| !c.is_alphanumeric())
            .map(str::to_lowercase)
            .collect();
        for w in [
            "du", "dir", "dich", "dein", "schreib", "sie", "ihnen", "ihr", "bitte",
        ] {
            assert!(!words.iter().any(|x| x == w), "{w}");
        }
        assert!(texts("de").notice.contains("stopp"));
        assert!(texts("en").notice.contains("stop"));
    }

    /// The user's own line, on one line; empty or a bare "stop" is Sokki's.
    #[test]
    fn own_line() {
        use super::line;
        assert_eq!(line("", "de"), texts("de").notice);
        assert_eq!(line("   ", "en"), texts("en").notice);
        assert_eq!(line(" Stopp! ", "de"), texts("de").notice);
        assert_eq!(
            line("Wir nehmen auf.\nEinwände? „stopp“", "de"),
            "Wir nehmen auf. Einwände? „stopp“"
        );
        assert_eq!(line(&"a".repeat(400), "de").chars().count(), 300);
    }

    #[test]
    fn notice_is_not_a_stop() {
        for lang in ["de", "en"] {
            let t = texts(lang);
            assert!(!meeting_chat::is_stop(t.notice));
            assert!(!meeting_chat::is_stop(t.stopped_reply));
        }
    }
}
