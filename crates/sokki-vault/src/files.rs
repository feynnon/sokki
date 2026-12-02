//! Reading and changing the folder: list, read, write, create, rename, move
//! and delete. Every path is checked to stay inside the root.

use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::NOTE_EXT;

/// Where deleted notes and folders go, inside the root, like Obsidian's
/// "Move to Obsidian trash" (`.trash`): hidden, and nothing is lost.
pub const TRASH_DIR: &str = ".trash";

/// A folder or a note in the tree.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Entry {
    /// Relative to the root, `/` between parts.
    pub path: String,
    pub dir: bool,
    /// Last change, ms since 1970 (0 when unknown).
    pub modified_ms: f64,
}

/// `rel` as a path inside `root`. Refuses absolute paths, `..` and hidden
/// parts, so nothing outside the folder (or in `.obsidian`) is touched.
pub fn resolve(root: &Path, rel: &str) -> Result<PathBuf> {
    let rel = rel.trim_matches('/');
    let mut out = root.to_path_buf();
    for c in Path::new(rel).components() {
        match c {
            Component::Normal(part) => {
                let s = part.to_string_lossy();
                if s.starts_with('.') {
                    bail!("hidden path: {rel}");
                }
                out.push(part);
            }
            Component::CurDir => {}
            _ => bail!("path leaves the notes folder: {rel}"),
        }
    }
    Ok(out)
}

fn rel_of(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn modified_ms(meta: &std::fs::Metadata) -> f64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

pub(crate) fn is_note(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(NOTE_EXT))
}

fn hidden(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

/// Every folder and note under `root`, folders first, then by name
/// (case-insensitive), depth first. Other files are left out.
pub fn list(root: &Path) -> Result<Vec<Entry>> {
    let mut out = Vec::new();
    walk(root, root, &mut out)?;
    Ok(out)
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<Entry>) -> Result<()> {
    let rd = std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))?;
    let mut items: Vec<(bool, String, PathBuf, std::fs::Metadata)> = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name();
        if hidden(&name) {
            continue;
        }
        let path = e.path();
        // Follows symlinks: a linked folder shows like a folder.
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.is_dir() || is_note(&path) {
            items.push((
                meta.is_dir(),
                name.to_string_lossy().to_lowercase(),
                path,
                meta,
            ));
        }
    }
    items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for (is_dir, _, path, meta) in items {
        out.push(Entry {
            path: rel_of(root, &path),
            dir: is_dir,
            modified_ms: modified_ms(&meta),
        });
        if is_dir {
            walk(root, &path, out)?;
        }
    }
    Ok(())
}

/// A note's text.
pub fn read(root: &Path, rel: &str) -> Result<String> {
    let p = resolve(root, rel)?;
    std::fs::read_to_string(&p).with_context(|| format!("reading {}", p.display()))
}

/// Saves a note: written to a hidden file next to it, then renamed over it,
/// so another app never reads half a note.
pub fn write(root: &Path, rel: &str, text: &str) -> Result<()> {
    let p = resolve(root, rel)?;
    if !is_note(&p) {
        bail!("not a note: {rel}");
    }
    let dir = p.parent().context("no folder")?;
    std::fs::create_dir_all(dir)?;
    let name = p.file_name().context("no name")?.to_string_lossy();
    let tmp = dir.join(format!(".{name}.sokki-tmp"));
    std::fs::write(&tmp, text).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, &p).with_context(|| format!("saving {}", p.display()))?;
    Ok(())
}

/// A name that is free in `dir`: `base.ext`, else `base 2.ext`, `base 3.ext` …
fn free_name(dir: &Path, base: &str, ext: Option<&str>) -> PathBuf {
    let make = |n: u32| {
        let stem = if n == 1 {
            base.to_string()
        } else {
            format!("{base} {n}")
        };
        match ext {
            Some(e) => dir.join(format!("{stem}.{e}")),
            None => dir.join(stem),
        }
    };
    let mut n = 1;
    while make(n).exists() {
        n += 1;
    }
    make(n)
}

/// A name the file system takes: no `/`, no `:` (Finder shows it as `/`),
/// no leading dot, not empty.
fn clean_name(name: &str) -> Result<String> {
    let n: String = name
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '/' | ':' | '\\') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let n = n.trim_start_matches('.').trim().to_string();
    if n.is_empty() {
        bail!("empty name");
    }
    Ok(n)
}

