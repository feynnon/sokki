//! Updates (Sokki build only).
//!
//! A minute after launch, after the Mac wakes and then every hour, the app asks the update feed
//! (`plugins.updater` in brands/sokki/tauri.conf.json) for a newer release and
//! downloads it in the background; the download's signature is checked against
//! the public key in the config. Then it installs by itself as soon as nothing
//! records or is processed and the window has been left alone for a while
//! (checked every minute); until then the footer
//! offers "Update now" (`get_ready_update`, `update_now`).
//!
//! Until 8 Dec 2026 it installed only after the first login of the day, so
//! Macs ran up to a day behind while we released 5-10 times a day
//! (docs/research/update-lag-2026-12.md). Robin: "Können wir nicht mehrmals
//! am Tag einfach Sokki updaten? Wenn einfach gerade keine dictation oder
//! meeting recording am Start ist?"
//!
//! Installing replaces the app's bundle and starts the new version in the
//! background; the window comes back as it was. On Windows the download is
//! the signed NSIS installer (`windows-x86_64` in the feed, written by
//! scripts/windows/build-release.sh); tauri-plugin-updater runs it with
//! `/S /R /UPDATE` (`plugins.updater.windows.installMode` "quiet": no window,
//! a per-user install needs no admin) and exits, and the installer starts
//! Sokki again when it is done. Until 22 Dec 2026 Windows never updated
//! itself: the check gave up for want of an .app bundle (feynnon/sokki#2).
//! Nothing is installed while a dictation or meeting records, a meeting is
//! processed, setup runs, or within 10 minutes of Sokki's window being in
//! front.
//!
//! Security: only an update whose minisign signature matches the public key
//! built into the app (`plugins.updater.pubkey`) is installed; `download`
//! refuses anything else, and the bytes installed are the bytes checked
//! (their SHA-256 is compared again when they are read back from disk). The
//! feed decides only which signed file to fetch: no path, argument or
//! command comes from it. The installer's arguments are the plugin's fixed
//! ones plus Sokki's own start arguments, quoted by the plugin; nothing goes
//! through a shell.
//!
//! The feed is a release's `latest.json`, written by `scripts/release.sh`,
//! asked through sokki.org/update/latest.json (which counts the check, see
//! website-counter/README.md) and straight from GitHub if that fails.
//! There is no override at run time: a test build that needs its own feed
//! sets `plugins.updater.endpoints` (and its own key) at build time, as the
//! Windows probe does (scripts/windows/windows-app.yml).

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::Context;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::managers::audio::AudioRecordingManager;
use crate::meeting::store::{MeetingStatus, MeetingStore};
use crate::meeting::MeetingManager;
use crate::settings;

const FIRST_CHECK: Duration = Duration::from_secs(60);
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
/// While an update waits for a recording or processing to end.
const IDLE_POLL: Duration = Duration::from_secs(60);
/// Roughly how long Sokki is gone while an update installs and restarts.
#[cfg(not(target_os = "windows"))]
const DOWNTIME_SECONDS: u32 = 10;
/// Windows runs an installer in between (not measured on office PCs yet).
#[cfg(target_os = "windows")]
const DOWNTIME_SECONDS: u32 = 60;

/// A downloaded, verified update waiting to be installed.
struct Ready {
    update: Update,
    file: PathBuf,
    /// SHA-256 of the bytes whose signature `download` checked.
    sha256: [u8; 32],
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).into()
}

/// The update's bytes from disk, only if they are still the ones whose
/// signature was checked.
fn read_verified(r: &Ready) -> anyhow::Result<Vec<u8>> {
    check_file(&r.file, &r.sha256)
}

fn check_file(file: &std::path::Path, sum: &[u8; 32]) -> anyhow::Result<Vec<u8>> {
    let bytes = std::fs::read(file).context("reading the update")?;
    if &sha256(&bytes) != sum {
        anyhow::bail!("the downloaded update changed on disk; not installing it");
    }
    Ok(bytes)
}

fn ready() -> &'static Mutex<Option<Ready>> {
    static READY: OnceLock<Mutex<Option<Ready>>> = OnceLock::new();
    READY.get_or_init(|| Mutex::new(None))
}

/// One check or download at a time.
fn fetching() -> &'static tauri::async_runtime::Mutex<()> {
    static FETCHING: OnceLock<tauri::async_runtime::Mutex<()>> = OnceLock::new();
    FETCHING.get_or_init(|| tauri::async_runtime::Mutex::new(()))
}

/// What the footer shows: the new version and how long Sokki will be away.
#[derive(Serialize, Type, Clone)]
pub struct ReadyUpdate {
    pub version: String,
    pub seconds: u32,
}

