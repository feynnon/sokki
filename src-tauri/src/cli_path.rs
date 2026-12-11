//! Windows: puts the `sokki` command on the person's `PATH`, as installers
//! do, so a terminal, Git Bash and new Claude Code sessions find it. The
//! folder is the app's own `resources\bin`, so an update keeps it current.
//! Only `HKCU\Environment\Path` changes: one entry added once, the rest of
//! the value left as it was (and its type, REG_EXPAND_SZ or REG_SZ).
//! Programs started afterwards see it (`WM_SETTINGCHANGE "Environment"`).

use std::path::Path;
use tauri::AppHandle;
use winreg::enums::{RegType, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::{RegKey, RegValue};

/// Adds the folder of the app's `sokki.exe`, unless it's there already.
pub fn ensure(app: &AppHandle) {
    let Some(bin) = crate::commands::workflows::sokki_bin(app) else {
        return;
    };
    let Some(dir) = bin.parent() else { return };
    match add(dir) {
        Ok(true) => log::info!("sokki command: {} added to PATH", dir.display()),
        Ok(false) => {}
        Err(e) => log::warn!("sokki command: PATH not changed: {e}"),
    }
}

/// `path` with `dir` added, or `None` when one entry already is `dir`
/// (case and a trailing `\` don't matter).
pub fn with_dir(path: &str, dir: &str) -> Option<String> {
    let norm = |s: &str| s.trim().trim_end_matches('\\').to_lowercase();
    if path.split(';').any(|p| norm(p) == norm(dir)) {
        return None;
    }
    let path = path.trim_end_matches(';');
    Some(if path.is_empty() {
        dir.to_string()
    } else {
        format!("{path};{dir}")
    })
}

fn add(dir: &Path) -> std::io::Result<bool> {
    let env = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE)?;
    let (old, vtype) = match env.get_raw_value("Path") {
        Ok(v) => (from_wide(&v.bytes), v.vtype),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            (String::new(), RegType::REG_EXPAND_SZ)
        }
        Err(e) => return Err(e),
    };
    let Some(new) = with_dir(&old, &dir.to_string_lossy()) else {
        return Ok(false);
    };
    env.set_raw_value(
        "Path",
        &RegValue {
            bytes: to_wide(&new),
            vtype,
        },
    )?;
    announce();
    Ok(true)
}

/// REG_SZ / REG_EXPAND_SZ bytes: UTF-16LE, ending in a NUL.
fn from_wide(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

fn to_wide(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// Tells running programs (Explorer, which starts the next terminal) that
/// the environment changed.
fn announce() {
    use windows::core::w;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
    };
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("Environment").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            2000,
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::with_dir;

    #[test]
    fn adds_once_and_keeps_the_rest() {
        let dir = r"C:\Users\x\AppData\Local\Sokki\resources\bin";
        assert_eq!(
            with_dir(r"%USERPROFILE%\.local\bin;C:\Tools", dir).unwrap(),
            format!(r"%USERPROFILE%\.local\bin;C:\Tools;{dir}")
        );
        assert_eq!(with_dir("", dir).unwrap(), dir);
        assert_eq!(with_dir("C:\\A;", dir).unwrap(), format!("C:\\A;{dir}"));
        assert!(with_dir(&format!("C:\\A;{}\\", dir.to_uppercase()), dir).is_none());
    }
}
