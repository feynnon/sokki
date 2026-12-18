//! `~/.config/sokki/sokki.toml`: every setting, in one file the person can
//! edit. Missing keys take their defaults; the daemon re-reads the file on
//! `sokki reload` (the Omarchy menu's "Settings" opens it and reloads).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sokki_engine::llm::LlmSettings;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub meetings: Meetings,
    pub dictation: Dictation,
    pub llm: LlmSettings,
    pub updates: Updates,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// Look for a new Sokki once a day (one request to GitHub's release
    /// list) and offer it in a notification. `sokki update` installs it.
    pub check: bool,
}

impl Default for Updates {
    fn default() -> Self {
        Updates { check: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meetings {
    /// How you appear in notes.
    pub user_name: String,
    /// Where notes go. `~/` is your home folder.
    pub notes_dir: String,
    /// Ask to record when a call app starts using the microphone.
    pub detect_calls: bool,
    /// Seconds the question waits; no answer means no recording.
    pub ask_seconds: u64,
    /// Tell speakers apart.
    pub speakers: bool,
    /// Summary, decisions and tasks with the language model.
    pub summary: bool,
    /// Names and terms the summary spells right.
    pub glossary: Vec<String>,
    /// Your own prompt for summaries, replacing Sokki's. Empty: Sokki's.
    pub summary_prompt: String,
    /// End summaries with the Sokki line ("Summarized by AI. Local, free,
    /// open source. Dictation app and meeting notetaker: sokki.org"). Turning it off needs a valid
    /// `supporter_code` (at least €20 paid for Sokki).
    pub footer: bool,
    /// Supporter code, checked offline. Empty: none.
    pub supporter_code: String,
    /// Keep the audio this many days after the note is written (0: delete
    /// right away).
    pub keep_audio_days: u32,
    /// Keep screen video recordings this many days (0: keep forever).
    pub keep_video_days: u32,
    /// Record only the call app's own sound instead of everything the
    /// computer plays.
    ///
    /// OFF by default: browsers replace their audio stream mid-call (after a
    /// silence, seen in the Omarchy VM after ~12 s), and the recording then
    /// loses the call. Everything the computer plays is the reliable choice.
    pub call_app_only: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dictation {
    /// Language hint ("de", "en"); empty lets the model decide.
    pub language: String,
    /// "paste" (clipboard, then Omarchy's paste: Ctrl+V, in terminals
    /// Ctrl+Shift+V; elsewhere Shift+Insert), "type" (wtype, letter by
    /// letter) or "clipboard" (copy only).
    pub output: String,
    /// What shows while you dictate: "glow" (a light along the bottom edge
    /// of the screen), "pill" (a small pill above it) or "off".
    pub indicator: String,
    /// Escape cancels a dictation (only while one runs; the key still
    /// reaches the window).
    pub escape_cancels: bool,
    /// Keep every dictation in `~/.local/share/sokki/history.db` (history,
    /// usage, search). Only on this computer.
    pub history: bool,
}

fn german() -> bool {
    std::env::var("LANG").is_ok_and(|l| l.starts_with("de"))
}

impl Default for Meetings {
    fn default() -> Self {
        Meetings {
            user_name: if german() { "Ich" } else { "Me" }.into(),
            notes_dir: "~/Documents/Sokki".into(),
            detect_calls: true,
            ask_seconds: 60,
            speakers: true,
            summary: true,
            // Words every Omarchy user says and the speech model doesn't
            // know (the demo call came out as "Omati" without them).
            glossary: vec!["Omarchy".into(), "Hyprland".into()],
            summary_prompt: String::new(),
            footer: true,
            supporter_code: String::new(),
            keep_audio_days: 0,
            keep_video_days: 90,
            call_app_only: false,
        }
    }
}

impl Default for Dictation {
    fn default() -> Self {
        Dictation {
            language: String::new(),
            output: "paste".into(),
            indicator: "glow".into(),
            escape_cancels: true,
            history: true,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            meetings: Meetings::default(),
            dictation: Dictation::default(),
            llm: LlmSettings::default(),
            updates: Updates::default(),
        }
    }
}

const HEADER: &str = "\
# Sokki settings. Edit and save; then `sokki reload` (the Omarchy menu does
# this for you). Delete a line to get its default back.
# All options: https://github.com/feynnon/sokki/blob/main/CONFIG.md

";

impl Config {
    /// Reads the file; writes it with defaults first if it is missing.
    pub fn load(path: &Path) -> Result<Config> {
        if !path.exists() {
            let cfg = Config::default();
            cfg.save(path)?;
            return Ok(cfg);
        }
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let cfg: Config =
            toml::from_str(&text).with_context(|| format!("{} is not valid", path.display()))?;
        Ok(cfg)
    }

    /// Writes the settings. An existing file keeps its comments, its order
    /// and every line that didn't change: only the values that differ from
    /// what the file said are written, so a line someone deleted to get its
    /// default back stays deleted.
    pub fn save(&self, path: &Path) -> Result<()> {
        self.write(path, None)
    }

    /// [`save`](Self::save) for a window that read the settings earlier:
    /// writes only what changed since `base`, so an edit made to the file
    /// meanwhile (by hand, or `sokki config`) stays.
    pub fn save_changes(&self, path: &Path, base: &Config) -> Result<()> {
        self.write(path, Some(base))
    }

    fn write(&self, path: &Path, base: Option<&Config>) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let body = toml::to_string_pretty(self)?;
        let text = match std::fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                format!("{HEADER}config_version = {FORMAT}\n\n{body}")
            }
            // Unreadable is not missing: never write defaults over it.
            Err(e) => {
                return Err(e).with_context(|| format!("reading {}; not saved", path.display()))
            }
            // A file broken by hand meanwhile is never replaced: the edits
            // in it would be lost.
            Ok(file) => edited(&file, base, &body)
                .with_context(|| format!("{} is not valid; not saved", path.display()))?,
        };
        write_whole(path, &text)
    }

    /// The settings processing needs.
    pub fn engine(&self) -> sokki_engine::Settings {
        let m = &self.meetings;
        sokki_engine::Settings {
            user_name: m.user_name.clone(),
            summary: m.summary,
            glossary: m.glossary.clone(),
            footer: m.footer,
            supporter_code: m.supporter_code.clone(),
            notes_dir: crate::paths::expand(&m.notes_dir),
            llm: self.llm.clone(),
            summary_prompt: m.summary_prompt.clone(),
            language: Some(if german() {
                meeting_core::lang::Language::German
            } else {
                meeting_core::lang::Language::English
            }),
            // Linux: no settings for it yet.
            ..Default::default()
        }
    }
}

/// The file's format, written as `config_version`. Files without it are
/// from before Dec 2026: they hold every default of their time, so
/// `output = "type"` there is the old default, not a choice; dictation
/// pastes now, as Superwhisper on Omarchy does (one step instead of letter
/// by letter).
const FORMAT: i64 = 1;

/// Moves an older file to [`FORMAT`], once: the service calls it when it
/// starts (after every update), so reading the settings never writes them.
/// A read-only file stays as it is.
pub fn upgrade_file(path: &Path) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let Some(up) = upgraded(&text) else {
        return;
    };
    let typed = toml::from_str::<Config>(&text).is_ok_and(|c| c.dictation.output == "type");
    match write_whole(path, &up) {
        Ok(()) if typed => log::info!(
            "{}: output \"type\" (the old default) is \"paste\" now; \
             set it back to \"type\" to type letter by letter",
            path.display()
        ),
        Ok(()) => {}
        Err(e) => log::warn!("{}: not upgraded: {e:#}", path.display()),
    }
}