pub fn start(app: &AppHandle) {
    load_failed_install(app);
    // The verdict on a failed update falls in the loop below.
    let _ = crate::window_frame::comeback(app);
    // Downloads from earlier runs: nothing is ready yet in this one.
    if let Ok(dir) = app.path().app_cache_dir() {
        let _ = std::fs::remove_dir_all(dir.join("updates"));
    }
    #[cfg(target_os = "windows")]
    {
        let name = app.package_info().name.clone();
        std::thread::spawn(move || remove_installer_copies(&name));
    }
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        let mut minute: u64 = 0;
        let mut last_tick = std::time::SystemTime::now();
        // The last scan's answer, and how many scans in a row found no
        // installer: one empty scan (a process it couldn't open) is no end.
        let mut installing = false;
        let mut empty_scans: u32 = 0;
        loop {
            // The loop's sleep stops while the Mac sleeps, the wall clock
            // doesn't: a gap means it just woke up, so ask the feed now
            // instead of up to an hour later.
            let now = std::time::SystemTime::now();
            if woke_up(now.duration_since(last_tick).unwrap_or_default()) {
                log::info!("Update: the Mac woke up, checking now");
                minute = 0;
            }
            last_tick = now;
            if window_in_front(&a) {
                note_window_used();
            }
            // One rule: while any of Sokki's installers runs, or the verdict
            // on the last one waits, nothing is fetched or installed, so two
            // never run at once and a failed version isn't fetched again
            // before it is held. Scanned only when it matters.
            let pending = crate::window_frame::verdict_pending();
            let on = enabled(&a);
            // While one ran at the last scan, every minute, so the hold
            // clears soon after it ends.
            if pending || installing || (on && (lock_ready().is_some() || check_due(minute))) {
                let name = a.package_info().name.clone();
                let scan = tauri::async_runtime::spawn_blocking(move || installer_running(&name))
                    .await
                    .ok()
                    .flatten();
                if scan.is_none() {
                    log::warn!("Update: no installer scan this minute; the hold stays");
                }
                (installing, empty_scans) = after_scan(installing, empty_scans, scan);
            }
            if let Some(version) = crate::window_frame::settle_verdict(&a, empty_scans < 3) {
                note_failed_install(&a, version);
            }
            let held = installing || crate::window_frame::verdict_pending();
            INSTALL_HELD.store(held, std::sync::atomic::Ordering::Relaxed);
            if on && !held {
                if check_due(minute) {
                    if let Err(e) = fetch(&a).await {
                        log::warn!("Update: {e:#}");
                    }
                }
                let ready = lock_ready().as_ref().map(|r| r.update.version.clone());
                if let Some(version) = ready {
                    // Every tick, so its clock resets whenever no such work
                    // runs; once a tick, off the async workers (the Windows
                    // process scan blocks). A failed scan counts as work,
                    // with the same hour's cap.
                    let b = a.clone();
                    let what = tauri::async_runtime::spawn_blocking(move || running_work(&b))
                        .await
                        .unwrap_or_else(|e| {
                            log::warn!("Update: process scan failed: {e}");
                            Some("the process scan failed")
                        });
                    let work = held_by_running_work(what);
                    let waits = busy(&a)
                        .or_else(|| transcribing(&a))
                        .or_else(|| {
                            window_recently_used(lock_window_used().map(|t| t.elapsed()))
                                .then_some("Sokki's window is in use")
                        })
                        .or(work)
                        .or_else(|| failed_recently(&version));
                    match waits {
                        Some(what) => log::debug!("Update: {version} waits, {what}"),
                        // Nobody asked: Sokki comes back without taking focus.
                        None => {
                            if let Err(e) = install_and_restart(&a, false) {
                                log::warn!("Update: {e:#}");
                            }
                        }
                    }
                }
            }
            minute += 1;
            tokio::time::sleep(IDLE_POLL).await;
        }
    });
}

/// Whether `gap` of wall-clock time between two loop minutes means the Mac
/// slept in between.
fn woke_up(gap: Duration) -> bool {
    gap > 5 * IDLE_POLL
}

/// Whether the update loop's `minute` asks the feed: the first one, then
/// every `CHECK_EVERY`.
fn check_due(minute: u64) -> bool {
    minute.is_multiple_of(CHECK_EVERY.as_secs() / IDLE_POLL.as_secs())
}

/// How long after Sokki's window was last in front an update waits before
/// it restarts Sokki: someone may be typing there, or reading an answer
/// Sokki is still writing (Robin, 8.12.: "können wir das nicht verhindern?").
const WINDOW_QUIET: Duration = Duration::from_secs(10 * 60);

fn window_used() -> &'static Mutex<Option<std::time::Instant>> {
    static USED: OnceLock<Mutex<Option<std::time::Instant>>> = OnceLock::new();
    USED.get_or_init(|| Mutex::new(None))
}

fn lock_window_used() -> Option<std::time::Instant> {
    *window_used().lock().unwrap_or_else(|e| e.into_inner())
}

/// The main window came to the front or left it (lib.rs `on_window_event`),
/// or is in front now.
pub fn note_window_used() {
    *window_used().lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
}

fn window_in_front(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false)
}

/// Whether the window was used `since` ago, close enough to wait.
fn window_recently_used(since: Option<Duration>) -> bool {
    since.is_some_and(|d| d < WINDOW_QUIET)
}

fn enabled(app: &AppHandle) -> bool {
    settings::update_checks_effectively_enabled(&settings::get_settings(app))
}

