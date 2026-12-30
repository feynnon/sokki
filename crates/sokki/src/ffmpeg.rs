//! ffmpeg for `sokki transcribe`, on a file that may come from anywhere.
//!
//! ffmpeg guesses a file's format from its content, and some formats are
//! lists of other files or URLs (a concat list, a playlist). So on every
//! platform it reads the input only through the file protocol and only as
//! a real audio or video container ([`input_args`]). On macOS it also runs
//! in a sandbox (`sandbox-exec`, [`command`]): it reads only the input and
//! its own libraries, writes only into its output folder, opens no network
//! connection and starts no other program. On Linux, Landlock does the
//! same where the kernel has it (5.13 or newer; networking from 6.7).
//! Windows gets the allowlists only.
//!
//! Measurements and sources: docs/research/ffmpeg-sandbox-2026-12.md.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The protocol ffmpeg may open for the input: the file itself, nothing a
/// file could point at.
pub const PROTOCOLS: &str = "file";

/// The demuxers ffmpeg may read the input with: the containers recordings,
/// voice messages and videos come in. Left out are the formats that make
/// ffmpeg open other files or URLs (concat, hls, dash, image2, ...) and
/// those that aren't audio or video files at all (lavfi, devices, ...).
pub const FORMATS: &str = "mov,mp3,ogg,wav,matroska,flac,aac,aiff,caf,amr,w64,asf,avi,\
mpegts,mpeg,flv,dv,mxf,rm,wv,ape,mpc,mpc8,au,ac3,eac3,dts,truehd,tta,dsf,xwma,qcp,loas,nut";

/// [`FORMATS`] as people know them, for the error when a file isn't one.
pub const ACCEPTED: &str = "m4a, mp4, mov, 3gp, mp3, ogg, opus, wav, mkv, webm, flac, aac, \
aiff, caf, amr, wma, avi, ts/mts, mpg, flv, dv, mxf, rm, wv, ape, mpc, au, ac3, dts, truehd, \
tta, dsf, qcp, nut";

/// ffmpeg's arguments up to and including the input: `-protocol_whitelist`,
/// `-format_whitelist` and `-i file:<path>` (the `file:` prefix keeps a
/// name like `http:x` a file name).
pub fn input_args(input: &Path) -> Vec<OsString> {
    let mut url = OsString::from("file:");
    url.push(input.as_os_str());
    vec![
        "-protocol_whitelist".into(),
        PROTOCOLS.into(),
        "-format_whitelist".into(),
        FORMATS.into(),
        "-i".into(),
        url,
    ]
}

/// The first `name` on PATH that can run, as execvp finds it: entries that
/// aren't executable files are skipped.
pub fn find(name: &str) -> Option<PathBuf> {
    find_in(name, &std::env::var_os("PATH")?)
}

fn find_in(name: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .map(|d| d.join(name))
        .find(|f| runnable(f))
}

