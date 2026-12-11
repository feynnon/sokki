//! Updates on Linux. The Mac and Windows apps update themselves; here the
//! package does, so the service only finds out that a new release is out
//! and offers it in a notification, and `sokki update` installs it:
//!
//! - from the AUR (`yay`), when `sokki-bin` is there: then `omarchy update`
//!   also updates it, like every other AUR package;
//! - otherwise from the newest GitHub release that already has the Linux
//!   files: its PKGBUILD, built and installed with `makepkg -si`, the same
//!   way install.sh does it.
//!
//! The check is one request to GitHub's release list a day, and only the
//! release list (nothing about this machine but the address). Off with
//! `[updates] check = false` in sokki.toml.
//!
//! After the package is replaced the running service is still the old
//! binary; `binary_replaced` tells the service, which restarts itself as
//! soon as nothing is recorded, dictated or processed.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

const REPO: &str = "feynnon/sokki";
const PACKAGE: &str = "sokki-bin";

/// This binary's version (the release's, see build.rs).
pub fn current() -> &'static str {
    env!("SOKKI_VERSION")
}

/// `a` is a later version than `b` ("0.2.153" > "0.2.152"; numbers, not
/// text, so "0.2.100" > "0.2.99"). Anything that isn't dotted numbers is
/// never newer.
pub fn newer(a: &str, b: &str) -> bool {
    let parse = |v: &str| -> Option<Vec<u64>> {
        v.trim()
            .trim_start_matches('v')
            .split('.')
            .map(|p| p.parse().ok())
            .collect()
    };
    match (parse(a), parse(b)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// The machine's architecture as the release files name it.
fn arch() -> &'static str {
    std::env::consts::ARCH
}

/// From GitHub's release list (newest first): the newest published release
/// whose Linux files for this machine and PKGBUILD are attached. Right
/// after a release is made they aren't yet (the Linux build takes ~8 min),
/// and "latest" would then point at a release without them.
pub fn pick(releases: &serde_json::Value, arch: &str) -> Option<String> {
    for r in releases.as_array()? {
        if r["draft"].as_bool() == Some(true) || r["prerelease"].as_bool() == Some(true) {
            continue;
        }
        let Some(tag) = r["tag_name"].as_str() else {
            continue;
        };
        let version = tag.trim_start_matches('v');
        let names: Vec<&str> = r["assets"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x["name"].as_str()).collect())
            .unwrap_or_default();
        let tarball = format!("sokki-{version}-linux-{arch}.tar.gz");
        if names.contains(&"PKGBUILD") && names.contains(&tarball.as_str()) {
            return Some(version.to_string());
        }
    }
    None
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .build()
        .into()
}

fn get_json(url: &str) -> Result<serde_json::Value> {
    let mut resp = agent()
        .get(url)
        .header("User-Agent", "sokki")
        .header("Accept", "application/vnd.github+json")
        .call()
        .with_context(|| format!("asking {url}"))?;
    let text = resp.body_mut().read_to_string()?;
    Ok(serde_json::from_str(&text)?)
}

/// The newest release this machine can install.
pub fn latest() -> Result<Option<String>> {
    let list = get_json(&format!(
        "https://api.github.com/repos/{REPO}/releases?per_page=10"
    ))?;
    Ok(pick(&list, arch()))
}

/// The newest release, if it is newer than this binary.
pub fn available() -> Result<Option<String>> {
    Ok(latest()?.filter(|v| newer(v, current())))
}

/// `sokki-bin` is in the AUR.
fn in_aur() -> bool {
    get_json(&format!(
        "https://aur.archlinux.org/rpc/v5/info?arg%5B%5D={PACKAGE}"
    ))
    .is_ok_and(|v| v["resultcount"].as_u64().unwrap_or(0) > 0)
}

fn have(cmd: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file()))
}

fn interactive() -> bool {
    unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 }
}