/// Downloads a newer release, if there is one and it isn't downloaded yet.
/// Returns whether an update is ready.
async fn fetch(app: &AppHandle) -> anyhow::Result<bool> {
    let _one = fetching().lock().await;
    crate::usage::count(app, crate::usage::Count::UpdateCheck);
    let builder = app.updater_builder();
    #[cfg(target_os = "windows")]
    let builder = {
        let a = app.clone();
        builder.on_before_exit(move || before_installer(&a))
    };
    let Some(update) = builder.build()?.check().await? else {
        log::info!("Update: {} is the newest", app.package_info().version);
        // A failed version was withdrawn: nothing left to say.
        crate::notices::clear(app, crate::notices::NoticeSource::Update);
        return Ok(false);
    };
    let version = update.version.clone();
    if lock_ready()
        .as_ref()
        .is_some_and(|r| r.update.version == version)
    {
        return Ok(true);
    }
    can_install(&version)?;
    if let Some(why) = failed_recently(&version) {
        log::info!("Update: {version} waits, {why}");
        return Ok(false);
    }
    log::info!("Update: downloading {version}");
    // `download` checks the minisign signature against the built-in key and
    // fails on a mismatch.
    let bytes = update.download(|_, _| {}, || {}).await?;
    let sha256 = sha256(&bytes);
    let dir = app.path().app_cache_dir()?.join("updates");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(download_name(&version, std::env::consts::OS));
    std::fs::write(&file, &bytes).context("saving the update")?;
    // Older downloads go only once this one is ready, so "Update now" never
    // finds the ready update's file deleted under it.
    let old = lock_ready().replace(Ready {
        update,
        file: file.clone(),
        sha256,
    });
    if let Some(old) = old.filter(|o| o.file != file) {
        let _ = std::fs::remove_file(&old.file);
    }
    *work_seen().lock().unwrap_or_else(|e| e.into_inner()) = None;
    log::info!("Update: {version} is ready");
    // A newer version than the one that failed is on its way.
    crate::notices::clear(app, crate::notices::NoticeSource::Update);
    let _ = app.emit("update-ready", ());
    Ok(true)
}

/// The newer version that is downloaded and may be installed (readiness):
/// none while an installer may still run or this version failed lately.
pub fn ready_version() -> Option<String> {
    if install_held() {
        return None;
    }
    lock_ready()
        .as_ref()
        .filter(|r| failed_recently(&r.update.version).is_none())
        .map(|r| r.update.version.clone())
}

/// The update the footer offers, while nothing keeps it from installing.
#[tauri::command]
#[specta::specta]
pub fn get_ready_update(app: AppHandle) -> Option<ReadyUpdate> {
    if busy(&app).is_some() || install_held() {
        return None;
    }
    if lock_ready()
        .as_ref()
        .is_some_and(|r| failed_recently(&r.update.version).is_some())
    {
        return None;
    }
    lock_ready().as_ref().map(|r| ReadyUpdate {
        version: r.update.version.clone(),
        seconds: DOWNTIME_SECONDS,
    })
}

/// "Update now" from `sokki doctor --fix`: says at once whether it can
/// install, then installs a moment later, so the doctor gets its answer
/// before the app quits.
pub fn update_soon(app: AppHandle) -> Result<(), String> {
    if let Some(what) = busy(&app) {
        return Err(format!("not now: {what}"));
    }
    if install_held() {
        return Err("not now: an installer of Sokki may still run".into());
    }
    let version = lock_ready().as_ref().map(|r| r.update.version.clone());
    let Some(version) = version else {
        return Err("no update is downloaded".into());
    };
    if let Some(why) = failed_recently(&version) {
        return Err(format!("not now: {why}"));
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        if let Err(e) = update_now(app) {
            log::warn!("Update from the doctor: {e}");
        }
    });
    Ok(())
}

/// "Update now": installs the downloaded update and restarts into it.
#[tauri::command]
#[specta::specta]
pub fn update_now(app: AppHandle) -> Result<(), String> {
    if let Some(what) = busy(&app) {
        return Err(format!("not now: {what}"));
    }
    install_and_restart(&app, true).map_err(|e| format!("{e:#}"))
}