/// An older file moved to [`FORMAT`]: `output = "type"` becomes "paste" and
/// `config_version` is added, so this runs once and a "type" chosen later
/// stays. Comments and order kept; None when the file needs nothing.
fn upgraded(text: &str) -> Option<String> {
    let mut doc = text.parse::<toml_edit::DocumentMut>().ok()?;
    if doc.contains_key("config_version") {
        return None;
    }
    if let Some(d) = doc
        .get_mut("dictation")
        .and_then(toml_edit::Item::as_table_like_mut)
    {
        if let Some(toml_edit::Item::Value(v)) = d.get_mut("output") {
            if v.as_str() == Some("type") {
                set_keeping_decor(v, "paste".into());
            }
        }
    }
    doc.insert("config_version", toml_edit::value(FORMAT));
    Some(doc.to_string())
}

/// Replaces the file in one step (a new file renamed over it), so whoever
/// reads it meanwhile sees the old or the new settings, never half. A
/// symlinked file (dotfiles) stays a symlink: its target is replaced.
fn write_whole(path: &Path, text: &str) -> Result<()> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    // Its own name for each writer: two at once never share a file.
    let mut tmp = target.clone().into_os_string();
    tmp.push(format!(
        ".{}.{}.new",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, text).with_context(|| format!("writing {}", tmp.display()))?;
    if let Ok(meta) = std::fs::metadata(&target) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    std::fs::rename(&tmp, &target).with_context(|| format!("writing {}", target.display()))
}

