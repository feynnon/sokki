//! Sokki's own source code on this computer, for agents that check what
//! `sokki docs` says (`sokki docs source --download`; over MCP `about_sokki`
//! with `file` or `find`, since MCP clients can't read this computer's files).
//!
//! Only when asked: downloads the release's tarball from GitHub (the public
//! repository, about 45 MB, nothing sent but the request) and unpacks it with
//! the system's `tar`, so neither git nor a browser is needed. A build between
//! releases has no tag yet and gets `main`.

use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const REPO: &str = "https://github.com/feynnon/sokki";

/// Where the downloaded code goes: the user's cache folder, since it can
/// always be fetched again.
pub fn cache_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    if cfg!(target_os = "macos") {
        return home.join("Library/Caches/org.sokki.app/source");
    }
    if cfg!(windows) {
        if let Some(d) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(d).join("sokki/source");
        }
    }
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".cache"))
        .join("sokki/source")
}

/// The folder for version `v`, if it was downloaded.
pub fn downloaded(v: &str) -> Option<PathBuf> {
    let dir = cache_dir().join(format!("v{v}"));
    dir.join("ARCHITECTURE.md").is_file().then_some(dir)
}

/// What a download gave: the folder, and which code it is.
pub struct Fetched {
    pub dir: PathBuf,
    /// `v<version>`, or `main` when the version has no tag yet.
    pub git_ref: String,
    pub note: Option<String>,
}

/// The code of version `v` on this computer, downloaded first if needed.
pub fn fetch(v: &str) -> Result<Fetched> {
    let tag = format!("v{v}");
    if let Some(dir) = downloaded(v) {
        return Ok(Fetched {
            dir,
            git_ref: tag,
            note: None,
        });
    }
    let root = cache_dir();
    std::fs::create_dir_all(&root).with_context(|| format!("creating {}", root.display()))?;
    let url = format!("{REPO}/archive/refs/tags/{tag}.tar.gz");
    match unpack(&url, &root.join(&tag)) {
        Ok(()) => Ok(Fetched {
            dir: root.join(&tag),
            git_ref: tag,
            note: None,
        }),
        Err(e) if e.downcast_ref::<NoTag>().is_some() => {
            // `main` moves, so it is fetched fresh each time.
            let dir = root.join("main");
            unpack(&format!("{REPO}/archive/refs/heads/main.tar.gz"), &dir)?;
            Ok(Fetched {
                dir,
                git_ref: "main".into(),
                note: Some(format!(
                    "Sokki {v} has no tag on GitHub yet (a build between releases), so this is `main`, \
                     which may be newer than the Sokki on this computer."
                )),
            })
        }
        Err(e) => Err(e),
    }
}

#[derive(Debug)]
struct NoTag;
impl std::fmt::Display for NoTag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no such tag")
    }
}
impl std::error::Error for NoTag {}

/// Downloads a tarball and unpacks it into `dest`, replacing what was there
/// only once the whole of it has arrived.
fn unpack(url: &str, dest: &Path) -> Result<()> {
    let part = dest.with_extension("part");
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part)?;
    let mut resp = match ureq::get(url).call() {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(404)) => {
            let _ = std::fs::remove_dir_all(&part);
            return Err(NoTag.into());
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(&part);
            return Err(e).with_context(|| format!("downloading {url}"));
        }
    };
    let mut tar = Command::new("tar")
        .args(["-xzf", "-", "--strip-components=1", "-C"])
        .arg(&part)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("starting tar to unpack Sokki's code")?;
    let copied = {
        let mut stdin = tar.stdin.take().context("tar's input")?;
        std::io::copy(&mut resp.body_mut().as_reader(), &mut stdin)
    };
    let out = tar.wait_with_output()?;
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&part);
        return Err(e).with_context(|| format!("downloading {url}"));
    }
    if !out.status.success() || !part.join("ARCHITECTURE.md").is_file() {
        let _ = std::fs::remove_dir_all(&part);
        bail!(
            "unpacking {url} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let _ = std::fs::remove_dir_all(dest);
    std::fs::rename(&part, dest).with_context(|| format!("saving {}", dest.display()))?;
    Ok(())
}

/// A path inside the code, refusing anything that would leave it.
fn inside(dir: &Path, rel: &str) -> Result<PathBuf> {
    let rel = rel.trim_start_matches("./");
    if rel.is_empty()
        || Path::new(rel).is_absolute()
        || Path::new(rel)
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        bail!("{rel:?}: give a path from the repository's root, like src-tauri/src/voice_data.rs");
    }
    Ok(dir.join(rel))
}