/// Whether this copy of Sokki can install `version` by itself; if not, the
/// person updates by hand and the error says why.
#[cfg(target_os = "windows")]
fn can_install(version: &str) -> anyhow::Result<()> {
    // The installer would put a portable copy into the normal install folder
    // instead of replacing it: it finds the portable folder only when it is
    // started from there.
    if crate::portable::is_portable() {
        anyhow::bail!("{version} is out; a portable Sokki is updated by hand");
    }
    // Installed for all users (Program Files) and running as a normal user:
    // the quiet installer would need an admin it can't ask for.
    let dir = std::env::current_exe()?
        .parent()
        .map(std::path::Path::to_path_buf)
        .context("install folder")?;
    if !writable(&dir) {
        anyhow::bail!("{version} is out; {} is not writable", dir.display());
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn can_install(version: &str) -> anyhow::Result<()> {
    let Some(bundle) = app_bundle() else {
        anyhow::bail!("{version} is out; this app is not in an .app bundle");
    };
    // Replacing the bundle needs write access to its folder; without it macOS
    // would ask for an admin password, so leave it to a manual update.
    if !writable(bundle.parent().unwrap_or(&bundle)) {
        anyhow::bail!("{version} is out; {} is not writable", bundle.display());
    }
    Ok(())
}

/// The file a downloaded update is kept in until it installs: the feed
/// serves an app archive for macOS and the NSIS installer for Windows.
fn download_name(version: &str, os: &str) -> String {
    match os {
        "windows" => format!("Sokki-{version}-x64-setup.exe"),
        _ => format!("Sokki-{version}.tar.gz"),
    }
}

/// Windows: the plugin writes the installer to a temp folder, calls
/// [`before_installer`], starts the installer and ends this process at once
/// (`std::process::exit`, so no `RunEvent::Exit`); the installer starts
/// Sokki again. Runs on the main thread: "Update now" is a sync command and
/// runs there already, the idle loop sends it there. `asked` ("Update now")
/// installs at once, without the idle loop's re-checks (busy, window in
/// use, running work, a failed version): the person chose. Either way the
/// window comes back as it was at quit (`window_frame::Comeback`), in
/// front if it had the focus.
#[cfg(target_os = "windows")]
fn install_and_restart(app: &AppHandle, asked: bool) -> anyhow::Result<()> {
    if asked {
        return install_now(app);
    }
    let a = app.clone();
    app.run_on_main_thread(move || {
        // Something may have started since the loop looked. Running work
        // outside the window the loop scanned this tick already.
        let waits = busy(&a)
            .or_else(|| transcribing(&a))
            .or_else(|| {
                window_recently_used(lock_window_used().map(|t| t.elapsed()))
                    .then_some("Sokki's window is in use")
            })
            .or_else(|| {
                let version = lock_ready().as_ref().map(|r| r.update.version.clone());
                version.and_then(|v| failed_recently(&v))
            });
        if let Some(what) = waits {
            log::info!("Update: waits, {what}");
            return;
        }
        if let Err(e) = install_now(&a) {
            log::warn!("Update: {e:#}");
        }
    })
    .context("main thread")
}

/// Returns only if the installer could not be started; the download is
/// then dropped and the next hourly check fetches it again, so a broken
/// installer isn't retried every minute.
#[cfg(target_os = "windows")]
fn install_now(app: &AppHandle) -> anyhow::Result<()> {
    // Never a second installer while one runs ("Update now" included);
    // the loop's scan of this minute, so no scan on the main thread.
    if install_held() {
        anyhow::bail!("an installer of Sokki may still run, or its verdict waits");
    }
    let Some(r) = lock_ready().take() else {
        anyhow::bail!("no update downloaded");
    };
    let bytes = read_verified(&r)?;
    // The watchdog first: without it a failed quiet install would leave
    // Sokki gone. No watchdog (PowerShell blocked), no install; the version
    // waits a day like a failed one.
    if let Err(e) = start_watchdog(&r.update.version) {
        log::warn!("Update: no watchdog, so no install: {e}");
        let _ = std::fs::remove_file(&r.file);
        note_failed_install(app, r.update.version.clone());
        return Err(e);
    }
    // The plugin keeps its own copy for the installer. Once it has written
    // that copy it calls `before_installer`, starts the installer and exits
    // whether or not the start worked (tauri-plugin-updater 2.10.1
    // updater.rs, `install_inner` for Windows: the `ShellExecuteW` result is
    // not checked), so an error here means nothing was stopped yet; a failed
    // start is the watchdog's to catch.
    let _ = std::fs::remove_file(&r.file);
    log::info!(
        "Update: installing {}; Sokki restarts when it is done",
        r.update.version
    );
    *installing().lock().unwrap_or_else(|e| e.into_inner()) = r.update.version.clone();
    if let Err(e) = r.update.install(bytes) {
        note_failed_install(app, r.update.version.clone());
        return Err(e.into());
    }
    Ok(())
}

/// A quiet installer that fails (a locked file, a full disk) never runs its
/// `/R` restart, and Sokki would stay gone without a word. This hidden
/// PowerShell waits while the installer (`<app>-<version>-installer.exe`,
/// named by the plugin) runs (see [`WATCHDOG`] for how long), then starts Sokki with
/// this start's arguments (`--start-hidden` from autostart, say) if it
/// isn't running. The script is a constant ([`WATCHDOG`]); Sokki's path,
/// arguments and the version reach it as environment variables, never
/// spliced into its text.
/// Started before the installer is written: if writing it fails, Sokki
/// keeps running and the watchdog, finding it running, does nothing.
#[cfg(target_os = "windows")]
fn start_watchdog(version: &str) -> anyhow::Result<()> {
    let exe = std::env::current_exe().context("own path")?;
    let exe = plain_exe_path(&exe.to_string_lossy());
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let args = serde_json::to_string(&args)?;
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-EncodedCommand",
        &encoded(WATCHDOG),
    ])
    .env("SOKKI_WATCHDOG_EXE", exe)
    .env("SOKKI_WATCHDOG_ARGS", args)
    .env("SOKKI_WATCHDOG_VERSION", version);
    meeting_core::cli_llm::no_window(&mut cmd);
    cmd.spawn().context("PowerShell")?;
    Ok(())
}

/// A script as PowerShell's `-EncodedCommand` takes it: base64 of UTF-16LE,
/// so no quoting of the command line is involved.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn encoded(script: &str) -> String {
    use base64::Engine;
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    base64::engine::general_purpose::STANDARD.encode(utf16)
}

/// `C:\x` for `\\?\C:\x`, `\\server\x` for `\\?\UNC\server\x`: the
/// form Get-Process reports and Start-Process takes.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn plain_exe_path(p: &str) -> String {
    if let Some(rest) = p.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        p.strip_prefix(r"\\?\").unwrap_or(p).to_string()
    }
}