/// `file` with the values of `body` (all settings, as Sokki writes them)
/// that differ from `base` (default: what `file` says); None when `file`
/// isn't valid.
fn edited(file: &str, base: Option<&Config>, body: &str) -> Option<String> {
    let before = match base {
        Some(b) => toml::to_string_pretty(b).ok()?,
        None => toml::to_string_pretty(&toml::from_str::<Config>(file).ok()?).ok()?,
    };
    let before: toml_edit::DocumentMut = before.parse().ok()?;
    let after: toml_edit::DocumentMut = body.parse().ok()?;
    let mut doc: toml_edit::DocumentMut = file.parse().ok()?;
    merge(doc.as_table_mut(), before.as_table(), after.as_table());
    Some(doc.to_string())
}

fn merge(file: &mut dyn toml_edit::TableLike, before: &toml_edit::Table, after: &toml_edit::Table) {
    use toml_edit::Item;
    for (key, item) in after.iter() {
        let was = before.get(key);
        if was.map(Item::to_string) == Some(item.to_string()) {
            continue;
        }
        if let (Item::Table(after), Some(Item::Table(before))) = (item, was) {
            if file.get(key).and_then(Item::as_table_like).is_none() {
                file.insert(key, Item::Table(toml_edit::Table::new()));
            }
            if let Some(file) = file.get_mut(key).and_then(Item::as_table_like_mut) {
                merge(file, before, after);
            }
            continue;
        }
        match (file.get_mut(key), item) {
            (Some(Item::Value(old)), Item::Value(new)) => set_keeping_decor(old, new.clone()),
            _ => {
                file.insert(key, item.clone());
            }
        }
    }
}

