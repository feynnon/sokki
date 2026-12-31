//! The focused text field through macOS Accessibility (AXUIElement).
//!
//! Every call waits at most `TIMEOUT_S` for the app, so a hung app costs Sokki's own thread
//! a moment and never the keyboard. Never a password or protected field, nor anything
//! while secure input is on (password managers, sudo).
//! SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashSet;
use std::ffi::c_void;
use std::ptr;
use std::sync::Mutex;

use crate::Field;

type CFTypeRef = *const c_void;
type AXError = i32;

const TIMEOUT_S: f32 = 0.25;
const UTF8: u32 = 0x0800_0100;
const AX_VALUE_CF_RANGE: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CFRange {
    location: isize,
    length: isize,
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementCopyAttributeValue(e: CFTypeRef, attr: CFTypeRef, out: *mut CFTypeRef)
        -> AXError;
    fn AXUIElementSetAttributeValue(e: CFTypeRef, attr: CFTypeRef, value: CFTypeRef) -> AXError;
    fn AXUIElementIsAttributeSettable(e: CFTypeRef, attr: CFTypeRef, out: *mut u8) -> AXError;
    fn AXUIElementSetMessagingTimeout(e: CFTypeRef, seconds: f32) -> AXError;
    fn AXValueCreate(kind: u32, value: *const c_void) -> CFTypeRef;
    fn AXValueGetValue(v: CFTypeRef, kind: u32, out: *mut c_void) -> u8;
    fn AXIsProcessTrusted() -> u8;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventCreateKeyboardEvent(source: CFTypeRef, key: u16, down: bool) -> CFTypeRef;
    fn CGEventKeyboardSetUnicodeString(e: CFTypeRef, n: usize, s: *const u16);
    fn CGEventSetFlags(e: CFTypeRef, flags: u64);
    fn CGEventPostToPid(pid: i32, e: CFTypeRef);
}

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: CFTypeRef);
    fn CFGetTypeID(cf: CFTypeRef) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFBooleanGetTypeID() -> usize;
    fn CFBooleanGetValue(b: CFTypeRef) -> u8;
    fn CFEqual(a: CFTypeRef, b: CFTypeRef) -> u8;
    fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    static kCFBooleanTrue: CFTypeRef;
    fn CFStringCreateWithBytes(
        a: CFTypeRef,
        b: *const u8,
        n: isize,
        enc: u32,
        ext: u8,
    ) -> CFTypeRef;
    fn CFStringGetLength(s: CFTypeRef) -> isize;
    fn CFStringGetMaximumSizeForEncoding(n: isize, enc: u32) -> isize;
    fn CFStringGetCString(s: CFTypeRef, buf: *mut u8, size: isize, enc: u32) -> u8;
}

struct Cf(CFTypeRef);

impl Drop for Cf {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) }
        }
    }
}

fn cfstr(s: &str) -> Cf {
    Cf(unsafe { CFStringCreateWithBytes(ptr::null(), s.as_ptr(), s.len() as isize, UTF8, 0) })
}

