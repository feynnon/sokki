//! The notes' index, in memory: every note's text, for ⌘K (jump to a file
//! by name, find text) and for resolving `[[links]]`. Built from the files,
//! updated from the watcher's changes; building it again gives the same
//! index, so it is never saved.

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::files;
use crate::watch::Changes;

/// Notes larger than this are listed and found by name, but their text is
/// not searched (a pasted log, an export).
const MAX_TEXT_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum HitKind {
    /// The note's name or folder matches.
    Name,
    /// A line of the note matches.
    Text,
}

/// One result of [`Index::search`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Hit {
    pub path: String,
    pub kind: HitKind,
    /// 1-based line of a text hit.
    pub line: Option<u32>,
    /// The matching line (trimmed, at most ~160 characters) of a text hit.
    pub snippet: Option<String>,
}

#[derive(Debug, Default)]
pub struct Index {
    root: PathBuf,
    notes: BTreeMap<String, String>,
}

fn lower(s: &str) -> String {
    s.to_lowercase()
}

fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name)
}

fn snippet(line: &str) -> String {
    let t = line.trim();
    if t.chars().count() <= 160 {
        return t.to_string();
    }
    let mut s: String = t.chars().take(159).collect();
    s.push('…');
    s
}

impl Index {
    /// Reads every note under `root`.
    pub fn build(root: &Path) -> Self {
        let mut ix = Index {
            root: root.to_path_buf(),
            notes: BTreeMap::new(),
        };
        if let Ok(entries) = files::list(root) {
            for e in entries.into_iter().filter(|e| !e.dir) {
                let text = ix.load(&e.path);
                ix.notes.insert(e.path, text);
            }
        }
        ix
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn load(&self, rel: &str) -> String {
        let Ok(p) = files::resolve(&self.root, rel) else {
            return String::new();
        };
        match std::fs::metadata(&p) {
            Ok(m) if m.len() <= MAX_TEXT_BYTES => std::fs::read_to_string(&p).unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// Applies the watcher's changes (only notes; folders have no text).
    pub fn apply(&mut self, changes: &Changes) {
        for p in &changes.removed {
            self.notes.remove(p);
        }
        for p in changes.added.iter().chain(&changes.changed) {
            if files::is_note(Path::new(p)) {
                let text = self.load(p);
                self.notes.insert(p.clone(), text);
            }
        }
    }

    /// Takes in a note Sokki itself just wrote, without waiting for the
    /// watcher.
    pub fn put(&mut self, rel: &str, text: &str) {
        self.notes.insert(rel.to_string(), text.to_string());
    }

    pub fn len(&self) -> usize {
        self.notes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.notes.keys().map(String::as_str)
    }

    pub fn text(&self, rel: &str) -> Option<&str> {
        self.notes.get(rel).map(String::as_str)
    }

    /// The note `[[target]]` points to from the note `from`.
    pub fn resolve_link(&self, target: &str, from: &str) -> Option<String> {
        crate::links::resolve_link(target, from, self.paths())
    }

    /// ⌘K: notes whose name or folder holds every word of `query` first
    /// (a name that starts with it before one that only contains it, then
    /// shorter paths), then lines that hold every word. Case-insensitive.
    /// An empty query lists the notes by name.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Hit> {
        let words: Vec<String> = query.split_whitespace().map(lower).collect();
        let mut names: Vec<(u8, usize, &str)> = Vec::new();
        for p in self.notes.keys() {
            let lp = lower(p);
            if !words.iter().all(|w| lp.contains(w.as_str())) {
                continue;
            }
            let ls = lower(stem(p));
            let q = words.join(" ");
            let rank = if words.is_empty() || ls == q {
                0
            } else if ls.starts_with(&q) {
                1
            } else if words.iter().all(|w| ls.contains(w.as_str())) {
                2
            } else {
                3
            };
            names.push((rank, p.len(), p));
        }
        names.sort();
        let mut out: Vec<Hit> = names
            .into_iter()
            .take(limit)
            .map(|(_, _, p)| Hit {
                path: p.to_string(),
                kind: HitKind::Name,
                line: None,
                snippet: None,
            })
            .collect();
        if words.is_empty() {
            return out;
        }
        'notes: for (p, text) in &self.notes {
            for (i, line) in text.lines().enumerate() {
                if out.len() >= limit {
                    break 'notes;
                }
                let ll = lower(line);
                if words.iter().all(|w| ll.contains(w.as_str())) {
                    out.push(Hit {
                        path: p.clone(),
                        kind: HitKind::Text,
                        line: Some(i as u32 + 1),
                        snippet: Some(snippet(line)),
                    });
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::watch;

    fn vault() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::create_dir_all(r.join("Projekte/Gartenhaus")).unwrap();
        std::fs::write(
            r.join("Projekte/Gartenhaus/Planung.md"),
            "# Planung\nFundament vor dem Frost.\nHolz bestellen, [[Angebote Holz]] vergleichen.",
        )
        .unwrap();
        std::fs::write(
            r.join("Projekte/Gartenhaus/Angebote Holz.md"),
            "Lärche oder Douglasie",
        )
        .unwrap();
        std::fs::write(r.join("Rezepte.md"), "Brot: Mehl, Wasser, Salz").unwrap();
        d
    }

    #[test]
    fn rebuilding_gives_the_same_index() {
        let d = vault();
        let a = Index::build(d.path());
        let b = Index::build(d.path());
        assert_eq!(a.notes, b.notes);
        assert_eq!(a.len(), 3);
    }

    #[test]
    fn names_first_then_text() {
        let d = vault();
        let ix = Index::build(d.path());
        let hits = ix.search("holz", 20);
        assert_eq!(hits[0].path, "Projekte/Gartenhaus/Angebote Holz.md");
        assert_eq!(hits[0].kind, HitKind::Name);
        let text: Vec<_> = hits.iter().filter(|h| h.kind == HitKind::Text).collect();
        assert_eq!(text.len(), 1);
        assert_eq!(text[0].path, "Projekte/Gartenhaus/Planung.md");
        assert_eq!(text[0].line, Some(3));
        // Every word, any order, any case.
        let hits = ix.search("FROST fundament", 20);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, Some(2));
        // Folder names count for the jump.
        assert!(ix
            .search("gartenhaus", 20)
            .iter()
            .any(|h| h.kind == HitKind::Name && h.path.ends_with("Planung.md")));
        assert_eq!(ix.search("", 20).len(), 3);
        assert_eq!(ix.search("holz", 1).len(), 1);
    }

    #[test]
    fn a_prefix_beats_a_contained_name() {
        let d = vault();
        std::fs::write(d.path().join("Holzarten.md"), "").unwrap();
        let ix = Index::build(d.path());
        let hits = ix.search("holz", 20);
        assert_eq!(hits[0].path, "Holzarten.md");
    }

    #[test]
    fn follows_changes_from_outside() {
        let d = vault();
        let mut ix = Index::build(d.path());
        let before = watch::scan(d.path());
        std::fs::write(d.path().join("Rezepte.md"), "Pizza: Tomaten").unwrap();
        std::fs::write(d.path().join("Neu.md"), "Kürbis").unwrap();
        std::fs::remove_file(d.path().join("Projekte/Gartenhaus/Angebote Holz.md")).unwrap();
        // A same-second write must still show: the size changed.
        let after = watch::scan(d.path());
        let changes = before.diff(&after);
        ix.apply(&changes);
        assert_eq!(ix.search("tomaten", 5)[0].path, "Rezepte.md");
        assert_eq!(ix.search("kürbis", 5)[0].path, "Neu.md");
        assert!(ix.search("lärche", 5).is_empty());
        assert_eq!(ix.len(), 3);
        // Same as building it again.
        assert_eq!(ix.notes, Index::build(d.path()).notes);
    }

    #[test]
    fn resolves_links_against_its_notes() {
        let d = vault();
        let ix = Index::build(d.path());
        assert_eq!(
            ix.resolve_link("Angebote Holz", "Projekte/Gartenhaus/Planung.md")
                .as_deref(),
            Some("Projekte/Gartenhaus/Angebote Holz.md")
        );
    }
}
