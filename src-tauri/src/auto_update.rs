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
//! background; the window comes back as it was. Nothing is installed while a
//! dictation or meeting records, a meeting is processed, setup runs, or
//! within 10 minutes of Sokki's window being in front.
//!
//! The feed is a release's `latest.json`, written by `scripts/release.sh`,
//! asked through sokki.org/update/latest.json (which counts the check, see
//! website-counter/README.md) and straight from GitHub if that fails.
//! `SOKKI_UPDATE_ENDPOINT` replaces the feed URL, for testing.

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
const DOWNTIME_SECONDS: u32 = 10;

/// A downloaded, verified update waiting to be installed.
struct Ready {
    update: Update,
    file: PathBuf,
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
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        let mut minute: u64 = 0;
        let mut last_tick = std::time::SystemTime::now();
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
            if enabled(&a) {
                if check_due(minute) {
                    if let Err(e) = fetch(&a).await {
                        log::warn!("Update: {e:#}");
                    }
                }
                let ready = lock_ready().as_ref().map(|r| r.update.version.clone());
                if let Some(version) = ready {
                    let waits = busy(&a).or_else(|| {
                        window_recently_used(lock_window_used().map(|t| t.elapsed()))
                            .then_some("Sokki's window is in use")
                    });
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
    let mut builder = app.updater_builder();
    if let Ok(url) = std::env::var("SOKKI_UPDATE_ENDPOINT") {
        builder = builder.endpoints(vec![url.parse()?])?;
    }
    let Some(update) = builder.build()?.check().await? else {
        log::info!("Update: {} is the newest", app.package_info().version);
        return Ok(false);
    };
    let version = update.version.clone();
    if lock_ready()
        .as_ref()
        .is_some_and(|r| r.update.version == version)
    {
        return Ok(true);
    }
    let Some(bundle) = app_bundle() else {
        anyhow::bail!("{version} is out; this app is not in an .app bundle");
    };
    // Replacing the bundle needs write access to its folder; without it macOS
    // would ask for an admin password, so leave it to a manual update.
    if !writable(bundle.parent().unwrap_or(&bundle)) {
        anyhow::bail!("{version} is out; {} is not writable", bundle.display());
    }
    log::info!("Update: downloading {version}");
    // `download` checks the signature.
    let bytes = update.download(|_, _| {}, || {}).await?;
    let dir = app.path().app_cache_dir()?.join("updates");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("Sokki-{version}.tar.gz"));
    std::fs::write(&file, &bytes).context("saving the update")?;
    *lock_ready() = Some(Ready { update, file });
    log::info!("Update: {version} is ready");
    let _ = app.emit("update-ready", ());
    Ok(true)
}

/// The update the footer offers, while nothing keeps it from installing.
#[tauri::command]
#[specta::specta]
pub fn get_ready_update(app: AppHandle) -> Option<ReadyUpdate> {
    if busy(&app).is_some() {
        return None;
    }
    lock_ready().as_ref().map(|r| ReadyUpdate {
        version: r.update.version.clone(),
        seconds: DOWNTIME_SECONDS,
    })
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

/// `asked`: the person pressed "Update now" in Sokki's window, so the new
/// version may come to the front. Either way the window comes back as it was
/// (`window_frame::Comeback`).
fn install_and_restart(app: &AppHandle, asked: bool) -> anyhow::Result<()> {
    let Some(r) = lock_ready().take() else {
        anyhow::bail!("no update downloaded");
    };
    let bundle = app_bundle().context("not in an .app bundle")?;
    let bytes = std::fs::read(&r.file).context("reading the update")?;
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
    use super::{check_due, restart_script, window_recently_used, woke_up};
    use std::time::Duration;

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
