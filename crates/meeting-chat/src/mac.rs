//! Finding and using a meeting's chat field through Accessibility.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;

use crate::ax::{self, Element};
use crate::keys;
use crate::{is_stop, normalize, pick_chat_field, PostError, Target};

/// Most elements one search visits. Meet's whole page is ~2–4k elements.
const BUDGET: usize = 8000;

/// Buttons that end the call. A window with one of these is a meeting
/// window; no button with these words is ever pressed.
const LEAVE_WORDS: &[&str] = &[
    "leave", "verlassen", "hang up", "auflegen", "end call", "end meeting", "anruf beenden",
    "meeting beenden", "besprechung beenden",
];

/// Words in the name of the button that opens the chat panel.
const CHAT_BUTTON_WORDS: &[&str] = &["chat", "unterhaltung", "conversation"];

fn has_any(label: &str, words: &[&str]) -> bool {
    words.iter().any(|w| label.contains(w))
}

fn app_pid(target: Target) -> Option<i32> {
    // Retried every few seconds from long-lived threads: the pool frees the
    // autoreleased app lists (KNOWN_ISSUES R21).
    objc2::rc::autoreleasepool(|_| app_pid_unpooled(target))
}

fn app_pid_unpooled(target: Target) -> Option<i32> {
    // Tests and the `chat` example (debug builds only, never the shipped
    // app): a browser on the test stage shares its bundle id with the
    // person's own, so they name the process.
    #[cfg(debug_assertions)]
    if let Some(pid) = std::env::var("MEETING_CHAT_PID")
        .ok()
        .and_then(|p| p.parse().ok())
    {
        return Some(pid);
    }
    for id in target.bundle_ids() {
        let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(id));
        if let Some(app) = apps.iter().next() {
            return Some(app.processIdentifier());
        }
    }
    None
}

fn is_text_input(e: &Element) -> bool {
    matches!(e.role().as_str(), "AXTextArea" | "AXTextField" | "AXComboBox")
}

fn is_search(e: &Element) -> bool {
    e.string("AXSubrole").as_deref() == Some("AXSearchField") || {
        let l = e.label();
        l.contains("search") || l.contains("such")
    }
}

/// The title of Zoom's call window. Its toolbar, with the leave button,
/// leaves the accessibility tree while it is hidden (mouse elsewhere), so
/// the title has to do. The join preview is "<name>'s Zoom Meeting".
fn is_zoom_call_title(title: &str) -> bool {
    matches!(title.trim(), "zoom meeting" | "zoom-meeting" | "zoom webinar" | "zoom-webinar")
}

/// Whether this window holds a running call: it has a "leave" button.
fn is_meeting_window(win: &Element) -> bool {
    win.find(BUDGET, &mut |e| {
        matches!(e.role().as_str(), "AXButton" | "AXMenuButton" | "AXCheckBox")
            && has_any(&e.label(), LEAVE_WORDS)
    })
    .is_some()
}

/// Windows that may hold the meeting's chat, meeting windows first.
fn meeting_windows(app: &Element, target: Target) -> Vec<Element> {
    let windows = app.elements("AXWindows");
    // Chrome writes "Google\u{a0}Meet" with a no-break space.
    let title = |w: &Element| {
        w.string("AXTitle")
            .unwrap_or_default()
            .to_lowercase()
            .replace('\u{a0}', " ")
    };
    let mut meeting: Vec<Element> = match target {
        // Only a window whose active tab is Meet: the title is the tab's.
        Target::Meet { .. } => windows
            .iter()
            .filter(|w| {
                let t = title(w);
                t.starts_with("meet") || t.contains("google meet") || has_meet_code(&t)
            })
            .filter(|w| is_meeting_window(w))
            .cloned()
            .collect(),
        Target::Zoom => windows
            .iter()
            .filter(|w| is_zoom_call_title(&title(w)) || is_meeting_window(w))
            .cloned()
            .collect(),
        Target::Teams => windows.iter().filter(|w| is_meeting_window(w)).cloned().collect(),
    };
    if !meeting.is_empty() && target == Target::Zoom {
        // Zoom can pop the chat out into a window of its own.
        for w in &windows {
            let t = title(w);
            if t.contains("chat") && !meeting.contains(w) && !t.contains("team chat") {
                meeting.push(w.clone());
            }
        }
    }
    if meeting.is_empty() {
        let titles: Vec<String> = windows.iter().map(|w| format!("{:?}", title(w))).collect();
        log::info!("meeting-chat: no {} meeting window among {}", target.name(), titles.join(", "));
    }
    meeting
}