/// A new empty note in `folder` (`""` is the root), named `name` or the next
/// free variant of it. Returns its path.
pub fn create_note(root: &Path, folder: &str, name: &str) -> Result<String> {
    let dir = resolve(root, folder)?;
    std::fs::create_dir_all(&dir)?;
    let base = clean_name(name.strip_suffix(".md").unwrap_or(name))?;
    let p = free_name(&dir, &base, Some(NOTE_EXT));
    std::fs::write(&p, "").with_context(|| format!("creating {}", p.display()))?;
    Ok(rel_of(root, &p))
}

/// A new folder in `parent`, named `name` or the next free variant.
pub fn create_folder(root: &Path, parent: &str, name: &str) -> Result<String> {
    let dir = resolve(root, parent)?;
    let p = free_name(&dir, &clean_name(name)?, None);
    std::fs::create_dir_all(&p).with_context(|| format!("creating {}", p.display()))?;
    Ok(rel_of(root, &p))
}

/// Renames a note or folder in place. A note keeps its `.md`. Refuses a
/// name that is taken. Returns the new path.
pub fn rename(root: &Path, rel: &str, new_name: &str) -> Result<String> {
    let from = resolve(root, rel)?;
    if !from.exists() {
        bail!("not found: {rel}");
    }
    let mut name = clean_name(new_name)?;
    if from.is_file() && !is_note(Path::new(&name)) {
        name.push_str(".md");
    }
    let to = from.parent().context("no folder")?.join(&name);
    if to == from {
        return Ok(rel.to_string());
    }
    // A change of case only ("planung" → "Planung") on a case-insensitive
    // disk is the same file: allowed.
    let same_file = to
        .to_string_lossy()
        .eq_ignore_ascii_case(&from.to_string_lossy());
    if to.exists() && !same_file {
        bail!("taken: {name}");
    }
    std::fs::rename(&from, &to)?;
    Ok(rel_of(root, &to))
}

/// Moves a note or folder into `folder` (`""` is the root), keeping its
/// name, or the next free variant when taken. Returns the new path.
pub fn move_entry(root: &Path, rel: &str, folder: &str) -> Result<String> {
    let from = resolve(root, rel)?;
    let dest = resolve(root, folder)?;
    if !from.exists() {
        bail!("not found: {rel}");
    }
    if !dest.is_dir() {
        bail!("not a folder: {folder}");
    }
    if dest.starts_with(&from) {
        bail!("a folder can't move into itself");
    }
    if from.parent() == Some(dest.as_path()) {
        return Ok(rel.to_string());
    }
    let to = if from.is_dir() {
        let name = from.file_name().context("no name")?.to_string_lossy();
        free_name(&dest, &name, None)
    } else {
        let stem = from.file_stem().context("no name")?.to_string_lossy();
        free_name(&dest, &stem, Some(NOTE_EXT))
    };
    std::fs::rename(&from, &to)?;
    Ok(rel_of(root, &to))
}