fn to_string(s: CFTypeRef) -> Option<String> {
    unsafe {
        if s.is_null() || CFGetTypeID(s) != CFStringGetTypeID() {
            return None;
        }
        let size = CFStringGetMaximumSizeForEncoding(CFStringGetLength(s), UTF8) + 1;
        let mut buf = vec![0u8; size.max(1) as usize];
        if CFStringGetCString(s, buf.as_mut_ptr(), size, UTF8) == 0 {
            return None;
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        buf.truncate(end);
        String::from_utf8(buf).ok()
    }
}

/// Whether macOS grants Sokki Accessibility. Never prompts.
pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

/// Whether macOS hides typed keys from apps right now.
pub fn secure_input() -> bool {
    unsafe { IsSecureEventInputEnabled() != 0 }
}

struct El(Cf);

impl El {
    fn copy(&self, attr: &str) -> Option<Cf> {
        let a = cfstr(attr);
        let mut out: CFTypeRef = ptr::null();
        let err = unsafe { AXUIElementCopyAttributeValue(self.0 .0, a.0, &mut out) };
        (err == 0 && !out.is_null()).then(|| Cf(out))
    }

    fn string(&self, attr: &str) -> Option<String> {
        self.copy(attr).and_then(|v| to_string(v.0))
    }

    fn bool(&self, attr: &str) -> Option<bool> {
        let v = self.copy(attr)?;
        unsafe { (CFGetTypeID(v.0) == CFBooleanGetTypeID()).then(|| CFBooleanGetValue(v.0) != 0) }
    }

    fn element(&self, attr: &str) -> Option<El> {
        self.copy(attr).map(El)
    }

    fn settable(&self, attr: &str) -> bool {
        let a = cfstr(attr);
        let mut out = 0u8;
        unsafe { AXUIElementIsAttributeSettable(self.0 .0, a.0, &mut out) == 0 && out != 0 }
    }

    fn set(&self, attr: &str, value: CFTypeRef) -> bool {
        let a = cfstr(attr);
        unsafe { AXUIElementSetAttributeValue(self.0 .0, a.0, value) == 0 }
    }
}

/// The focused text field Sokki may fix words in.
pub struct AxField {
    el: El,
    app: String,
    pid: i32,
}

/// How long Sokki waits for an app to show a change it asked for: Chrome applies
/// Accessibility changes a few ms later, in its page process.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(250);

/// Apps (pids) Sokki has asked to show their text fields, and (app, role) pairs of focused
/// elements that weren't text fields, logged once each.
static ASKED: Mutex<Option<HashSet<i32>>> = Mutex::new(None);
static LOGGED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Adds `x` to the set; true the first time.
fn first<T: std::hash::Hash + Eq>(set: &Mutex<Option<HashSet<T>>>, x: T) -> bool {
    set.lock()
        .map(|mut s| s.get_or_insert_with(HashSet::new).insert(x))
        .unwrap_or(false)
}

/// Chromium browsers: they show web page text fields to Accessibility only in their
/// screen-reader mode (`AXEnhancedUserInterface`); they don't know `AXManualAccessibility`.
/// Measured in Chrome 2026-11-25 with the lab (`scripts/autocorrect-lab.sh`): without it the
/// app has no focused element; about 2 s after setting it, the page's field is there.
const CHROMIUM: &[&str] = &[
    "com.google.Chrome",
    "com.google.Chrome.beta",
    "com.google.Chrome.canary",
    "org.chromium.Chromium",
    "com.brave.Browser",
    "com.microsoft.edgemac",
    "company.thebrowser.Browser",
    "com.vivaldi.Vivaldi",
    "com.operasoftware.Opera",
];

/// Asks an app once (per running process) to show its text fields to Accessibility, only
/// while autocorrect is on. Electron apps (Slack, Claude, Notion …) do it on
/// `AXManualAccessibility`; Chromium browsers on `AXEnhancedUserInterface`, which also makes
/// the browser animate window moves by window managers (KNOWN_ISSUES M1). Other apps don't
/// know either attribute and ignore it.
fn ask_for_fields(app_el: &El, pid: i32, app: &str) {
    if first(&ASKED, pid) {
        let attr = if CHROMIUM.contains(&app) {
            "AXEnhancedUserInterface"
        } else {
            "AXManualAccessibility"
        };
        let ok = app_el.set(attr, unsafe { kCFBooleanTrue });
        log::debug!("autocorrect: asked {app} to show its text fields ({attr}): {ok}");
    }
}

/// Logs once per app and role that the focused element isn't a text field Sokki can read,
/// with the role only (never the text), so a real try shows which apps hide their fields.
fn log_no_field(app: &str, role: &str) {
    if first(&LOGGED, format!("{app} {role}")) {
        log::info!("autocorrect: {app}: focused element is {role:?}, not a text field");
    }
}

/// Makes the app the active one (for the lab's tests only).
#[doc(hidden)]
pub fn bring_to_front(pid: i32) -> bool {
    let app_el = El(Cf(unsafe { AXUIElementCreateApplication(pid) }));
    app_el.set("AXFrontmost", unsafe { kCFBooleanTrue })
}

/// Whether the app is the active one (for the lab's tests only).
#[doc(hidden)]
pub fn is_front(pid: i32) -> bool {
    let app_el = El(Cf(unsafe { AXUIElementCreateApplication(pid) }));
    app_el.bool("AXFrontmost") == Some(true)
}

/// Asks the app in front to show its text fields, ahead of the first key: Chrome takes about
/// 2 s to wake up its screen-reader mode, and the first words typed would be missed.
pub fn prepare(front: Option<(i32, String)>, excluded: &[String]) {
    let Some((pid, app)) = front else { return };
    if secure_input() || !crate::allowed(&app, excluded) {
        return;
    }
    let app_el = El(Cf(unsafe { AXUIElementCreateApplication(pid) }));
    unsafe { AXUIElementSetMessagingTimeout(app_el.0 .0, TIMEOUT_S) };
    ask_for_fields(&app_el, pid, &app);
}

/// What Sokki sees of an app's focused element, without its text: for the log and tests.
pub fn describe(pid: i32) -> String {
    let app_el = El(Cf(unsafe { AXUIElementCreateApplication(pid) }));
    unsafe { AXUIElementSetMessagingTimeout(app_el.0 .0, TIMEOUT_S) };
    let Some(el) = app_el.element("AXFocusedUIElement") else {
        return "no focused element".into();
    };
    unsafe { AXUIElementSetMessagingTimeout(el.0 .0, TIMEOUT_S) };
    let f = AxField {
        el,
        app: String::new(),
        pid,
    };
    format!(
        "role {:?} subrole {:?} value {} selection {:?} replaceable {}",
        f.el.string("AXRole"),
        f.el.string("AXSubrole"),
        f.value()
            .map(|v| format!("{} chars", v.chars().count()))
            .unwrap_or("none".into()),
        f.selection(),
        f.replaceable()
    )
}

/// The role of the app's focused element ("AXTextArea", "AXGroup" …), without its text; None
/// when nothing is focused, secure input is on, or the app doesn't answer in time.
pub fn focused_role(pid: i32) -> Option<String> {
    if secure_input() {
        return None;
    }
    let app_el = El(Cf(unsafe { AXUIElementCreateApplication(pid) }));
    unsafe { AXUIElementSetMessagingTimeout(app_el.0 .0, TIMEOUT_S) };
    let el = app_el.element("AXFocusedUIElement")?;
    unsafe { AXUIElementSetMessagingTimeout(el.0 .0, TIMEOUT_S) };
    el.string("AXRole")
}

/// Roles of a real text field: what [`field_of`] reads and what [`FocusAtStart`] keeps.
const TEXT_ROLES: &[&str] = &["AXTextField", "AXTextArea", "AXComboBox"];

/// `kAXErrorNoValue`: the app answered, and has no such element (nothing focused).
const AX_NO_VALUE: AXError = -25212;

/// An element's attribute, telling "the app has none" (`Ok(None)`) from "the app didn't
/// answer" (`Err`: a timeout, a busy or gone app).
fn copy_checked(el: &El, attr: &str) -> Result<Option<Cf>, AXError> {
    let a = cfstr(attr);
    let mut out: CFTypeRef = ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(el.0 .0, a.0, &mut out) };
    match answered(err, !out.is_null()) {
        Ok(true) => Ok(Some(Cf(out))),
        Ok(false) => Ok(None),
        Err(e) => Err(e),
    }
}