/// A Meet code like "abc-defg-hij" in a window title.
fn has_meet_code(title: &str) -> bool {
    title.split(|c: char| !(c.is_ascii_lowercase() || c == '-')).any(|w| {
        let parts: Vec<&str> = w.split('-').collect();
        parts.len() == 3 && parts[0].len() == 3 && parts[1].len() == 4 && parts[2].len() == 3
    })
}

fn find_field(win: &Element) -> Option<Element> {
    // A disabled field: the host switched the chat off.
    let inputs = win.find_all(BUDGET, &mut |e| {
        is_text_input(e) && !is_search(e) && e.bool("AXEnabled") != Some(false)
    });
    let described: Vec<(String, String)> = inputs.iter().map(|e| (e.role(), e.label())).collect();
    let refs: Vec<(&str, &str)> = described.iter().map(|(r, l)| (r.as_str(), l.as_str())).collect();
    if let Some(i) = pick_chat_field(&refs) {
        let f = &inputs[i];
        if !has_any(&described[i].1, crate::FIELD_WORDS) {
            log::info!("meeting-chat: using the only text field: {}", f.describe());
        }
        return Some(f.clone());
    }
    if !inputs.is_empty() {
        let names: Vec<String> = inputs.iter().map(|e| e.describe()).collect();
        log::info!("meeting-chat: no chat field among {}", names.join("; "));
    }
    None
}

fn find_chat_button(win: &Element) -> Option<Element> {
    let buttons = win.find_all(BUDGET, &mut |e| {
        matches!(e.role().as_str(), "AXButton" | "AXCheckBox" | "AXRadioButton" | "AXMenuButton")
            && {
                let l = e.label();
                l.len() < 80 && has_any(&l, CHAT_BUTTON_WORDS) && !has_any(&l, LEAVE_WORDS)
            }
    });
    // "Chat" itself before "Chat with everyone" before anything else.
    buttons
        .iter()
        .min_by_key(|b| {
            let l = b.label();
            if l == "chat" || l.starts_with("chat |") {
                0
            } else if l.starts_with("chat") {
                1
            } else {
                2
            }
        })
        .cloned()
}

/// Lets Chromium build the tree of web content (it does so only for
/// assistive apps that ask).
///
/// - Chrome 158 and later (measured: Chrome 159 on macOS 26.7, 16 Dec 2026)
///   turn native and web accessibility on when an assistive app reads the
///   application's role (Chromium's `accessibilityRole` override, "as Apple
///   recommends for Voice Control"). `AXEnhancedUserInterface` is answered
///   with -25208 and reads back true, but Chrome's modes stay off: on 7–16
///   Dec Sokki saw no Meet window content at all (KNOWN_ISSUES P28,
///   docs/research/call-roster-2026-12.md). A tab only gets its tree when
///   it is the one shown at that moment; a Meet call is.
/// - Electron apps take `AXManualAccessibility`.
/// - Older Chromium browsers took `AXEnhancedUserInterface` and turn it on
///   2 s after the last change, so it is set once per process: setting it
///   again restarts that wait.
fn wake_web_accessibility(app: &Element) {
    let _ = app.role();
    let manual = app.set_bool_code("AXManualAccessibility", true);
    if manual == 0 {
        return;
    }
    static ENHANCED: Mutex<Vec<i32>> = Mutex::new(Vec::new());
    let Some(pid) = app.pid() else { return };
    {
        let mut asked = ENHANCED.lock().unwrap_or_else(|e| e.into_inner());
        if asked.contains(&pid) {
            return;
        }
        asked.push(pid);
    }
    let enhanced = app.set_bool_code("AXEnhancedUserInterface", true);
    if enhanced != 0 {
        log::info!(
            "meeting-chat: asked the browser for web accessibility by its role (AXManualAccessibility {manual}, AXEnhancedUserInterface {enhanced}, reads back {:?})",
            app.bool("AXEnhancedUserInterface")
        );
    }
}

fn web_tree_empty(win: &Element) -> bool {
    match win.find(BUDGET, &mut |e| e.role() == "AXWebArea") {
        Some(web) => web.children().is_empty(),
        None => true,
    }
}