/// The watchdog (see [`start_watchdog`]). The version is compared as plain
/// text, never as a pattern.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const WATCHDOG: &str = r#"
$exe = $env:SOKKI_WATCHDOG_EXE
# Plain string methods only, which PowerShell's Constrained Language Mode
# allows too.
$installer = '-' + $env:SOKKI_WATCHDOG_VERSION + '-installer'
# One argument quoted the way CommandLineToArgvW reads it back: backslashes
# double before a quote or the closing quote, quotes get a backslash.
function Quote([string]$a) {
  if ($a -ne '' -and $a -notmatch '[\s"]') { return $a }
  $out = '"'; $bs = 0
  foreach ($c in $a.ToCharArray()) {
    if ($c -eq [char]92) { $bs++; continue }
    if ($c -eq [char]34) { $out += ([string][char]92 * (2 * $bs + 1)) + [char]34 }
    else { $out += ([string][char]92 * $bs) + $c }
    $bs = 0
  }
  return $out + ([string][char]92 * (2 * $bs)) + [char]34
}
# Windows PowerShell 5.1 doesn't unroll a JSON array: unroll it here.
$argv = @(($env:SOKKI_WATCHDOG_ARGS | ConvertFrom-Json) | ForEach-Object { Quote $_ })
function Installing { [bool](Get-Process | Where-Object { $_.ProcessName.EndsWith($installer) }) }
# The installer may take a moment to start (a virus scan of the new file):
# wait for it up to 3 minutes; if it never came, Sokki starts then.
$end = (Get-Date).AddMinutes(3)
while ((Get-Date) -lt $end -and -not (Installing)) { Start-Sleep 1 }
# Then let it finish, up to 45 minutes. Never killed: ending it mid-copy
# could leave no sokki.exe at all. Still running then, it starts Sokki
# itself when it is done (/R).
$end = (Get-Date).AddMinutes(45)
while ((Get-Date) -lt $end -and (Installing)) { Start-Sleep 1 }
if (Installing) { exit }
# Sokki itself, not one of its workers (same sokki.exe, a --...-worker
# argument) that may still be ending.
function Running {
  [bool](Get-CimInstance Win32_Process -Filter "Name = 'sokki.exe'" |
    Where-Object { $_.ExecutablePath -eq $exe -and $_.CommandLine -notmatch '--[a-z-]+-worker' })
}
# A working installer left its mark (installer.nsi) and starts Sokki itself
# through Explorer, which may take a while (a virus scan of the new
# sokki.exe): give it 5 minutes, so Sokki isn't started twice. A failed one
# starts nothing: 5 seconds.
$mark = Join-Path (Split-Path $exe) 'update-installed'
$wait = 5
if (Test-Path -LiteralPath $mark) { $wait = 300 }
$end = (Get-Date).AddSeconds($wait)
while ((Get-Date) -lt $end -and -not (Running)) { Start-Sleep 1 }
# Start-Process reads -FilePath as a pattern: escape [ ] * ? and backticks.
$file = $exe -replace '([\[\]\*\?`])', '`$1'
if (-not (Running)) {
  if ($argv.Count -gt 0) { Start-Process -FilePath $file -ArgumentList $argv } else { Start-Process -FilePath $file }
}
"#;

/// Set by the update loop each minute: an installer of Sokki ran at its
/// last scan, or the verdict on a failed update still waits. Nothing
/// installs meanwhile, "Update now" included.
static INSTALL_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn install_held() -> bool {
    INSTALL_HELD.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether any of this app's update installers runs (Windows; elsewhere
/// there is none). The plugin names them `<app>-<version>-installer.exe`.
/// None: the process list couldn't be read.
pub fn installer_running(app_name: &str) -> Option<bool> {
    #[cfg(target_os = "windows")]
    return win::installer_runs(app_name);
    #[cfg(not(target_os = "windows"))]
    {
        let _ = app_name;
        Some(false)
    }
}

/// The loop's installer state after one scan (`None`: it failed): whether
/// an installer runs, and how many scans in a row found none. Only a scan
/// that worked and found none counts toward a verdict; a failed one starts
/// the count again and keeps the last answer.
fn after_scan(installing: bool, empty_scans: u32, scan: Option<bool>) -> (bool, u32) {
    match scan {
        Some(true) => (true, 0),
        Some(false) => (false, empty_scans.saturating_add(1)),
        None => (installing, 0),
    }
}

/// Whether a program's path is one of this app's update installers.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn is_installer_image(path: &str, app_name: &str) -> bool {
    let file = path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .to_lowercase();
    file.strip_prefix(&format!("{}-", app_name.to_lowercase()))
        .is_some_and(|rest| rest.ends_with("-installer.exe"))
}

/// The plugin's copies of earlier installers: it writes each into a kept
/// `%TEMP%\<app>-<version>-updater-*` folder and the process ends right
/// after starting it, so nothing removes it (tauri-plugin-updater 2.10.1,
/// `make_temp_dir` keeps the folder, `write_to_temp`). One still running
/// (the installer that just restarted Sokki) is locked and stays; one
/// younger than an hour may be an installer that hasn't started yet (a
/// virus scan) and stays too. Off the setup thread: %TEMP% can be large.
#[cfg(target_os = "windows")]
fn remove_installer_copies(app_name: &str) {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > Duration::from_secs(60 * 60));
        if old && is_installer_copy(&name, app_name) && e.path().is_dir() {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Whether a %TEMP% folder name is the plugin's for this app.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn is_installer_copy(name: &str, app_name: &str) -> bool {
    name.to_lowercase()
        .strip_prefix(&app_name.to_lowercase())
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|rest| rest.contains("-updater-"))
}

