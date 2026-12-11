//! The notes space ("Notizen ⇧⌘N"): a normal folder of Markdown files, also
//! an Obsidian vault, opened in Sokki's window (design "Notizraum A", Robin
//! 2026-12-02; `docs/research/replace-obsidian-2026-12.md`).
//!
//! The files are the only truth (`sokki_vault`). This module holds the
//! in-memory index and the watcher for the open folder, and tells the window
//! about edits made outside Sokki with the event `notes-space-changed`.
//!
//! Commands are `async`, so reading a large folder never runs on the main
//! thread.

use log::{info, warn};
use serde::Serialize;
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use sokki_vault::{Changes, Entry, Hit, Index, Watcher};

/// The event the window listens to; its payload is [`Changes`].
pub const CHANGED_EVENT: &str = "notes-space-changed";

/// How often the watcher looks at the folder.
const POLL: Duration = Duration::from_millis(700);

struct Space {
    root: PathBuf,
    index: Index,
    _watcher: Option<Watcher>,
}

static SPACE: Mutex<Option<Space>> = Mutex::new(None);

fn lock() -> std::sync::MutexGuard<'static, Option<Space>> {
    SPACE.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the window needs to show the space.
#[derive(Serialize, Type, Clone, Debug)]
pub struct NotesSpace {
    /// The folder, absolute.
    pub root: String,
    /// Its name, for the tree's header.
    pub name: String,
    pub entries: Vec<Entry>,
}

fn home() -> PathBuf {
    crate::utils::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

/// The Obsidian vault opened last, from Obsidian's own list of vaults
/// (`obsidian.json`: `vaults.<id>.path`, `ts`, `open`). `None` without
/// Obsidian.
fn obsidian_vault() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let file = home().join("Library/Application Support/obsidian/obsidian.json");
    // Obsidian keeps it in %APPDATA%\obsidian on Windows.
    #[cfg(windows)]
    let file = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join("AppData").join("Roaming"))
        .join("obsidian")
        .join("obsidian.json");
    #[cfg(not(any(target_os = "macos", windows)))]
    let file = home().join(".config/obsidian/obsidian.json");
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    json.get("vaults")?
        .as_object()?
        .values()
        .filter_map(|v| {
            let path = PathBuf::from(v.get("path")?.as_str()?);
            let open = v.get("open").and_then(|o| o.as_bool()).unwrap_or(false);
            let ts = v.get("ts").and_then(|t| t.as_f64()).unwrap_or(0.0);
            path.is_dir().then_some((open, ts, path))
        })
        .max_by(|a, b| {
            (a.0, a.1)
                .partial_cmp(&(b.0, b.1))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(_, _, p)| p)
}

/// The folder when none is set: the Obsidian vault opened last (the person
/// who has one wants it, "in Sokki in Obsidian reinschlüpfen"), else
/// ~/Documents/Notizen. Test mode never looks outside its own data folder.
pub fn default_root(app: &AppHandle) -> PathBuf {
    if crate::test_mic::active() {
        return crate::portable::app_data_dir(app)
            .unwrap_or_else(|_| std::env::temp_dir())
            .join("Notizen");
    }
    obsidian_vault().unwrap_or_else(|| home().join("Documents").join("Notizen"))
}

/// The set folder, or the default, which is then kept in the settings so
/// the space never moves on its own.
fn configured_root(app: &AppHandle) -> PathBuf {
    let mut s = crate::settings::get_settings(app);
    if let Some(dir) = s
        .notes_space_dir
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        return expand(dir);
    }
    let root = default_root(app);
    info!("Notes space: using {}", root.display());
    s.notes_space_dir = Some(root.to_string_lossy().into_owned());
    crate::settings::write_settings(app, s);
    root
}

fn expand(dir: &str) -> PathBuf {
    match dir.strip_prefix("~/").or_else(|| dir.strip_prefix("~\\")) {
        Some(rest) => home().join(rest),
        None if dir == "~" => home(),
        None => PathBuf::from(dir),
    }
}

