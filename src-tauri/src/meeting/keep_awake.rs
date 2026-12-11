//! Keeps the Mac awake while a meeting is being recorded.
//!
//! On 2026-11-19 an in-person meeting recorded in front of the laptop was cut
//! off because the Mac went to idle sleep. On 2026-11-23 the display still
//! turned off (and locked) two minutes into a recording, which looks like
//! sleep to someone sitting in front of the laptop. A
//! `PreventUserIdleDisplaySleep` power assertion keeps the display on, and so
//! the system and the capture, while a meeting records. It is held by
//! `KeepAwake`, which lives
//! in the active meeting, so it ends whenever the recording does: stop,
//! failed start, quit (`finalize_on_exit`), or a crash (macOS releases a
//! process's assertions when it exits).
//!
//! Only the recording holds it. Processing needs no assertion: sleep only
//! pauses it, and its timeouts use `Instant`, which does not advance while
//! the Mac sleeps.
//!
//! Limits: closing the lid (without an external display) still sleeps the
//! Mac; no power assertion prevents that (only the admin-level
//! `pmset disablesleep`). Windows: a power request (`PowerSetRequest`,
//! display and system required, listed by `powercfg /requests`), released
//! the same way. Elsewhere this app holds nothing; the Linux host
//! (`crates/sokki/src/keep_awake.rs`) and Android (`MainActivity.kt`) have
//! their own.

/// The reason shown by `pmset -g assertions` and Activity Monitor.
pub fn reason() -> String {
    format!("{} is recording a meeting", crate::brand::app_name())
}

/// Holds the power assertion until dropped.
#[derive(Debug)]
pub struct KeepAwake {
    #[cfg(target_os = "macos")]
    id: Option<u32>,
    #[cfg(target_os = "windows")]
    request: Option<win::Request>,
}

impl KeepAwake {
    /// Takes the assertion. Never fails: a recording without it still
    /// records, so a failure is only logged.
    pub fn acquire() -> Self {
        #[cfg(target_os = "macos")]
        {
            let id = match macos::create(&reason()) {
                Ok(id) => Some(id),
                Err(code) => {
                    log::warn!("Keeping the Mac awake failed (IOReturn {code:#x})");
                    None
                }
            };
            Self { id }
        }
        #[cfg(target_os = "windows")]
        {
            let request = match win::Request::create(&reason()) {
                Ok(r) => Some(r),
                Err(e) => {
                    log::warn!("Keeping the computer awake failed: {e}");
                    None
                }
            };
            Self { request }
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            Self {}
        }
    }

    /// Whether the assertion is held (always false off macOS and Windows).
    pub fn is_held(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            self.id.is_some()
        }
        #[cfg(target_os = "windows")]
        {
            self.request.is_some()
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            false
        }
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        if let Some(id) = self.id.take() {
            macos::release(id);
        }
    }
}

/// A Windows power request: display and system stay on while it lives.
#[cfg(target_os = "windows")]
mod win {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Power::{
        PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired,
        PowerRequestSystemRequired, PowerSetRequest,
    };
    use windows::Win32::System::Threading::{
        POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
    };

    #[derive(Debug)]
    pub struct Request(HANDLE);

    // SAFETY: a power request handle is a kernel handle; any thread may
    // clear and close it.
    unsafe impl Send for Request {}
    unsafe impl Sync for Request {}

    impl Request {
        pub fn create(reason: &str) -> windows::core::Result<Self> {
            let mut text: Vec<u16> = reason.encode_utf16().chain(Some(0)).collect();
            let context = REASON_CONTEXT {
                Version: 0, // POWER_REQUEST_CONTEXT_VERSION
                Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
                Reason: REASON_CONTEXT_0 {
                    SimpleReasonString: PWSTR(text.as_mut_ptr()),
                },
            };
            // SAFETY: `context` and its string live until the call returns
            // (Windows copies the reason).
            let handle = unsafe { PowerCreateRequest(&context) }?;
            let request = Self(handle);
            // SAFETY: a valid power request handle.
            unsafe {
                PowerSetRequest(request.0, PowerRequestDisplayRequired)?;
                PowerSetRequest(request.0, PowerRequestSystemRequired)?;
            }
            log::info!("Keeping the computer awake while recording (power request)");
            Ok(request)
        }
    }

