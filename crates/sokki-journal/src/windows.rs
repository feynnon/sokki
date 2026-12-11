//! Reading the focused text field through Windows UI Automation (the Mac's
//! Accessibility, `mac.rs`).
//!
//! Never read: password fields (`IsPassword`), Sokki itself, and the
//! excluded apps (by file name, "notepad.exe"). Every UI Automation call
//! waits at most `TIMEOUT_MS` for the app (`IUIAutomation2`'s transaction
//! timeout), so a hung app costs this thread a moment and nobody else
//! anything. Windows asks for no permission; an app running as
//! administrator can't be read from a normal one and is left alone.

use std::cell::RefCell;

use windows::core::Interface;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Ole::{
    SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationElement,
    IUIAutomationTextPattern, IUIAutomationValuePattern, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UIA_TextPatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::entry::Observation;

/// Longer texts (a whole document) are not a piece of writing to keep.
pub const MAX_CHARS: usize = 20_000;

/// How long one UI Automation call may wait for an app.
const TIMEOUT_MS: u32 = 250;

/// UI Automation's "the app didn't answer in time".
const UIA_E_TIMEOUT: i32 = 0x8004_0204_u32 as i32;

thread_local! {
    static UIA: RefCell<Option<IUIAutomation>> = const { RefCell::new(None) };
}

fn automation() -> Option<IUIAutomation> {
    UIA.with(|cell| {
        if let Some(a) = cell.borrow().as_ref() {
            return Some(a.clone());
        }
        // SAFETY: COM for this thread, then plain object creation.
        let a: IUIAutomation = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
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

/// A process's file name ("notepad.exe"): the app's id on Windows.
fn process_name(pid: u32) -> Option<String> {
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

fn front_pid() -> Option<u32> {
    // SAFETY: plain queries.
    unsafe {
        let w: HWND = GetForegroundWindow();
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, Some(&mut pid));
        (pid != 0).then_some(pid)
    }
}

/// UI Automation's id of an element, stable while the element lives.
fn runtime_id(el: &IUIAutomationElement) -> Option<Vec<i32>> {
    // SAFETY: the array is read within its bounds and destroyed after.
    unsafe {
        let sa = el.GetRuntimeId().ok()?;
        if sa.is_null() {
            return None;
        }
        let mut out = Vec::new();
        if let (Ok(lo), Ok(hi)) = (SafeArrayGetLBound(sa, 1), SafeArrayGetUBound(sa, 1)) {
            for i in lo..=hi {
                let mut v = 0i32;
                if SafeArrayGetElement(sa, &i, &mut v as *mut i32 as *mut _).is_ok() {
                    out.push(v);
                }
            }
        }
        let _ = SafeArrayDestroy(sa);
        (!out.is_empty()).then_some(out)
    }
}

/// Which field a read came from: the app and the element.
#[derive(PartialEq)]
pub struct FieldKey {
    pid: u32,
    element: Vec<i32>,
}

/// What one read found.
pub enum Read {
    Field(Observation<FieldKey>),
    /// No field Sokki may read: none focused, a password field, Sokki itself
    /// or an excluded app.
    NoField,
    /// The app didn't answer in time: no news.
    NoAnswer,
}

/// Reads the focused field.
pub struct Reader {
    own_pid: i32,
    /// Test mode: read only a field of this process.
    test_pid: Option<i32>,
    /// Test mode: the last reason a read found nothing, logged on change.
    last_reason: String,
}

impl Reader {
    pub fn new(own_pid: i32, test_pid: Option<i32>) -> Self {
        Reader {
            own_pid,
            test_pid,
            last_reason: String::new(),
        }
    }

    /// The focused field, if Sokki may read it. In test mode, logs why not.
    pub fn read(&mut self, excluded: &[String]) -> Read {
        let read = self.read_inner(excluded);
        if self.test_pid.is_some() {
            let reason = match &read {
                Read::Field(o) => {
                    format!("a field of {} ({} chars)", o.app, o.text.chars().count())
                }
                Read::NoField => self.last_reason.clone(),
                Read::NoAnswer => "no answer".into(),
            };
            static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
            if let Ok(mut last) = LAST.lock() {
                if *last != reason {
                    log::info!("journal test: read {reason}");
                    *last = reason;
                }
            }
        }
        read
    }

    fn no_field(&mut self, why: &str) -> Read {
        if self.test_pid.is_some() {
            self.last_reason = why.to_string();
        }
        Read::NoField
    }

    fn read_inner(&mut self, excluded: &[String]) -> Read {
        let Some(uia) = automation() else {
            return self.no_field("nothing: no UI Automation");
        };
        let Some(front) = front_pid() else {
            return Read::NoAnswer;
        };
        if front as i32 == self.own_pid {
            return self.no_field("nothing: Sokki itself");
        }
        // SAFETY: COM calls on this thread's client; each may fail.
        unsafe {
            let el = match uia.GetFocusedElement() {
                Ok(el) => el,
                Err(e) if e.code().0 == UIA_E_TIMEOUT => return Read::NoAnswer,
                Err(_) => return self.no_field("nothing: no focused element"),
            };
            let Ok(pid) = el.CurrentProcessId().map(|p| p as u32) else {
                return Read::NoAnswer;
            };
            if pid as i32 == self.own_pid {
                return self.no_field("nothing: Sokki itself");
            }
            if self.test_pid.is_some_and(|t| t as u32 != pid) {
                return self.no_field("nothing: focus is in another process");
            }
            let app_id = process_name(pid).unwrap_or_default();
            if excluded.iter().any(|x| x.eq_ignore_ascii_case(&app_id)) {
                return self.no_field(&format!("nothing: {app_id} is excluded"));
            }
            let ct = el.CurrentControlType().unwrap_or_default();
            if ct != UIA_EditControlTypeId && ct != UIA_DocumentControlTypeId {
                return self.no_field(&format!(
                    "nothing: focus on control type {} in {app_id}",
                    ct.0
                ));
            }
            if el.CurrentIsPassword().is_ok_and(|b| b.as_bool()) {
                return self.no_field("nothing: a password field");
            }
            let value = el
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                .ok();
            let text = el
                .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .ok()
                .and_then(|t| t.DocumentRange().ok())
                .and_then(|r| r.GetText(-1).ok())
                .map(|b| String::from_utf16_lossy(&b))
                .or_else(|| {
                    value
                        .as_ref()
                        .and_then(|v| v.CurrentValue().ok())
                        .map(|b| String::from_utf16_lossy(&b))
                });
            let Some(text) = text else {
                return self.no_field("nothing: the field has no value");
            };
            if text.chars().count() > MAX_CHARS {
                return self.no_field("nothing: text too long");
            }
            let Some(element) = runtime_id(&el) else {
                return Read::NoAnswer;
            };
            let hint = [el.CurrentName().ok(), el.CurrentHelpText().ok()]
                .into_iter()
                .flatten()
                .map(|b| String::from_utf16_lossy(&b))
                .find(|s| !s.trim().is_empty())
                .unwrap_or_default();
            // read-only check: autocorrect selects a word and types over it
            let replaceable = Some(
                value
                    .as_ref()
                    .is_none_or(|v| !v.CurrentIsReadOnly().is_ok_and(|b| b.as_bool())),
            );
            Read::Field(Observation {
                key: FieldKey { pid, element },
                app: app_id,
                hint,
                text,
                replaceable,
            })
        }
    }
}