/// Opens `root`: builds the index and starts the watcher, unless it is
/// open already.
fn open_root(app: &AppHandle, root: &Path) -> Result<(), String> {
    {
        let g = lock();
        if g.as_ref().is_some_and(|s| s.root == root) {
            return Ok(());
        }
    }
    std::fs::create_dir_all(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let t = std::time::Instant::now();
    let index = Index::build(root);
    info!(
        "Notes space: {} notes indexed in {} ms",
        index.len(),
        t.elapsed().as_millis()
    );
    let handle = app.clone();
    let watched = root.to_path_buf();
    let watcher = Watcher::start(root.to_path_buf(), POLL, move |changes: Changes| {
        {
            let mut g = lock();
            match g.as_mut() {
                Some(s) if s.root == watched => s.index.apply(&changes),
                _ => return,
            }
        }
        let _ = handle.emit(CHANGED_EVENT, changes);
    })
    .map_err(|e| warn!("Notes space: no watcher: {e}"))
    .ok();
    *lock() = Some(Space {
        root: root.to_path_buf(),
        index,
        _watcher: watcher,
    });
    Ok(())
}

fn with_space<T>(f: impl FnOnce(&mut Space) -> anyhow::Result<T>) -> Result<T, String> {
    let mut g = lock();
    let s = g.as_mut().ok_or("The notes space is not open")?;
    f(s).map_err(|e| format!("{e:#}"))
}

fn info_of(root: &Path) -> Result<NotesSpace, String> {
    Ok(NotesSpace {
        root: root.to_string_lossy().into_owned(),
        name: root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.to_string_lossy().into_owned()),
        entries: sokki_vault::list(root).map_err(|e| format!("{e:#}"))?,
    })
}