/// An Accessibility call's error code: `Ok(true)` a value came, `Ok(false)` the app has none,
/// `Err` it didn't answer (timeout `kAXErrorCannotComplete`, a gone or busy app).
fn answered(err: AXError, value: bool) -> Result<bool, AXError> {
    match err {
        0 => Ok(value),
        AX_NO_VALUE | AX_ATTRIBUTE_UNSUPPORTED => Ok(false),
        e => Err(e),
    }
}

/// `kAXErrorAttributeUnsupported`: the element has no such attribute.
const AX_ATTRIBUTE_UNSUPPORTED: AXError = -25205;

fn same(a: &El, b: &El) -> bool {
    unsafe { CFEqual(a.0 .0, b.0 .0) != 0 }
}

/// Which web page an element is in: in a browser, which tab; in an Electron app, its one page.
enum Page {
    /// Its nearest `AXWebArea` (itself included).
    On(El),
    /// Not on a page: the walk reached the window (a browser's toolbar, a native field).
    None,
    /// No parent before the window: unknown.
    Unknown,
    /// The app didn't answer in time, or the walk ran past its deadline.
    NoAnswer,
}

/// `timeout_s` for each call, and no answer after `deadline`.
fn web_area(el: &El, timeout_s: f32, deadline: std::time::Instant) -> Page {
    let mut cur = El(Cf(unsafe { CFRetain(el.0 .0) }));
    // no app nests 1,000 levels; the bound only stops a loop
    for _ in 0..1000 {
        if std::time::Instant::now() > deadline {
            return Page::NoAnswer;
        }
        unsafe { AXUIElementSetMessagingTimeout(cur.0 .0, timeout_s) };
        let role = match copy_checked(&cur, "AXRole") {
            Ok(r) => r.and_then(|v| to_string(v.0)),
            Err(_) => return Page::NoAnswer,
        };
        match role.as_deref() {
            Some("AXWebArea") => return Page::On(cur),
            Some("AXWindow" | "AXApplication") => return Page::None,
            _ => {}
        }
        match copy_checked(&cur, "AXParent") {
            Ok(Some(p)) => cur = El(p),
            Ok(None) => return Page::Unknown,
            Err(_) => return Page::NoAnswer,
        }
    }
    Page::Unknown
}