fn wait_until(timeout: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    loop {
        if done() {
            return true;
        }
        if start.elapsed() >= timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Brings `pid`'s window to the front. Returns the app that was in front.
fn bring_to_front(app: &Element, win: &Element, pid: i32) -> Option<i32> {
    keys::wait_for_typing_pause(Duration::from_millis(1500), Duration::from_secs(15));
    let before = Element::frontmost_pid();
    win.set_bool("AXMain", true);
    win.perform("AXRaise");
    app.set_bool("AXFrontmost", true);
    if !wait_until(Duration::from_millis(1500), || {
        Element::frontmost_pid() == Some(pid)
    }) {
        log::info!("meeting-chat: the meeting app did not come to the front");
    }
    before
}

fn give_front_back(before: Option<i32>, pid: i32) {
    if let Some(prev) = before.filter(|p| *p != pid) {
        Element::app(prev).set_bool("AXFrontmost", true);
    }
}

fn field_text(field: &Element) -> String {
    field.string("AXValue").unwrap_or_default()
}

/// Puts `text` into the focused field and presses Return. `Ok` once the
/// field has emptied (the app took the message).
fn send(field: &Element, pid: i32, text: &str, web: bool) -> Result<(), PostError> {
    field.set_bool("AXFocused", true);
    std::thread::sleep(Duration::from_millis(150));
    let wanted = normalize(text);
    let cleared = || normalize(&field_text(field)) != wanted;

    // 1. As the field's value: instant, and nothing typed. Not in a web
    // page: Meet shows such a value but its own state never sees it, and
    // the next typing lands behind it (the line went out twice).
    if !web
        && field.settable("AXValue")
        && field.set_string("AXValue", text)
        && normalize(&field_text(field)) == wanted
    {
        std::thread::sleep(Duration::from_millis(120));
        keys::press_return(pid);
        if wait_until(Duration::from_millis(1500), cleared) {
            return Ok(());
        }
        // A web app may not notice a value it didn't see typed.
        log::info!("meeting-chat: Return after setting the value did not send; typing instead");
        field.set_string("AXValue", "");
    }
    // 2. Typed, key by key, into the meeting app only, into an empty field.
    field.set_bool("AXFocused", true);
    if !field_text(field).trim().is_empty() {
        keys::shortcut(pid, keys::KEY_A, keys::FLAG_COMMAND);
        keys::shortcut(pid, keys::KEY_DELETE, 0);
        if !wait_until(Duration::from_millis(800), || {
            field_text(field).trim().is_empty()
        }) {
            log::info!("meeting-chat: the field would not empty; not sending");
            return Err(PostError::NotSent);
        }
    }
    keys::type_text(pid, text);
    // Chrome's accessibility tree can lag behind the page.
    if !wait_until(Duration::from_millis(2500), || {
        normalize(&field_text(field)) == wanted
    }) {
        let readable = field.string("AXValue").is_some();
        let shown = normalize(&field_text(field));
        log::info!("meeting-chat: the field shows {shown:?} after typing (readable: {readable})");
        // Only part of it arrived (the app lost the front while typing):
        // Return would send a fragment or nothing, and "the field emptied"
        // would look like a sent line; before 17 Dec 2026 that counted as
        // posted. Take back what arrived, so a retry starts clean. A field
        // that shows the line rewritten (an emoji, a quote) is sent.
        // A field whose text can't be read at all proves nothing: sent as
        // before.
        if readable && (shown.is_empty() || (wanted.starts_with(&shown) && shown.len() < wanted.len())) {
            if !shown.is_empty() {
                field.set_bool("AXFocused", true);
                keys::shortcut(pid, keys::KEY_A, keys::FLAG_COMMAND);
                keys::shortcut(pid, keys::KEY_DELETE, 0);
            }
            return Err(PostError::NotTyped);
        }
    }
    std::thread::sleep(Duration::from_millis(120));
    keys::press_return(pid);
    if wait_until(Duration::from_millis(2000), cleared) {
        Ok(())
    } else {
        Err(PostError::NotSent)
    }
}

/// The part of the window that shows the sent line: the closest ancestor
/// of the field that contains it.
fn chat_region(field: &Element, win: &Element, text: &str) -> Element {
    let needle: String = normalize(text).chars().take(28).collect();
    let shows_line = |root: &Element| {
        root.find(3000, &mut |e| {
            !is_text_input(e) && e.text().is_some_and(|t| normalize(&t).contains(&needle))
        })
        .is_some()
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let mut node = field.element("AXParent");
        let mut depth = 0;
        while let Some(n) = node {
            if &n == win || depth > 14 {
                break;
            }
            if shows_line(&n) {
                log::info!("meeting-chat: watching the chat at {} (level {depth})", n.describe());
                return n;
            }
            node = n.element("AXParent");
            depth += 1;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    log::info!("meeting-chat: sent line not found in the chat; watching the whole window");
    win.clone()
}

fn count_stops(region: &Element) -> usize {
    region
        .find_all(BUDGET, &mut |e| {
            !is_text_input(e) && e.text().is_some_and(|t| is_stop(&t))
        })
        .len()
}

/// One meeting chat Sokki has posted into.
pub struct Chat {
    target: Target,
    pid: i32,
    window: Element,
    region: Element,
    stops_seen: usize,
}

struct Found {
    pid: i32,
    app: Element,
    windows: Vec<Element>,
    /// The meeting window with its chat field, when the chat is open.
    chat: Option<(Element, Element)>,
    /// The app that was in front before Sokki brought the meeting app to
    /// this desktop, to give the front back to.
    before: Option<i32>,
}

/// Bringing the call app to this desktop takes the person's screen there:
/// at most once a minute, not on every retry.
fn may_raise() -> bool {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
        return false;
    }
    *last = Some(Instant::now());
    true
}

fn locate(target: Target) -> Result<Found, PostError> {
    if !ax::trusted() {
        return Err(PostError::NotTrusted);
    }
    let pid = app_pid(target).ok_or(PostError::NotRunning)?;
    let app = Element::app(pid);
    if matches!(target, Target::Meet { .. }) {
        wake_web_accessibility(&app);
    }
    let mut windows = meeting_windows(&app, target);
    if windows.is_empty() && matches!(target, Target::Meet { .. }) {
        // A browser that had no assistive app yet needs a moment.
        std::thread::sleep(Duration::from_millis(800));
        windows = meeting_windows(&app, target);
        if windows.is_empty() {
            let all = app.elements("AXWindows");
            if all.iter().any(web_tree_empty) {
                log::info!("meeting-chat: the browser shows no web content to Accessibility");
            }
        }
    }
    let mut before = None;
    // Only a native call app: a browser has many windows, and the one in
    // front need not be the call's.
    let native = matches!(target, Target::Zoom | Target::Teams);
    if native && windows.is_empty() && app.elements("AXWindows").is_empty() && may_raise() {
        // Accessibility lists only windows on the current desktop (Space).
        // The call runs on another one: bring the app here.
        log::info!("meeting-chat: {} has no window on this desktop; bringing it here", target.name());
        before = Element::frontmost_pid();
        app.set_bool("AXFrontmost", true);
        wait_until(Duration::from_millis(1500), || {
            !app.elements("AXWindows").is_empty()
        });
        windows = meeting_windows(&app, target);
        if windows.is_empty() {
            give_front_back(before, pid);
        }
    }
    if windows.is_empty() {
        return Err(PostError::NoMeeting);
    }
    let chat = windows.iter().find_map(|w| find_field(w).map(|f| (w.clone(), f)));
    Ok(Found { pid, app, windows, chat, before })
}

/// Opens the chat panel (its button, else the app's shortcut) and finds the
/// field. The app must already be in front for the shortcut.
fn open_chat(found_app: &Element, pid: i32, target: Target, windows: &[Element]) -> Option<(Element, Element)> {
    let wait_for_field = |win: &Element| {
        let mut field = None;
        wait_until(Duration::from_secs(3), || {
            field = find_field(win);
            field.is_some()
        });
        if field.is_some() {
            // A panel that just opened is still sliding in; keys typed at
            // once got lost on the stage (Meet, Chrome 159, 17 Dec 2026).
            std::thread::sleep(Duration::from_millis(500));
        }
        field
    };
    let mut open_already = false;
    for w in windows {
        if let Some(button) = find_chat_button(w) {
            // Meet's "Chat with everyone" is a toggle (aria-expanded): when
            // the panel is open, pressing it closes the chat. On 17 Dec 2026
            // Sokki did just that in Robin's call, because it didn't know the
            // open chat's field.
            if button.bool("AXExpanded") == Some(true) {
                // It may still be sliding in.
                if let Some(f) = wait_for_field(w) {
                    return Some((w.clone(), f));
                }
                log::info!(
                    "meeting-chat: the chat is open ({}), but has no field Sokki knows; leaving it open",
                    button.describe()
                );
                open_already = true;
                continue;
            }
            log::info!("meeting-chat: opening the chat with {}", button.describe());
            button.perform("AXPress");
            if let Some(f) = wait_for_field(w) {
                return Some((w.clone(), f));
            }
            // The press opened it late: the shortcut would close it again.
            if button.bool("AXExpanded") == Some(true) {
                open_already = true;
            }
        }
    }
    if open_already {
        // The shortcut toggles too.
        return None;
    }
    let shortcut = match target {
        Target::Zoom => Some((keys::KEY_H, keys::FLAG_COMMAND | keys::FLAG_SHIFT)),
        Target::Meet { .. } => Some((keys::KEY_C, keys::FLAG_COMMAND | keys::FLAG_CONTROL)),
        Target::Teams => None,
    };
    if let Some((key, flags)) = shortcut {
        log::info!("meeting-chat: opening the chat with its shortcut");
        keys::shortcut(pid, key, flags);
        for w in meeting_windows(found_app, target) {
            if let Some(f) = wait_for_field(&w) {
                return Some((w, f));
            }
        }
    }
    None
}

pub fn post(target: Target, text: &str) -> Result<Chat, PostError> {
    let started = Instant::now();
    let found = locate(target)?;
    let pid = found.pid;
    let (window, field, before) = match found.chat {
        Some((window, field)) => {
            if !field_text(&field).trim().is_empty() {
                give_front_back(found.before, pid);
                return Err(PostError::DraftInField);
            }
            let front = bring_to_front(&found.app, &window, pid);
            (window, field, found.before.or(front))
        }
        None => {
            let first = &found.windows[0];
            let before = found.before.or(bring_to_front(&found.app, first, pid));
            match open_chat(&found.app, pid, target, &found.windows) {
                Some((w, f)) => (w, f, before),
                None => {
                    give_front_back(before, pid);
                    return Err(PostError::NoChatField);
                }
            }
        }
    };
    let result = send(&field, pid, text, matches!(target, Target::Meet { .. }));
    give_front_back(before, pid);
    result?;
    log::info!(
        "meeting-chat: posted into the {} chat in {} ms",
        target.name(),
        started.elapsed().as_millis()
    );
    let region = chat_region(&field, &window, text);
    let stops_seen = count_stops(&region);
    Ok(Chat { target, pid, window, region, stops_seen })
}

impl Chat {
    pub fn stop_requested(&mut self) -> Option<bool> {
        if !self.region.alive() {
            return None;
        }
        let n = count_stops(&self.region);
        if n > self.stops_seen {
            self.stops_seen = n;
            return Some(true);
        }
        // A message can scroll out of the list; never count down below it.
        self.stops_seen = self.stops_seen.max(n);
        Some(false)
    }

    pub fn reply(&mut self, text: &str) -> Result<(), PostError> {
        let app = Element::app(self.pid);
        let field = find_field(&self.window).ok_or(PostError::NoChatField)?;
        if !field_text(&field).trim().is_empty() {
            return Err(PostError::DraftInField);
        }
        let before = bring_to_front(&app, &self.window, self.pid);
        let result = send(&field, self.pid, text, matches!(self.target, Target::Meet { .. }));
        give_front_back(before, self.pid);
        log::info!("meeting-chat: reply in the {} chat: {result:?}", self.target.name());
        result
    }
}

/// Words in the name of Meet's caption region and of its button.
const CAPTION_REGION_WORDS: &[&str] = &[
    "untertitel",
    "captions",
    "subtítulos",
    "sous-titres",
    "sottotitoli",
];
const CAPTIONS_ON_WORDS: &[&str] = &[
    "untertitel aktivieren",
    "turn on captions",
    "activar subtítulos",
    "activer les sous-titres",
    "attiva sottotitoli",
];
/// Since about Dec 2026 Meet's toolbar has no captions button: a toggle
/// "Untertitel und Übersetzung" / "Captions and translation" opens a small
/// dialog that holds "Untertitel aktivieren" / "Turn on captions" (seen
/// 16 Dec 2026, German and English; the other languages are guesses).
const CAPTIONS_MENU_WORDS: &[&str] = &[
    "untertitel und übersetzung",
    "captions and translation",
    "subtítulos y traducción",
    "sous-titres et traduction",
    "sottotitoli e traduzione",
];
/// Words in the name of Meet's list of people (the "People" side panel).
const PEOPLE_LIST_WORDS: &[&str] = &[
    "teilnehmer",
    "participants",
    "participantes",
    "partecipanti",
];
/// How often the roster is read: it walks the whole call window.
const ROSTER_EVERY: Duration = Duration::from_secs(5);

/// Who is speaking in a running call, read from the call app's window:
/// Meet's captions (Sokki turns them on once if they're off) and Zoom's
/// "active speaker" tile; and who is in the call ([`SpeakerWatch::roster`]):
/// the names on the video tiles and, when it is open, Meet's People panel.
/// Teams isn't read yet.
pub struct SpeakerWatch {
    target: Target,
    app: Element,
    region: Option<Element>,
    captions_pressed: bool,
    tracker: crate::CaptionTracker,
    roster_at: Option<Instant>,
}

impl SpeakerWatch {
    pub fn new(target: Target) -> Result<Self, PostError> {
        if !ax::trusted() {
            return Err(PostError::NotTrusted);
        }
        let pid = app_pid(target).ok_or(PostError::NotRunning)?;
        let app = Element::app(pid);
        if matches!(target, Target::Meet { .. }) {
            wake_web_accessibility(&app);
        }
        Ok(Self {
            target,
            app,
            region: None,
            captions_pressed: false,
            tracker: crate::CaptionTracker::default(),
            roster_at: None,
        })
    }

    /// The Meet call's code, from the address bar of its window.
    pub fn meet_code(&self) -> Option<String> {
        if !matches!(self.target, Target::Meet { .. }) {
            return None;
        }
        meeting_windows(&self.app, self.target)
            .iter()
            .find_map(|w| {
                w.find(400, &mut |e| {
                    e.role() == "AXTextField"
                        && e.string("AXValue")
                            .is_some_and(|v| v.contains("meet.google.com/"))
                })
                .and_then(|f| f.string("AXValue"))
                .and_then(|v| crate::meet_code(&v))
            })
    }

    /// The names the call window shows right now (tiles, Meet's People
    /// panel), at most every [`ROSTER_EVERY`]; `None` between reads. Not
    /// everyone who joined: a tile can be off screen, and nobody who left
    /// before a read is seen.
    pub fn roster(&mut self) -> Option<Vec<String>> {
        if self.roster_at.is_some_and(|t| t.elapsed() < ROSTER_EVERY) {
            return None;
        }
        self.roster_at = Some(Instant::now());
        let windows = meeting_windows(&self.app, self.target);
        let mut names: Vec<String> = Vec::new();
        let mut add = |n: String| {
            if let Some(n) = crate::roster_name(&n) {
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        };
        match self.target {
            Target::Meet { .. } => {
                for page in windows.iter().flat_map(meet_pages) {
                    meet_people_panel(&page).into_iter().for_each(&mut add);
                    meet_tiles(&page).into_iter().for_each(&mut add);
                }
            }
            Target::Zoom => {
                for w in &windows {
                    for tile in w.find_all(BUDGET, &mut |e| e.role() == "AXTabGroup") {
                        for attr in ["AXDescription", "AXTitle"] {
                            if let Some(n) =
                                tile.string(attr).as_deref().and_then(crate::zoom_tile_name)
                            {
                                add(n);
                            }
                        }
                    }
                }
            }
            Target::Teams => {}
        }
        Some(names)
    }

    /// The names speaking right now (usually none or one).
    pub fn poll(&mut self) -> Vec<String> {
        match self.target {
            Target::Meet { .. } => self.poll_meet(),
            Target::Zoom => self.poll_zoom(),
            Target::Teams => Vec::new(),
        }
    }

    fn poll_zoom(&mut self) -> Vec<String> {
        let mut names = Vec::new();
        for w in meeting_windows(&self.app, self.target) {
            for tile in w.find_all(BUDGET, &mut |e| e.role() == "AXTabGroup") {
                for attr in ["AXDescription", "AXTitle"] {
                    if let Some(name) = tile
                        .string(attr)
                        .as_deref()
                        .and_then(crate::zoom_active_speaker)
                    {
                        if !names.contains(&name) {
                            names.push(name);
                        }
                    }
                }
            }
        }
        names
    }

    fn poll_meet(&mut self) -> Vec<String> {
        if !self.region.as_ref().is_some_and(|r| r.alive()) {
            self.region = self.find_caption_region();
        }
        let Some(region) = self.region.clone() else {
            return Vec::new();
        };
        let blocks: Vec<(String, String)> = caption_blocks(&region)
            .iter()
            .filter_map(|block| {
                let texts = static_texts(block);
                let (name, rest) = texts.split_first()?;
                Some((name.clone(), rest.join(" ")))
            })
            .collect();
        self.tracker.update(&blocks)
    }

    fn find_caption_region(&mut self) -> Option<Element> {
        let windows = meeting_windows(&self.app, self.target);
        let find = |w: &Element| {
            w.find(BUDGET, &mut |e| {
                e.role() == "AXGroup" && {
                    let l = e.label();
                    CAPTION_REGION_WORDS
                        .iter()
                        .any(|x| l == *x || l.starts_with(&format!("{x} |")))
                }
            })
        };
        if let Some(r) = windows.iter().find_map(find) {
            return Some(r);
        }
        if self.captions_pressed {
            return None;
        }
        // Captions are off: their own button, once (never a key press, which
        // could land in the chat field). Today's Meet keeps it in a dialog
        // behind the "captions and translation" toggle.
        let mut menu = None;
        let on_item = |w: &Element| {
            w.find(BUDGET, &mut |e| {
                pressable(&e.role()) && has_any(&e.label(), CAPTIONS_ON_WORDS)
            })
        };
        for w in &windows {
            if on_item(w).is_some() {
                break;
            }
            let toggle = w.find(BUDGET, &mut |e| {
                matches!(
                    e.role().as_str(),
                    "AXButton" | "AXCheckBox" | "AXPopUpButton"
                ) && has_any(&e.label(), CAPTIONS_MENU_WORDS)
            });
            if let Some(t) = toggle {
                log::info!(
                    "meeting-chat: opening the captions menu with {}",
                    t.describe()
                );
                if !t.actions().iter().any(|a| a == "AXPress") {
                    // Chrome 159 in the mode an app's role read turns on
                    // offers no press on web content (measured 16 Dec 2026).
                    log::info!("meeting-chat: the browser offers no press on it ({:?}); captions stay as they are", t.actions());
                    self.captions_pressed = true;
                    return None;
                }
                if !t.perform("AXPress") {
                    log::info!("meeting-chat: the browser refused to press it");
                }
                let opened = wait_until(Duration::from_millis(1500), || on_item(w).is_some());
                if !opened {
                    // Captions may be on already (nobody spoke yet): the
                    // dialog then has no "turn on". Close it again.
                    log::info!("meeting-chat: no \"turn on captions\" in the captions menu");
                    self.captions_pressed = true;
                    t.perform("AXPress");
                    return None;
                }
                menu = Some(t);
                break;
            }
        }
        for w in &windows {
            if let Some(b) = on_item(w) {
                log::info!("meeting-chat: turning on captions with {}", b.describe());
                self.captions_pressed = true;
                b.perform("AXPress");
                std::thread::sleep(Duration::from_millis(500));
                // The dialog stays open over the call: close it again, if
                // pressing didn't already.
                if let Some(t) = &menu {
                    if on_item(w).is_some() {
                        t.perform("AXPress");
                    }
                }
                let region = windows.iter().find_map(find);
                if region.is_none() {
                    log::info!("meeting-chat: captions pressed, no caption region yet");
                }
                return region;
            }
        }
        if let Some(t) = menu {
            // The menu opened but its item is gone: close it, don't retry.
            log::info!("meeting-chat: no captions item in the menu");
            self.captions_pressed = true;
            t.perform("AXPress");
        }
        // No button yet (the toolbar may still be loading): look again at
        // the next poll.
        None
    }
}

/// Roles a person can press: Meet's dialogs use any of them for an item.
fn pressable(role: &str) -> bool {
    matches!(
        role,
        "AXButton" | "AXCheckBox" | "AXRadioButton" | "AXMenuItem" | "AXMenuButton" | "AXSwitch"
    )
}

/// The names in Meet's People panel, when the person has it open: a list
/// ("Teilnehmer" / "Participants") of one group per person, its first text
/// the name. People waiting to be let in are in another region, not this
/// list.
fn meet_people_panel(win: &Element) -> Vec<String> {
    let Some(list) = win.find(BUDGET, &mut |e| {
        e.role() == "AXList" && {
            let l = e.label();
            PEOPLE_LIST_WORDS
                .iter()
                .any(|w| l == *w || l.starts_with(&format!("{w} |")))
        }
    }) else {
        return Vec::new();
    };
    list.children()
        .iter()
        .filter_map(|person| static_texts(person).into_iter().next())
        .collect()
}

/// The Meet pages of a call window, the only places its names are read
/// from. 17 Dec 2026 a call's roster jumped from 4 names to 99: every text
/// of another web page (a meeting prep page) was taken for a name, because
/// the window shown held a second page (Chrome's split view puts two tabs'
/// pages in one window) and the first main area found was that page's.
/// A page counts by its address (`AXURL`) on meet.google.com; a window
/// whose one page has no readable address is taken as before.
fn meet_pages(win: &Element) -> Vec<Element> {
    // The pages themselves, not frames inside them: no walk into a page.
    let mut pages = Vec::new();
    let mut stack = vec![(win.clone(), 0usize)];
    let mut seen = 0usize;
    while let Some((e, depth)) = stack.pop() {
        seen += 1;
        if seen > BUDGET {
            break;
        }
        if e.role() == "AXWebArea" {
            pages.push(e);
            continue;
        }
        if depth < 40 {
            for k in e.children().into_iter().rev() {
                stack.push((k, depth + 1));
            }
        }
    }
    let urls: Vec<Option<String>> = pages.iter().map(|p| p.url("AXURL")).collect();
    let refs: Vec<Option<&str>> = urls.iter().map(|u| u.as_deref()).collect();
    crate::meet_page_indices(&refs)
        .into_iter()
        .map(|i| pages[i].clone())
        .collect()
}

/// The names on Meet's video tiles: the texts in the call's main area,
/// leaving out the captions (spoken words) and the side panels (chat).
/// Seen 16 Dec 2026: each tile holds one text, the person's name.
fn meet_tiles(win: &Element) -> Vec<String> {
    let Some(main) = win.find(BUDGET, &mut |e| {
        e.string("AXSubrole").as_deref() == Some("AXLandmarkMain")
    }) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut stack = vec![(main, 0usize)];
    let mut seen = 0usize;
    while let Some((e, depth)) = stack.pop() {
        seen += 1;
        if seen > BUDGET {
            break;
        }
        let role = e.role();
        if role == "AXStaticText" {
            if let Some(t) = e.text() {
                out.push(t.trim().to_string());
            }
            continue;
        }
        let sub = e.string("AXSubrole").unwrap_or_default();
        if sub == "AXLandmarkComplementary"
            || matches!(role.as_str(), "AXButton" | "AXTextField" | "AXTextArea")
        {
            continue;
        }
        if role == "AXGroup" && {
            let l = e.label();
            CAPTION_REGION_WORDS
                .iter()
                .any(|x| l == *x || l.starts_with(&format!("{x} |")))
        } {
            continue;
        }
        if depth < 40 {
            for k in e.children().into_iter().rev() {
                stack.push((k, depth + 1));
            }
        }
    }
    out
}

/// Meet's caption lines: each is a group that starts with the speaker's
/// picture, then the name, then the words. They sit a level or two below
/// the region; without pictures, the region's children are taken.
fn caption_blocks(region: &Element) -> Vec<Element> {
    let mut blocks = Vec::new();
    let mut level = vec![region.clone()];
    for _ in 0..4 {
        let mut next = Vec::new();
        for e in &level {
            for k in e.children() {
                if k.children().iter().any(|c| c.role() == "AXImage") {
                    blocks.push(k);
                } else {
                    next.push(k);
                }
            }
        }
        if !blocks.is_empty() {
            return blocks;
        }
        level = next;
    }
    region.children()
}

/// The texts inside an element, in reading order.
fn static_texts(e: &Element) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![e.clone()];
    let mut n = 0;
    while let Some(x) = stack.pop() {
        n += 1;
        if n > 400 {
            break;
        }
        if x.role() == "AXStaticText" {
            if let Some(t) = x.text().filter(|t| !t.trim().is_empty()) {
                out.push(t.trim().to_string());
            }
            continue;
        }
        for k in x.children().into_iter().rev() {
            stack.push(k);
        }
    }
    out
}

pub fn dump(target: Target, max: usize) -> Result<String, PostError> {
    if !ax::trusted() {
        return Err(PostError::NotTrusted);
    }
    let pid = app_pid(target).ok_or(PostError::NotRunning)?;
    let app = Element::app(pid);
    if matches!(target, Target::Meet { .. }) {
        wake_web_accessibility(&app);
        std::thread::sleep(Duration::from_millis(800));
    }
    let mut out = String::new();
    let mut stack: Vec<(Element, usize)> =
        app.elements("AXWindows").into_iter().rev().map(|w| (w, 0)).collect();
    let mut n = 0;
    while let Some((e, depth)) = stack.pop() {
        n += 1;
        if n > max {
            out.push_str("…\n");
            break;
        }
        out.push_str(&format!("{}{}\n", "  ".repeat(depth), e.describe()));
        for k in e.children().into_iter().rev() {
            stack.push((k, depth + 1));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::has_meet_code;

    #[test]
    fn meet_codes() {
        assert!(has_meet_code("meet – abc-defg-hij"));
        assert!(has_meet_code("abc-defg-hij - google chrome"));
        assert!(!has_meet_code("zoom meeting"));
        assert!(!has_meet_code("re-plan-now"));
    }

    #[test]
    fn zoom_call_titles() {
        use super::is_zoom_call_title;
        assert!(is_zoom_call_title("zoom meeting"));
        assert!(is_zoom_call_title("zoom webinar"));
        assert!(!is_zoom_call_title("robin's zoom meeting"));
        assert!(!is_zoom_call_title("zoom workplace"));
    }
}
