//! The focused text field through Windows UI Automation (the Mac's Accessibility, `mac.rs`).
//!
//! Every UI Automation call waits at most `TIMEOUT_MS` for the app (`IUIAutomation2`'s
//! transaction timeout), so a hung app costs Sokki's own thread a moment and never the
//! keyboard. Never a password field (`IsPassword`), never a read-only one. Windows needs no
//! permission for this; an app running as administrator can't be read from a normal one, and
//! is left alone.
//!
//! Sokki types the fix as key presses (`SendInput`, Unicode), only while the app that owned
//! the field is still in front. Its own keys carry [`sokki_keys::OWN_INPUT`], so the keyboard
//! hook doesn't count them as the user's. While it swaps a word, the hook holds the user's
//! keys and sends them on after it (`sokki_keys::hold`), as on the Mac.
//! SPDX-License-Identifier: GPL-3.0-only

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::core::Interface;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationElement,
    IUIAutomationTextPattern, IUIAutomationTextRange, IUIAutomationValuePattern,
    TextPatternRangeEndpoint_End, TextPatternRangeEndpoint_Start, TextUnit_Character,
    UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_TextPatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardLayout, MapVirtualKeyExW, SendInput, ToUnicodeEx, INPUT, INPUT_0,
    INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MAPVK_VSC_TO_VK_EX, VIRTUAL_KEY, VK_RIGHT, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::Field;

/// How long one UI Automation call may wait for an app.
const TIMEOUT_MS: u32 = 250;

/// How long Sokki waits for an app to show a change it asked for.
const SETTLE: Duration = Duration::from_millis(250);

thread_local! {
    /// UI Automation, per thread (COM objects stay on the thread that made them).
    static UIA: RefCell<Option<IUIAutomation>> = const { RefCell::new(None) };
}

/// This thread's UI Automation client, made on first use.
fn automation() -> Option<IUIAutomation> {
    UIA.with(|cell| {
        if let Some(a) = cell.borrow().as_ref() {
            return Some(a.clone());
        }
        // SAFETY: COM for this thread; a second call (or another apartment already set up by
        // the host) only returns a status, which is fine either way.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        // SAFETY: plain COM object creation.
        let a: IUIAutomation = unsafe {
            match CoCreateInstance::<_, IUIAutomation2>(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
            {
                Ok(a2) => {
                    let _ = a2.SetTransactionTimeout(TIMEOUT_MS);
                    let _ = a2.SetConnectionTimeout(TIMEOUT_MS * 4);
                    a2.cast().ok()?
                }
                Err(_) => CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?,
            }
        };
        *cell.borrow_mut() = Some(a.clone());
        Some(a)
    })
}

/// The process behind a window or element: its file name ("notepad.exe", "msedge.exe"),
/// Sokki's app id on Windows (the Mac's bundle id).
pub fn process_name(pid: u32) -> Option<String> {
    // SAFETY: the handle is closed below; the buffer is local.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(h);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/']).next().map(str::to_string)
    }
}

fn foreground() -> (HWND, u32) {
    // SAFETY: plain queries.
    unsafe {
        let w = GetForegroundWindow();
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, Some(&mut pid));
        (w, pid)
    }
}

/// The app in front: (pid, its file name), from the foreground window (no UI Automation call).
pub fn front() -> Option<(i32, String)> {
    let (w, pid) = foreground();
    if w.0.is_null() || pid == 0 {
        return None;
    }
    Some((pid as i32, process_name(pid)?))
}

/// Windows asks for no permission: UI Automation is open to every app.
pub fn trusted() -> bool {
    true
}

/// The letter keys of the layout in use in the app in front, row by row, as the Mac's
/// `input::keyboard_letter_rows` gives them: a key that types no letter is a space.
pub fn keyboard_rows() -> Option<[String; 3]> {
    // the same keys as the Mac's, by scan code: Q..P [, A..L ; ', Z..M
    const ROWS: [&[u32]; 3] = [
        &[
            0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A,
        ],
        &[
            0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28,
        ],
        &[0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32],
    ];
    // SAFETY: plain queries; the buffers are local.
    let hkl = unsafe {
        let w = GetForegroundWindow();
        let thread = GetWindowThreadProcessId(w, None);
        GetKeyboardLayout(thread)
    };
    if hkl.0.is_null() {
        return None;
    }
    let letter = |sc: u32| -> char {
        let state = [0u8; 256];
        let mut out = [0u16; 4];
        // SAFETY: as above. Flag 4: leave the keyboard's dead-key state alone (Windows 10 1607+).
        let n = unsafe {
            let vk = MapVirtualKeyExW(sc, MAPVK_VSC_TO_VK_EX, Some(hkl));
            if vk == 0 {
                return ' ';
            }
            ToUnicodeEx(vk, sc, &state, &mut out, 4, Some(hkl))
        };
        match (n == 1).then(|| char::decode_utf16([out[0]]).next()) {
            Some(Some(Ok(c))) if c.is_alphabetic() => c.to_lowercase().next().unwrap_or(c),
            _ => ' ',
        }
    };
    let row = |keys: &[u32]| keys.iter().map(|&k| letter(k)).collect::<String>();
    Some([row(ROWS[0]), row(ROWS[1]), row(ROWS[2])])
}

