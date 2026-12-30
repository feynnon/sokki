//! `sokki daemon`: the Linux host. One thread owns all state and reacts to
//! messages (requests, detection, workers, dictation); helper threads only
//! block on I/O and send messages. No polling: the loop sleeps until a
//! message arrives or the prompt's deadline passes.

use anyhow::{Context, Result};
use meeting_detect::{MeetingApp, MeetingEvent};
use sokki_engine::lifecycle::{CallApp, Effect, Input, Lifecycle, Phase};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::api::{
    DictationState, Download, Event, MeetingState, ModelsState, NoteInfo, Processing, Reply,
    Request, SpeakerInfo, State,
};
use crate::audio::Capture;
use crate::config::Config;
use crate::store::{Status, Store};

enum Msg {
    Request(Request, Sender<Reply>),
    Subscribe(UnixStream),
    Detect(MeetingEvent),
    WorkerLine(String, serde_json::Value),
    WorkerExit(String),
    /// A dictation's audio and its result carry the dictation's number:
    /// one cancelled with Escape must not paste into the next one.
    DictationAudio(u64, Vec<f32>),
    DictationDone(u64, Result<Dictated, String>),
    /// The text was pasted (or failed) and the history holds it.
    DictationDelivered(u64, Result<(), String>),
    Download(Option<Download>),
    /// The speech models are on disk (or failed).
    SpeechReady(Result<(), String>),
    /// The whole install, language model included, is over.
    ModelsDone(Result<(), String>),
    /// From the hooks runner's thread.
    HookReport(sokki_engine::hooks::Report),
    /// A hook event, for subscribers (without content).
    HookEvent(Box<sokki_engine::hooks::HookEvent>),
    /// Every few minutes: restart onto an updated binary when idle.
    Clock,
    /// A newer release than this binary (`update.rs`).
    UpdateAvailable(String),
    Shutdown,
}

/// How often the clock looks whether the package replaced this binary.
const CLOCK: Duration = Duration::from_secs(5 * 60);
/// The first look for a new release after the start, then once a day.
const UPDATE_FIRST: Duration = Duration::from_secs(10 * 60);
const UPDATE_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// A duration from the environment, for tests only
/// (`packaging/docker/update-test.sh`): `SOKKI_CLOCK_SECS`,
/// `SOKKI_UPDATE_FIRST_SECS`.
fn env_secs(var: &str, default: Duration) -> Duration {
    std::env::var(var)
        .ok()
        .and_then(|v| v.parse().ok())
        .map(Duration::from_secs)
        .unwrap_or(default)
}
/// Exit code that has systemd start the service again (Restart=on-failure),
/// now from the new binary.
const EXIT_RESTART: i32 = 75;

/// What the hooks runner reads to keep out of a meeting's way.
const GATE_FREE: u8 = 0;
const GATE_RECORDING: u8 = 1;
const GATE_PROCESSING: u8 = 2;

/// A dictation's text and how long getting it took.
struct Dictated {
    text: String,
    audio_ms: u64,
    /// The speech model's time for it.
    asr_ms: u64,
}

struct Recording {
    id: String,
    mic: Capture,
    call: Option<Capture>,
    // No sleep until the recording ends; dropped with it, after both
    // captures are stopped.
    _awake: crate::keep_awake::KeepAwake,
}

struct Daemon {
    tx: Sender<Msg>,
    cfg: Config,
    store: Store,
    lifecycle: Lifecycle,
    asked_at_ms: u64,
    /// The title of the notification asking to record, while it is shown.
    ask_notification: Option<String>,
    recording: Option<Recording>,
    /// Detected apps by id, for finding the call's own audio stream.
    apps: HashMap<String, MeetingApp>,
    queue: VecDeque<String>,
    processing: Option<Processing>,
    dictation: DictationState,
    dictation_capture: Option<Capture>,
    /// When the person stopped speaking, for the time to the text.
    dictation_stopped: Option<Instant>,
    /// Counts dictations; only the current one's text is delivered.
    dictation_seq: u64,
    transcriber: Option<Arc<sokki_engine::asr::LocalTranscriber>>,
    /// The current dictation's text is being pasted (off the loop).
    delivering: bool,
    /// The thread pasting it, waited for at shutdown so its hook event
    /// isn't lost.
    delivery: Option<std::thread::JoinHandle<()>>,
    models: ModelsState,
    downloading: bool,
    subscribers: Vec<UnixStream>,
    last_state: Option<State>,
    /// Recording or processing, for the hooks runner.
    gate: Arc<AtomicU8>,
    _watcher: Option<meeting_detect::Watcher>,
}

/// Tells the loop a dictation's text is out, also when the thread pasting
/// it panics: dictation never stays stuck in "transcribing".
struct Delivered {
    tx: Sender<Msg>,
    seq: u64,
    result: Option<Result<(), String>>,
}

impl Delivered {
    fn send(mut self, result: Result<(), String>) {
        self.result = Some(result);
    }
}

impl Drop for Delivered {
    fn drop(&mut self) {
        let result = self
            .result
            .take()
            .unwrap_or_else(|| Err("Dictation: pasting stopped with an error".into()));
        let _ = self.tx.send(Msg::DictationDelivered(self.seq, result));
    }
}

/// The longest a dictation's text may take to arrive (typing a long one
/// letter by letter included) before dictation is free again.
const DELIVERY_LIMIT: Duration = Duration::from_secs(20);

/// Pastes (or types) `text`, but gives up waiting after `limit`: a paste
/// tool that hangs (a busy compositor, a dead Wayland socket) must not
/// leave dictation stuck. The hung tool is left to finish on its own.
fn deliver_within(text: &str, mode: &str, limit: Duration) -> Result<(), String> {
    let (text, mode) = (text.to_string(), mode.to_string());
    within(limit, move || crate::output::deliver_text(&text, &mode))
}