/// The page depth of an element, for the night run's measurement: how many parents up to its
/// `AXWebArea`, and how long the walk took. Reads only.
#[doc(hidden)]
pub fn page_depth(pid: i32) -> String {
    let app_el = El(Cf(unsafe { AXUIElementCreateApplication(pid) }));
    unsafe { AXUIElementSetMessagingTimeout(app_el.0 .0, TIMEOUT_S) };
    let Some(el) = app_el.element("AXFocusedUIElement") else {
        return "nothing focused".into();
    };
    let role = el.string("AXRole").unwrap_or_default();
    let t = std::time::Instant::now();
    let mut cur = el;
    let mut depth = 0;
    let found = loop {
        match cur.string("AXRole").as_deref() {
            Some("AXWebArea") => break "AXWebArea",
            Some("AXWindow" | "AXApplication") | None => break "no page",
            _ => {}
        }
        match cur.element("AXParent") {
            Some(p) => cur = p,
            None => break "no parent",
        }
        depth += 1;
        if depth > 1000 {
            break "too deep";
        }
    };
    format!(
        "focused {role}: {found} after {depth} parents in {} ms",
        t.elapsed().as_millis()
    )
}

/// Whether an element the user may have chosen to write in: a text field, or a web editor
/// that shows itself as a group or page (contenteditable: `AXEditableAncestor`, or a
/// settable selection). `Err`: the app didn't say (a timeout).
fn takes_text(el: &El, role: &str) -> Result<bool, AXError> {
    if TEXT_ROLES.contains(&role) {
        return Ok(true);
    }
    if !matches!(role, "AXGroup" | "AXWebArea") {
        return Ok(false);
    }
    let ancestor = copy_checked(el, "AXEditableAncestor").map(|v| v.is_some());
    let a = cfstr("AXSelectedTextRange");
    let mut out = 0u8;
    let err = unsafe { AXUIElementIsAttributeSettable(el.0 .0, a.0, &mut out) };
    editor(ancestor, answered(err, out != 0))
}

/// [`takes_text`] for a group or page, from the two answers: an editor when either says so,
/// unknown when one didn't answer and the other didn't say yes.
fn editor(
    ancestor: Result<bool, AXError>,
    settable: Result<bool, AXError>,
) -> Result<bool, AXError> {
    match (ancestor, settable) {
        (Ok(true), _) | (_, Ok(true)) => Ok(true),
        (Err(e), _) | (_, Err(e)) => Err(e),
        _ => Ok(false),
    }
}

/// For [`FocusAtStart::wait_for`]: whether the role the app shows as focused, after a try
/// that kept no field, is the answer (a button or such: no field to keep), so trying again is
/// pointless. Nothing or only the page may mean the app is still building what it shows; a
/// text role means the field showed up right after the try (night run 31 Dec 2026: Chrome
/// for Testing, first dictation), so the next try keeps it, unless that field is a password or
/// protected field (`refused`), which stays refused (second review, 31 Dec 2026).
fn settled_elsewhere(role: Option<&str>, refused: bool) -> bool {
    match role {
        Some(r) if TEXT_ROLES.contains(&r) => refused,
        Some(r) => r != "AXWebArea" && r != "AXGroup",
        None => false,
    }
}

/// The role of `pid`'s focused element, and whether it is a password or protected field.
fn focused_kind(pid: i32) -> Option<(String, bool)> {
    if secure_input() {
        return None;
    }
    let app_el = El(Cf(unsafe { AXUIElementCreateApplication(pid) }));
    unsafe { AXUIElementSetMessagingTimeout(app_el.0 .0, TIMEOUT_S) };
    let el = app_el.element("AXFocusedUIElement")?;
    unsafe { AXUIElementSetMessagingTimeout(el.0 .0, TIMEOUT_S) };
    let refused = el.string("AXSubrole").as_deref() == Some("AXSecureTextField")
        || el.bool("AXProtectedContent") == Some(true);
    Some((el.string("AXRole")?, refused))
}

