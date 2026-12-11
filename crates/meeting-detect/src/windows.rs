//! Which programs hold the microphone on Windows.
//!
//! Windows records every program's microphone use in the current user's
//! consent store, the list behind the taskbar's microphone icon and
//! Settings › Privacy › Microphone:
//!
//! ```text
//! HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\
//!   ConsentStore\microphone\<package family name>          Store apps
//!   ConsentStore\microphone\NonPackaged\C:#Program Files#…#Zoom.exe   the rest
//! ```
//!
//! Each key has `LastUsedTimeStart` and `LastUsedTimeStop` (FILETIME QWORDs).
//! While a program has the microphone open, `LastUsedTimeStop` is 0. Reading
//! it opens no audio device and needs no permission.
//!
//! The parsing ([`client_for_key`], [`in_use`]) is pure and compiled
//! everywhere, so its tests run on any OS; only the registry walk is
//! Windows-only.

use crate::AudioClient;

/// The consent store's key for the microphone, under HKCU.
pub const CONSENT_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

/// Whether a program with these two timestamps has the microphone now.
pub fn in_use(start: Option<u64>, stop: Option<u64>) -> bool {
    start.is_some_and(|s| s != 0) && stop == Some(0)
}

/// The client a consent-store key stands for. `packaged` is false for the
/// keys under `NonPackaged`, whose names are the program's path with `#`
/// for `\`; it is true for Store apps, whose names are their package family
/// name (`MSTeams_8wekyb3d8bbwe`), kept without the publisher hash as the
/// client's bundle id (`MSTeams`). Paths come out with forward slashes, as
/// the app table writes them. Windows gives no process id here: `pid` is 0.
pub fn client_for_key(name: &str, packaged: bool) -> AudioClient {
    if packaged {
        let package = name.rsplit_once('_').map_or(name, |(p, _)| p);
        let mut client = AudioClient::new(0, Some(package), None);
        client.name = package
            .rsplit('.')
            .next()
            .filter(|n| !n.is_empty())
            .unwrap_or(package)
            .to_string();
        client
    } else {
        let path = name.replace(['#', '\\'], "/");
        AudioClient::new(0, None, Some(&path))
    }
}

/// Whether a consent-store path is this program's own (Sokki's dictation
/// and meeting recordings hold the microphone too).
pub fn is_own(path: &str, own_exe: &str) -> bool {
    !own_exe.is_empty() && path.replace('\\', "/").eq_ignore_ascii_case(&own_exe.replace('\\', "/"))
}

/// Every program using a microphone now. Sokki itself is left out.
#[cfg(target_os = "windows")]
pub(crate) fn audio_input_clients() -> crate::Result<Vec<AudioClient>> {
    let own = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut clients = Vec::new();
    for (name, packaged, start, stop) in registry::entries().map_err(crate::Error::Registry)? {
        if !in_use(start, stop) {
            continue;
        }
        let client = client_for_key(&name, packaged);
        if client.exe_path.as_deref().is_some_and(|p| is_own(p, &own)) {
            continue;
        }
        clients.push(client);
    }
    Ok(clients)
}

#[cfg(target_os = "windows")]
mod registry {
    use super::CONSENT_KEY;
    use windows::core::{HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_READ, REG_QWORD, REG_VALUE_TYPE,
    };

    /// (key name, packaged, LastUsedTimeStart, LastUsedTimeStop) for every
    /// program in the microphone's consent store.
    pub(super) fn entries() -> Result<Vec<(String, bool, Option<u64>, Option<u64>)>, String> {
        let root = Key::open(HKEY_CURRENT_USER, CONSENT_KEY)?;
        let mut out = Vec::new();
        for name in root.subkeys() {
            if name.eq_ignore_ascii_case("NonPackaged") {
                let Ok(nonpackaged) = Key::open(root.0, &name) else { continue };
                for program in nonpackaged.subkeys() {
                    if let Ok(key) = Key::open(nonpackaged.0, &program) {
                        out.push((program, false, key.qword("LastUsedTimeStart"), key.qword("LastUsedTimeStop")));
                    }
                }
            } else if let Ok(key) = Key::open(root.0, &name) {
                out.push((name, true, key.qword("LastUsedTimeStart"), key.qword("LastUsedTimeStop")));
            }
        }
        Ok(out)
    }

    struct Key(HKEY);

    impl Key {
        fn open(parent: HKEY, path: &str) -> Result<Self, String> {
            let mut key = HKEY::default();
            // SAFETY: valid parent key and NUL-terminated path; `key` is
            // closed in Drop.
            let status = unsafe {
                RegOpenKeyExW(parent, &HSTRING::from(path), Some(0), KEY_READ, &mut key)
            };
            if status == ERROR_SUCCESS {
                Ok(Key(key))
            } else {
                Err(format!("RegOpenKeyExW({path}) failed: {}", status.0))
            }
        }