/// (app, control type) pairs of focused elements that weren't text fields, logged once each.
static LOGGED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn log_no_field(app: &str, what: &str) {
    let first = LOGGED
        .lock()
        .map(|mut s| {
            s.get_or_insert_with(HashSet::new)
                .insert(format!("{app} {what}"))
        })
        .unwrap_or(false);
    if first {
        log::info!("autocorrect: {app}: focused element is {what}, not a text field");
    }
}

/// Nothing to wake on Windows: Chromium and Electron turn on their UI Automation tree when a
/// client first asks (the first read may come back empty).
pub fn prepare(_front: Option<(i32, String)>, _excluded: &[String]) {}

/// The focused field of the app in front, or None: no text field, a password or read-only
/// field, an app that doesn't answer in time, or an app Sokki leaves alone.
pub fn focused(front: Option<(i32, String)>, excluded: &[String]) -> Option<UiaField> {
    let (front_pid, front_app) = front?;
    if !crate::allowed(&front_app, excluded) {
        return None;
    }
    let field = field_of(front_pid, &front_app)?;
    // a store app's window belongs to ApplicationFrameHost.exe; the field to the app itself
    (field.app == front_app || crate::allowed(&field.app, excluded)).then_some(field)
}

/// What Sokki sees of the focused element, without its text: for the log and tests.
pub fn describe() -> String {
    let Some(uia) = automation() else {
        return "no UI Automation".into();
    };
    // SAFETY: COM calls on this thread's client.
    unsafe {
        let Ok(el) = uia.GetFocusedElement() else {
            return "no focused element".into();
        };
        let ct = el.CurrentControlType().map(|c| c.0).unwrap_or(0);
        let class = el
            .CurrentClassName()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let text = el
            .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
            .is_ok();
        format!("control type {ct} class {class:?} text pattern {text}")
    }
}

fn field_of(front_pid: i32, front_app: &str) -> Option<UiaField> {
    let uia = automation()?;
    // SAFETY: COM calls on this thread's client; every one may fail, which ends the read.
    unsafe {
        let el = uia.GetFocusedElement().ok()?;
        let pid = el.CurrentProcessId().ok()?;
        let app = if pid == front_pid {
            front_app.to_string()
        } else {
            process_name(pid as u32).unwrap_or_default()
        };
        if pid as u32 == std::process::id() {
            return None;
        }
        let ct = el.CurrentControlType().ok()?;
        if ct != UIA_EditControlTypeId && ct != UIA_DocumentControlTypeId {
            log_no_field(&app, &format!("control type {}", ct.0));
            return None;
        }
        if el.CurrentIsPassword().is_ok_and(|b| b.as_bool()) {
            return None;
        }
        let Ok(text) = el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) else {
            log_no_field(
                &app,
                &format!("control type {} without a text pattern", ct.0),
            );
            return None;
        };
        Some(UiaField {
            el,
            text,
            app,
            front_pid: front_pid as u32,
        })
    }
}

/// The focused text field Sokki may fix words in.
pub struct UiaField {
    el: IUIAutomationElement,
    text: IUIAutomationTextPattern,
    app: String,
    /// the process whose window was in front: keys go only while it still is
    front_pid: u32,
}

fn u16_text(r: &IUIAutomationTextRange) -> Option<Vec<u16>> {
    // SAFETY: a COM call; the BSTR is copied out.
    unsafe { r.GetText(-1).ok().map(|b| b.to_vec()) }
}

impl UiaField {
    fn document(&self) -> Option<IUIAutomationTextRange> {
        // SAFETY: a COM call.
        unsafe { self.text.DocumentRange().ok() }
    }

    /// Where `r` starts and how long it is, UTF-16, as [`Field::value`] counts.
    fn offsets(
        &self,
        doc: &IUIAutomationTextRange,
        r: &IUIAutomationTextRange,
    ) -> Option<(usize, usize)> {
        // SAFETY: COM calls on ranges of this field.
        unsafe {
            let pre = doc.Clone().ok()?;
            pre.MoveEndpointByRange(
                TextPatternRangeEndpoint_End,
                r,
                TextPatternRangeEndpoint_Start,
            )
            .ok()?;
            Some((u16_text(&pre)?.len(), u16_text(r)?.len()))
        }
    }

    /// Whether the app that owned the field is still in front, so typed keys reach it.
    fn in_front(&self) -> bool {
        foreground().1 == self.front_pid
    }

    /// Sends keys to the app in front, marked as Sokki's own.
    fn send(&self, inputs: &[INPUT]) -> bool {
        if !self.in_front() {
            return false;
        }
        // SAFETY: the inputs are local and fully initialised.
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        sent as usize == inputs.len()
    }
}

fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: sokki_keys::OWN_INPUT,
            },
        },
    }
}

impl Field for UiaField {
    fn app(&self) -> &str {
        &self.app
    }

    fn value(&self) -> Option<String> {
        let doc = self.document()?;
        Some(String::from_utf16_lossy(&u16_text(&doc)?))
    }

    fn selection(&self) -> Option<(usize, usize)> {
        let doc = self.document()?;
        // SAFETY: COM calls on this field's pattern.
        let sel = unsafe {
            let all = self.text.GetSelection().ok()?;
            if all.Length().ok()? < 1 {
                return None;
            }
            all.GetElement(0).ok()?
        };
        self.offsets(&doc, &sel)
    }

    fn replaceable(&self) -> bool {
        // SAFETY: COM calls; a field without a value pattern counts as writable (rich editors).
        unsafe {
            match self
                .el
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            {
                Ok(v) => !v.CurrentIsReadOnly().is_ok_and(|b| b.as_bool()),
                Err(_) => true,
            }
        }
    }

    fn select(&self, start: usize, len: usize) -> bool {
        let Some(doc) = self.document() else {
            return false;
        };
        // SAFETY: COM calls on ranges of this field.
        let r = unsafe {
            let Ok(r) = doc.Clone() else { return false };
            if r.MoveEndpointByRange(
                TextPatternRangeEndpoint_End,
                &doc,
                TextPatternRangeEndpoint_Start,
            )
            .is_err()
            {
                return false;
            }
            let _ = r.MoveEndpointByUnit(
                TextPatternRangeEndpoint_End,
                TextUnit_Character,
                (start + len) as i32,
            );
            let _ = r.MoveEndpointByUnit(
                TextPatternRangeEndpoint_Start,
                TextUnit_Character,
                start as i32,
            );
            // An app's "character" may be two UTF-16 units (an emoji) or a line break of
            // two: move the ends until they sit where the text says.
            for _ in 0..4 {
                let Some((s, l)) = self.offsets(&doc, &r) else {
                    return false;
                };
                if (s, l) == (start, len) {
                    break;
                }
                let end_off = (start + len) as i64 - (s + l) as i64;
                if end_off != 0 {
                    let _ = r.MoveEndpointByUnit(
                        TextPatternRangeEndpoint_End,
                        TextUnit_Character,
                        end_off.signum() as i32,
                    );
                }
                let start_off = start as i64 - s as i64;
                if start_off != 0 {
                    let _ = r.MoveEndpointByUnit(
                        TextPatternRangeEndpoint_Start,
                        TextUnit_Character,
                        start_off.signum() as i32,
                    );
                }
            }
            if self.offsets(&doc, &r) != Some((start, len)) || r.Select().is_err() {
                return false;
            }
            r
        };
        drop(r);
        // wait until the app shows the selection, so the fix lands on the word
        let until = Instant::now() + SETTLE;
        loop {
            if self.selection() == Some((start, len)) {
                return true;
            }
            if Instant::now() > until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    /// Types `text` over the selection as Unicode key presses, in one `SendInput` so no key
    /// of the user's lands in between, and only while the field's app is in front.
    fn insert(&self, text: &str) -> bool {
        let mut inputs = Vec::new();
        for unit in text.encode_utf16() {
            for up in [false, true] {
                let flags = if up {
                    KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
                } else {
                    KEYEVENTF_UNICODE
                };
                inputs.push(key(VIRTUAL_KEY(0), unit, flags));
            }
        }
        self.send(&inputs)
    }

    /// The Right arrow key, `n` times; not while Shift is held (it would select).
    fn step_right(&self, n: usize) -> bool {
        // SAFETY: a plain query.
        if unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0 {
            return false;
        }
        if n == 0 {
            return true;
        }
        let mut inputs = Vec::new();
        for _ in 0..n {
            inputs.push(key(VK_RIGHT, 0, KEYEVENTF_EXTENDEDKEY));
            inputs.push(key(VK_RIGHT, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP));
        }
        self.send(&inputs)
    }

    /// The keyboard hook holds the user's keys (`sokki_keys::hold`) and later sends them on
    /// to the app in front, after Sokki's typed fix.
    fn hold_keys(&self) -> Option<crate::Held> {
        let h = sokki_keys::hold_keys(self.front_pid as i32)?;
        Some(crate::Held {
            keys: h.keys,
            since_last_key_ms: h.since_last_key.as_millis().min(u64::MAX as u128) as u64,
        })
    }

    fn release_keys(&self) {
        sokki_keys::release_keys();
    }

    fn settle_within(&self, ms: u64, ok: &dyn Fn(&str) -> bool) -> bool {
        let until = Instant::now() + Duration::from_millis(ms);
        loop {
            if self.value().is_some_and(|v| ok(&v)) {
                return true;
            }
            if Instant::now() > until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    }
}
