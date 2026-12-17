//! Sortformer's own streaming mode during a meeting, in a child process on
//! the GPU, so live lines get their speaker within seconds instead of at
//! the next speaker window (docs/research/live-speakers-2026-12.md).
//!
//! Like [`super::diarize_worker`], the app starts itself with [`FLAG`]: the
//! app process must stay CPU-only for dictation. Unlike it, this child
//! lives for the whole recording: the parent writes each track's audio to
//! its stdin as it comes (one frame: track byte, sample count as u32, the
//! samples as f32, all little-endian) and reads one JSON line per change
//! from its stdout ([`StreamUpdate`]: the track's speakers so far). It
//! exits when its stdin closes. Both tracks share one model.
//!
//! The parent ([`ChildStream`]) starts it at the first audio, runs it in
//! the background band while a meeting records, and stops it above
//! [`MAX_BYTES`]. If it fails, the speaker windows still name every line,
//! only later.

use anyhow::{anyhow, bail, Context, Result};
use meeting_core::quick_speakers::{SpeakerStream, StreamUpdate};
use meeting_core::SpeakerTurn;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const FLAG: &str = "--speaker-stream-worker";
const ERROR_PREFIX: &str = "speaker stream worker: ";
/// Measured: 216-610 MB per run including the whole decoded call; the
/// stream alone stays far below. Above this something is wrong.
const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Frames (a second of one track each) that may wait for the worker:
/// 10 minutes of a call with two tracks (77 MB), room for the GPU shaders
/// it compiles on its first start after an update (246 s measured on an
/// M1 Pro). Past that it hangs; it is stopped.
const QUEUE: usize = 1200;
/// Once it has answered, a worker this far behind the audio it was sent
/// (its ~10 s lookahead included) that has decided nothing new for
/// [`NO_PROGRESS`] is stopped: the windows are sooner. A burst (system
/// audio starting late, padded) is caught up in seconds.
const MAX_BEHIND_S: f64 = 70.0;
const NO_PROGRESS: Duration = Duration::from_secs(60);
/// How long a feed waits for room in a full queue before the worker counts
/// as hung (it reads ~50x faster than real time once running).
const FULL_WAIT: Duration = Duration::from_secs(30);
/// A worker that could not start (no model yet on a new install: the
/// windows download it) is tried again this much later, this often.
const RETRY: Duration = Duration::from_secs(60);
const STARTS: u32 = 5;
/// Most samples in one frame (a minute), against a garbled length.
const MAX_FRAME: usize = 60 * 16_000;

/// Whether this process was started as the stream worker.
pub fn is_invocation() -> bool {
    std::env::args_os().nth(1).is_some_and(|a| a == FLAG)
}

/// Worker entry: `--speaker-stream-worker <models_dir>`. Returns the exit
/// code.
pub fn run() -> i32 {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let stdin = std::io::stdin().lock();
    let stdout = std::io::stdout().lock();
    match run_inner(&args, stdin, stdout) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{ERROR_PREFIX}{e:#}");
            1
        }
    }
}