fn within(
    limit: Duration,
    job: impl FnOnce() -> Result<()> + Send + 'static,
) -> Result<(), String> {
    let (done, wait) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(job());
    });
    match wait.recv_timeout(limit) {
        Ok(r) => r.map_err(|e| format!("Dictation: {e:#}")),
        Err(_) => Err(format!(
            "Dictation: the text didn't arrive within {} s; it may be on the clipboard",
            limit.as_secs()
        )),
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn main() -> Result<()> {
    // Handle SIGTERM/SIGINT in one thread (systemd stop, Ctrl-C), so a
    // running recording is closed cleanly instead of cut off.
    let signals = block_signals();
    // Once per file, here and nowhere else: reading the settings never
    // writes them.
    crate::config::upgrade_file(&crate::paths::config_file());
    let cfg = Config::load(&crate::paths::config_file())?;
    let (tx, rx) = mpsc::channel();
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut sig = 0;
            unsafe { libc::sigwait(&signals, &mut sig) };
            let _ = tx.send(Msg::Shutdown);
        });
    }
    listen(tx.clone())?;
    let mut d = Daemon {
        lifecycle: Lifecycle::new(Duration::from_secs(cfg.meetings.ask_seconds.max(5))),
        store: Store::new(crate::paths::meetings_dir()),
        tx,
        cfg,
        asked_at_ms: 0,
        ask_notification: None,
        recording: None,
        apps: HashMap::new(),
        queue: VecDeque::new(),
        processing: None,
        dictation: DictationState::Idle,
        dictation_capture: None,
        dictation_stopped: None,
        dictation_seq: 0,
        transcriber: None,
        delivering: false,
        delivery: None,
        models: ModelsState {
            ready: crate::models::all_present(),
            busy: false,
            downloading: None,
        },
        downloading: false,
        subscribers: Vec::new(),
        last_state: None,
        gate: Arc::new(AtomicU8::new(GATE_FREE)),
        _watcher: None,
    };
    // An Escape bind left by a run that ended without stopping (a crash).
    crate::output::escape_cancels(false);
    start_hooks(&d.tx, d.gate.clone());
    start_clock(&d.tx, d.cfg.updates.check);
    d.recover();
    d.start_detection();
    if !d.models.ready {
        d.install_models(false);
    }
    d.next_job();
    log::info!("Sokki is running ({})", crate::paths::socket().display());
    d.run(rx);
    Ok(())
}

/// The clock thread: a tick every few minutes, and the release check.
fn start_clock(tx: &Sender<Msg>, check_updates: bool) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let clock = env_secs("SOKKI_CLOCK_SECS", CLOCK);
        let mut next_check = Instant::now() + env_secs("SOKKI_UPDATE_FIRST_SECS", UPDATE_FIRST);
        loop {
            std::thread::sleep(clock);
            if tx.send(Msg::Clock).is_err() {
                return;
            }
            if check_updates && Instant::now() >= next_check {
                next_check = Instant::now() + UPDATE_EVERY;
                match crate::update::available() {
                    Ok(Some(v)) => {
                        let _ = tx.send(Msg::UpdateAvailable(v));
                    }
                    Ok(None) => {}
                    Err(e) => log::info!("Update check: {e:#}"),
                }
            }
        }
    });
}

/// The person's hooks (HOOKS.md): `~/.config/sokki/hooks.toml`, their
/// queue and logs in `~/.local/share/sokki/hooks/`.
fn start_hooks(tx: &Sender<Msg>, gate: Arc<AtomicU8>) {
    use sokki_engine::hooks::{self, Gate, Host};
    let report_tx = std::sync::Mutex::new(tx.clone());
    let event_tx = std::sync::Mutex::new(tx.clone());
    hooks::subscribe(move |e| {
        let _ = event_tx
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .send(Msg::HookEvent(Box::new(e.clone())));
    });
    let host = Host {
        paths: crate::hooks::paths(),
        gate: Arc::new(move || match gate.load(Ordering::Relaxed) {
            GATE_RECORDING => Gate::Recording,
            GATE_PROCESSING => Gate::Processing,
            _ => Gate::Free,
        }),
        report: Arc::new(move |r| {
            let _ = report_tx
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .send(Msg::HookReport(r));
        }),
        env: Arc::new(|| {
            let notes = Config::load(&crate::paths::config_file())
                .map(|c| c.engine().notes_dir)
                .unwrap_or_default();
            vec![
                (
                    "SOKKI_NOTES_DIR".to_string(),
                    notes.to_string_lossy().into_owned(),
                ),
                (
                    "SOKKI_APP_DATA".to_string(),
                    crate::paths::data_dir().to_string_lossy().into_owned(),
                ),
            ]
        }),
    };
    if let Err(e) = hooks::start(host) {
        log::warn!("Hooks off: {e:#}");
    }
}

/// A meeting event from its record.
fn meeting_event(kind: &str, r: &crate::store::Record) {
    use sokki_engine::hooks::{HookEvent, Meta};
    sokki_engine::hooks::emit(HookEvent::meeting(
        kind,
        &r.id,
        r.note_path.as_deref().map(std::path::Path::new),
        Meta {
            title: r.title.clone(),
            started_at: Some(r.started_at.clone()),
            duration_s: (r.duration_s > 0.0).then_some(r.duration_s),
            app: r.source_app.clone(),
            participants: r.speakers.clone(),
            // People and their tags live in the Mac app's contacts; the
            // Linux service has none yet.
            ..Default::default()
        },
    ));
}

fn block_signals() -> libc::sigset_t {
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGTERM);
        libc::sigaddset(&mut set, libc::SIGINT);
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        set
    }
}

/// The socket server: one thread accepting, one per connection.
fn listen(tx: Sender<Msg>) -> Result<()> {
    let path = crate::paths::socket();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    if UnixStream::connect(&path).is_ok() {
        anyhow::bail!("Sokki is already running");
    }
    let _ = std::fs::remove_file(&path);
    let listener =
        UnixListener::bind(&path).with_context(|| format!("listening on {}", path.display()))?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let _ = serve(stream, tx);
            });
        }
    });
    Ok(())
}

