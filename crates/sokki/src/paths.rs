//! Where Sokki keeps things, following the XDG base directories (Linux;
//! on the Mac and Windows only the socket is used here, see `mac.rs`).
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::path::PathBuf;

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(fallback))
}

/// `~/.config/sokki/sokki.toml`
pub fn config_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("sokki/sokki.toml")
}

/// `~/.local/share/sokki`
pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("sokki")
}

/// One folder per meeting: audio, `meeting.json`, `speakers.json`.
pub fn meetings_dir() -> PathBuf {
    data_dir().join("meetings")
}

pub fn models_dir() -> PathBuf {
    data_dir().join("models")
}

pub fn voice_profiles() -> PathBuf {
    data_dir().join("voice-profiles.json")
}

/// `$XDG_RUNTIME_DIR/sokki/sokki.sock` (Linux), `<data folder>/sokki.sock`
/// (macOS, Windows).
pub fn socket() -> PathBuf {
    // The Mac and Windows: in the installed app's data folder
    // (`SOKKI_DATA_DIR` for a test app), unless `SOKKI_SOCKET` says otherwise.
    #[cfg(app_host)]
    if std::env::var_os("SOKKI_SOCKET").is_none_or(|s| s.is_empty()) {
        return crate::mac::data_dir().join("sokki.sock");
    }
    sokki_api::socket_path()
}

/// Expands a leading `~/`.
pub fn expand(path: &str) -> PathBuf {
    sokki_engine::process::expand_home(path)
}

/// This program's path. After a package update replaced the file, Linux
/// shows the running binary as "/usr/bin/sokki (deleted)"; the new one is
/// at the same path, and that is what helpers (the worker, a notification's
/// button) should start.
pub fn own_exe() -> PathBuf {
    match std::env::current_exe() {
        Ok(p) => {
            let s = p.to_string_lossy();
            match s.strip_suffix(" (deleted)") {
                Some(base) => PathBuf::from(base),
                None => p,
            }
        }
        Err(_) => PathBuf::from("sokki"),
    }
}
