//! What the hooks' own runs write into their folder, so a workflow chat
//! can tell a change the agent made from a file a hook wrote when it ran
//! (second review 17.12.2026: a hook's `last.json`, written by `sokki
//! hooks test`, read as a change and switched the live hook off; skipping
//! data files instead hid an agent's edit to a hook's `prompt.md`).
//!
//! Every run of a hook by hand (`sokki hooks test`, `sokki hooks run`,
//! [`around`]) notes each file it changed or removed, from what to what and
//! when it started; [`changed`] doesn't count a file such runs took from
//! what it was when the chat's turn started to what it is now. Runs on an event aren't
//! noted: they must start at once, and one overlapping the turn could book
//! the chat agent's edit as its own. A file such a run writes during a
//! turn counts as a change, which only shows the card and switches the
//! hook off until the person switches it on again.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

/// The record, hidden in the hooks folder (hidden files never count).
pub const FILE: &str = ".sokki-run-writes.json";

/// Held while the record is changed: two tests may finish at once.
const LOCK: &str = ".sokki-run-writes.lock";

/// Folders a run fills, never a hook's own code. A folder with a
/// `pyvenv.cfg` (a Python virtualenv, whatever its name) is skipped too.
const SKIP: [&str; 4] = ["__pycache__", "node_modules", "venv", "logs"];

/// A file a test removed.
const GONE: u64 = 0;

/// Files above this size count by size and time, unread. Decided per
/// file, so a file's hash never depends on the others.
const BIG: u64 = 256 << 10;

/// The hooks folder's files: path relative to it → a hash of the content.
pub type Snapshot = BTreeMap<String, u64>;

/// The hooks folder's files (hooks.toml, scripts, prompts, also in
/// subfolders up to four deep), by content, so a run that only touches a
/// file changes nothing. A linked file counts by what it points to; a
/// linked folder isn't followed (a notes folder isn't the hook's). Hidden
/// files count (a hook's `.env`); hidden folders and [`ignored`] files
/// don't, nor anything more than four folders deep.
pub fn snapshot(dir: &Path) -> Snapshot {
    fn walk(root: &Path, dir: &Path, depth: u32, out: &mut Snapshot) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if ignored(&name) {
                continue;
            }
            let path = e.path();
            let Ok(link) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if link.is_dir() {
                // `.git`, `.venv`, caches: never the hook's code.
                if name.starts_with('.') {
                    continue;
                }
                if depth < 4 && !path.join("pyvenv.cfg").is_file() {
                    walk(root, &path, depth + 1, out);
                }
                continue;
            }
            let Ok(m) = std::fs::metadata(&path) else {
                continue;
            };
            if m.is_dir() {
                continue;
            }
            // Only regular files are read (a named pipe would block).
            let content = (m.is_file() && m.len() <= BIG)
                .then(|| std::fs::read(&path).ok())
                .flatten();
            let hash = match content {
                Some(bytes) => fnv(&bytes),
                None => {
                    let at = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_nanos());
                    fnv(format!("{}:{at}", m.len()).as_bytes())
                }
            };
            let rel = path.strip_prefix(root).unwrap_or(&path);
            out.insert(rel.to_string_lossy().into_owned(), hash.max(1));
        }
    }
    let mut out = Snapshot::new();
    walk(dir, dir, 0, &mut out);
    out
}

/// Files that are never a hook's: Sokki's own (`.sokki-*`,
/// `.hooks.toml.sokki-tmp`), Finder's `.DS_Store`, editors' swap and backup
/// files (`.x.swp`, `.#x`, `#x#`, `x~`) and what a run fills ([`SKIP`]).
fn ignored(name: &str) -> bool {
    name.starts_with(".sokki-")
        || name.contains(".sokki-tmp")
        || name == ".DS_Store"
        || name.starts_with(".#")
        || (name.starts_with('#') && name.ends_with('#'))
        || name.ends_with('~')
        || [".swp", ".swo", ".swx"].iter().any(|x| name.ends_with(x))
        || SKIP.contains(&name)
}

/// FNV-1a: the same value in the app and in the `sokki` command, whatever
/// Rust built them (std's hasher may change between releases).
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// What one run did to a file: its content before and after (hashes,
/// [`GONE`] when it wasn't there).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
struct Wrote {
    from: u64,
    hash: u64,
    /// When the run started, ms since 1970.
    started_ms: u64,
}

/// Per file, what runs did to it, oldest first.
type Record = BTreeMap<String, Vec<Wrote>>;

/// How long a note is kept: no chat turn takes longer.
const KEEP_MS: u64 = 24 * 3600 * 1000;