/// The text field an app had focused when a dictation started, kept to give it the focus back
/// at the stop. On 29 Dec 2026 a two-minute dictation into T3 Code (Electron) stopped with the
/// focus on another element of the app, not the message field: the paste went nowhere and the
/// text waited on the clipboard.
pub struct FocusAtStart {
    el: El,
    /// The field's window and web page, so a refocus never switches the user's window or tab.
    window: Option<El>,
    page: Page,
    pid: i32,
    role: String,
}

// An AXUIElement is a CF object that the Accessibility API may use from any thread.
unsafe impl Send for FocusAtStart {}

/// What [`FocusAtStart::restore`] found and did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refocus {
    /// The field still has the focus: nothing to do.
    Kept,
    /// The focus is on another text field or editor: the user chose it, so it stays.
    OtherField(String),
    /// The focus is in another window or tab of the app (or that can't be told): it stays.
    OtherPlace(String),
    /// The app didn't answer in time, or secure input is on: nothing is changed on a guess.
    NoAnswer,
    /// The focus had moved off the field (role it was on); it is back on the field.
    Restored(String),
    /// The focus had moved off the field, and putting it back didn't take (the field is gone).
    Failed(String),
}

/// How long the start may look for the field's page (on its own thread).
const SHOW_PAGE: std::time::Duration = std::time::Duration::from_secs(1);

/// The most [`FocusAtStart::restore`] takes, the wait after the set included: each
/// Accessibility call may use only part of it, and it sets the focus only with time left.
const RESTORE_BUDGET: std::time::Duration = std::time::Duration::from_millis(150);

impl FocusAtStart {
    /// Whether Sokki may touch the app's fields at all: not under secure input, not Sokki
    /// itself (as [`pasted_into`], whose paste this refocus is for).
    pub fn may_touch(app: &str) -> bool {
        !secure_input() && !app.is_empty() && !app.starts_with("org.sokki.")
    }

    /// The focused element of the app in front, if it is a text field or web editor Sokki may touch
    /// ([`FocusAtStart::may_touch`]), and not a password or protected field (as [`pasted_into`]).
    /// `ask`: ask Chrome and Electron apps to show their fields first (they show none until
    /// asked; Chrome's screen-reader mode, KNOWN_ISSUES M1), only where Sokki asks anyway
    /// (autocorrect or the cleanup on). The first ask takes up to about 2 s, so a caller on its
    /// own thread tries again ([`FocusAtStart::wait_for`]).
    pub fn now(front: (i32, String), ask: bool) -> Option<FocusAtStart> {
        let (pid, app) = front;
        if !Self::may_touch(&app) {
            return None;
        }
        let app_el = El(Cf(unsafe { AXUIElementCreateApplication(pid) }));
        unsafe { AXUIElementSetMessagingTimeout(app_el.0 .0, TIMEOUT_S) };
        if ask {
            ask_for_fields(&app_el, pid, &app);
            // newer Chrome ignores both attributes; reading the app's role wakes it (backstage
            // README, 16 Dec 2026)
            let _ = app_el.string("AXRole");
        }
        let el = app_el.element("AXFocusedUIElement")?;
        unsafe { AXUIElementSetMessagingTimeout(el.0 .0, TIMEOUT_S) };
        let role = el.string("AXRole")?;
        if takes_text(&el, &role) != Ok(true)
            || el.string("AXSubrole").as_deref() == Some("AXSecureTextField")
            || el.bool("AXProtectedContent") == Some(true)
        {
            return None;
        }
        Some(FocusAtStart {
            window: el.element("AXWindow"),
            page: web_area(&el, TIMEOUT_S, std::time::Instant::now() + SHOW_PAGE),
            el,
            pid,
            role,
        })
    }