fn runnable(f: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(f) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

/// Folders ffmpeg's own libraries may sit in outside the system ones:
/// `lib`, `lib64`, `libexec`, `Frameworks` and `share/ffmpeg` beside the
/// `bin` folder of the path it was found at and of the file that path
/// leads to (Homebrew, nix, a prefix under /opt). linuxbrew's libraries
/// sit in its Cellar, outside these, so its ffmpeg runs without the
/// sandbox (KNOWN_ISSUES IX29). Never a prefix
/// that is `/`, the home folder or a folder right inside it (`~/.local`,
/// `~/miniconda3`): those hold the person's own data. An ffmpeg that needs
/// libraries from there doesn't start in the sandbox and runs without it.
#[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
fn prefix_dirs(found: &Path, real: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let home = home.and_then(|h| h.canonicalize().ok());
    let mut dirs = Vec::new();
    for p in [found, real] {
        let Some(prefix) = p.parent().and_then(Path::parent) else {
            continue;
        };
        let Ok(prefix) = prefix.canonicalize() else {
            continue;
        };
        let personal = home.as_deref().is_some_and(|h| {
            prefix.starts_with(h) && prefix.components().count() <= h.components().count() + 1
        });
        if prefix.parent().is_none() || personal {
            continue;
        }
        for sub in ["lib", "lib64", "libexec", "Frameworks", "share/ffmpeg"] {
            if let Ok(d) = prefix.join(sub).canonicalize() {
                if d.is_dir() && d.starts_with(&prefix) && !dirs.contains(&d) {
                    dirs.push(d);
                }
            }
        }
    }
    dirs
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Whether `f` is a program itself (Mach-O or ELF), not a script or other
/// launcher that would start something else.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn native(f: &Path) -> bool {
    use std::io::Read;
    let mut magic = [0u8; 4];
    std::fs::File::open(f)
        .and_then(|mut h| h.read_exact(&mut magic))
        .is_ok()
        && matches!(
            magic,
            [0x7f, b'E', b'L', b'F']
                | [0xcf, 0xfa, 0xed, 0xfe]
                | [0xce, 0xfa, 0xed, 0xfe]
                | [0xca, 0xfe, 0xba, 0xbe]
                | [0xca, 0xfe, 0xba, 0xbf]
        )
}

/// Runs `-version` on a prepared command: does ffmpeg start at all there?
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn starts(mut c: std::process::Command) -> bool {
    c.arg("-version")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The sandboxed ffmpeg from `make`, or plain `found` with one warning
/// when the sandbox can't work: `make` fails (no descriptors left, a
/// security module refusing, an odd kernel), `found` is a launcher rather
/// than ffmpeg itself, or ffmpeg doesn't start in it. `make` giving
/// `None` (no such sandbox here) is plain without a warning.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn pick(
    found: &Path,
    sandbox: &str,
    mut make: impl FnMut() -> std::io::Result<Option<std::process::Command>>,
) -> std::process::Command {
    let plain = || std::process::Command::new(found);
    let why = match make() {
        Ok(None) => return plain(),
        Err(e) => format!("{sandbox} could not be set up ({e})"),
        Ok(Some(probe)) => {
            if !found.canonicalize().is_ok_and(|r| native(&r)) {
                format!("{} is a launcher, not ffmpeg itself", found.display())
            } else if !starts(probe) {
                format!("{} does not start in {sandbox}", found.display())
            } else {
                match make() {
                    Ok(Some(c)) => return c,
                    Ok(None) => return plain(),
                    Err(e) => format!("{sandbox} could not be set up ({e})"),
                }
            }
        }
    };
    unsandboxed(&why);
    plain()
}

/// Says once, on stderr, that ffmpeg runs without its sandbox and why.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn unsandboxed(why: &str) {
    eprintln!(
        "sokki: {why}; ffmpeg runs without its sandbox, still reading only the file, as an \
         audio or video container"
    );
}

/// Why ffmpeg failed on `file`, in words a person can act on: a format
/// `sokki transcribe` doesn't take, a file that points at other files or
/// addresses, or ffmpeg's own last lines.
pub fn failure(file: &str, stderr: &[u8]) -> anyhow::Error {
    let log = String::from_utf8_lossy(stderr);
    let tail: Vec<&str> = log.lines().rev().take(3).collect();
    let tail = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
    if log.contains("Format not on whitelist") {
        anyhow::anyhow!(
            "{file} is not in an audio or video format sokki transcribe reads ({ACCEPTED})"
        )
    } else if log.contains("not on whitelist") {
        anyhow::anyhow!(
            "{file} points at other files or addresses, which sokki transcribe doesn't open"
        )
    } else {
        anyhow::anyhow!("could not read audio from {file}: {tail}")
    }
}

/// The sandbox ffmpeg runs in on macOS, for `libs` extra library folders.
/// Only parameters (`-D`) name paths, so no path ever becomes part of the
/// profile's text.
#[cfg(target_os = "macos")]
fn profile(libs: usize) -> String {
    let mut p = String::from(
        r#"(version 1)
(deny default)
(import "system.sb")
(allow process-exec (literal (param "FFMPEG")) (literal (param "FFMPEG_REAL")))
(allow file-read* (literal (param "FFMPEG")) (literal (param "FFMPEG_REAL")))
(allow file-read*
  (subpath "/opt/homebrew") (subpath "/usr/local") (subpath "/opt/local")
  (subpath "/nix/store") (subpath "/usr/lib") (subpath "/System")
  (subpath "/Library/Apple") (subpath "/private/var/db/dyld"))
(allow file-read* (literal (param "INPUT")))
(allow file-read* file-write* (subpath (param "OUT")))
(deny network*)
"#,
    );
    for i in 0..libs {
        p.push_str(&format!(
            "(allow file-read* (subpath (param \"LIB{i}\")))\n"
        ));
    }
    p
}