        fn subkeys(&self) -> Vec<String> {
            let mut names = Vec::new();
            let mut buffer = [0u16; 1024];
            for index in 0.. {
                let mut len = buffer.len() as u32;
                // SAFETY: the buffer holds `len` UTF-16 units.
                let status: WIN32_ERROR = unsafe {
                    RegEnumKeyExW(
                        self.0,
                        index,
                        Some(PWSTR(buffer.as_mut_ptr())),
                        &mut len,
                        None,
                        None,
                        None,
                        None,
                    )
                };
                if status == ERROR_NO_MORE_ITEMS || status != ERROR_SUCCESS {
                    break;
                }
                names.push(String::from_utf16_lossy(&buffer[..len as usize]));
            }
            names
        }

        fn qword(&self, value: &str) -> Option<u64> {
            let mut data = [0u8; 8];
            let mut len = data.len() as u32;
            let mut kind = REG_VALUE_TYPE::default();
            let name = HSTRING::from(value);
            // SAFETY: an 8-byte buffer for a QWORD; Windows writes at most `len` bytes.
            let status = unsafe {
                RegQueryValueExW(
                    self.0,
                    PCWSTR(name.as_ptr()),
                    None,
                    Some(&mut kind),
                    Some(data.as_mut_ptr()),
                    Some(&mut len),
                )
            };
            (status == ERROR_SUCCESS && kind == REG_QWORD && len == 8)
                .then(|| u64::from_le_bytes(data))
        }
    }

    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: opened by RegOpenKeyExW, closed once.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify_all;

    #[test]
    fn only_an_open_microphone_counts() {
        assert!(in_use(Some(133_000_000_000_000_000), Some(0)));
        assert!(!in_use(Some(133_000_000_000_000_000), Some(133_000_000_100_000_000)));
        assert!(!in_use(Some(0), Some(0)), "never used");
        assert!(!in_use(None, None));
        assert!(!in_use(Some(1), None), "no stop value: not sure, so no");
    }

    #[test]
    fn desktop_programs_by_path() {
        let zoom = client_for_key(r"C:#Users#Ann#AppData#Roaming#Zoom#bin#Zoom.exe", false);
        assert_eq!(zoom.exe_path.as_deref(), Some("C:/Users/Ann/AppData/Roaming/Zoom/bin/Zoom.exe"));
        assert_eq!(zoom.name, "Zoom");
        let apps = classify_all(&[zoom], 4242);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].id, "zoom");

        let cases = [
            (r"C:#Program Files#Google#Chrome#Application#chrome.exe", "chrome"),
            (r"C:#Program Files (x86)#Microsoft#Edge#Application#msedge.exe", "edge"),
            (r"C:#Program Files#Mozilla Firefox#firefox.exe", "firefox"),
            (r"C:#Users#Ann#AppData#Local#Microsoft#Teams#current#Teams.exe", "teams"),
            (r"C:#Users#Ann#AppData#Local#slack#app-4.41.105#slack.exe", "slack"),
            (r"C:#Users#Ann#AppData#Local#Discord#app-1.0.9175#Discord.exe", "discord"),
            (r"C:#Program Files#BraveSoftware#Brave-Browser#Application#brave.exe", "brave"),
            (r"C:#Users#Ann#AppData#Local#CiscoSparkLauncher#CiscoCollabHost.exe", "webex"),
        ];
        for (key, id) in cases {
            let apps = classify_all(&[client_for_key(key, false)], 4242);
            assert_eq!(apps.first().map(|a| a.id), Some(id), "{key}");
        }
    }

    #[test]
    fn store_apps_by_package() {
        let teams = client_for_key("MSTeams_8wekyb3d8bbwe", true);
        assert_eq!(teams.bundle_id.as_deref(), Some("MSTeams"));
        let apps = classify_all(&[teams], 4242);
        assert_eq!(apps.first().map(|a| a.id), Some("teams"));

        let whatsapp = client_for_key("5319275A.WhatsAppDesktop_cv1g1gvanyjgm", true);
        assert_eq!(whatsapp.name, "WhatsAppDesktop");
        assert_eq!(classify_all(&[whatsapp], 4242).first().map(|a| a.id), Some("whatsapp"));

        let recorder = client_for_key("Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe", true);
        assert!(classify_all(&[recorder], 4242).is_empty(), "not a call app");
    }

    #[test]
    fn other_dictation_apps_and_sokki_are_not_calls() {
        let wispr = client_for_key(r"C:#Users#Ann#AppData#Local#Programs#Wispr Flow#Wispr Flow.exe", false);
        assert!(classify_all(&[wispr], 4242).is_empty());
        assert!(is_own(
            "C:/Program Files/Sokki/sokki.exe",
            r"C:\Program Files\Sokki\sokki.exe"
        ));
        assert!(!is_own("C:/Program Files/Zoom/Zoom.exe", ""));
    }
}