fn run_inner(args: &[String], mut input: impl Read, mut output: impl Write) -> Result<()> {
    use transcribe_cpp::{
        DiarizeExtension, DiarizeOptions, Model, SortformerDiarizeOptions, SortformerPreset,
    };
    let [models] = args else {
        bail!("usage: {FLAG} <models_dir>");
    };
    // The windows' worker downloads the model; without it there is no
    // stream (and the windows name the lines).
    let path = PathBuf::from(models).join(diarize::models::SORTFORMER_Q8_0.path);
    if !path.exists() {
        bail!("no Sortformer model at {}", path.display());
    }
    // GPU (Metal) plus CPU: this process does nothing else.
    transcribe_cpp::init_backends_default().map_err(|e| anyhow!("backends: {e}"))?;
    let model = Model::load(&path).with_context(|| format!("load {}", path.display()))?;
    let mut sessions = [model.diarize_session()?, model.diarize_session()?];
    // ~10 s lookahead: measured the best trade (1.2 s of GPU per minute of
    // audio, the same speakers as ~1 s lookahead at a twelfth of its cost).
    let options = DiarizeOptions {
        family: Some(DiarizeExtension::Sortformer(SortformerDiarizeOptions {
            preset: Some(SortformerPreset::HighLatency),
        })),
    };
    let [s0, s1] = &mut sessions;
    let mut streams = [s0.stream(&options)?, s1.stream(&options)?];
    let mut sent = [(0usize, 0i64); 2];
    while let Some((track, samples)) = read_frame(&mut input)? {
        // Never skip a frame (every later time would shift): silence for
        // samples that aren't numbers, and a busy model is asked again.
        let samples: Vec<f32> = samples
            .into_iter()
            .map(|x| if x.is_finite() { x } else { 0.0 })
            .collect();
        let mut tries = 0;
        let u = loop {
            match streams[track].feed(&samples) {
                Err(transcribe_cpp::Error::Busy(e)) if tries < 100 => {
                    tries += 1;
                    eprintln!("busy, again: {e}");
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                r => break r?,
            }
        };
        let state = (u.segments.len(), u.processed_ms);
        if state == sent[track] {
            continue;
        }
        sent[track] = state;
        let update = to_update(track, &u.segments, u.processed_ms);
        serde_json::to_writer(&mut output, &update)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
    Ok(())
}

/// The stream's segments as the track's turns so far, cut at what it has
/// decided.
fn to_update(track: usize, segs: &[transcribe_cpp::SpeakerSegment], until_ms: i64) -> StreamUpdate {
    let until_s = until_ms as f64 / 1000.0;
    StreamUpdate {
        track,
        turns: segs
            .iter()
            .filter(|s| (s.t0_ms as f64 / 1000.0) < until_s)
            .map(|s| SpeakerTurn {
                start_s: s.t0_ms as f64 / 1000.0,
                end_s: (s.t1_ms as f64 / 1000.0).min(until_s),
                speaker: format!("T{}", s.speaker_id),
                embedding: None,
            })
            .collect(),
        until_s,
    }
}

/// One frame; `None` at the end of the input.
fn read_frame(input: &mut impl Read) -> Result<Option<(usize, Vec<f32>)>> {
    let mut head = [0u8; 5];
    match input.read_exact(&mut head) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    let track = head[0] as usize;
    let n = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if track > 1 || n > MAX_FRAME {
        bail!("bad frame (track {track}, {n} samples)");
    }
    let mut bytes = vec![0u8; n * 4];
    input.read_exact(&mut bytes)?;
    let samples = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    Ok(Some((track, samples)))
}

fn frame(track: usize, samples: &[f32]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(5 + samples.len() * 4);
    buf.push(track as u8);
    buf.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    for s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    buf
}

#[cfg(test)]
fn write_frame(out: &mut impl Write, track: usize, samples: &[f32]) -> std::io::Result<()> {
    out.write_all(&frame(track, samples))
}

/// The app's side: starts the worker at the first audio and talks to it.
pub struct ChildStream {
    models: PathBuf,
    child: Option<Running>,
    /// The running worker, shared with [`SpeakerStream::stopper`] so the
    /// stop kills it at once, also while a feed waits.
    proc: Arc<Mutex<Option<Child>>>,
    stopped: Arc<AtomicBool>,
    feeds: u64,
    /// The worker's highest memory footprint seen, bytes.
    peak: u64,
    /// Starts tried, and when to try again after a failed one.
    starts: u32,
    retry_at: Option<Instant>,
    /// Seconds of each track that went by before the worker ran: its
    /// times start there.
    skipped: [f64; 2],
    /// Per track: seconds sent to the worker, and decided by it.
    sent_s: [f64; 2],
    done_s: [f64; 2],
    answered: bool,
    /// When the worker last decided more audio.
    progress_at: Option<Instant>,
}

struct Running {
    pid: u32,
    /// To the thread that writes the worker's stdin, so a busy or hung
    /// worker never blocks the feed.
    frames: SyncSender<Vec<u8>>,
    updates: Receiver<StreamUpdate>,
    /// The worker's own error line, once it printed one.
    error: Receiver<String>,
    band: super::priority::Class,
}

impl ChildStream {
    pub fn new(models: PathBuf) -> Self {
        Self {
            models,
            child: None,
            proc: Default::default(),
            stopped: Default::default(),
            feeds: 0,
            peak: 0,
            starts: 0,
            retry_at: None,
            skipped: [0.0; 2],
            sent_s: [0.0; 2],
            done_s: [0.0; 2],
            answered: false,
            progress_at: None,
        }
    }

    fn start(&self) -> Result<Running> {
        // The windows' worker downloads the model on a new install: until
        // then there is nothing to start (tried again later).
        let model = self.models.join(diarize::models::SORTFORMER_Q8_0.path);
        if !model.exists() {
            bail!("no Sortformer model yet");
        }
        let exe = std::env::current_exe()?;
        let mut child = Command::new(exe)
            .arg(FLAG)
            .arg(&self.models)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("start the speaker stream worker")?;
        let mut stdin = child.stdin.take().context("no stdin")?;
        let (frames, to_write) = mpsc::sync_channel::<Vec<u8>>(QUEUE);
        std::thread::Builder::new()
            .name("meeting-stream-in".into())
            .spawn(move || {
                // Ends when the worker is gone (write fails) or the parent
                // dropped its side.
                while let Ok(f) = to_write.recv() {
                    if stdin.write_all(&f).is_err() {
                        break;
                    }
                }
            })?;
        let stdout = child.stdout.take().context("no stdout")?;
        let stderr = child.stderr.take().context("no stderr")?;
        let (tx, updates) = mpsc::channel();
        std::thread::Builder::new()
            .name("meeting-stream-out".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    match serde_json::from_str::<StreamUpdate>(&line) {
                        Ok(u) => {
                            if tx.send(u).is_err() {
                                break;
                            }
                        }
                        Err(e) => log::warn!("Speaker stream: bad line: {e}"),
                    }
                }
            })?;
        // ggml logs on stderr: read it all so the pipe never fills, keep
        // only the worker's own error line.
        let (etx, error) = mpsc::channel();
        std::thread::Builder::new()
            .name("meeting-stream-err".into())
            .spawn(move || {
                for line in BufReader::new(stderr).lines() {
                    let Ok(line) = line else { break };
                    if let Some(e) = line.strip_prefix(ERROR_PREFIX) {
                        let _ = etx.send(e.trim().to_string());
                    }
                }
            })?;
        log::info!("Live speakers: stream worker started (pid {})", child.id());
        let pid = child.id();
        *self.proc.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);
        // The stop came while this one started: it found nothing to kill.
        if self.stopped.load(Ordering::SeqCst) {
            kill(&self.proc);
            bail!("stopped");
        }
        Ok(Running {
            pid,
            frames,
            updates,
            error,
            band: super::priority::Class::Normal,
        })
    }
}