#[cfg(target_os = "macos")]
const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";

/// `ffmpeg` with the input's arguments ([`input_args`]), sandboxed: it reads
/// `input` and its libraries and writes only below `out_dir`; no network,
/// no other program. It runs by the path it was found at. Where the sandbox
/// can't work (no `sandbox-exec`, a launcher instead of ffmpeg itself, an
/// ffmpeg that doesn't start in it) ffmpeg runs with the allowlists alone,
/// and says so once on stderr.
#[cfg(target_os = "macos")]
pub fn command(
    ffmpeg: &Path,
    input: &Path,
    out_dir: &Path,
) -> std::io::Result<std::process::Command> {
    let found = std::path::absolute(ffmpeg)?;
    let input = input.canonicalize()?;
    let mut cmd = if !Path::new(SANDBOX_EXEC).is_file() {
        unsandboxed(&format!("{SANDBOX_EXEC} is missing"));
        std::process::Command::new(&found)
    } else {
        pick(&found, "the sandbox", || {
            sandboxed(&found, &input, out_dir).map(Some)
        })
    };
    cmd.args(["-nostdin", "-hide_banner", "-loglevel", "error"])
        .args(input_args(&input))
        .stdin(std::process::Stdio::null());
    Ok(cmd)
}

/// Bare ffmpeg in the sandbox, no arguments yet.
#[cfg(target_os = "macos")]
fn sandboxed(
    ffmpeg: &Path,
    input: &Path,
    out_dir: &Path,
) -> std::io::Result<std::process::Command> {
    let found = std::path::absolute(ffmpeg)?;
    let real = found.canonicalize()?;
    let input = input.canonicalize()?;
    let out_dir = out_dir.canonicalize()?;
    let libs = prefix_dirs(&found, &real, home().as_deref());
    let mut c = std::process::Command::new(SANDBOX_EXEC);
    c.arg("-p").arg(profile(libs.len()));
    let mut params = vec![
        ("FFMPEG".to_string(), found.clone()),
        ("FFMPEG_REAL".to_string(), real),
        ("INPUT".to_string(), input),
        ("OUT".to_string(), out_dir),
    ];
    params.extend(
        libs.into_iter()
            .enumerate()
            .map(|(i, d)| (format!("LIB{i}"), d)),
    );
    for (k, v) in params {
        let mut d = OsString::from(format!("{k}="));
        d.push(v.as_os_str());
        c.arg("-D").arg(d);
    }
    c.arg("--").arg(&found);
    Ok(c)
}

/// `ffmpeg` with the input's arguments ([`input_args`]), under Landlock:
/// it reads `input`, the system's programs and libraries (`/usr`, `/lib*`,
/// `/bin`, `/etc`, `/opt`, `/nix/store`, `/gnu/store`, ffmpeg's own
/// prefix), `/proc/self`, `/sys/devices/system`, `/dev/null` and
/// `/dev/urandom`, writes no file (its output goes to stdout), connects to
/// nothing over TCP (kernel 6.7+) and signals no process outside (6.12+).
/// It runs by the path it was found at. A kernel without Landlock runs it
/// with the allowlists alone; a launcher or an ffmpeg that doesn't start
/// under Landlock (snap) too, and says so once on stderr.
#[cfg(target_os = "linux")]
pub fn command(ffmpeg: &Path, input: &Path) -> std::io::Result<std::process::Command> {
    let found = std::path::absolute(ffmpeg)?;
    let input = input.canonicalize()?;
    let mut cmd = pick(&found, "Landlock", || sandboxed(&found, &input));
    cmd.args(["-nostdin", "-hide_banner", "-loglevel", "error"])
        .args(input_args(&input))
        .stdin(std::process::Stdio::null());
    Ok(cmd)
}