fn serve(stream: UnixStream, tx: Sender<Msg>) -> Result<()> {
    let mut line = String::new();
    BufReader::new(stream.try_clone()?).read_line(&mut line)?;
    let req: Request = match serde_json::from_str(line.trim()) {
        Ok(r) => r,
        Err(e) => {
            return write_line(&stream, &Reply::error(format!("bad request: {e}")));
        }
    };
    if req == Request::Subscribe {
        let _ = tx.send(Msg::Subscribe(stream));
        return Ok(());
    }
    let (reply_tx, reply_rx) = mpsc::channel();
    tx.send(Msg::Request(req, reply_tx))?;
    let reply = reply_rx
        .recv_timeout(Duration::from_secs(30))
        .unwrap_or_else(|_| Reply::error("no answer from the daemon"));
    write_line(&stream, &reply)
}

fn write_line(mut stream: &UnixStream, v: &impl serde::Serialize) -> Result<()> {
    let mut text = serde_json::to_string(v)?;
    text.push('\n');
    stream.write_all(text.as_bytes())?;
    Ok(())
}

impl Daemon {
    fn run(&mut self, rx: Receiver<Msg>) {
        loop {
            let msg = match self.lifecycle.next_deadline() {
                Some(at) => {
                    let wait = at.saturating_duration_since(Instant::now());
                    match rx.recv_timeout(wait) {
                        Ok(m) => Some(m),
                        Err(RecvTimeoutError::Timeout) => None,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                None => match rx.recv() {
                    Ok(m) => Some(m),
                    Err(_) => return,
                },
            };
            match msg {
                None => self.lifecycle_input(Input::Tick),
                Some(Msg::Shutdown) => {
                    self.shutdown();
                    return;
                }
                Some(m) => self.handle(m),
            }
            self.broadcast_state();
        }
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Request(req, reply) => {
                let r = self.request(req);
                let _ = reply.send(r);
            }
            Msg::Subscribe(stream) => {
                let state = Event::State(self.state());
                if write_line(&stream, &state).is_ok() {
                    self.subscribers.push(stream);
                }
            }
            Msg::Detect(MeetingEvent::Started { app }) => {
                log::info!("Call detected: {} (pid {})", label(&app), app.pid);
                let call = call_app(&app);
                self.apps.insert(app.id.to_string(), app);
                self.lifecycle_input(Input::CallStarted(call));
            }
            Msg::Detect(MeetingEvent::Ended { app, .. }) => {
                log::info!("Call ended: {}", label(&app));
                self.apps.remove(&app.id.to_string());
                self.lifecycle_input(Input::CallEnded {
                    id: app.id.to_string(),
                });
            }
            // The end comes with `Ended`, after the grace period.
            Msg::Detect(MeetingEvent::Released { app }) => {
                log::info!("Call let go of the mic: {}", label(&app));
            }
            Msg::Detect(MeetingEvent::Resumed { app }) => {
                log::info!("Call took the mic back: {}", label(&app));
            }
            Msg::WorkerLine(id, v) => {
                if let Some(stage) = v["stage"].as_str() {
                    self.processing = Some(Processing {
                        id,
                        stage: stage.to_string(),
                        progress: v["progress"].as_f64().map(|p| p as f32),
                    });
                }
            }
            Msg::WorkerExit(id) => self.worker_done(&id),
            Msg::DictationAudio(seq, samples) => self.transcribe_dictation(seq, samples),
            Msg::DictationDone(seq, result) => self.dictation_done(seq, result),
            Msg::DictationDelivered(seq, result) => self.dictation_delivered(seq, result),
            Msg::Download(d) => self.models.downloading = d,
            Msg::SpeechReady(result) => {
                self.models.ready = crate::models::all_present();
                if let Err(e) = result {
                    self.error(format!("Model download failed: {e}"));
                }
                self.next_job();
            }
            Msg::ModelsDone(result) => {
                self.downloading = false;
                self.models.busy = false;
                self.models.downloading = None;
                if let Err(e) = result {
                    self.error(format!("Language model download failed: {e}"));
                }
            }
            Msg::HookEvent(e) => {
                self.subscribers.retain(|s| write_line(s, &*e).is_ok());
            }
            Msg::HookReport(r) => {
                use sokki_engine::hooks::Report;
                match r {
                    Report::Failed { hook, what, log } => {
                        self.error(format!("Hook {hook} {what}. Log: {}", log.display()))
                    }
                    Report::ConfigInvalid { error } => {
                        self.error(format!("Hooks paused, hooks.toml has a mistake: {error}"))
                    }
                    Report::Succeeded { .. } => {}
                }
            }
            Msg::Clock => self.restart_if_replaced(),
            Msg::UpdateAvailable(v) => {
                log::info!("Sokki {v} is out (this is {})", crate::update::current());
                if !crate::update::already_offered(&v) {
                    crate::update::mark_offered(&v);
                    crate::output::notify(
                        &format!("Sokki {v} is ready"),
                        "Install it now (it asks for your password), or it comes with your next omarchy update.",
                        &[("Update", &["update"])],
                    );
                }
            }
            Msg::Shutdown => {}
        }
    }

    /// Nothing is being recorded, dictated or processed, and no question
    /// is waiting.
    fn idle(&self) -> bool {
        self.recording.is_none()
            && self.processing.is_none()
            && self.queue.is_empty()
            && matches!(self.dictation, DictationState::Idle)
            && self.dictation_capture.is_none()
            && !self.downloading
            && matches!(self.lifecycle.phase(), Phase::Idle)
            // A call the person said no to: a new service would ask again.
            && self.apps.is_empty()
    }

    /// After a package update: the running service is the old binary.
    /// Restart onto the new one, but never in the middle of something.
    fn restart_if_replaced(&mut self) {
        if !crate::update::binary_replaced() || !self.idle() {
            return;
        }
        log::info!("Sokki was updated; restarting onto the new version");
        self.shutdown();
        std::process::exit(EXIT_RESTART);
    }

    fn request(&mut self, req: Request) -> Reply {
        match req {
            Request::Status => Reply {
                state: Some(self.state()),
                ..Reply::ok()
            },
            Request::Subscribe => Reply::error("subscribe on its own connection"),
            Request::MeetingRecord => self.lifecycle_reply(Input::Start),
            Request::MeetingDismiss => self.lifecycle_reply(Input::No),
            Request::MeetingStop => self.lifecycle_reply(Input::Stop),
            Request::MeetingToggle => self.lifecycle_reply(Input::Toggle),
            Request::MeetingAsk { .. } => Reply::error("meeting ask is macOS only"),
            Request::WordTyped { .. } => Reply::error("the word judge is macOS only"),
            Request::DictationStart => self.dictation_start(),
            Request::DictationStop => self.dictation_stop(false),
            Request::DictationCancel => self.dictation_stop(true),
            Request::DictationToggle => {
                if self.dictation == DictationState::Listening {
                    self.dictation_stop(false)
                } else {
                    self.dictation_start()
                }
            }
            Request::Notes { limit } => Reply {
                notes: Some(
                    self.store
                        .list()
                        .iter()
                        .take(limit)
                        .map(note_info)
                        .collect(),
                ),
                ..Reply::ok()
            },
            Request::MeetingDelete { meeting } => match self.store.get(&meeting) {
                Err(_) => Reply::error(format!("no meeting {meeting}")),
                Ok(r)
                    if matches!(
                        r.status,
                        Status::Recording | Status::Queued | Status::Processing
                    ) =>
                {
                    Reply::error("Stop the recording or wait for processing to finish first.")
                }
                Ok(_) => match std::fs::remove_dir_all(self.store.dir(&meeting)) {
                    Ok(()) => Reply::ok(),
                    Err(e) => Reply::error(format!("deleting {meeting}: {e}")),
                },
            },
            Request::MeetingAddPerson { .. } | Request::MeetingRemovePerson { .. } => {
                Reply::error("Adding a person to a meeting works on the Mac only so far.")
            }
            Request::Speakers { meeting } => {
                let dir = self.store.dir(&meeting);
                let speakers = sokki_engine::speakers::load(&dir)
                    .into_iter()
                    .map(|s| SpeakerInfo {
                        unnamed: sokki_engine::speakers::is_placeholder(&s.name),
                        has_voice: s.embedding.is_some(),
                        name: s.name,
                    })
                    .collect();
                Reply {
                    speakers: Some(speakers),
                    ..Reply::ok()
                }
            }
            Request::NameSpeaker {
                meeting,
                speaker,
                name,
                remember,
            } => match self.name_speaker(&meeting, &speaker, &name, remember) {
                Ok(()) => Reply::ok(),
                Err(e) => Reply::error(format!("{e:#}")),
            },
            Request::InstallModels => {
                self.install_models(true);
                Reply::ok()
            }
            Request::Reload => match Config::load(&crate::paths::config_file()) {
                Ok(cfg) => {
                    let detect_changed =
                        cfg.meetings.detect_calls != self.cfg.meetings.detect_calls;
                    let language_changed =
                        cfg.dictation.language.trim() != self.cfg.dictation.language.trim();
                    if self.cfg.dictation.escape_cancels && !cfg.dictation.escape_cancels {
                        crate::output::escape_cancels(false);
                    }
                    self.cfg = cfg;
                    if detect_changed {
                        self._watcher = None;
                        self.start_detection();
                    }
                    if language_changed {
                        self.apply_language();
                    }
                    Reply::ok()
                }
                Err(e) => Reply::error(format!("{e:#}")),
            },
            // The coach runs in the Mac app only so far (KNOWN_ISSUES.md).
            Request::CoachProfile { .. } => Reply::error("the coach is not on Linux yet"),
            // On Linux `sokki doctor` checks the setup itself.
            Request::Readiness | Request::Fix { .. } => {
                Reply::error("on Linux, sokki doctor checks the setup itself")
            }
        }
    }

    // ------------------------------------------------------------ meetings

    fn lifecycle_reply(&mut self, input: Input) -> Reply {
        self.lifecycle_input(input);
        Reply {
            state: Some(self.state()),
            ..Reply::ok()
        }
    }

    fn lifecycle_input(&mut self, input: Input) {
        let label = format!("{input:?}");
        let effects = self.lifecycle.handle(Instant::now(), input);
        if !effects.is_empty() || !label.starts_with("Tick") {
            log::info!("{label} -> {:?} {:?}", self.lifecycle.phase(), effects);
        }
        for effect in effects {
            match effect {
                Effect::Ask(app) => {
                    self.asked_at_ms = now_ms();
                    // The shell plugin shows its own prompt; without one, a
                    // notification asks.
                    if self.subscribers.is_empty() {
                        let title = format!("{} is using your microphone", app.label);
                        self.ask_notification = Some(title.clone());
                        crate::output::notify(
                            &title,
                            "Record this call?",
                            &[
                                ("Record", &["meeting", "record"]),
                                ("Not now", &["meeting", "dismiss"]),
                            ],
                        );
                    }
                }
                // Answered by a key, the bar or the CLI, or timed out: the
                // notification asking goes too.
                Effect::CloseAsk => {
                    if let Some(title) = self.ask_notification.take() {
                        crate::output::dismiss(&title);
                    }
                }
                Effect::StartRecording { app } => {
                    if let Err(e) = self.start_recording(app) {
                        self.error(format!("Recording failed to start: {e:#}"));
                        // Back to idle so the next try works.
                        self.lifecycle.handle(Instant::now(), Input::Stop);
                    }
                }
                Effect::StopRecording => self.stop_recording(),
            }
        }
    }

    fn start_recording(&mut self, app: Option<CallApp>) -> Result<()> {
        let record = self.store.create(app.as_ref().map(|a| a.label.clone()))?;
        let dir = self.store.dir(&record.id);
        // Held from before the captures open; released if starting fails.
        let awake = crate::keep_awake::KeepAwake::acquire();
        let mic = Capture::to_file(&dir.join(sokki_engine::tracks::MIC_FILE), None, false)?;
        // Everything the computer plays; only the call app's own stream if
        // the person turned that on (see `call_app_only`).
        let only_app = self.cfg.meetings.call_app_only;
        let target = app.as_ref().filter(|_| only_app).and_then(|a| {
            let m = self.apps.get(&a.id)?;
            crate::audio::playback_stream_of(m.exe_path.as_deref().unwrap_or(""), m.name)
        });
        let system_file = dir.join(sokki_engine::tracks::SYSTEM_FILE);
        let call = match &target {
            Some(serial) => Capture::to_file(&system_file, Some(serial), false),
            None => Capture::to_file(&system_file, None, true),
        };
        let call = match call {
            Ok(c) => Some(c),
            Err(e) => {
                log::warn!("Call audio not recorded: {e:#}");
                None
            }
        };
        log::info!(
            "Recording {} ({})",
            record.id,
            match &target {
                Some(t) => format!("call stream {t}"),
                None => "all output".into(),
            }
        );
        meeting_event(sokki_engine::hooks::event::MEETING_STARTED, &record);
        self.recording = Some(Recording {
            id: record.id,
            mic,
            call,
            _awake: awake,
        });
        Ok(())
    }

    fn stop_recording(&mut self) {
        let Some(rec) = self.recording.take() else {
            return;
        };
        let timing = sokki_engine::tracks::TrackTiming {
            mic_first_us: rec.mic.started_us,
            system_first_us: rec.call.as_ref().map(|c| c.started_us).unwrap_or(0),
        };
        let had_call = rec.call.is_some();
        let _ = rec.mic.stop();
        if let Some(c) = rec.call {
            let _ = c.stop();
        }
        let dir = self.store.dir(&rec.id);
        if let Ok(text) = serde_json::to_string(&timing) {
            let _ = std::fs::write(dir.join(sokki_engine::tracks::TIMING_FILE), text);
        }
        let mut tracks = vec![sokki_engine::tracks::MIC_FILE.to_string()];
        if had_call {
            tracks.push(sokki_engine::tracks::SYSTEM_FILE.to_string());
        }
        let started = self.store.get(&rec.id).ok().map(|r| r.started_at);
        let duration_s = started
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
            .map(|t| {
                (chrono::Local::now() - t.with_timezone(&chrono::Local)).num_milliseconds() as f64
                    / 1000.0
            })
            .unwrap_or(0.0);
        let _ = self.store.update(&rec.id, |r| {
            r.status = Status::Queued;
            r.tracks = tracks;
            r.duration_s = duration_s;
        });
        if let Ok(r) = self.store.get(&rec.id) {
            meeting_event(sokki_engine::hooks::event::MEETING_RECORDED, &r);
        }
        self.queue.push_back(rec.id);
        self.next_job();
    }

    /// Starts the next queued meeting in a worker, if none is running and
    /// the models are there.
    fn next_job(&mut self) {
        if self.processing.is_some() || !self.models.ready {
            return;
        }
        let Some(id) = self.queue.pop_front() else {
            return;
        };
        let exe = crate::paths::own_exe();
        let child = Command::new(exe)
            .args(["process", &id])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                self.error(format!("Could not start processing: {e}"));
                return;
            }
        };
        self.processing = Some(Processing {
            id: id.clone(),
            stage: "preparing".into(),
            progress: None,
        });
        let stdout = child.stdout.take();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            if let Some(out) = stdout {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if let Ok(v) = serde_json::from_str(&line) {
                        let _ = tx.send(Msg::WorkerLine(id.clone(), v));
                    }
                }
            }
            let _ = child.wait();
            let _ = tx.send(Msg::WorkerExit(id));
        });
    }

    fn worker_done(&mut self, id: &str) {
        self.processing = None;
        match self.store.get(id) {
            Ok(r) if r.status == Status::Done => {
                meeting_event(sokki_engine::hooks::event::MEETING_NOTE_READY, &r);
                let info = note_info(&r);
                let title = r.title.clone().unwrap_or_else(|| "Meeting".into());
                self.send(&Event::Note(info));
                // The shell plugin announces notes itself.
                if self.subscribers.is_empty() {
                    crate::output::notify("Meeting note ready", &title, &[("Open", &["open", id])]);
                }
            }
            Ok(r) => {
                let msg = r.error.unwrap_or_else(|| "processing stopped".into());
                self.error(format!("Meeting note failed: {msg}"));
            }
            // The worker removed it: nobody spoke.
            Err(_) if !self.store.dir(id).exists() => {
                self.send(&Event::State(self.state()));
                crate::output::notify(
                    "No speech, nothing saved",
                    "Sokki heard nobody speak in this recording.",
                    &[],
                );
            }
            Err(e) => self.error(format!("Meeting note failed: {e:#}")),
        }
        self.next_job();
    }

    fn name_speaker(&mut self, id: &str, from: &str, to: &str, remember: bool) -> Result<()> {
        let record = self.store.get(id)?;
        let dir = self.store.dir(id);
        let note = record.note_path.as_deref().map(std::path::Path::new);
        let embedding = sokki_engine::speakers::rename(
            &dir,
            note,
            from,
            to,
            Some(sokki_engine::speakers::NamedBy::User),
        )?;
        if remember {
            let embedding = embedding.context("This speaker has no voice sample to remember.")?;
            diarize::VoiceProfiles::open(crate::paths::voice_profiles())?
                .enroll(to.trim(), &embedding)?;
        }
        self.store.update(id, |r| {
            for s in &mut r.speakers {
                if s == from {
                    *s = to.trim().to_string();
                }
            }
        })?;
        if let Ok(r) = self.store.get(id) {
            meeting_event(sokki_engine::hooks::event::MEETING_SPEAKERS_NAMED, &r);
        }
        Ok(())
    }

    /// After a restart: meetings that were waiting or being processed are
    /// queued again; a recording cut off by a crash is processed as far as
    /// it got.
    fn recover(&mut self) {
        let mut ids: Vec<String> = Vec::new();
        for r in self.store.list() {
            match r.status {
                Status::Queued | Status::Processing => ids.push(r.id),
                Status::Recording => {
                    let dir = self.store.dir(&r.id);
                    let tracks: Vec<String> = [
                        sokki_engine::tracks::MIC_FILE,
                        sokki_engine::tracks::SYSTEM_FILE,
                    ]
                    .iter()
                    .filter(|f| dir.join(f).exists())
                    .map(|f| f.to_string())
                    .collect();
                    let _ = self.store.update(&r.id, |r| {
                        r.status = Status::Queued;
                        r.tracks = tracks;
                        r.warnings.push("The recording was interrupted.".into());
                    });
                    ids.push(r.id);
                }
                _ => {}
            }
        }
        // Oldest first.
        ids.reverse();
        self.queue.extend(ids);
    }

    fn shutdown(&mut self) {
        log::info!("Stopping");
        if self.recording.is_some() {
            self.stop_recording();
        }
        if let Some(c) = self.dictation_capture.take() {
            let _ = c.stop();
        }
        // A dictation being pasted finishes (its history row and hook
        // event) before the hooks are flushed; at most a few seconds.
        if let Some(t) = self.delivery.take() {
            let until = Instant::now() + Duration::from_secs(3);
            while !t.is_finished() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        // Waits: the process ends right after, with any queued request.
        crate::output::escape_cancels_off_now();
        // Hook events still in memory run at the next start.
        sokki_engine::hooks::flush();
        let _ = std::fs::remove_file(crate::paths::socket());
    }

    // ----------------------------------------------------------- detection

    fn start_detection(&mut self) {
        if !self.cfg.meetings.detect_calls {
            return;
        }
        let tx = self.tx.clone();
        match meeting_detect::Watcher::spawn(
            meeting_detect::WatcherConfig::default(),
            std::process::id(),
            move |e| {
                let _ = tx.send(Msg::Detect(e));
            },
        ) {
            Ok(w) => self._watcher = Some(w),
            Err(e) => self.error(format!("Call detection is off: {e}")),
        }
    }

    // ----------------------------------------------------------- dictation

    fn dictation_start(&mut self) -> Reply {
        if self.dictation != DictationState::Idle {
            return Reply::ok();
        }
        if !self.models.ready {
            self.install_models(false);
            return Reply::error("The speech model is still downloading.");
        }
        let mut cap = match Capture::raw() {
            Ok(c) => c,
            Err(e) => return Reply::error(format!("{e:#}")),
        };
        let stdout = cap.take_stdout();
        let tx = self.tx.clone();
        self.dictation_seq += 1;
        let seq = self.dictation_seq;
        std::thread::spawn(move || {
            let samples = stdout.map(crate::audio::read_f32).unwrap_or_default();
            let _ = tx.send(Msg::DictationAudio(seq, samples));
        });
        self.dictation_capture = Some(cap);
        self.dictation = DictationState::Listening;
        if self.cfg.dictation.escape_cancels {
            crate::output::escape_cancels(true);
        }
        sokki_engine::hooks::emit(sokki_engine::hooks::HookEvent::dictation_started(
            Default::default(),
        ));
        // Load the model while the person speaks.
        self.load_transcriber();
        Reply::ok()
    }

    fn dictation_stop(&mut self, cancel: bool) -> Reply {
        let Some(cap) = self.dictation_capture.take() else {
            // Escape while the text is still being worked out: it never
            // arrives (`dictation_done` drops it). Once it is being pasted
            // it is too late.
            if cancel && self.dictation == DictationState::Transcribing && !self.delivering {
                self.dictation = DictationState::Idle;
                crate::output::escape_cancels(false);
                log::info!("Dictation cancelled before its text came");
            }
            return Reply::ok();
        };
        let _ = cap.stop();
        self.dictation_stopped = Some(Instant::now());
        self.dictation = if cancel {
            crate::output::escape_cancels(false);
            log::info!("Dictation cancelled");
            DictationState::Idle
        } else {
            DictationState::Transcribing
        };
        Reply::ok()
    }

    fn dictation_done(&mut self, seq: u64, result: Result<Dictated, String>) {
        if seq != self.dictation_seq || self.dictation != DictationState::Transcribing {
            return; // cancelled meanwhile (and maybe a new one started)
        }
        crate::output::escape_cancels(false);
        let d = match result {
            Ok(d) if !d.text.trim().is_empty() => d,
            Ok(d) => {
                self.dictation = DictationState::Idle;
                log::info!(
                    "Dictation: no words in {:.1} s of audio",
                    d.audio_ms as f64 / 1000.0
                );
                return;
            }
            Err(e) => {
                self.dictation = DictationState::Idle;
                return self.error(format!("Dictation: {e}"));
            }
        };
        let ms_to_text = self
            .dictation_stopped
            .take()
            .map(|t| t.elapsed().as_millis() as u64)
            .unwrap_or(0);
        // Pasting and the history run off this loop, so a meeting's start or
        // stop never waits for them (CLAUDE.md, "Recording outranks
        // everything"). The state stays "transcribing" until both are done:
        // the bar's list of dictations then already holds this one.
        let mode = self.cfg.dictation.output.clone();
        let history = self.cfg.dictation.history;
        let lang = Some(self.cfg.dictation.language.trim().to_string()).filter(|l| !l.is_empty());
        let report = Delivered {
            tx: self.tx.clone(),
            seq,
            result: None,
        };
        self.delivering = true;
        self.delivery = Some(std::thread::spawn(move || {
            // The whole guard lives in this thread, panics included.
            let report = report;
            let pasted = Instant::now();
            let delivered = deliver_within(&d.text, &mode, DELIVERY_LIMIT);
            let paste_ms = pasted.elapsed().as_millis() as u64;
            // Every action logs how long it took (CLAUDE.md, "Every action
            // feels instant").
            log::info!(
                "Dictation: {:.1} s of audio, text out {ms_to_text} ms after the stop \
                 (speech model {} ms, {mode} {paste_ms} ms)",
                d.audio_ms as f64 / 1000.0,
                d.asr_ms,
            );
            let at_ms = now_ms();
            let mut id = at_ms as i64;
            if history {
                match crate::history::add(
                    &crate::history::path(),
                    &d.text,
                    at_ms as i64,
                    d.audio_ms as i64,
                    // What the person waited: up to the text in the window.
                    (ms_to_text + paste_ms) as i64,
                    lang.as_deref(),
                ) {
                    Ok(saved) => id = saved,
                    Err(e) => log::warn!("Dictation history: {e:#}"),
                }
            }
            sokki_engine::hooks::emit(sokki_engine::hooks::HookEvent::dictation(
                id,
                &d.text,
                Default::default(),
            ));
            report.send(delivered);
        }));
    }

    fn dictation_delivered(&mut self, seq: u64, result: Result<(), String>) {
        if seq == self.dictation_seq {
            self.delivering = false;
            if self.dictation == DictationState::Transcribing {
                self.dictation = DictationState::Idle;
            }
        }
        if let Err(e) = result {
            self.error(e);
        }
    }

    fn load_transcriber(&mut self) {
        if self.transcriber.is_some() {
            return;
        }
        let path = crate::models::path(&crate::models::PARAKEET);
        match sokki_engine::asr::LocalTranscriber::load(&path) {
            Ok(mut t) => {
                t.set_language(self.dictation_language());
                self.transcriber = Some(Arc::new(t));
            }
            Err(e) => self.error(format!("Speech model: {e:#}")),
        }
    }

    /// The language hint for dictations; None lets the model detect it.
    fn dictation_language(&self) -> Option<String> {
        Some(self.cfg.dictation.language.trim().to_string()).filter(|l| !l.is_empty())
    }

    /// A language changed in the settings counts from the next dictation,
    /// without a restart. A dictation being transcribed right now holds the
    /// model: then the next one loads it afresh with the new language.
    fn apply_language(&mut self) {
        let lang = self.dictation_language();
        log::info!(
            "Dictation language: {}",
            lang.as_deref().unwrap_or("automatic")
        );
        match self.transcriber.as_mut().map(Arc::get_mut) {
            Some(Some(t)) => t.set_language(lang),
            Some(None) => {
                self.transcriber = None;
                // One listening now gets the model back before it stops.
                if self.dictation != DictationState::Idle {
                    self.load_transcriber();
                }
            }
            None => {}
        }
    }

    fn transcribe_dictation(&mut self, seq: u64, samples: Vec<f32>) {
        if seq != self.dictation_seq || self.dictation != DictationState::Transcribing {
            return; // cancelled
        }
        let Some(t) = self.transcriber.clone() else {
            // The model didn't load (its error was shown at the start).
            self.dictation = DictationState::Idle;
            crate::output::escape_cancels(false);
            return;
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let audio_ms = samples.len() as u64 * 1000 / 16_000;
            let began = Instant::now();
            let r = t
                .transcribe_long(&samples)
                .map(|text| Dictated {
                    text,
                    audio_ms,
                    asr_ms: began.elapsed().as_millis() as u64,
                })
                .map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::DictationDone(seq, r));
        });
    }

    // -------------------------------------------------------------- models

    /// Downloads what is missing: the speech models, and with `with_llm`
    /// the local language model through Ollama (`sokki models install`, so
    /// the first note already gets its summary). Meetings can be processed
    /// as soon as the speech models are there.
    fn install_models(&mut self, with_llm: bool) {
        if self.downloading {
            return;
        }
        let speech = !crate::models::all_present();
        let llm = with_llm && llm_to_pull(&self.cfg).is_some();
        if !speech && !llm {
            self.models.ready = true;
            return;
        }
        self.downloading = true;
        self.models.busy = true;
        let tx = self.tx.clone();
        let cfg = self.cfg.clone();
        std::thread::spawn(move || {
            let speech_result = (|| -> Result<()> {
                for f in crate::models::all() {
                    let name = f.path.to_string();
                    crate::models::ensure(&f, |done, total| {
                        let _ = tx.send(Msg::Download(Some(Download {
                            file: name.clone(),
                            done,
                            total,
                        })));
                    })?;
                }
                Ok(())
            })();
            let _ = tx.send(Msg::SpeechReady(
                speech_result.map_err(|e| format!("{e:#}")),
            ));
            let llm_result = match with_llm.then(|| llm_to_pull(&cfg)).flatten() {
                None => Ok(()),
                Some(model) => sokki_engine::llm::pull_model(&cfg.llm, |p| {
                    if p.total > 0 {
                        let _ = tx.send(Msg::Download(Some(Download {
                            file: model.clone(),
                            done: p.completed,
                            total: p.total,
                        })));
                    }
                }),
            };
            let _ = tx.send(Msg::ModelsDone(llm_result.map_err(|e| format!("{e:#}"))));
        });
    }

    // ---------------------------------------------------------------- state

    fn state(&self) -> State {
        let meeting = match self.lifecycle.phase() {
            Phase::Idle => MeetingState::Idle,
            Phase::Asking { app, .. } => MeetingState::Asking {
                app: app.label.clone(),
                since_ms: self.asked_at_ms,
                expires_ms: self.asked_at_ms + self.lifecycle.ask_timeout().as_millis() as u64,
            },
            Phase::Recording { app, .. } => match &self.recording {
                Some(r) => MeetingState::Recording {
                    id: r.id.clone(),
                    app: app.as_ref().map(|a| a.label.clone()),
                    since_ms: r.mic.started_us / 1000,
                    call_audio: r.call.is_some(),
                },
                None => MeetingState::Idle,
            },
        };
        State {
            meeting,
            processing: self.processing.clone(),
            queued: self.queue.len(),
            dictation: self.dictation,
            models: self.models.clone(),
            indicator: self.cfg.dictation.indicator.clone(),
        }
    }

    fn broadcast_state(&mut self) {
        let gate = if self.recording.is_some() {
            GATE_RECORDING
        } else if self.processing.is_some() {
            GATE_PROCESSING
        } else {
            GATE_FREE
        };
        self.gate.store(gate, Ordering::Relaxed);
        let state = self.state();
        if self.last_state.as_ref() == Some(&state) {
            return;
        }
        self.last_state = Some(state.clone());
        self.send(&Event::State(state));
    }

    fn send(&mut self, event: &Event) {
        self.subscribers.retain(|s| write_line(s, event).is_ok());
    }

    fn error(&mut self, message: String) {
        log::error!("{message}");
        self.send(&Event::Error {
            message: message.clone(),
        });
        if self.subscribers.is_empty() {
            crate::output::notify("Sokki", &message, &[]);
        }
    }
}

