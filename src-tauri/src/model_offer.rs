//! A better speech model for Macs that had the old default.
//!
//! Robin (2026-12-10): new installs on a strong machine start with Cohere
//! Transcribe 2; whoever installed before keeps their model and gets a
//! message in the "Message from Sokki" window instead, with one button that
//! downloads it (through sokki.org, so it is counted) and switches to it.
//! Measurements: docs/research/transcription-quality-2026-12.md.

use tauri::AppHandle;

use crate::voice_data::{self, Localized, MessageAction};

/// The model offered, as the catalog names it.
pub const OFFERED: &str = "cohere-transcribe-2.0";
/// Stays the same for this offer, so it is made once and answered once.
const OFFER_ID: i64 = -20_261_210;
/// Installs from before this (2026-12-11 00:00 CET) chose their model when
/// Parakeet Ultra was the default; later ones were offered Cohere 2 in setup.
const OLD_INSTALL_BEFORE: i64 = 1_796_943_600;
/// The old default.
const OLD_DEFAULT: &str = "parakeet-ultra";
/// Waits this long after start, so the message never meets the first window.
const DELAY: std::time::Duration = std::time::Duration::from_secs(90);

/// Whether this machine runs Cohere 2 well: the Mac half of the "strong"
/// class (`machineClass` in src/lib/models/machine.ts): Apple Silicon with
/// at least 15 GB (a 16 GB Mac), and transcription not set to the
/// processor. Other systems get the offer once the class is read here too.
fn strong_machine(cpu_only: bool) -> bool {
    if cpu_only || !(cfg!(target_os = "macos") && cfg!(target_arch = "aarch64")) {
        return false;
    }
    let mem = std::process::Command::new("sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<u64>()
                .ok()
        });
    mem.is_some_and(|b| b >= 15 * 1024 * 1024 * 1024)
}

/// Who gets the offer: an install from before the switch, still on the old
/// default, on a strong machine.
fn due(first_start: i64, selected_model: &str, strong: bool) -> bool {
    strong
        && first_start > 0
        && first_start < OLD_INSTALL_BEFORE
        && selected_model.contains(OLD_DEFAULT)
}

fn message() -> (Localized, Localized, MessageAction) {
    let s = |de: &str, en: &str| Localized {
        de: Some(de.to_string()),
        en: en.to_string(),
    };
    (
        s(
            "Neues Spracherkennungsmodell: Cohere Transcribe 2",
            "New speech model: Cohere Transcribe 2",
        ),
        s(
            "In unseren Tests macht es bis zu halb so viele Fehler, vor allem in lauter Umgebung. \
             Dafür ist es größer (2,3 GB statt 0,7 GB) und braucht pro Diktat einen Moment länger, \
             bleibt aber viel schneller als Echtzeit.\n\n\
             Sokki lädt es einmal herunter und nutzt es dann für Diktate und Meetings. \
             Zurück zu Parakeet geht es jederzeit unter Einstellungen › Modelle.",
            "In our tests it makes up to half as many mistakes, most of all where it's loud. \
             It is bigger (2.3 GB instead of 0.7 GB) and takes a moment longer per dictation, \
             but stays far faster than real time.\n\n\
             Sokki downloads it once and then uses it for dictations and meetings. \
             You can go back to Parakeet any time in Settings › Models.",
        ),
        MessageAction {
            label: s("Laden und nutzen", "Download and use"),
            url: None,
            update: false,
            model: Some(OFFERED.to_string()),
        },
    )
}

/// Puts up the offer once, a little after start, when it is due.
/// `SOKKI_TEST_MODEL_OFFER=1` puts it up in Sokki Test whatever the machine.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let forced = std::env::var_os("SOKKI_TEST_MODEL_OFFER").is_some_and(|v| !v.is_empty());
        std::thread::sleep(if forced {
            std::time::Duration::from_secs(5)
        } else {
            DELAY
        });
        let settings = crate::settings::get_settings(&app);
        let cpu_only =
            settings.transcribe_accelerator == crate::settings::TranscribeAcceleratorSetting::Cpu;
        let strong = strong_machine(cpu_only);
        if !forced
            && !due(
                crate::usage::first_start(&app),
                &settings.selected_model,
                strong,
            )
        {
            return;
        }
        let (title, text, action) = message();
        match voice_data::offer_message(&app, OFFER_ID, title, text, action) {
            Ok(true) => log::info!("Model offer: {} offered in the message window", OFFERED),
            Ok(false) => {}
            Err(e) => log::warn!("Model offer: couldn't put it up: {}", e),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const ULTRA: &str = "handy-computer/parakeet-ultra-gguf/parakeet-ultra-Q8_0.gguf";

    #[test]
    fn only_old_installs_on_the_old_default_on_a_strong_machine() {
        let old = OLD_INSTALL_BEFORE - 86_400;
        assert!(due(old, ULTRA, true));
        assert!(!due(old, ULTRA, false), "weak machine");
        assert!(
            !due(OLD_INSTALL_BEFORE + 60, ULTRA, true),
            "new install chose in setup"
        );
        assert!(!due(0, ULTRA, true), "first start unknown");
        assert!(
            !due(
                old,
                "handy-computer/cohere-transcribe-2.0-gguf/cohere-transcribe-2.0-Q8_0.gguf",
                true
            ),
            "already on Cohere"
        );
        assert!(
            !due(old, "whisper-large-v3-turbo", true),
            "picked another model"
        );
    }

    #[test]
    fn the_offer_names_a_catalog_model() {
        let (_, text, action) = message();
        assert_eq!(action.model.as_deref(), Some(OFFERED));
        assert!(text.de.is_some());
        // Descriptor ids are "{repo}/{file}": handy-computer/cohere-transcribe-2.0-gguf/…
        let repo = format!("handy-computer/{OFFERED}-gguf/");
        assert!(crate::catalog::CATALOG
            .iter()
            .any(|d| d.id.starts_with(&repo)));
    }
}