/// Bare ffmpeg under Landlock, no arguments yet; `None` without Landlock.
#[cfg(target_os = "linux")]
fn sandboxed(ffmpeg: &Path, input: &Path) -> std::io::Result<Option<std::process::Command>> {
    use std::os::unix::process::CommandExt;
    let found = std::path::absolute(ffmpeg)?;
    let real = found.canonicalize()?;
    let input = input.canonicalize()?;
    let libs = prefix_dirs(&found, &real, home().as_deref());
    let Some(rules) = landlock::Ruleset::for_ffmpeg(&real, &libs, &input)? else {
        return Ok(None);
    };
    let mut cmd = std::process::Command::new(&found);
    // SAFETY: the closure only makes syscalls (open, landlock_add_rule,
    // close, prctl, landlock_restrict_self) on data prepared before the
    // fork; nothing allocates or locks.
    unsafe {
        cmd.pre_exec(move || rules.restrict_self());
    }
    Ok(Some(cmd))
}

/// Linux Landlock through its three syscalls (libc), no extra crate.
/// <https://docs.kernel.org/userspace-api/landlock.html>
#[cfg(target_os = "linux")]
mod landlock {
    use std::ffi::CString;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;
    use std::sync::Arc;

    const CREATE_RULESET_VERSION: u32 = 1;
    const RULE_PATH_BENEATH: libc::c_int = 1;

    const EXECUTE: u64 = 1 << 0;
    const WRITE_FILE: u64 = 1 << 1;
    const READ_FILE: u64 = 1 << 2;
    const READ_DIR: u64 = 1 << 3;
    /// Every file system right of ABI 1 (bits 0..=12).
    const FS_V1: u64 = (1 << 13) - 1;
    const REFER: u64 = 1 << 13; // ABI 2
    const TRUNCATE: u64 = 1 << 14; // ABI 3
    const IOCTL_DEV: u64 = 1 << 15; // ABI 5
    const NET_BIND_TCP: u64 = 1 << 0; // ABI 4
    const NET_CONNECT_TCP: u64 = 1 << 1;
    const SCOPE_ABSTRACT_UNIX: u64 = 1 << 0; // ABI 6
    const SCOPE_SIGNAL: u64 = 1 << 1;

    #[repr(C)]
    struct RulesetAttr {
        handled_access_fs: u64,
        handled_access_net: u64,
        scoped: u64,
    }

    #[repr(C, packed)]
    struct PathBeneathAttr {
        allowed_access: u64,
        parent_fd: i32,
    }

    /// Directories ffmpeg loads itself and its libraries from.
    const SYSTEM: &[&str] = &[
        "/usr",
        "/lib",
        "/lib64",
        "/bin",
        "/etc",
        "/opt",
        "/nix/store",
        "/gnu/store",
    ];

    /// A ruleset ready before the fork; the child adds its own `/proc/self`
    /// (opened in the parent it would name the parent) and enforces it.
    #[derive(Clone)]
    pub struct Ruleset {
        fd: Arc<OwnedFd>,
    }