impl SpeakerStream for ChildStream {
    fn stopper(&self) -> Box<dyn Fn() + Send + Sync> {
        let (proc, stopped) = (self.proc.clone(), self.stopped.clone());
        Box::new(move || {
            stopped.store(true, Ordering::SeqCst);
            if kill(&proc) {
                log::info!("Live speakers: stream worker killed at the stop");
            }
        })
    }

    fn feed(&mut self, track: usize, samples: &[f32]) -> Result<Vec<StreamUpdate>> {
        let track = track.min(1);
        if self.stopped.load(Ordering::Relaxed) {
            bail!("stopped");
        }
        if self.child.is_none() {
            let wait = self.retry_at.is_some_and(|t| Instant::now() < t);
            let started = if wait {
                None
            } else {
                self.starts += 1;
                match self.start() {
                    Ok(r) => Some(r),
                    // No model yet: the windows download it, however long
                    // that takes; that wait counts no start.
                    Err(e) if format!("{e:#}").contains("no Sortformer model yet") => {
                        self.starts -= 1;
                        log::info!("Live speakers: stream waits for its model");
                        None
                    }
                    Err(e) if self.starts < STARTS => {
                        log::info!("Live speakers: stream not started yet ({e:#}); trying again");
                        None
                    }
                    Err(e) => return Err(e),
                }
            };
            match started {
                Some(r) => self.child = Some(r),
                None => {
                    if !wait {
                        self.retry_at = Some(Instant::now() + RETRY);
                    }
                    // This audio is not the stream's: its times start later.
                    self.skipped[track] += samples.len() as f64 / 16_000.0;
                    return Ok(Vec::new());
                }
            }
        }
        let Some(r) = self.child.as_mut() else {
            return Ok(Vec::new());
        };
        self.feeds += 1;
        // In the background band while a meeting records (recording wins).
        super::priority::follow_recording_child(r.pid, &mut r.band);
        if self.feeds % 10 == 0 {
            if let Some(b) = super::memguard::footprint_of(r.pid as i32) {
                self.peak = self.peak.max(b);
                if b > MAX_BYTES {
                    bail!(
                        "speaker stream worker used {:.1} GB; stopped",
                        b as f64 / 1e9
                    );
                }
            }
        }
        // A full queue is a burst (a late system track's padding, the first
        // start's shaders) or a hang: wait up to [`FULL_WAIT`] for room.
        let mut f = frame(track, samples);
        let waited = Instant::now();
        loop {
            match r.frames.try_send(f) {
                Ok(()) => break,
                Err(TrySendError::Full(_)) if self.stopped.load(Ordering::Relaxed) => {
                    bail!("stopped")
                }
                Err(TrySendError::Full(back)) if waited.elapsed() < FULL_WAIT => {
                    f = back;
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(TrySendError::Full(_)) => bail!(
                    "speaker stream worker stuck ({QUEUE} frames waiting for {} s); stopped",
                    FULL_WAIT.as_secs()
                ),
                Err(TrySendError::Disconnected(_)) => {
                    let why = r
                        .error
                        .try_recv()
                        .unwrap_or_else(|_| "no error message".into());
                    bail!("speaker stream worker ended: {why}");
                }
            }
        }
        let mut latest: [Option<StreamUpdate>; 2] = [None, None];
        loop {
            match r.updates.try_recv() {
                Ok(mut u) => {
                    let k = u.track.min(1);
                    // In the call's time, not the worker's.
                    let at = self.skipped[k];
                    for t in &mut u.turns {
                        t.start_s += at;
                        t.end_s += at;
                    }
                    u.until_s += at;
                    if u.until_s - at > self.done_s[k] {
                        self.progress_at = Some(Instant::now());
                    }
                    self.done_s[k] = u.until_s - at;
                    self.answered = true;
                    latest[k] = Some(u);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let why = r
                        .error
                        .try_recv()
                        .unwrap_or_else(|_| "no error message".into());
                    bail!("speaker stream worker ended: {why}");
                }
            }
        }
        self.sent_s[track] += samples.len() as f64 / 16_000.0;
        let behind = self.sent_s[track] - self.done_s[track];
        let stalled = self.progress_at.is_some_and(|t| t.elapsed() > NO_PROGRESS);
        if self.answered && behind > MAX_BEHIND_S && stalled {
            bail!("speaker stream {behind:.0} s behind the call; stopped");
        }
        Ok(latest.into_iter().flatten().collect())
    }
}

/// Kills the worker and waits for it to go; the log line says how it did.
fn kill(proc: &Mutex<Option<Child>>) -> bool {
    let Some(mut c) = proc.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return false;
    };
    // The windows decide everything from the stop on: no need to let it
    // finish.
    let _ = c.kill();
    let _ = c.wait();
    true
}