/// Standalone notes from before the notes space ("+ Notiz", sidebar
/// "Nur Notizen") move into it: each with text becomes `<title>.md` in the
/// folder's root, once. The record and its `notes.md` stay where they were.
#[cfg(meetings)]
fn import_old_notes(app: &AppHandle, root: &Path) {
    use crate::meeting::store::MeetingStore;
    use std::sync::Arc;
    let Some(store) = app.try_state::<Arc<MeetingStore>>() else {
        return;
    };
    let mut s = crate::settings::get_settings(app);
    let mut done = 0;
    for r in store.list().into_iter().filter(|r| r.note_only) {
        if s.notes_space_imported.contains(&r.id) {
            continue;
        }
        let text = crate::meeting::own_notes::text(&store, &r.id);
        if !text.trim().is_empty() {
            let title = r
                .title
                .clone()
                .or_else(|| {
                    text.lines()
                        .find(|l| !l.trim().is_empty())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| "Notiz".into());
            let title: String = title
                .trim()
                .trim_start_matches('#')
                .trim()
                .chars()
                .take(80)
                .collect();
            let made = sokki_vault::create_note(root, "", &title)
                .and_then(|p| sokki_vault::write(root, &p, &format!("{text}\n")).map(|_| p));
            match made {
                Ok(p) => info!("Notes space: note {} copied to {p}", r.id),
                Err(e) => {
                    warn!("Notes space: could not copy note {}: {e:#}", r.id);
                    continue;
                }
            }
        }
        s.notes_space_imported.push(r.id.clone());
        done += 1;
    }
    if done > 0 {
        crate::settings::write_settings(app, s);
    }
}

#[cfg(not(meetings))]
fn import_old_notes(_app: &AppHandle, _root: &Path) {}

/// Opens the space at its folder and lists it.
#[tauri::command]
#[specta::specta]
pub async fn notes_space_open(app: AppHandle) -> Result<NotesSpace, String> {
    let root = configured_root(&app);
    // Before the index is built, so the copies are in it.
    import_old_notes(&app, &root);
    open_root(&app, &root)?;
    info_of(&root)
}

/// Points the space at another folder ("Ordner wählen …").
#[tauri::command]
#[specta::specta]
pub async fn notes_space_set_root(app: AppHandle, path: String) -> Result<NotesSpace, String> {
    let root = expand(path.trim());
    if !root.is_absolute() {
        return Err("The folder must be an absolute path".into());
    }
    let mut s = crate::settings::get_settings(&app);
    s.notes_space_dir = Some(root.to_string_lossy().into_owned());
    crate::settings::write_settings(&app, s);
    import_old_notes(&app, &root);
    open_root(&app, &root)?;
    info_of(&root)
}

/// The folder's tree, folders first.
#[tauri::command]
#[specta::specta]
pub async fn notes_space_list() -> Result<Vec<Entry>, String> {
    let root = with_space(|s| Ok(s.root.clone()))?;
    sokki_vault::list(&root).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
#[specta::specta]
pub async fn notes_space_read(path: String) -> Result<String, String> {
    with_space(|s| sokki_vault::read(&s.root, &path))
}

/// Saves a note as it is typed.
#[tauri::command]
#[specta::specta]
pub async fn notes_space_write(path: String, text: String) -> Result<(), String> {
    with_space(|s| {
        sokki_vault::write(&s.root, &path, &text)?;
        s.index.put(&path, &text);
        Ok(())
    })
}

#[tauri::command]
#[specta::specta]
pub async fn notes_space_create_note(folder: String, name: String) -> Result<String, String> {
    with_space(|s| {
        let p = sokki_vault::create_note(&s.root, &folder, &name)?;
        s.index.put(&p, "");
        Ok(p)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn notes_space_create_folder(parent: String, name: String) -> Result<String, String> {
    with_space(|s| sokki_vault::create_folder(&s.root, &parent, &name))
}

/// Renames a note or folder; returns its new path.
#[tauri::command]
#[specta::specta]
pub async fn notes_space_rename(path: String, name: String) -> Result<String, String> {
    with_space(|s| {
        let to = sokki_vault::rename(&s.root, &path, &name)?;
        s.index = Index::build(&s.root);
        Ok(to)
    })
}

/// Moves a note or folder into `folder` (`""`: the top); returns its new
/// path.
#[tauri::command]
#[specta::specta]
pub async fn notes_space_move(path: String, folder: String) -> Result<String, String> {
    with_space(|s| {
        let to = sokki_vault::move_entry(&s.root, &path, &folder)?;
        s.index = Index::build(&s.root);
        Ok(to)
    })
}

/// Moves a note or folder to the folder's `.trash`.
#[tauri::command]
#[specta::specta]
pub async fn notes_space_delete(path: String) -> Result<(), String> {
    with_space(|s| {
        sokki_vault::delete(&s.root, &path)?;
        s.index = Index::build(&s.root);
        Ok(())
    })
}

/// ⌘K in the space: notes by name, then lines with the words.
#[tauri::command]
#[specta::specta]
pub async fn notes_space_search(query: String, limit: Option<u32>) -> Result<Vec<Hit>, String> {
    with_space(|s| Ok(s.index.search(&query, limit.unwrap_or(30) as usize)))
}

/// Where `[[target]]` in the note `from` leads; `None` when no note has
/// that name.
#[tauri::command]
#[specta::specta]
pub async fn notes_space_resolve_link(
    target: String,
    from: String,
) -> Result<Option<String>, String> {
    with_space(|s| Ok(s.index.resolve_link(&target, &from)))
}

/// Shows a note or folder in Finder.
#[tauri::command]
#[specta::specta]
pub async fn notes_space_reveal(app: AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let p = with_space(|s| sokki_vault::resolve(&s.root, &path))?;
    app.opener()
        .reveal_item_in_dir(&p)
        .map_err(|e| format!("{e}"))
}