/// Moves a note or folder to the root's `.trash`, where Obsidian keeps its
/// own deleted files. Nothing is erased.
pub fn delete(root: &Path, rel: &str) -> Result<()> {
    let from = resolve(root, rel)?;
    if from == root {
        bail!("the notes folder itself can't be deleted");
    }
    if !from.exists() {
        bail!("not found: {rel}");
    }
    let trash = root.join(TRASH_DIR);
    std::fs::create_dir_all(&trash)?;
    let to = if from.is_dir() {
        free_name(
            &trash,
            &from.file_name().context("no name")?.to_string_lossy(),
            None,
        )
    } else {
        free_name(
            &trash,
            &from.file_stem().context("no name")?.to_string_lossy(),
            from.extension().and_then(|e| e.to_str()),
        )
    };
    std::fs::rename(&from, &to)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::create_dir_all(r.join("Projekte/Gartenhaus")).unwrap();
        std::fs::create_dir_all(r.join(".obsidian")).unwrap();
        std::fs::write(r.join(".obsidian/app.json"), "{}").unwrap();
        std::fs::write(r.join("Projekte/Gartenhaus/Planung.md"), "# Planung").unwrap();
        std::fs::write(r.join("Projekte/Gartenhaus/foto.png"), [0u8; 4]).unwrap();
        std::fs::write(r.join("Einkaufsliste.md"), "- Milch").unwrap();
        std::fs::write(r.join("ideen.md"), "").unwrap();
        d
    }

    fn paths(r: &Path) -> Vec<String> {
        list(r).unwrap().into_iter().map(|e| e.path).collect()
    }

    #[test]
    fn lists_folders_first_skips_hidden_and_other_files() {
        let d = vault();
        assert_eq!(
            paths(d.path()),
            vec![
                "Projekte",
                "Projekte/Gartenhaus",
                "Projekte/Gartenhaus/Planung.md",
                "Einkaufsliste.md",
                "ideen.md",
            ]
        );
    }

    #[test]
    fn refuses_paths_outside_or_hidden() {
        let d = vault();
        assert!(resolve(d.path(), "../x.md").is_err());
        assert!(resolve(d.path(), "/etc/passwd").is_ok_and(|p| p.starts_with(d.path())));
        assert!(read(d.path(), ".obsidian/app.json").is_err());
        assert!(write(d.path(), "a/../../b.md", "x").is_err());
    }

    #[test]
    fn write_is_atomic_and_leaves_no_temp_file() {
        let d = vault();
        write(d.path(), "Projekte/Neu.md", "Hallo").unwrap();
        assert_eq!(read(d.path(), "Projekte/Neu.md").unwrap(), "Hallo");
        let names: Vec<_> = std::fs::read_dir(d.path().join("Projekte"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(!names.iter().any(|n| n.contains("sokki-tmp")), "{names:?}");
        assert!(write(d.path(), "bild.png", "x").is_err());
    }

    #[test]
    fn create_picks_a_free_name() {
        let d = vault();
        assert_eq!(
            create_note(d.path(), "", "Unbenannt").unwrap(),
            "Unbenannt.md"
        );
        assert_eq!(
            create_note(d.path(), "", "Unbenannt").unwrap(),
            "Unbenannt 2.md"
        );
        assert_eq!(
            create_folder(d.path(), "Projekte", "Website").unwrap(),
            "Projekte/Website"
        );
        assert_eq!(
            create_folder(d.path(), "Projekte", "Website").unwrap(),
            "Projekte/Website 2"
        );
        assert_eq!(create_note(d.path(), "", "a/b:c").unwrap(), "a-b-c.md");
        assert!(create_note(d.path(), "", "  ").is_err());
    }

    #[test]
    fn rename_keeps_md_and_refuses_taken_names() {
        let d = vault();
        assert_eq!(
            rename(d.path(), "Einkaufsliste.md", "Liste").unwrap(),
            "Liste.md"
        );
        assert!(rename(d.path(), "Liste.md", "ideen.md").is_err());
        assert_eq!(rename(d.path(), "Liste.md", "liste").unwrap(), "liste.md");
        assert_eq!(rename(d.path(), "Projekte", "Arbeit").unwrap(), "Arbeit");
        assert!(d.path().join("Arbeit/Gartenhaus/Planung.md").exists());
    }

    #[test]
    fn move_into_folder_never_overwrites() {
        let d = vault();
        std::fs::write(d.path().join("Projekte/ideen.md"), "alt").unwrap();
        assert_eq!(
            move_entry(d.path(), "ideen.md", "Projekte").unwrap(),
            "Projekte/ideen 2.md"
        );
        assert_eq!(read(d.path(), "Projekte/ideen.md").unwrap(), "alt");
        assert!(move_entry(d.path(), "Projekte", "Projekte/Gartenhaus").is_err());
        assert_eq!(
            move_entry(d.path(), "Projekte/Gartenhaus", "").unwrap(),
            "Gartenhaus"
        );
    }

    #[test]
    fn delete_moves_to_trash() {
        let d = vault();
        delete(d.path(), "ideen.md").unwrap();
        assert!(!d.path().join("ideen.md").exists());
        assert!(d.path().join(".trash/ideen.md").exists());
        std::fs::write(d.path().join("ideen.md"), "").unwrap();
        delete(d.path(), "ideen.md").unwrap();
        assert!(d.path().join(".trash/ideen 2.md").exists());
        delete(d.path(), "Projekte").unwrap();
        assert!(d
            .path()
            .join(".trash/Projekte/Gartenhaus/Planung.md")
            .exists());
        assert!(delete(d.path(), "").is_err());
        assert!(!paths(d.path()).iter().any(|p| p.contains("trash")));
    }
}