    impl Ruleset {
        /// The rules for one ffmpeg run, or `None` when the kernel has no
        /// Landlock (or it is turned off).
        pub fn for_ffmpeg(
            ffmpeg: &Path,
            libs: &[std::path::PathBuf],
            input: &Path,
        ) -> std::io::Result<Option<Ruleset>> {
            // SAFETY: the documented ABI probe: null attributes, size 0.
            let abi = unsafe {
                libc::syscall(
                    libc::SYS_landlock_create_ruleset,
                    std::ptr::null::<RulesetAttr>(),
                    0usize,
                    CREATE_RULESET_VERSION,
                )
            };
            if abi < 1 {
                return Ok(None);
            }
            let mut fs = FS_V1;
            if abi >= 2 {
                fs |= REFER;
            }
            if abi >= 3 {
                fs |= TRUNCATE;
            }
            if abi >= 5 {
                fs |= IOCTL_DEV;
            }
            let attr = RulesetAttr {
                handled_access_fs: fs,
                handled_access_net: if abi >= 4 {
                    NET_BIND_TCP | NET_CONNECT_TCP
                } else {
                    0
                },
                scoped: if abi >= 6 {
                    SCOPE_ABSTRACT_UNIX | SCOPE_SIGNAL
                } else {
                    0
                },
            };
            // The kernel takes the struct up to the fields its ABI knows.
            let size = match abi {
                1..=3 => 8usize,
                4 | 5 => 16,
                _ => std::mem::size_of::<RulesetAttr>(),
            };
            // SAFETY: attr outlives the call; size is within the struct.
            let fd = unsafe { libc::syscall(libc::SYS_landlock_create_ruleset, &attr, size, 0u32) };
            if fd < 0 {
                return Err(std::io::Error::last_os_error());
            }
            // SAFETY: a fresh descriptor the kernel just returned, ours alone.
            let set = unsafe { OwnedFd::from_raw_fd(fd as i32) };
            for dir in SYSTEM {
                add(&set, Path::new(dir), EXECUTE | READ_FILE | READ_DIR)?;
            }
            for dir in libs {
                add(&set, dir, EXECUTE | READ_FILE | READ_DIR)?;
            }
            add(&set, ffmpeg, EXECUTE | READ_FILE)?;
            add(&set, Path::new("/dev/urandom"), READ_FILE)?;
            // glibc and some libraries read the CPU layout; nothing personal.
            add(&set, Path::new("/sys/devices/system"), READ_FILE | READ_DIR)?;
            let null = READ_FILE | WRITE_FILE | if abi >= 3 { TRUNCATE } else { 0 };
            add(&set, Path::new("/dev/null"), null)?;
            add(&set, input, READ_FILE)?;
            Ok(Some(Ruleset { fd: Arc::new(set) }))
        }

        /// In the forked child: its own `/proc/self` readable, no new
        /// privileges, then the rules.
        pub fn restrict_self(&self) -> std::io::Result<()> {
            // SAFETY: plain syscalls on a static path and open descriptors.
            unsafe {
                let me = libc::open(
                    c"/proc/self".as_ptr(),
                    libc::O_PATH | libc::O_CLOEXEC | libc::O_DIRECTORY,
                );
                if me >= 0 {
                    let rule = PathBeneathAttr {
                        allowed_access: READ_FILE | READ_DIR,
                        parent_fd: me,
                    };
                    libc::syscall(
                        libc::SYS_landlock_add_rule,
                        self.fd.as_raw_fd(),
                        RULE_PATH_BENEATH,
                        &rule,
                        0u32,
                    );
                    libc::close(me);
                }
                if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::syscall(libc::SYS_landlock_restrict_self, self.fd.as_raw_fd(), 0u32) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        }
    }

    /// Allows `access` beneath `path` (a file takes only file rights). A
    /// path that doesn't exist is left out.
    fn add(set: &OwnedFd, path: &Path, mut access: u64) -> std::io::Result<()> {
        let Ok(meta) = std::fs::metadata(path) else {
            return Ok(());
        };
        if !meta.is_dir() {
            access &= EXECUTE | WRITE_FILE | READ_FILE | TRUNCATE;
        }
        let c = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
        // SAFETY: a valid C string; O_PATH opens no content.
        let raw = unsafe { libc::open(c.as_ptr(), libc::O_PATH | libc::O_CLOEXEC) };
        if raw < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: a fresh descriptor, ours alone.
        let parent = unsafe { OwnedFd::from_raw_fd(raw) };
        let rule = PathBeneathAttr {
            allowed_access: access,
            parent_fd: parent.as_raw_fd(),
        };
        // SAFETY: rule outlives the call; both descriptors are open.
        let r = unsafe {
            libc::syscall(
                libc::SYS_landlock_add_rule,
                set.as_raw_fd(),
                RULE_PATH_BENEATH,
                &rule,
                0u32,
            )
        };
        if r != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    /// The ffmpeg on PATH. Without one these tests can't check anything:
    /// they pass with a note, or fail with `SOKKI_REQUIRE_FFMPEG=1`.
    fn ffmpeg() -> Option<PathBuf> {
        let found = find("ffmpeg");
        if found.is_none() {
            assert!(
                std::env::var("SOKKI_REQUIRE_FFMPEG").as_deref() != Ok("1"),
                "SOKKI_REQUIRE_FFMPEG=1 but no ffmpeg on PATH"
            );
            eprintln!("ffmpeg not installed; skipped");
        }
        found
    }

    /// Whether this machine has the sandbox (sandbox-exec, Landlock). Tests
    /// of the sandbox itself skip without it, or fail with
    /// `SOKKI_REQUIRE_FFMPEG=1`.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn sandbox_here(ff: &Path) -> bool {
        #[cfg(target_os = "macos")]
        let here = Path::new(SANDBOX_EXEC).is_file();
        #[cfg(target_os = "linux")]
        let here = matches!(sandboxed(ff, ff), Ok(Some(_)));
        let _ = ff;
        if !here {
            assert!(
                std::env::var("SOKKI_REQUIRE_FFMPEG").as_deref() != Ok("1"),
                "SOKKI_REQUIRE_FFMPEG=1 but no sandbox on this machine"
            );
            eprintln!("no sandbox here; skipped");
        }
        here
    }