/// "Google Meet" for a call in a browser, else the app's name.
/// The local Ollama model to download, if summaries use one that Ollama
/// does not have yet. Starts an installed Ollama that is not running.
fn llm_to_pull(cfg: &Config) -> Option<String> {
    let llm = &cfg.llm;
    let local = !sokki_engine::llm::leaves_device(&llm.provider)
        && sokki_engine::llm::is_ollama(llm.base_url.trim().trim_end_matches('/'));
    if !local || !cfg.meetings.summary {
        return None;
    }
    let mut state = sokki_engine::llm::check(llm, &cfg.meetings.user_name, false).state;
    if state == "not_running" && sokki_engine::llm::start_ollama(llm).is_ok() {
        state = sokki_engine::llm::check(llm, &cfg.meetings.user_name, false).state;
    }
    (state == "model_missing").then(|| llm.model.trim().to_string())
}

fn label(app: &MeetingApp) -> String {
    app.label().to_string()
}

fn call_app(app: &MeetingApp) -> CallApp {
    CallApp {
        id: app.id.to_string(),
        label: label(app),
    }
}

fn note_info(r: &crate::store::Record) -> NoteInfo {
    NoteInfo {
        id: r.id.clone(),
        title: r.title.clone(),
        started_at: r.started_at.clone(),
        duration_s: r.duration_s,
        status: r.status.as_str().to_string(),
        path: r.note_path.clone(),
        app: r.source_app.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_daemon() -> Daemon {
        // Never the live session's Escape bind (cargo test inside Hyprland).
        std::env::remove_var("HYPRLAND_INSTANCE_SIGNATURE");
        let dir = std::env::temp_dir().join(format!("sokki-daemon-{}", std::process::id()));
        let (tx, _rx) = mpsc::channel();
        let mut cfg = Config::default();
        cfg.dictation.history = false;
        Daemon {
            lifecycle: Lifecycle::new(Duration::from_secs(60)),
            store: Store::new(dir),
            tx,
            cfg,
            asked_at_ms: 0,
            ask_notification: None,
            recording: None,
            apps: HashMap::new(),
            queue: VecDeque::new(),
            processing: None,
            dictation: DictationState::Idle,
            dictation_capture: None,
            dictation_stopped: None,
            dictation_seq: 0,
            transcriber: None,
            delivering: false,
            delivery: None,
            models: ModelsState {
                ready: true,
                busy: false,
                downloading: None,
            },
            downloading: false,
            subscribers: Vec::new(),
            last_state: None,
            gate: Arc::new(AtomicU8::new(GATE_FREE)),
            _watcher: None,
        }
    }

    fn said(text: &str) -> Result<Dictated, String> {
        Ok(Dictated {
            text: text.into(),
            audio_ms: 1000,
            asr_ms: 100,
        })
    }

    /// Escape on dictation 1 while its text is worked out, then dictation 2
    /// at once: 1's text, arriving late, is dropped; only 2's counts.
    #[test]
    fn a_cancelled_dictations_late_text_never_lands_in_the_next() {
        let mut d = test_daemon();
        d.dictation_seq = 1;
        d.dictation = DictationState::Transcribing;
        d.dictation_stop(true);
        assert_eq!(d.dictation, DictationState::Idle);
        // Dictation 2 is being transcribed when 1's result comes in.
        d.dictation_seq = 2;
        d.dictation = DictationState::Transcribing;
        d.dictation_done(1, said("text of the cancelled one"));
        assert_eq!(
            d.dictation,
            DictationState::Transcribing,
            "1's text was taken as 2's"
        );
        d.dictation_done(2, said(""));
        assert_eq!(d.dictation, DictationState::Idle);
    }

    #[test]
    fn a_dictation_is_done_once_its_text_was_pasted() {
        let mut d = test_daemon();
        d.dictation_seq = 2;
        d.dictation = DictationState::Transcribing;
        // A late report of dictation 1 doesn't end dictation 2.
        d.handle(Msg::DictationDelivered(1, Ok(())));
        assert_eq!(d.dictation, DictationState::Transcribing);
        d.handle(Msg::DictationDelivered(2, Ok(())));
        assert_eq!(d.dictation, DictationState::Idle);
    }

    #[test]
    fn a_paste_that_hangs_frees_dictation_after_the_limit() {
        let began = Instant::now();
        let hung = within(Duration::from_millis(50), || {
            std::thread::sleep(Duration::from_secs(5));
            Ok(())
        });
        assert!(hung.unwrap_err().contains("didn't arrive"));
        assert!(began.elapsed() < Duration::from_secs(1));
        assert_eq!(within(Duration::from_secs(5), || Ok(())), Ok(()));
        let failed = within(Duration::from_secs(5), || {
            anyhow::bail!("wl-copy is not installed")
        });
        assert_eq!(failed.unwrap_err(), "Dictation: wl-copy is not installed");
    }

    #[test]
    fn a_paste_thread_that_panics_still_frees_dictation() {
        let (tx, rx) = mpsc::channel();
        let report = Delivered {
            tx,
            seq: 4,
            result: None,
        };
        let _ = std::thread::spawn(move || {
            let _keep = report;
            panic!("made-up failure");
        })
        .join();
        match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(Msg::DictationDelivered(4, Err(e))) => assert!(e.contains("pasting stopped")),
            _ => panic!("no report"),
        }
    }

    #[test]
    fn escape_while_the_text_is_pasted_changes_nothing() {
        let mut d = test_daemon();
        d.dictation_seq = 3;
        d.dictation = DictationState::Transcribing;
        d.delivering = true;
        d.dictation_stop(true);
        assert_eq!(d.dictation, DictationState::Transcribing);
        d.handle(Msg::DictationDelivered(3, Ok(())));
        assert_eq!(d.dictation, DictationState::Idle);
        assert!(!d.delivering);
    }
}