    impl Drop for Request {
        fn drop(&mut self) {
            // SAFETY: the handle from PowerCreateRequest, closed once.
            unsafe {
                let _ = PowerClearRequest(self.0, PowerRequestDisplayRequired);
                let _ = PowerClearRequest(self.0, PowerRequestSystemRequired);
                let _ = CloseHandle(self.0);
            }
            log::info!("The computer may sleep again (power request released)");
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::{c_char, c_void, CString};

    type CfStringRef = *const c_void;
    const UTF8: u32 = 0x0800_0100; // kCFStringEncodingUTF8
    const ASSERTION_LEVEL_ON: u32 = 255; // kIOPMAssertionLevelOn
    const IO_RETURN_SUCCESS: i32 = 0;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithCString(
            alloc: *const c_void,
            c_str: *const c_char,
            encoding: u32,
        ) -> CfStringRef;
        fn CFRelease(value: *const c_void);
    }

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPMAssertionCreateWithName(
            assertion_type: CfStringRef,
            level: u32,
            name: CfStringRef,
            id: *mut u32,
        ) -> i32;
        fn IOPMAssertionRelease(id: u32) -> i32;
    }

    /// An owned CFString, released on drop.
    struct CfString(CfStringRef);

    impl CfString {
        fn new(text: &str) -> Option<Self> {
            let c = CString::new(text).ok()?;
            // SAFETY: `c` is a valid NUL-terminated UTF-8 string for the call.
            let s = unsafe { CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), UTF8) };
            (!s.is_null()).then_some(Self(s))
        }
    }

    impl Drop for CfString {
        fn drop(&mut self) {
            // SAFETY: created by CFStringCreateWithCString (a +1 reference).
            unsafe { CFRelease(self.0) };
        }
    }

    /// kIOPMAssertionTypePreventUserIdleDisplaySleep: the display stays on
    /// (no dimming, no lock), which also keeps the system awake.
    pub fn create(reason: &str) -> Result<u32, i32> {
        let kind = CfString::new("PreventUserIdleDisplaySleep").ok_or(-1)?;
        let name = CfString::new(reason).ok_or(-1)?;
        let mut id = 0u32;
        // SAFETY: both CFStrings are valid for the call; `id` is a valid out pointer.
        let code =
            unsafe { IOPMAssertionCreateWithName(kind.0, ASSERTION_LEVEL_ON, name.0, &mut id) };
        if code == IO_RETURN_SUCCESS {
            log::info!("Keeping the Mac awake while recording (assertion {id})");
            Ok(id)
        } else {
            Err(code)
        }
    }

    pub fn release(id: u32) {
        // SAFETY: `id` came from a successful IOPMAssertionCreateWithName.
        let code = unsafe { IOPMAssertionRelease(id) };
        if code == IO_RETURN_SUCCESS {
            log::info!("Mac may sleep again (assertion {id} released)");
        } else {
            log::warn!("Releasing power assertion {id} failed (IOReturn {code:#x})");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The assertions this process holds now, by name, from `pmset`.
    #[cfg(target_os = "macos")]
    fn held_by_us(name: &str) -> bool {
        let out = std::process::Command::new("pmset")
            .args(["-g", "assertions"])
            .output()
            .expect("pmset runs");
        let text = String::from_utf8_lossy(&out.stdout);
        let pid = format!("pid {}(", std::process::id());
        text.lines().any(|l| {
            l.contains(&pid) && l.contains("PreventUserIdleDisplaySleep") && l.contains(name)
        })
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn assertion_lives_exactly_as_long_as_the_guard() {
        let name = reason();
        let guard = KeepAwake::acquire();
        assert!(guard.is_held());
        assert!(
            held_by_us(&name),
            "pmset should list the assertion while held"
        );
        drop(guard);
        assert!(!held_by_us(&name), "pmset should not list it after drop");
    }

    #[test]
    #[cfg(target_os = "windows")]
    fn power_request_is_held_until_dropped() {
        let guard = KeepAwake::acquire();
        assert!(guard.is_held());
        drop(guard);
    }

    #[test]
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fn no_op_off_macos() {
        assert!(!KeepAwake::acquire().is_held());
    }
}
