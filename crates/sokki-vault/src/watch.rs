//! Notices edits made outside Sokki (Obsidian, an editor, Git, an agent).
//!
//! Polls: every interval the folder is listed and each entry's change time
//! and size compared with the last look. No file-system events, so it works
//! the same on every disk (iCloud Drive, network shares) and needs no
//! permission. One look at 1,000 notes in 20 folders takes a few
//! milliseconds (`polls_a_large_vault_quickly`).

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use crate::files;

/// What the folder looked like: each path with whether it is a folder, its
/// change time (ns) and its size.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot(BTreeMap<String, (bool, u128, u64)>);

/// Paths that appeared, changed or went away between two snapshots.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Changes {
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.changed.is_empty() && self.removed.is_empty()
    }
}

/// Looks at the folder once. A folder that can't be read gives an empty
/// snapshot.
pub fn scan(root: &Path) -> Snapshot {
    let mut map = BTreeMap::new();
    for e in files::list(root).unwrap_or_default() {
        let Ok(p) = files::resolve(root, &e.path) else {
            continue;
        };
        let Ok(m) = std::fs::metadata(&p) else {
            continue;
        };
        let t = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let len = if e.dir { 0 } else { m.len() };
        map.insert(e.path, (e.dir, t, len));
    }
    Snapshot(map)
}

impl Snapshot {
    pub fn diff(&self, newer: &Snapshot) -> Changes {
        let mut c = Changes::default();
        for (p, v) in &newer.0 {
            match self.0.get(p) {
                None => c.added.push(p.clone()),
                // A folder's time changes with every file in it; the files
                // themselves are reported.
                Some(old) if old != v && !v.0 => c.changed.push(p.clone()),
                _ => {}
            }
        }
        for p in self.0.keys() {
            if !newer.0.contains_key(p) {
                c.removed.push(p.clone());
            }
        }
        c
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Polls a folder on its own thread and calls `on_change` with what
/// changed. Stops when dropped.
pub struct Watcher {
    stop: Arc<AtomicBool>,
    root: PathBuf,
}

impl Watcher {
    pub fn start(
        root: PathBuf,
        every: Duration,
        on_change: impl Fn(Changes) + Send + 'static,
    ) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let dir = root.clone();
        std::thread::Builder::new()
            .name("notes-space-watch".into())
            .spawn(move || {
                let mut last = scan(&dir);
                while !flag.load(Ordering::Relaxed) {
                    std::thread::sleep(every);
                    if flag.load(Ordering::Relaxed) {
                        break;
                    }
                    let now = scan(&dir);
                    let changes = last.diff(&now);
                    last = now;
                    if !changes.is_empty() {
                        on_change(changes);
                    }
                }
            })?;
        Ok(Watcher { stop, root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn diff_reports_added_changed_removed() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::write(r.join("a.md"), "1").unwrap();
        std::fs::write(r.join("b.md"), "1").unwrap();
        let before = scan(r);
        std::fs::write(r.join("a.md"), "12").unwrap();
        std::fs::remove_file(r.join("b.md")).unwrap();
        std::fs::create_dir(r.join("Ordner")).unwrap();
        std::fs::write(r.join("Ordner/c.md"), "").unwrap();
        std::fs::write(r.join("bild.png"), "").unwrap();
        let c = before.diff(&scan(r));
        assert_eq!(c.added, vec!["Ordner", "Ordner/c.md"]);
        assert_eq!(c.changed, vec!["a.md"]);
        assert_eq!(c.removed, vec!["b.md"]);
        assert!(scan(r).diff(&scan(r)).is_empty());
    }

    #[test]
    fn watcher_reports_an_outside_edit() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.md"), "x").unwrap();
        let (tx, rx) = mpsc::channel();
        let w = Watcher::start(
            d.path().to_path_buf(),
            Duration::from_millis(20),
            move |c| {
                let _ = tx.send(c);
            },
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(60));
        std::fs::write(d.path().join("neu.md"), "y").unwrap();
        let c = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(c.added, vec!["neu.md"]);
        std::fs::rename(d.path().join("neu.md"), d.path().join("umbenannt.md")).unwrap();
        let c = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(c.added, vec!["umbenannt.md"]);
        assert_eq!(c.removed, vec!["neu.md"]);
        drop(w);
        std::thread::sleep(Duration::from_millis(60));
        std::fs::write(d.path().join("später.md"), "z").unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    }

    #[test]
    fn polls_a_large_vault_quickly() {
        let d = tempfile::tempdir().unwrap();
        for f in 0..20 {
            let dir = d.path().join(format!("Ordner {f}"));
            std::fs::create_dir(&dir).unwrap();
            for n in 0..50 {
                std::fs::write(dir.join(format!("Notiz {n}.md")), "text").unwrap();
            }
        }
        let t = std::time::Instant::now();
        let s = scan(d.path());
        let took = t.elapsed();
        assert_eq!(s.len(), 1020);
        // 1,000 notes, generous for a loaded machine.
        assert!(took < Duration::from_millis(500), "{took:?}");
    }
}