    /// [`FocusAtStart::now`], tried again until `deadline` while the app shows no focused
    /// element yet (Chrome and Electron, the first time they are asked). Stops early when
    /// `go_on` says the dictation is over.
    pub fn wait_for(
        front: (i32, String),
        ask: bool,
        deadline: std::time::Instant,
        go_on: &dyn Fn() -> bool,
    ) -> Option<FocusAtStart> {
        // refused for good: no point asking again
        if !Self::may_touch(&front.1) {
            return None;
        }
        loop {
            // secure input on (anywhere on the Mac): Sokki touches no app's fields now
            if secure_input() {
                return None;
            }
            if let Some(f) = Self::now(front.clone(), ask) {
                return Some(f);
            }
            let kind = focused_kind(front.0);
            let (role, refused) = match &kind {
                Some((r, refused)) => (Some(r.as_str()), *refused),
                None => (None, false),
            };
            if settled_elsewhere(role, refused) {
                return None;
            }
            if std::time::Instant::now() >= deadline || !go_on() {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    }

    /// The app this field is in.
    pub fn pid(&self) -> i32 {
        self.pid
    }

    /// The field's role ("AXTextArea").
    pub fn role(&self) -> &str {
        &self.role
    }

    /// Gives the field the focus back if the app's focus has moved off every text field within
    /// the same window and page. Leaves it alone when the field still has it, another field or
    /// editor does, the user is in another window or tab (or that can't be told), secure input
    /// is on, or the app doesn't answer within [`RESTORE_BUDGET`].
    pub fn restore(&self) -> Refocus {
        let started = std::time::Instant::now();
        if secure_input() {
            return Refocus::NoAnswer;
        }
        // each call may wait only part of the budget, so the whole stays within it
        let call_s = RESTORE_BUDGET.as_secs_f32() / 6.0;
        let app_el = El(Cf(unsafe { AXUIElementCreateApplication(self.pid) }));
        unsafe { AXUIElementSetMessagingTimeout(app_el.0 .0, call_s) };
        let now = match copy_checked(&app_el, "AXFocusedUIElement") {
            Ok(el) => el.map(El),
            Err(_) => return Refocus::NoAnswer,
        };
        if let Some(el) = &now {
            unsafe { AXUIElementSetMessagingTimeout(el.0 .0, call_s) };
            if same(el, &self.el) {
                return Refocus::Kept;
            }
        }
        let role = match &now {
            Some(el) => match copy_checked(el, "AXRole") {
                Ok(r) => r.and_then(|v| to_string(v.0)).unwrap_or_default(),
                Err(_) => return Refocus::NoAnswer,
            },
            None => "nothing".into(),
        };
        if let Some(el) = &now {
            // a web editor shows as a group or page: when the app doesn't say whether it is
            // one, nothing is changed on a guess
            match takes_text(el, &role) {
                Ok(true) => return Refocus::OtherField(role),
                Ok(false) => {}
                Err(_) => return Refocus::NoAnswer,
            }
        }
        // the same window: of the focused element, or the app's focused window when nothing is
        let window = match &now {
            Some(el) => el.element("AXWindow"),
            None => app_el.element("AXFocusedWindow"),
        };
        let same_window = match (&window, &self.window) {
            (Some(a), Some(b)) => same(a, b),
            _ => false,
        };
        // and the same page (a browser tab): tabs share a window. Anything not known to be the
        // field's page counts as another place.
        let same_page = match (&self.page, &now) {
            // a field outside any page (native, a browser's toolbar): the focus must be outside
            // one too, or it may be in a tab
            (Page::None, Some(el)) => match web_area(el, call_s, started + RESTORE_BUDGET) {
                Page::None => true,
                Page::NoAnswer => return Refocus::NoAnswer,
                _ => false,
            },
            (Page::None, None) => false,
            (Page::Unknown | Page::NoAnswer, _) => false,
            (Page::On(page), Some(el)) => match web_area(el, call_s, started + RESTORE_BUDGET) {
                Page::On(p) => same(&p, page),
                // past the budget or no answer: nothing is changed, and the log says so
                Page::NoAnswer => return Refocus::NoAnswer,
                Page::None | Page::Unknown => false,
            },
            // nothing focused: perhaps another tab
            (Page::On(_), None) => false,
        };
        if !same_window || !same_page {
            return Refocus::OtherPlace(role);
        }
        // the set and the wait for it after it count too (Chrome: 5-18 ms measured)
        let until = started + RESTORE_BUDGET;
        if std::time::Instant::now() + std::time::Duration::from_millis(30) > until {
            return Refocus::NoAnswer;
        }
        unsafe { AXUIElementSetMessagingTimeout(self.el.0 .0, call_s) };
        if !self.el.set("AXFocused", unsafe { kCFBooleanTrue }) {
            // the field is gone (a page drawn anew): no wait for what can't come
            return Refocus::Failed(role);
        }
        loop {
            if app_el
                .element("AXFocusedUIElement")
                .is_some_and(|el| same(&el, &self.el))
            {
                return Refocus::Restored(role);
            }
            if std::time::Instant::now() >= until {
                return Refocus::Failed(role);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

/// The focused field of the app in front, or None: no text field, a password or protected
/// field, secure input, an app that doesn't answer in time, or an app Sokki leaves alone.
/// `front`: the app in front, (pid, bundle id), from NSWorkspace (no Accessibility call).
pub fn focused(front: Option<(i32, String)>, excluded: &[String]) -> Option<AxField> {
    let app = &front.as_ref()?.1;
    if !crate::allowed(app, excluded) {
        return None;
    }
    field_of(front)
}

/// The focused field of the app in front, in any app but Sokki itself: for editing what
/// Sokki pasted there ([`crate::tail`]). None for a password or protected field, secure
/// input, or an app that doesn't answer in time.
pub fn pasted_into(front: Option<(i32, String)>) -> Option<AxField> {
    let app = &front.as_ref()?.1;
    if app.is_empty() || app.starts_with("org.sokki.") {
        return None;
    }
    field_of(front)
}

/// Asks the app in front to show its text fields (Chrome needs about 2 s the first time), for
/// [`pasted_into`]: called when a dictation starts.
pub fn wake(front: Option<(i32, String)>) {
    let Some((pid, app)) = front else { return };
    if secure_input() || app.starts_with("org.sokki.") {
        return;
    }
    let app_el = El(Cf(unsafe { AXUIElementCreateApplication(pid) }));
    unsafe { AXUIElementSetMessagingTimeout(app_el.0 .0, TIMEOUT_S) };
    ask_for_fields(&app_el, pid, &app);
}

fn field_of(front: Option<(i32, String)>) -> Option<AxField> {
    if secure_input() {
        return None;
    }
    let (pid, app) = front?;
    let app_el = El(Cf(unsafe { AXUIElementCreateApplication(pid) }));
    unsafe { AXUIElementSetMessagingTimeout(app_el.0 .0, TIMEOUT_S) };
    ask_for_fields(&app_el, pid, &app);
    let Some(el) = app_el.element("AXFocusedUIElement") else {
        log_no_field(&app, "nothing");
        return None;
    };
    unsafe { AXUIElementSetMessagingTimeout(el.0 .0, TIMEOUT_S) };
    let role = el.string("AXRole").unwrap_or_default();
    if !TEXT_ROLES.contains(&role.as_str()) {
        log_no_field(&app, &role);
        return None;
    }
    if el.string("AXSubrole").as_deref() == Some("AXSecureTextField")
        || el.bool("AXProtectedContent") == Some(true)
    {
        return None;
    }
    Some(AxField { el, app, pid })
}

impl Field for AxField {
    fn app(&self) -> &str {
        &self.app
    }

    fn value(&self) -> Option<String> {
        self.el.string("AXValue")
    }

    fn selection(&self) -> Option<(usize, usize)> {
        let v = self.el.copy("AXSelectedTextRange")?;
        let mut r = CFRange::default();
        let ok = unsafe {
            AXValueGetValue(
                v.0,
                AX_VALUE_CF_RANGE,
                &mut r as *mut CFRange as *mut c_void,
            ) != 0
        };
        (ok && r.location >= 0 && r.length >= 0).then_some((r.location as usize, r.length as usize))
    }

    fn replaceable(&self) -> bool {
        // the fix is typed as keys, so only the selection has to be settable
        self.el.settable("AXSelectedTextRange")
    }

    fn select(&self, start: usize, len: usize) -> bool {
        let r = CFRange {
            location: start as isize,
            length: len as isize,
        };
        let v =
            Cf(unsafe { AXValueCreate(AX_VALUE_CF_RANGE, &r as *const CFRange as *const c_void) });
        if v.0.is_null() || !self.el.set("AXSelectedTextRange", v.0) {
            return false;
        }
        // wait until the app shows the selection, so the fix lands on the word
        let until = std::time::Instant::now() + SETTLE;
        loop {
            if self.selection() == Some((start, len)) {
                return true;
            }
            if std::time::Instant::now() > until {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    }

    /// Types `text` over the selection as key presses sent to the app only (never to another
    /// app). Chrome ignores `AXSelectedText` (it answers success and changes nothing), and
    /// typed keys work the same in every editor and keep the app's own undo.
    fn insert(&self, text: &str) -> bool {
        let units: Vec<u16> = text.encode_utf16().collect();
        // macOS takes at most 20 UTF-16 units per key event
        for chunk in units.chunks(20) {
            for down in [true, false] {
                let e = Cf(unsafe { CGEventCreateKeyboardEvent(ptr::null(), 0, down) });
                if e.0.is_null() {
                    return false;
                }
                unsafe {
                    CGEventSetFlags(e.0, 0);
                    CGEventKeyboardSetUnicodeString(e.0, chunk.len(), chunk.as_ptr());
                    CGEventPostToPid(self.pid, e.0);
                }
            }
        }
        true
    }

    /// The Right arrow key, sent to the app only, `n` times (no modifiers, so a held Shift
    /// never turns it into a selection).
    fn step_right(&self, n: usize) -> bool {
        for _ in 0..n {
            for down in [true, false] {
                let e = Cf(unsafe { CGEventCreateKeyboardEvent(ptr::null(), 124, down) });
                if e.0.is_null() {
                    return false;
                }
                unsafe {
                    CGEventSetFlags(e.0, 0);
                    CGEventPostToPid(self.pid, e.0);
                }
            }
        }
        true
    }

    /// The keyboard hook holds the user's keys (`sokki_keys::hold`) and later sends them to
    /// this app, after Sokki's typed fix.
    fn hold_keys(&self) -> Option<crate::Held> {
        let h = sokki_keys::hold_keys(self.pid)?;
        Some(crate::Held {
            keys: h.keys,
            since_last_key_ms: h.since_last_key.as_millis().min(u64::MAX as u128) as u64,
        })
    }

    fn release_keys(&self) {
        sokki_keys::release_keys();
    }

    fn settle_within(&self, ms: u64, ok: &dyn Fn(&str) -> bool) -> bool {
        let until = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        loop {
            if self.value().is_some_and(|v| ok(&v)) {
                return true;
            }
            if std::time::Instant::now() > until {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_showing_up_late_is_waited_for() {
        // night run 31 Dec 2026, Chrome for Testing freshly started: the first try saw no
        // focused element, the role read right after was already the text area
        assert!(!settled_elsewhere(Some("AXTextArea"), false));
        assert!(!settled_elsewhere(Some("AXTextField"), false));
        assert!(!settled_elsewhere(Some("AXComboBox"), false));
        assert!(!settled_elsewhere(Some("AXWebArea"), false));
        assert!(!settled_elsewhere(Some("AXGroup"), false));
        assert!(!settled_elsewhere(None, false));
        assert!(settled_elsewhere(Some("AXButton"), false));
        assert!(settled_elsewhere(Some("AXPopUpButton"), false));
    }

    #[test]
    fn a_password_field_stops_the_wait() {
        // second review 31 Dec 2026: `now` always refuses a password or protected field;
        // waiting the whole 2.5 s for it would ask the app 16 times
        assert!(settled_elsewhere(Some("AXTextField"), true));
        assert!(settled_elsewhere(Some("AXTextArea"), true));
    }

    #[test]
    fn asks_each_app_once() {
        let set: Mutex<Option<HashSet<i32>>> = Mutex::new(None);
        assert!(first(&set, 41));
        assert!(!first(&set, 41));
        assert!(first(&set, 42));
    }
}

#[cfg(test)]
mod refocus_tests {
    use super::*;

    /// 29 Dec 2026 review: an app that doesn't answer in time must not count as "the focus is
    /// gone", or Sokki forces the focus onto the field on a guess.
    #[test]
    fn a_timeout_is_no_answer_not_an_empty_focus() {
        assert_eq!(answered(-25204, false), Err(-25204)); // kAXErrorCannotComplete
        assert_eq!(answered(-25202, false), Err(-25202)); // kAXErrorInvalidUIElement
        assert_eq!(answered(AX_NO_VALUE, false), Ok(false));
        assert_eq!(answered(0, true), Ok(true));
        assert_eq!(answered(0, false), Ok(false));
    }

    /// 30 Dec 2026 review: a web editor the user chose, whose app is slow to answer, must not
    /// count as "no editor", or the focus is pulled back to the old field.
    #[test]
    fn an_editor_check_without_answer_is_unknown() {
        const TIMEOUT: AXError = -25204;
        // either answer says editor: an editor, whatever the other did
        assert_eq!(editor(Ok(true), Err(TIMEOUT)), Ok(true));
        assert_eq!(editor(Err(TIMEOUT), Ok(true)), Ok(true));
        // one timed out, the other said no: unknown, not "no editor"
        assert_eq!(editor(Ok(false), Err(TIMEOUT)), Err(TIMEOUT));
        assert_eq!(editor(Err(TIMEOUT), Ok(false)), Err(TIMEOUT));
        // both said no: not an editor
        assert_eq!(editor(Ok(false), Ok(false)), Ok(false));
    }
}