/// The version being installed, for [`before_installer`].
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn installing() -> &'static Mutex<String> {
    static V: OnceLock<Mutex<String>> = OnceLock::new();
    V.get_or_init(|| Mutex::new(String::new()))
}

/// What `RunEvent::Exit` does on Windows (lib.rs), once the installer is
/// written and about to start: nothing is stopped if writing it failed.
#[cfg(target_os = "windows")]
fn before_installer(app: &AppHandle) {
    let version = installing()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    crate::window_frame::note_at_quit_for_update(app, &version);
    crate::meeting::finalize_on_exit(app);
    crate::local_api::stop(app);
    crate::hooks::flush();
    app.cleanup_before_exit();
    // The plugin ends the process right after: these lines explain an update.
    log::logger().flush();
}

/// `asked`: the person pressed "Update now" in Sokki's window, so the new
/// version may come to the front. Either way the window comes back as it was
/// (`window_frame::Comeback`).
#[cfg(not(target_os = "windows"))]
fn install_and_restart(app: &AppHandle, asked: bool) -> anyhow::Result<()> {
    let Some(r) = lock_ready().take() else {
        anyhow::bail!("no update downloaded");
    };
    let bundle = app_bundle().context("not in an .app bundle")?;
    let bytes = read_verified(&r)?;
    r.update.install(bytes)?;
    let _ = std::fs::remove_file(&r.file);
    log::info!("Update: installed {}; restarting", r.update.version);
    // `open` once this process is gone, so the single-instance check lets the
    // new one start.
    let script = restart_script(std::process::id(), asked);
    std::process::Command::new("/bin/sh")
        .args(["-c", &script])
        .arg(&bundle)
        .spawn()
        .context("restart")?;
    app.exit(0);
    Ok(())
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
/// Waits for process `pid` to be gone, then starts the bundle in `$0`; with
/// `-g` (in the background) unless the person asked for the update.
fn restart_script(pid: u32, asked: bool) -> String {
    let background = if asked { "" } else { "-g " };
    format!("while kill -0 {pid} 2>/dev/null; do sleep 0.2; done; open {background}-a \"$0\"")
}

fn lock_ready() -> std::sync::MutexGuard<'static, Option<Ready>> {
    ready().lock().unwrap_or_else(|e| e.into_inner())
}

/// What keeps the app from updating now, if anything.
fn busy(app: &AppHandle) -> Option<&'static str> {
    if app.state::<Arc<AudioRecordingManager>>().is_recording() {
        return Some("dictating");
    }
    if app.state::<Arc<MeetingManager>>().is_recording() {
        return Some("a meeting is recording");
    }
    if !settings::get_settings(app).onboarding_completed {
        return Some("setup is running");
    }
    let processing = app.state::<Arc<MeetingStore>>().list().iter().any(|m| {
        matches!(
            m.status,
            MeetingStatus::Recording | MeetingStatus::Processing { .. }
        )
    });
    processing.then_some("a meeting is being processed")
}

/// What holds only an update nobody asked for: "Update now" may end a file
/// transcription, the person chose (on Windows the installer also ends its
/// worker).
fn transcribing(app: &AppHandle) -> Option<&'static str> {
    app.state::<Arc<crate::managers::transcription_jobs::TranscriptionJobManager>>()
        .is_busy()
        .then_some("a file is being transcribed")
}

/// How long Sokki leaves a version alone after its installer failed:
/// retrying every hour would quit Sokki every hour. It isn't downloaded
/// again until then, so "Update now" doesn't offer it either; the notice
/// says it tries again tomorrow.
const RETRY_FAILED_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// A version whose install failed, kept in the app's data folder so a
/// restart or reboot doesn't retry it before the day is over.
#[derive(Serialize, serde::Deserialize, Clone)]
struct FailedInstall {
    version: String,
    /// Unix seconds.
    at: u64,
}

const FAILED_FILE: &str = "update-failed.json";

fn failed_install() -> &'static Mutex<Option<FailedInstall>> {
    static FAILED: OnceLock<Mutex<Option<FailedInstall>>> = OnceLock::new();
    FAILED.get_or_init(|| Mutex::new(None))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The hold a failed install left, from an earlier run.
fn load_failed_install(app: &AppHandle) {
    let Ok(p) = crate::portable::resolve_app_data(app, FAILED_FILE) else {
        return;
    };
    let saved: Option<FailedInstall> = std::fs::read_to_string(p)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    *failed_install().lock().unwrap_or_else(|e| e.into_inner()) = saved;
}

/// `version` didn't install: say so, and hold it back for a day.
fn note_failed_install(app: &AppHandle, version: String) {
    log::warn!("Update: {version} didn't install; Sokki runs on as it was");
    // A download of that version isn't offered for the day either.
    {
        let mut ready = lock_ready();
        if ready.as_ref().is_some_and(|r| r.update.version == version) {
            if let Some(r) = ready.take() {
                let _ = std::fs::remove_file(&r.file);
            }
        }
    }
    crate::notices::raise(
        app,
        crate::notices::Notice::new(
            crate::notices::NoticeCode::UpdateFailed,
            crate::notices::NoticeSource::Update,
        )
        .with_detail(version.clone()),
    );
    let failed = FailedInstall {
        version,
        at: unix_now(),
    };
    if let (Ok(p), Ok(text)) = (
        crate::portable::resolve_app_data(app, FAILED_FILE),
        serde_json::to_string(&failed),
    ) {
        let _ = std::fs::write(p, text);
    }
    *failed_install().lock().unwrap_or_else(|e| e.into_inner()) = Some(failed);
}