/// Replaces a value, keeping the spaces and comment around it.
fn set_keeping_decor(v: &mut toml_edit::Value, new: toml_edit::Value) {
    let decor = v.decor().clone();
    *v = new;
    *v.decor_mut() = decor;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_partial_files() {
        let dir = std::env::temp_dir().join(format!("sokki-cfg-{}", std::process::id()));
        let path = dir.join("sokki.toml");
        let cfg = Config::load(&path).unwrap();
        assert!(path.exists());
        assert_eq!(Config::load(&path).unwrap(), cfg);
        std::fs::write(&path, "[meetings]\nuser_name = \"Robin\"\n").unwrap();
        let cfg = Config::load(&path).unwrap();
        assert_eq!(cfg.meetings.user_name, "Robin");
        assert!(cfg.meetings.detect_calls);
        assert_eq!(cfg.llm.model, "qwen3.5:9b");
        assert!(cfg.updates.check);
        // A file from before the correction step was removed still loads.
        std::fs::write(&path, "[meetings]\ncorrection = true\nsummary = false\n").unwrap();
        let cfg = Config::load(&path).unwrap();
        assert!(!cfg.meetings.summary);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_old_files_typing_default_becomes_paste() {
        let dir = std::env::temp_dir().join(format!("sokki-cfg-up-{}", std::process::id()));
        let path = dir.join("sokki.toml");
        std::fs::create_dir_all(&dir).unwrap();
        // As Sokki wrote it before `indicator`: every default, output "type".
        std::fs::write(&path, "[dictation]\nlanguage = \"\"\noutput = \"type\"\n").unwrap();
        // Reading never writes; the service's start upgrades.
        assert_eq!(Config::load(&path).unwrap().dictation.output, "type");
        upgrade_file(&path);
        let cfg = Config::load(&path).unwrap();
        assert_eq!(cfg.dictation.output, "paste");
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("config_version = 1"));
        // A choice made since then stays.
        std::fs::write(
            &path,
            "config_version = 1\n[dictation]\noutput = \"type\"\n",
        )
        .unwrap();
        upgrade_file(&path);
        assert_eq!(Config::load(&path).unwrap().dictation.output, "type");
        // Also when the settings window writes nothing but that one line
        // into a file that had no [dictation] at all.
        std::fs::write(&path, "[meetings]\nsummary = false\n").unwrap();
        upgrade_file(&path);
        let base = Config::load(&path).unwrap();
        let mut typed = base.clone();
        typed.dictation.output = "type".into();
        typed.save_changes(&path, &base).unwrap();
        upgrade_file(&path);
        assert_eq!(Config::load(&path).unwrap().dictation.output, "type");
        // A new file is written as the current format.
        std::fs::remove_file(&path).unwrap();
        Config::load(&path).unwrap();
        assert!(upgraded(&std::fs::read_to_string(&path).unwrap()).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_upgrade_changes_one_line_and_keeps_the_rest() {
        let file = "# my settings\n[dictation]\n# German mostly\nlanguage = \"de\"\noutput = \"type\"  # was the default\n\n[meetings]\nuser_name = \"Alex\"\n";
        let up = upgraded(file).unwrap();
        assert_eq!(
            up,
            "config_version = 1\n# my settings\n[dictation]\n# German mostly\nlanguage = \"de\"\noutput = \"paste\"  # was the default\n\n[meetings]\nuser_name = \"Alex\"\n"
        );
        // Once upgraded, a "type" chosen later stays.
        assert!(upgraded(&up.replace("\"paste\"", "\"type\"")).is_none());
    }

    #[test]
    fn saving_keeps_comments_order_and_deleted_lines() {
        let dir = std::env::temp_dir().join(format!("sokki-cfg-save-{}", std::process::id()));
        let path = dir.join("sokki.toml");
        std::fs::create_dir_all(&dir).unwrap();
        let file = "# mine\n[updates]\ncheck = true # daily\n\n[dictation]\n# quiet\nindicator = \"pill\"\nhistory = true\n";
        std::fs::write(&path, file).unwrap();
        let mut cfg = Config::load(&path).unwrap();
        cfg.dictation.indicator = "off".into();
        cfg.updates.check = false;
        cfg.meetings.user_name = "Alex".into();
        cfg.save(&path).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            saved,
            "# mine\n[updates]\ncheck = false # daily\n\n[dictation]\n# quiet\nindicator = \"off\"\nhistory = true\n\n[meetings]\nuser_name = \"Alex\"\n"
        );
        assert_eq!(Config::load(&path).unwrap(), cfg);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_window_saving_late_keeps_edits_made_meanwhile() {
        let dir = std::env::temp_dir().join(format!("sokki-cfg-late-{}", std::process::id()));
        let path = dir.join("sokki.toml");
        let base = Config::load(&path).unwrap();
        // Someone sets the language by hand while the window is open...
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, text.replace("language = \"\"", "language = \"de\"")).unwrap();
        // ...and the window then turns Escape off.
        let mut shown = base.clone();
        shown.dictation.escape_cancels = false;
        shown.save_changes(&path, &base).unwrap();
        let now = Config::load(&path).unwrap();
        assert_eq!(now.dictation.language, "de");
        assert!(!now.dictation.escape_cancels);
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left, ["sokki.toml"], "temporary files left");
        // A symlinked file (dotfiles) stays a symlink.
        let link = dir.join("link.toml");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        now.save(&link).unwrap();
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        // A file broken by hand meanwhile stays as it is.
        std::fs::write(&path, "[dictation\nlanguage = \"de\"\n").unwrap();
        assert!(shown.save_changes(&path, &base).is_err());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[dictation\nlanguage = \"de\"\n"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