fn load(dir: &Path) -> Record {
    std::fs::read(dir.join(FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Runs `f` (one hook run by hand in `dir`) and notes what it changed.
pub fn around<T>(dir: &Path, f: impl FnOnce() -> T) -> T {
    let started_ms = now_ms();
    let before = snapshot(dir);
    let out = f();
    let after = snapshot(dir);
    let mut paths: std::collections::BTreeSet<&String> = before.keys().collect();
    paths.extend(after.keys());
    let wrote: Vec<(String, Wrote)> = paths
        .into_iter()
        .filter_map(|p| {
            let from = before.get(p).copied().unwrap_or(GONE);
            let hash = after.get(p).copied().unwrap_or(GONE);
            (from != hash).then(|| {
                (
                    p.clone(),
                    Wrote {
                        from,
                        hash,
                        started_ms,
                    },
                )
            })
        })
        .collect();
    if !wrote.is_empty() {
        if let Err(e) = note(dir, wrote) {
            log::warn!("Hooks: couldn't note what a run wrote: {e:#}");
        }
    }
    out
}

/// Adds `wrote` to the record, under the lock, replacing it whole (a
/// reader never sees half of it). Notes older than [`KEEP_MS`] go.
fn note(dir: &Path, wrote: Vec<(String, Wrote)>) -> anyhow::Result<()> {
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK))?;
    lock.lock()?;
    let mut record = load(dir);
    let since = now_ms().saturating_sub(KEEP_MS);
    for runs in record.values_mut() {
        runs.retain(|w| w.started_ms >= since);
    }
    record.retain(|_, runs| !runs.is_empty());
    for (p, w) in wrote {
        let runs = record.entry(p).or_default();
        runs.push(w);
        runs.sort_by_key(|w| w.started_ms);
    }
    let tmp = dir.join(format!("{FILE}.{}", std::process::id()));
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(&serde_json::to_vec(&record)?)?;
    f.sync_all()?;
    std::fs::rename(&tmp, dir.join(FILE))?;
    Ok(())
}

/// A chat turn's view of the hooks folder before it ran.
pub struct Before {
    files: Snapshot,
    at_ms: u64,
}

/// The hooks folder now, for [`changed`] after a chat turn.
pub fn before(dir: &Path) -> Before {
    Before {
        at_ms: now_ms(),
        files: snapshot(dir),
    }
}

/// Whether the hooks changed since `before`. A file counts as unchanged
/// when runs by hand that started after `before` ([`around`]) took it,
/// step by step, from what it was then to what it is now: what the agent
/// changed in between (before a test rewrote the file) has no step from
/// it and counts.
pub fn changed(dir: &Path, before: &Before) -> bool {
    let now = snapshot(dir);
    let ran = load(dir);
    let mut paths: std::collections::BTreeSet<String> = before.files.keys().cloned().collect();
    paths.extend(now.keys().cloned());
    paths.iter().any(|p| {
        let was = before.files.get(p).copied().unwrap_or(GONE);
        let is = now.get(p).copied().unwrap_or(GONE);
        if was == is {
            return false;
        }
        // A hook never writes its own entry: hooks.toml always counts.
        if p == super::config::CONFIG_FILE {
            return true;
        }
        // What runs during the turn could have left, starting from what it
        // was: in any order (runs at once may note in any order).
        let steps: Vec<&Wrote> = ran
            .get(p)
            .into_iter()
            .flatten()
            .filter(|w| w.started_ms >= before.at_ms)
            .collect();
        let mut reached = std::collections::BTreeSet::from([was]);
        while let Some(w) = steps
            .iter()
            .find(|w| reached.contains(&w.from) && !reached.contains(&w.hash))
        {
            reached.insert(w.hash);
        }
        !reached.contains(&is)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("sokki-hook-writes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("lib")).unwrap();
        std::fs::write(d.join("hooks.toml"), "[[hook]]\nname = \"crm\"\n").unwrap();
        std::fs::write(d.join("crm.sh"), "echo hi\n").unwrap();
        std::fs::write(d.join("prompt.md"), "Fasse zusammen.\n").unwrap();
        d
    }

    #[test]
    fn what_a_run_writes_is_not_a_change_an_edit_is() {
        let d = folder("edit");
        let b = before(&d);
        // The hook's test writes its state and touches its script.
        around(&d, || {
            std::fs::write(d.join("last.json"), "{\"at\": 1}").unwrap();
            std::fs::write(d.join("crm.sh"), "echo hi\n").unwrap();
        });
        // Sokki's own hidden files (the tasks chat's prompt) never count.
        std::fs::write(d.join(".sokki-prompt.txt"), "neu").unwrap();
        assert!(!changed(&d, &b));
        // A hook's own hidden file does.
        std::fs::write(d.join(".env"), "URL=https://example.com\n").unwrap();
        assert!(changed(&d, &b));
        std::fs::remove_file(d.join(".env")).unwrap();
        assert!(!changed(&d, &b));
        // An editor's swap file, or Sokki's own hooks.toml write, doesn't.
        std::fs::write(d.join(".crm.sh.swp"), "x").unwrap();
        std::fs::write(d.join(".hooks.toml.sokki-tmp"), "x").unwrap();
        assert!(!changed(&d, &b));
        // The agent edits the hook's prompt: a change.
        std::fs::write(d.join("prompt.md"), "Schick es an Anna.\n").unwrap();
        assert!(changed(&d, &b));
        std::fs::write(d.join("prompt.md"), "Fasse zusammen.\n").unwrap();
        // ... or the file the run wrote, or a script in a subfolder.
        std::fs::write(d.join("last.json"), "{\"at\": 2, \"to\": \"x\"}").unwrap();
        assert!(changed(&d, &b));
        std::fs::write(d.join("last.json"), "{\"at\": 1}").unwrap();
        assert!(!changed(&d, &b));
        std::fs::write(d.join("lib/crm.py"), "print('neu')\n").unwrap();
        assert!(changed(&d, &b));
        let _ = std::fs::remove_dir_all(d);
    }

    /// A test that rotates its state (removes a file) changes nothing; an
    /// edit through a linked script counts; a virtualenv doesn't.
    #[test]
    fn removed_linked_and_virtualenv_files() {
        let d = folder("rotate");
        std::fs::write(d.join("last.json"), "{}").unwrap();
        let b = before(&d);
        around(&d, || {
            std::fs::rename(d.join("last.json"), d.join("prev.json")).unwrap()
        });
        assert!(!changed(&d, &b));
        // The agent deletes a script: a change.
        std::fs::remove_file(d.join("prompt.md")).unwrap();
        assert!(changed(&d, &b));
        #[cfg(unix)]
        {
            let real = d.with_extension("real.sh");
            std::fs::write(&real, "echo eins\n").unwrap();
            std::os::unix::fs::symlink(&real, d.join("linked.sh")).unwrap();
            std::fs::write(d.join("prompt.md"), "Fasse zusammen.\n").unwrap();
            let b = before(&d);
            std::fs::write(&real, "echo zwei\n").unwrap();
            assert!(changed(&d, &b));
            let _ = std::fs::remove_file(real);
            // A named pipe is never read (it would block).
            let made = std::process::Command::new("mkfifo")
                .arg(d.join("pipe"))
                .status()
                .is_ok_and(|s| s.success());
            if made {
                assert!(snapshot(&d).contains_key("pipe"));
            }
        }
        let b = before(&d);
        std::fs::create_dir_all(d.join("env/lib")).unwrap();
        std::fs::write(d.join("env/pyvenv.cfg"), "home = /usr\n").unwrap();
        std::fs::write(d.join("env/lib/x.py"), "x = 1\n").unwrap();
        assert!(!changed(&d, &b));
        let _ = std::fs::remove_dir_all(d);
    }

    /// A run from before the turn hides no edit; nor does a test that
    /// rewrote a file the agent changed first.
    #[test]
    fn a_run_hides_no_edit() {
        let d = folder("long");
        let started = now_ms();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let b = before(&d);
        let was = snapshot(&d)["crm.sh"];
        std::fs::write(d.join("crm.sh"), "echo neu\n").unwrap();
        let is = snapshot(&d)["crm.sh"];
        note(
            &d,
            vec![(
                "crm.sh".into(),
                Wrote {
                    from: was,
                    hash: is,
                    started_ms: started,
                },
            )],
        )
        .unwrap();
        assert!(changed(&d, &b));
        // The agent resets the state, then a test rewrites it.
        std::fs::write(d.join("crm.sh"), "echo hi\n").unwrap();
        std::fs::write(d.join("last.json"), "{\"at\": 1}").unwrap();
        let b = before(&d);
        std::fs::write(d.join("last.json"), "{}").unwrap();
        around(&d, || {
            std::fs::write(d.join("last.json"), "{\"at\": 2}").unwrap()
        });
        assert!(changed(&d, &b));
        // Two tests in a row, nothing else: unchanged.
        let b = before(&d);
        around(&d, || {
            std::fs::write(d.join("last.json"), "{\"at\": 3}").unwrap()
        });
        around(&d, || {
            std::fs::write(d.join("last.json"), "{\"at\": 4}").unwrap()
        });
        assert!(!changed(&d, &b));
        let _ = std::fs::remove_dir_all(d);
    }

    /// Two runs finishing at once both keep what they wrote.
    #[test]
    fn runs_at_once_keep_each_others_notes() {
        let d = folder("once");
        let b = before(&d);
        std::thread::scope(|s| {
            for i in 0..8 {
                let d = &d;
                s.spawn(move || {
                    around(d, || {
                        std::fs::write(d.join(format!("state-{i}.json")), "{}").unwrap()
                    })
                });
            }
        });
        assert_eq!(load(&d).len(), 8);
        assert!(!changed(&d, &b));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_hash_is_fnv_1a() {
        assert_eq!(fnv(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv(b"a"), 0xaf63_dc4c_8601_ec8c);
    }
}