/// Lines `from..=to` of one file (all of it without a range), with line
/// numbers to cite, and how many lines the file has. A folder lists what it
/// holds.
pub fn read(dir: &Path, rel: &str, range: Option<(usize, usize)>) -> Result<(String, usize)> {
    let path = inside(dir, rel)?;
    if path.is_dir() {
        let mut names: Vec<String> = std::fs::read_dir(&path)?
            .flatten()
            .map(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                if e.path().is_dir() {
                    format!("{n}/")
                } else {
                    n
                }
            })
            .collect();
        names.sort();
        return Ok((format!("{rel}/ holds:\n{}\n", names.join("\n")), 0));
    }
    let text = std::fs::read(&path).with_context(|| format!("no file {rel} in Sokki's code"))?;
    let text = String::from_utf8(text).map_err(|_| anyhow::anyhow!("{rel} is not a text file"))?;
    let total = text.lines().count();
    let (from, to) = range.unwrap_or((1, total));
    let mut out = String::new();
    for (i, line) in text.lines().enumerate().skip(from.max(1) - 1) {
        if i + 1 > to {
            break;
        }
        out.push_str(&format!("{:>5}  {line}\n", i + 1));
    }
    Ok((out, total))
}

/// "120-180" as lines 120 to 180.
pub fn parse_lines(s: &str) -> Result<(usize, usize)> {
    let (a, b) = s.split_once('-').unwrap_or((s, s));
    match (a.trim().parse::<usize>(), b.trim().parse::<usize>()) {
        (Ok(a), Ok(b)) if a >= 1 && b >= a => Ok((a, b)),
        _ => bail!("lines {s:?}: give FROM-TO, like 120-180"),
    }
}

/// Lines holding `needle` (case ignored), as `path:line: text`, at most
/// `limit` of them; `true` when there were more.
pub fn find(dir: &Path, needle: &str, limit: usize) -> Result<(Vec<String>, bool)> {
    if needle.trim().is_empty() {
        bail!("give the text to find");
    }
    let needle = needle.to_lowercase();
    let mut hits = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    let mut files = Vec::new();
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)?.flatten() {
            let p = e.path();
            let name = e.file_name();
            let name = name.to_string_lossy();
            if p.is_dir() {
                if !name.starts_with('.') && name != "node_modules" && name != "target" {
                    stack.push(p);
                }
            } else if e.metadata().map(|m| m.len() < 2 << 20).unwrap_or(false) {
                files.push(p);
            }
        }
    }
    files.sort();
    for p in files {
        let Ok(f) = std::fs::File::open(&p) else {
            continue;
        };
        let rel = p
            .strip_prefix(dir)
            .unwrap_or(&p)
            .to_string_lossy()
            .into_owned();
        for (i, line) in BufReader::new(f).lines().enumerate() {
            let Ok(line) = line else {
                break; // not text
            };
            if line.to_lowercase().contains(&needle) {
                if hits.len() == limit {
                    return Ok((hits, true));
                }
                let line = line.trim();
                let line: String = line.chars().take(200).collect();
                hits.push(format!("{rel}:{}: {line}", i + 1));
            }
        }
    }
    Ok((hits, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_finds_inside_the_code_only() {
        let dir = std::env::temp_dir().join(format!("sokki-source-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("ARCHITECTURE.md"), "# Map\n").unwrap();
        std::fs::write(
            dir.join("src/mail.rs"),
            "fn a() {}\n// Only the speakers get it\n",
        )
        .unwrap();
        let (text, total) = read(&dir, "src/mail.rs", None).unwrap();
        assert!(text.contains("    2  // Only the speakers"));
        assert_eq!(total, 2);
        let (text, _) = read(&dir, "src/mail.rs", Some((2, 9))).unwrap();
        assert!(text.starts_with("    2  "), "{text}");
        assert!(read(&dir, "src", None).unwrap().0.contains("mail.rs"));
        assert!(read(&dir, "../etc/passwd", None).is_err());
        assert!(read(&dir, "/etc/passwd", None).is_err());
        assert_eq!(parse_lines("120-180").unwrap(), (120, 180));
        assert!(parse_lines("0-5").is_err() && parse_lines("9-3").is_err());
        let (hits, more) = find(&dir, "only THE speakers", 10).unwrap();
        assert_eq!(hits, vec!["src/mail.rs:2: // Only the speakers get it"]);
        assert!(!more);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