fn failed_recently(version: &str) -> Option<&'static str> {
    let failed = failed_install().lock().unwrap_or_else(|e| e.into_inner());
    let f = failed.as_ref()?;
    let since = Duration::from_secs(unix_now().saturating_sub(f.at));
    holds_failed(&f.version, since, version).then_some("its install failed less than a day ago")
}

fn holds_failed(failed: &str, since: Duration, version: &str) -> bool {
    failed == version && since < RETRY_FAILED_AFTER
}

/// How long an update nobody asked for waits for work that runs outside the
/// window: a task hand-off (its result would be lost) and, on Windows, the
/// `sokki` command (a workflow, a hook, a terminal run, an AI app's MCP
/// server), since the installer ends every running sokki.exe. Then it
/// installs anyway: a hand-off can hang, and an AI app may keep its MCP
/// server open for days (it starts it again when it next needs it).
/// "Update now" doesn't wait: the person chose.
const WORK_WAIT: Duration = Duration::from_secs(60 * 60);

/// When the ready update first found such work running; cleared when it
/// stops and when a new update is ready.
fn work_seen() -> &'static Mutex<Option<std::time::Instant>> {
    static SEEN: OnceLock<Mutex<Option<std::time::Instant>>> = OnceLock::new();
    SEEN.get_or_init(|| Mutex::new(None))
}

/// What keeps a ready update from installing by itself, within `WORK_WAIT`.
fn held_by_running_work(what: Option<&'static str>) -> Option<&'static str> {
    let mut seen = work_seen().lock().unwrap_or_else(|e| e.into_inner());
    let Some(what) = what else {
        *seen = None;
        return None;
    };
    let since = seen.get_or_insert_with(std::time::Instant::now).elapsed();
    holds(since).then_some(what)
}

fn holds(since: Duration) -> bool {
    since < WORK_WAIT
}

fn running_work(app: &AppHandle) -> Option<&'static str> {
    if crate::commands::tasks::handing_off() {
        return Some("a task is being handed off");
    }
    #[cfg(target_os = "windows")]
    if crate::commands::workflows::sokki_bin(app).is_some_and(|bin| win::runs(&bin)) {
        return Some("the sokki command is running");
    }
    let _ = app;
    None
}

#[cfg(target_os = "windows")]
mod win {
    use std::path::Path;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::EnumProcesses;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    /// The plain path ([`super::plain_exe_path`]), lower case: how two
    /// paths of one file compare.
    fn plain(p: &str) -> String {
        super::plain_exe_path(p).to_lowercase()
    }

    /// Whether a process runs the program at `exe`.
    /// Unreadable process list: taken as running (the hold has its cap).
    pub fn runs(exe: &Path) -> bool {
        let want = plain(&exe.to_string_lossy());
        any_image(|p| plain(p) == want).unwrap_or(true)
    }

    /// Whether one of this app's update installers runs.
    pub fn installer_runs(app_name: &str) -> Option<bool> {
        any_image(|p| super::is_installer_image(p, app_name))
    }

    /// Whether any running program's path passes `pred`; None if the
    /// process list can't be read.
    fn any_image(pred: impl Fn(&str) -> bool) -> Option<bool> {
        let mut pids = vec![0u32; 4096];
        let mut bytes = 0u32;
        // A full buffer may have cut the list short: try a bigger one.
        loop {
            let size = (pids.len() * std::mem::size_of::<u32>()) as u32;
            // SAFETY: the buffer is local and its size in bytes is passed.
            if unsafe { EnumProcesses(pids.as_mut_ptr(), size, &mut bytes) }.is_err() {
                log::warn!("Update: the process list can't be read");
                return None;
            }
            if bytes < size || pids.len() >= 1 << 20 {
                break;
            }
            pids = vec![0u32; pids.len() * 2];
        }
        pids.truncate(bytes as usize / std::mem::size_of::<u32>());
        Some(pids.iter().any(|&pid| image(pid).is_some_and(|p| pred(&p))))
    }

    fn image(pid: u32) -> Option<String> {
        // SAFETY: the handle is closed below; the buffer is local.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            // Long enough for a long path (\\?\ paths reach 32767).
            let mut buf = vec![0u16; 32768];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                h,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            );
            let _ = CloseHandle(h);
            ok.ok()?;
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        }
    }
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
/// `/Applications/Sokki.app` for `/Applications/Sokki.app/Contents/MacOS/sokki`.
fn app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bundle = exe.parent()?.parent()?.parent()?.to_path_buf();
    (bundle.extension()? == "app").then_some(bundle)
}