/// `sokki update`: installs the newest release. It asks for the password
/// (pacman), so outside a terminal (the notification's button) it opens one,
/// Omarchy's floating terminal.
pub fn run(force: bool) -> Result<()> {
    if !interactive() && have("omarchy-launch-floating-terminal-with-presentation") {
        let me = crate::paths::own_exe();
        let mut cmd = Command::new("omarchy-launch-floating-terminal-with-presentation");
        cmd.arg(format!("{} update", me.display()));
        cmd.spawn().context("opening a terminal for the update")?;
        return Ok(());
    }
    if Command::new("pacman").arg("-Qq").arg("sokki-git").output().is_ok_and(|o| o.status.success()) {
        bail!("sokki-git is installed: update it from its source (cd sokki-git && makepkg -si)");
    }
    let latest = latest()?.context("no release with Linux files found")?;
    println!("Installed: Sokki {}", current());
    println!("Newest:    Sokki {latest}");
    if !newer(&latest, current()) && !force {
        println!("Sokki is up to date.");
        return Ok(());
    }
    if in_aur() && have("yay") {
        println!("Updating {PACKAGE} from the AUR…");
        let ok = Command::new("yay")
            .args(["-S", "--needed", "--noconfirm", PACKAGE])
            .status()?
            .success();
        if !ok {
            bail!("yay could not update {PACKAGE}");
        }
    } else {
        build_release(&latest)?;
    }
    println!("Sokki {latest} is installed. The service switches to it as soon as it is idle.");
    Ok(())
}

/// makepkg with the PKGBUILD attached to `version`'s release: it downloads
/// the tarball and checks it against the PKGBUILD's checksums.
fn build_release(version: &str) -> Result<()> {
    let dir = tempdir()?;
    let result = (|| -> Result<()> {
        for file in ["PKGBUILD", "sokki-bin.install"] {
            let url = format!("https://github.com/{REPO}/releases/download/v{version}/{file}");
            println!("Downloading {file}…");
            let mut resp = agent()
                .get(&url)
                .header("User-Agent", "sokki")
                .call()
                .with_context(|| format!("downloading {url}"))?;
            let text = resp.body_mut().read_to_string()?;
            std::fs::write(dir.join(file), text)?;
        }
        let ok = Command::new("makepkg")
            .args(["-si", "--needed", "--noconfirm"])
            .current_dir(&dir)
            .status()
            .context("makepkg is missing (base-devel)")?
            .success();
        if !ok {
            bail!("makepkg could not build or install Sokki {version}");
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn tempdir() -> Result<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join(format!("sokki-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// The package replaced this binary since it started (the kernel then shows
/// the running one as "(deleted)").
pub fn binary_replaced() -> bool {
    std::fs::read_link("/proc/self/exe")
        .is_ok_and(|p| p.to_string_lossy().ends_with(" (deleted)"))
}

/// The release already offered, so each one is offered once, not at every
/// start.
pub fn offered_file() -> PathBuf {
    crate::paths::data_dir().join("update-offered")
}

pub fn already_offered(version: &str) -> bool {
    std::fs::read_to_string(offered_file()).is_ok_and(|v| v.trim() == version)
}

pub fn mark_offered(version: &str) {
    let _ = std::fs::write(offered_file(), version);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.2.153", "0.2.152"));
        assert!(newer("0.2.100", "0.2.99"));
        assert!(newer("v0.3.0", "0.2.999"));
        assert!(!newer("0.2.152", "0.2.152"));
        assert!(!newer("0.2.151", "0.2.152"));
        assert!(!newer("nonsense", "0.2.1"));
    }

    #[test]
    fn picks_the_newest_release_with_linux_files() {
        let asset = |n: &str| json!({ "name": n });
        let list = json!([
            // Just made: the Mac files are there, the Linux build isn't yet.
            { "tag_name": "v0.2.154", "draft": false, "prerelease": false,
              "assets": [asset("latest.json"), asset("Sokki-0.2.154-arm64.zip")] },
            { "tag_name": "v0.2.153", "draft": true, "prerelease": false,
              "assets": [asset("PKGBUILD"), asset("sokki-0.2.153-linux-x86_64.tar.gz")] },
            { "tag_name": "v0.2.152", "draft": false, "prerelease": false,
              "assets": [asset("PKGBUILD"), asset("sokki-bin.install"),
                         asset("sokki-0.2.152-linux-x86_64.tar.gz"),
                         asset("sokki-0.2.152-linux-aarch64.tar.gz")] },
        ]);
        assert_eq!(pick(&list, "x86_64").as_deref(), Some("0.2.152"));
        assert_eq!(pick(&list, "aarch64").as_deref(), Some("0.2.152"));
        assert_eq!(pick(&list, "riscv64"), None);
        assert_eq!(pick(&json!({ "message": "rate limited" }), "x86_64"), None);
    }
}