    fn tmp(name: &str) -> PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d =
            std::env::temp_dir().join(format!("sokki-ffmpeg-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    /// A 1 s tone in `path`'s format, made by ffmpeg itself (no sandbox).
    fn tone(ffmpeg: &Path, path: &Path) {
        let mut c = Command::new(ffmpeg);
        c.args(["-nostdin", "-loglevel", "error", "-y", "-f", "lavfi"])
            .args(["-i", "sine=frequency=440:duration=1"]);
        // FLV takes only some sample rates; 3gp's default encoder (AMR)
        // isn't in every ffmpeg build.
        match path.extension().and_then(|e| e.to_str()) {
            Some("flv") => {
                c.args(["-ar", "44100", "-c:a", "aac"]);
            }
            Some("3gp") => {
                c.args(["-c:a", "aac"]);
            }
            _ => {}
        }
        let st = c.arg(path).status().unwrap();
        assert!(st.success(), "making {}", path.display());
    }

    /// Runs the guarded ffmpeg on `input` to 16 kHz WAV, as `sokki
    /// transcribe` does: into its own folder (macOS, Windows) or to stdout
    /// (Linux).
    fn decode(ffmpeg: &Path, input: &Path) -> bool {
        let out = tmp("out");
        let wav = out.join("audio.wav");
        #[cfg(target_os = "macos")]
        let mut cmd = command(ffmpeg, input, &out).unwrap();
        #[cfg(target_os = "linux")]
        let mut cmd = command(ffmpeg, input).unwrap();
        #[cfg(windows)]
        let mut cmd = {
            let mut c = Command::new(ffmpeg);
            c.args(input_args(input));
            c
        };
        cmd.args(["-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"]);
        let bytes = if cfg!(target_os = "linux") {
            let o = cmd.args(["-f", "wav", "-"]).output().unwrap();
            if o.status.success() {
                o.stdout.len()
            } else {
                0
            }
        } else {
            let ok = cmd.arg(&wav).status().unwrap().success();
            if ok {
                std::fs::metadata(&wav).map_or(0, |m| m.len() as usize)
            } else {
                0
            }
        };
        let _ = std::fs::remove_dir_all(&out);
        bytes > 1000
    }

    #[test]
    fn everyday_files_still_decode() {
        let Some(ff) = ffmpeg() else { return };
        let dir = tmp("ok");
        for ext in [
            "m4a", "mp3", "ogg", "opus", "wav", "flac", "mp4", "mov", "3gp", "mkv", "webm", "aiff",
            "caf", "aac", "wma", "avi", "ts", "mts", "mpg", "flv", "wv", "au", "ac3", "tta", "nut",
            "rm", "loas",
        ] {
            let f = dir.join(format!("tone.{ext}"));
            tone(&ff, &f);
            assert!(decode(&ff, &f), "{ext} no longer decodes");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A concat list named like a voice message would read the file next to
    /// it; it must not decode.
    #[test]
    fn a_list_cannot_read_another_file() {
        let Some(ff) = ffmpeg() else { return };
        let dir = tmp("list");
        tone(&ff, &dir.join("other.wav"));
        let list = dir.join("message.m4a");
        std::fs::write(&list, "ffconcat version 1.0\nfile 'other.wav'\n").unwrap();
        assert!(!decode(&ff, &list), "the list read other.wav");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_playlist_cannot_reach_the_network() {
        let Some(ff) = ffmpeg() else { return };
        let dir = tmp("hls");
        let list = dir.join("message.m3u8");
        std::fs::write(
            &list,
            "#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXTINF:1,\nhttp://127.0.0.1:9/a.ts\n#EXT-X-ENDLIST\n",
        )
        .unwrap();
        assert!(!decode(&ff, &list));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The sandbox alone, without the allowlists: ffmpeg told to read a
    /// concat list still reads nothing but the list, and writes nowhere.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn the_sandbox_reads_only_the_input() {
        let Some(ff) = ffmpeg() else { return };
        if !sandbox_here(&ff) {
            return;
        }
        let dir = tmp("sandbox");
        let other = dir.join("other.wav");
        tone(&ff, &other);
        let list = dir.join("list.txt");
        std::fs::write(&list, "file 'other.wav'\n").unwrap();
        let out = tmp("sandbox-out");
        let bare = |input: &Path| {
            #[cfg(target_os = "macos")]
            let mut c = sandboxed(&ff, input, &out).unwrap();
            #[cfg(target_os = "linux")]
            let mut c = sandboxed(&ff, input)
                .unwrap()
                .expect("no Landlock on this kernel");
            c.args(["-nostdin", "-hide_banner", "-loglevel", "error"]);
            c
        };
        // Unsandboxed, this list decodes (other.wav sits next to it).
        let plain = Command::new(&ff)
            .args(["-nostdin", "-loglevel", "error", "-f", "concat", "-i"])
            .arg(&list)
            .args(["-f", "wav", "-"])
            .output()
            .unwrap();
        assert!(plain.status.success() && plain.stdout.len() > 1000);
        let boxed = bare(&list)
            .args(["-f", "concat", "-i"])
            .arg(&list)
            .args(["-f", "wav", "-"])
            .output()
            .unwrap();
        assert!(
            !boxed.status.success(),
            "ffmpeg read other.wav inside the sandbox"
        );
        // Reading the input is fine; writing next to it is not.
        let escaped = dir.join("escaped.wav");
        let st = bare(&other)
            .arg("-i")
            .arg(&other)
            .arg("-y")
            .arg(&escaped)
            .status()
            .unwrap();
        assert!(
            !st.success() && !escaped.exists(),
            "ffmpeg wrote outside its folder"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&out);
    }

    /// A launcher that looks at its own name (a link in another folder,
    /// like Homebrew's or a version manager's) is run by that name, and its
    /// target's prefix is readable.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn ffmpeg_runs_from_the_path_it_was_found_at() {
        let Some(ff) = ffmpeg() else { return };
        let dir = tmp("link");
        let link = dir.join("bin").join("ffmpeg");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(ff.canonicalize().unwrap(), &link).unwrap();
        let f = dir.join("tone.m4a");
        tone(&ff, &f);
        assert!(decode(&link, &f), "a linked ffmpeg no longer decodes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn find_skips_files_that_cannot_run() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tmp("find");
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("tool"), "data").unwrap();
        std::fs::write(b.join("tool"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(b.join("tool"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::join_paths([&a, &b]).unwrap();
        let found = find_in("tool", &path);
        assert_eq!(found, Some(b.join("tool")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_refused_format_is_named_as_such() {
        let e = failure("x.txt", b"[in#0] Format not on whitelist 'mov'\n").to_string();
        assert!(
            e.contains("not in an audio or video format") && e.contains("m4a"),
            "{e}"
        );
        let e = failure("x.m4a", b"Protocol 'http' not on whitelist 'file'!\n").to_string();
        assert!(e.contains("points at other files"), "{e}");
        let e = failure("x.m4a", b"Invalid data found\n").to_string();
        assert!(e.starts_with("could not read audio from x.m4a"), "{e}");
    }

    /// A prefix in the home folder (`~/.local`, `~/bin`'s `~`) opens
    /// nothing; one elsewhere opens its library folders.
    #[test]
    fn home_prefixes_open_nothing() {
        let home = tmp("home");
        for d in [
            ".local/bin",
            ".local/lib",
            ".local/share",
            "bin",
            "lib",
            "tools/x/bin",
            "tools/x/lib",
        ] {
            std::fs::create_dir_all(home.join(d)).unwrap();
        }
        let none = |p: &str| prefix_dirs(&home.join(p), &home.join(p), Some(&home));
        assert!(none(".local/bin/ffmpeg").is_empty());
        assert!(none("bin/ffmpeg").is_empty());
        // Two levels down is a prefix of its own (a tool's install folder).
        assert_eq!(none("tools/x/bin/ffmpeg"), vec![home.join("tools/x/lib")]);
        let other = tmp("prefix");
        std::fs::create_dir_all(other.join("bin")).unwrap();
        std::fs::create_dir_all(other.join("lib")).unwrap();
        std::fs::create_dir_all(other.join("share/doc")).unwrap();
        let f = other.join("bin/ffmpeg");
        assert_eq!(prefix_dirs(&f, &f, Some(&home)), vec![other.join("lib")]);
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&other);
    }

    /// A launcher (here a shell script) runs without the sandbox, but the
    /// allowlists still hold.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn a_launcher_runs_with_the_allowlists_alone() {
        use std::os::unix::fs::PermissionsExt;
        let Some(ff) = ffmpeg() else { return };
        let dir = tmp("launcher");
        let sh = dir.join("bin").join("ffmpeg");
        std::fs::create_dir_all(sh.parent().unwrap()).unwrap();
        std::fs::write(&sh, format!("#!/bin/sh\nexec '{}' \"$@\"\n", ff.display())).unwrap();
        std::fs::set_permissions(&sh, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!native(&sh) && native(&ff.canonicalize().unwrap()));
        let f = dir.join("tone.m4a");
        tone(&ff, &f);
        assert!(decode(&sh, &f), "a launcher no longer decodes");
        tone(&ff, &dir.join("other.wav"));
        let list = dir.join("message.m4a");
        std::fs::write(&list, "ffconcat version 1.0\nfile 'other.wav'\n").unwrap();
        assert!(
            !decode(&sh, &list),
            "the list read other.wav through the launcher"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The everyday case must not quietly lose the sandbox: the ffmpeg on
    /// PATH starts in it, and on macOS `command` wraps it in sandbox-exec.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn the_installed_ffmpeg_runs_sandboxed() {
        let Some(ff) = ffmpeg() else { return };
        if !sandbox_here(&ff) {
            return;
        }
        let dir = tmp("installed");
        let f = dir.join("tone.wav");
        tone(&ff, &f);
        #[cfg(target_os = "macos")]
        {
            assert!(starts(sandboxed(&ff, &f, &dir).unwrap()));
            let cmd = command(&ff, &f, &dir).unwrap();
            assert_eq!(cmd.get_program(), SANDBOX_EXEC);
        }
        #[cfg(target_os = "linux")]
        assert!(starts(
            sandboxed(&ff, &f)
                .unwrap()
                .expect("no Landlock on this kernel")
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A sandbox that can't be set up (here: no descriptors left) means
    /// plain ffmpeg, not a failed transcription.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn a_sandbox_that_cannot_be_set_up_falls_back() {
        let ff = PathBuf::from("/usr/bin/true");
        let cmd = pick(&ff, "the sandbox", || {
            Err(std::io::Error::from_raw_os_error(libc::EMFILE))
        });
        assert_eq!(cmd.get_program(), ff.as_os_str());
        assert_eq!(cmd.get_args().count(), 0);
        let cmd = pick(&ff, "the sandbox", || Ok(None));
        assert_eq!(cmd.get_program(), ff.as_os_str());
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn universal_binaries_count_as_programs() {
        let dir = tmp("magic");
        for (name, magic) in [
            ("fat", [0xca, 0xfe, 0xba, 0xbe]),
            ("fat64", [0xca, 0xfe, 0xba, 0xbf]),
        ] {
            std::fs::write(dir.join(name), magic).unwrap();
            assert!(native(&dir.join(name)), "{name}");
        }
        std::fs::write(dir.join("script"), b"#!/bin/sh\n").unwrap();
        assert!(!native(&dir.join("script")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