fn writable(dir: &std::path::Path) -> bool {
    let probe = dir.join(format!(".sokki-update-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

#[cfg(test)]
mod tests {
    use super::{
        after_scan, check_due, check_file, download_name, encoded, holds, holds_failed,
        is_installer_copy, is_installer_image, plain_exe_path, restart_script, sha256,
        window_recently_used, woke_up, WATCHDOG,
    };
    use std::time::Duration;

    #[test]
    fn only_scans_that_worked_and_found_no_installer_count() {
        // Two empty scans, then one that failed: the count starts again.
        let (i, n) = after_scan(true, 0, Some(false));
        let (i, n) = after_scan(i, n, Some(false));
        assert_eq!((i, n), (false, 2));
        assert_eq!(after_scan(i, n, None), (false, 0));
        // A failed scan while an installer ran keeps it running.
        assert_eq!(after_scan(true, 0, None), (true, 0));
        assert_eq!(after_scan(false, 2, Some(true)), (true, 0));
        assert_eq!(after_scan(false, 2, Some(false)), (false, 3));
    }

    #[test]
    fn any_of_sokkis_installers_counts_as_installing() {
        let tmp = r"C:\Users\a\AppData\Local\Temp\Sokki-0.2.175-updater-x1";
        assert!(is_installer_image(
            &format!(r"{tmp}\Sokki-0.2.175-installer.exe"),
            "Sokki"
        ));
        assert!(is_installer_image(
            &format!(r"{tmp}\sokki-0.2.180-installer.exe"),
            "Sokki"
        ));
        assert!(!is_installer_image(r"C:\Program\Sokki\sokki.exe", "Sokki"));
        assert!(!is_installer_image(
            &format!(r"{tmp}\Other-1-installer.exe"),
            "Sokki"
        ));
    }

    #[test]
    fn only_the_plugins_installer_folders_are_cleaned() {
        assert!(is_installer_copy("Sokki-0.2.174-updater-a1B2c3", "Sokki"));
        assert!(!is_installer_copy("Sokki-notes", "Sokki"));
        assert!(!is_installer_copy("SokkiX-0.2.174-updater-a1", "Sokki"));
        assert!(!is_installer_copy("Other-0.2.174-updater-a1", "Sokki"));
    }

    #[test]
    fn the_watchdog_takes_its_data_from_the_environment_only() {
        for var in [
            "SOKKI_WATCHDOG_EXE",
            "SOKKI_WATCHDOG_ARGS",
            "SOKKI_WATCHDOG_VERSION",
        ] {
            assert!(WATCHDOG.contains(&format!("$env:{var}")), "{var}");
        }
        assert!(WATCHDOG.contains("ProcessName.EndsWith($installer)"));
        assert!(!WATCHDOG.contains("-like"));
        // It waits longer when the installer worked and restarts Sokki itself.
        assert!(WATCHDOG.contains("'update-installed'"));
        // "Hi" in UTF-16LE is 48 00 69 00.
        assert_eq!(encoded("Hi"), "SABpAA==");
    }

    #[test]
    fn an_update_changed_on_disk_is_not_installed() {
        let dir = std::env::temp_dir().join(format!("sokki-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("u.bin");
        std::fs::write(&file, b"signed bytes").unwrap();
        let sum = sha256(b"signed bytes");
        assert_eq!(check_file(&file, &sum).unwrap(), b"signed bytes");
        std::fs::write(&file, b"other bytes").unwrap();
        assert!(check_file(&file, &sum).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_watchdog_gets_paths_as_windows_tools_show_them() {
        assert_eq!(plain_exe_path(r"\\?\C:\S\sokki.exe"), r"C:\S\sokki.exe");
        assert_eq!(
            plain_exe_path(r"\\?\UNC\srv\share\sokki.exe"),
            r"\\srv\share\sokki.exe"
        );
        assert_eq!(plain_exe_path(r"C:\S\sokki.exe"), r"C:\S\sokki.exe");
    }

    #[test]
    fn a_failed_version_waits_a_day_and_a_newer_one_does_not() {
        let hour = Duration::from_secs(60 * 60);
        assert!(holds_failed("0.2.2", hour, "0.2.2"));
        assert!(!holds_failed("0.2.2", 24 * hour, "0.2.2"));
        assert!(!holds_failed("0.2.2", hour, "0.2.3"));
    }

    #[test]
    fn running_work_holds_an_update_for_an_hour_at_most() {
        assert!(holds(Duration::from_secs(0)));
        assert!(holds(Duration::from_secs(59 * 60)));
        assert!(!holds(Duration::from_secs(60 * 60)));
    }

    #[test]
    fn windows_keeps_the_installer_and_the_mac_the_app_archive() {
        assert_eq!(
            download_name("0.2.172", "windows"),
            "Sokki-0.2.172-x64-setup.exe"
        );
        assert_eq!(download_name("0.2.172", "macos"), "Sokki-0.2.172.tar.gz");
    }

    #[test]
    fn an_update_nobody_asked_for_restarts_in_the_background() {
        assert!(restart_script(7, false).ends_with("done; open -g -a \"$0\""));
        assert!(restart_script(7, true).ends_with("done; open -a \"$0\""));
    }

    #[test]
    fn checks_at_once_and_then_every_hour() {
        let due: Vec<u64> = (0..=180).filter(|m| check_due(*m)).collect();
        assert_eq!(due, vec![0, 60, 120, 180]);
    }

    #[test]
    fn waits_ten_minutes_after_the_window_was_in_front() {
        let min = |m: u64| Some(Duration::from_secs(m * 60));
        assert!(!window_recently_used(None), "never used: install");
        assert!(window_recently_used(min(0)), "in front now");
        assert!(window_recently_used(min(9)));
        assert!(!window_recently_used(min(10)), "quiet for 10 minutes");
    }

    #[test]
    fn a_sleep_is_noticed_and_a_normal_minute_is_not() {
        assert!(!woke_up(Duration::from_secs(61)));
        assert!(woke_up(Duration::from_secs(8 * 60 * 60)));
    }
}