impl Drop for ChildStream {
    fn drop(&mut self) {
        self.child = None;
        kill(&self.proc);
        if self.feeds > 0 {
            log::info!(
                "Live speakers: stream worker stopped after {} feeds (peak {:.0} MB)",
                self.feeds,
                self.peak as f64 / 1e6
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_go_through_the_pipe_unchanged() {
        let mut buf = Vec::new();
        write_frame(&mut buf, 1, &[0.25, -0.5, 1.0]).unwrap();
        write_frame(&mut buf, 0, &[]).unwrap();
        let mut r = &buf[..];
        assert_eq!(
            read_frame(&mut r).unwrap(),
            Some((1, vec![0.25, -0.5, 1.0]))
        );
        assert_eq!(read_frame(&mut r).unwrap(), Some((0, vec![])));
        assert_eq!(read_frame(&mut r).unwrap(), None);
    }

    // `sleep` and `kill -0` stand in for the worker: Unix only.
    #[cfg(unix)]
    #[test]
    fn the_stop_kills_the_worker_at_once() {
        let mut s = ChildStream::new(std::env::temp_dir());
        let child = Command::new("sleep").arg("60").spawn().unwrap();
        let pid = child.id();
        *s.proc.lock().unwrap() = Some(child);
        let t = std::time::Instant::now();
        (s.stopper())();
        assert!(t.elapsed() < Duration::from_secs(5));
        assert!(s.proc.lock().unwrap().is_none());
        // Gone (reaped): no such process any more.
        let alive = Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(!alive, "worker {pid} still there");
        // And no new one starts afterwards.
        assert!(s.feed(0, &[0.0; 16]).is_err());
    }

    #[test]
    fn a_garbled_frame_is_an_error() {
        let mut r: &[u8] = &[7, 1, 0, 0, 0];
        assert!(read_frame(&mut r).is_err());
    }

    #[test]
    fn without_the_model_the_worker_says_so() {
        let dir = std::env::temp_dir().join(format!("sokki-stream-none-{}", std::process::id()));
        let e = run_inner(&[dir.display().to_string()], &[][..], Vec::new()).unwrap_err();
        assert!(format!("{e:#}").contains("no Sortformer model"), "{e:#}");
    }
}
