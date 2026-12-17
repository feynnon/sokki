//! Speakers during the call, on one real recording: how soon each line of
//! the transcript has a speaker, whether it is the speaker the finished note
//! gives it, and whether it changes. Compares
//!
//! - `windows`: today, speaker windows every 5 min plus a provisional one
//!   every 2 min (`sokki_engine::live`);
//! - `quick`: the same windows, and after the last one every couple of
//!   seconds of speech matched by voice against the speakers found so far
//!   (`meeting_core::quick_speakers`);
//! - `stream-<preset>`: Sortformer's own streaming mode (transcribe-cpp's
//!   `DiarizeStream`), fed second by second.
//!
//! The reference is the finished note's speakers (`segments.jsonl`). Prints
//! numbers only; the per-line timeline (no text) goes to `out_dir`, which
//! must stay outside the repository.
//!
//!   cargo run --release --example live_speakers_eval -- <meeting dir> <out dir> [phase]
//!
//! phase: `windows`, `hops`, `stream-low`, `stream-high`, `score` (default:
//! all). Each phase caches its result in `out_dir`, so phases run apart
//! (e.g. under `/usr/bin/time -l` for CPU and memory).
use meeting_core::live::{CutConfig, PieceCutter};
use meeting_core::quick_speakers::{rms, Hop, QuickConfig, QuickLabeler, Sure};
use meeting_core::stitch::{StitchConfig, Stitcher};
use meeting_core::{Diarizer, SpeakerTurn};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const SR: f64 = 16_000.0;
/// What a piece's transcription takes once it is cut (live_eval: 3 min of
/// GPU work for 338 pieces).
const ASR_S: f64 = 0.5;
/// A provisional window every this many seconds (`live::SPEC_EVERY_S`).
const SPEC_EVERY_S: f64 = 120.0;
/// Stream feed size, seconds.
const FEED_S: f64 = 1.0;

fn decode(path: &Path) -> anyhow::Result<Vec<f32>> {
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-f", "f32le", "-ac", "1", "-ar", "16000", "-"])
        .output()?;
    anyhow::ensure!(out.status.success(), "ffmpeg failed on {}", path.display());
    Ok(out
        .stdout
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect())
}

fn slice(x: &[f32], a: f64, b: f64) -> &[f32] {
    let i = ((a * SR) as usize).min(x.len());
    let j = ((b * SR) as usize).min(x.len());
    &x[i..j.max(i)]
}

/// The tracks as the live worker sees them: lined up (the later one
/// padded, however late) and the mic echo-cancelled against the system.
fn tracks(dir: &Path) -> anyhow::Result<Vec<(String, Vec<f32>)>> {
    let mut mic = decode(&dir.join("mic.flac"))?;
    let mut sys = if dir.join("system.flac").exists() {
        decode(&dir.join("system.flac"))?
    } else {
        Vec::new()
    };
    if !sys.is_empty() {
        let t: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("timing.json"))?)?;
        let (m, s) = (
            t["mic_first_us"].as_u64().unwrap_or(0) as i64,
            t["system_first_us"].as_u64().unwrap_or(0) as i64,
        );
        if m > 0 && s > 0 {
            let pad = ((m - s).unsigned_abs() * 16_000 / 1_000_000) as usize;
            let later = if m > s { &mut mic } else { &mut sys };
            let mut p = vec![0.0f32; pad];
            p.extend_from_slice(later);
            *later = p;
        }
        meeting_core::aec::cancel_echo(&mut mic, &sys);
    }
    let mut v = vec![("mic".to_string(), mic)];
    if !sys.is_empty() {
        v.push(("system".to_string(), sys));
    }
    Ok(v)
}

/// One window run during the call.
#[derive(Serialize, Deserialize, Clone)]
struct Window {
    /// window, spec (provisional) or last.
    kind: String,
    a: f64,
    b: f64,
    /// Seconds the diarizer took (plus loading it: the app starts a worker
    /// process per window).
    dt: f64,
    turns: Vec<SpeakerTurn>,
}

#[derive(Serialize, Deserialize, Clone)]
struct HopRec {
    a: f64,
    b: f64,
    rms: f32,
    dt: f64,
    emb: Vec<f32>,
}

/// Per 100 ms frame of a stream run: when it got its final label and which.
#[derive(Serialize, Deserialize, Clone, Default)]
struct StreamRec {
    preset: String,
    /// Seconds of compute per feed, and the audio second it ended at.
    feeds: Vec<(f64, f64, i64)>,
    segments: Vec<(f64, f64, i32)>,
    load_s: f64,
}

fn models() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap()).join("Library/Caches/sokki/diarize-models")
}

fn phase_windows(track: &[f32]) -> anyhow::Result<Vec<Window>> {
    let t0 = Instant::now();
    let d = diarize::SortformerDiarizer::new(diarize::DiarizeConfig::new(models()))?;
    let load = t0.elapsed().as_secs_f64();
    let cfg = StitchConfig::default();
    let len = track.len() as f64 / SR;
    let mut out = Vec::new();
    let mut last_end: Option<f64> = None;
    let mut spec_from: Option<f64> = None;
    let mut now = 1.0;
    let run = |kind: &str, a: f64, b: f64, out: &mut Vec<Window>| -> anyhow::Result<()> {
        let t = Instant::now();
        let turns = d.diarize(slice(track, a, b))?;
        out.push(Window {
            kind: kind.into(),
            a,
            b,
            dt: t.elapsed().as_secs_f64() + load,
            turns,
        });
        Ok(())
    };
    while now <= len {
        if let Some((a, b)) = cfg.next_window(last_end, now) {
            run("window", a, b, &mut out)?;
            last_end = Some(b);
            spec_from = None;
        } else {
            let from = spec_from.unwrap_or(last_end.unwrap_or(0.0));
            if now - from >= SPEC_EVERY_S {
                let a = last_end.map_or(0.0, |e| (e - cfg.overlap_s).max(0.0));
                run("spec", a, now, &mut out)?;
                spec_from = Some(now);
            }
        }
        now += 1.0;
    }
    let a = last_end.map_or(0.0, |e| (e - cfg.overlap_s).max(0.0));
    run("last", a, len, &mut out)?;
    Ok(out)
}

fn phase_hops(track: &[f32], hop_s: f64) -> anyhow::Result<Vec<HopRec>> {
    let e = diarize::SpeakerEmbedder::new(&diarize::DiarizeConfig::new(models()))?;
    let len = track.len() as f64 / SR;
    let mut out = Vec::new();
    let mut a = 0.0;
    while a + hop_s <= len {
        let s = slice(track, a, a + hop_s);
        let r = rms(s);
        let t = Instant::now();
        let emb = if r >= 0.001 {
            e.embed(s).unwrap_or_default()
        } else {
            Vec::new()
        };
        out.push(HopRec {
            a,
            b: a + hop_s,
            rms: r,
            dt: t.elapsed().as_secs_f64(),
            emb,
        });
        a += hop_s;
    }
    Ok(out)
}

fn phase_stream(track: &[f32], preset: &str) -> anyhow::Result<StreamRec> {
    use transcribe_cpp::{
        DiarizeExtension, DiarizeOptions, Model, SortformerDiarizeOptions, SortformerPreset,
    };
    let p = match preset {
        "low" => SortformerPreset::LowLatency,
        "high" => SortformerPreset::HighLatency,
        _ => SortformerPreset::VeryHighLatency,
    };
    let t0 = Instant::now();
    let model = Model::load(models().join("diar_streaming_sortformer_4spk-v2.1-Q8_0.gguf"))?;
    let mut session = model.diarize_session()?;
    let load_s = t0.elapsed().as_secs_f64();
    let opts = DiarizeOptions {
        family: Some(DiarizeExtension::Sortformer(SortformerDiarizeOptions {
            preset: Some(p),
        })),
    };
    let mut stream = session.stream(&opts)?;
    let mut rec = StreamRec {
        preset: preset.into(),
        load_s,
        ..Default::default()
    };
    let step = (FEED_S * SR) as usize;
    let mut i = 0;
    while i < track.len() {
        let j = (i + step).min(track.len());
        let t = Instant::now();
        let u = stream.feed(&track[i..j])?;
        rec.feeds
            .push((t.elapsed().as_secs_f64(), j as f64 / SR, u.processed_ms));
        i = j;
    }
    let t = Instant::now();
    let u = stream.flush()?;
    rec.feeds.push((
        t.elapsed().as_secs_f64(),
        track.len() as f64 / SR,
        u.processed_ms,
    ));
    rec.segments = u
        .segments
        .iter()
        .map(|s| {
            (
                s.t0_ms as f64 / 1000.0,
                s.t1_ms as f64 / 1000.0,
                s.speaker_id,
            )
        })
        .collect();
    Ok(rec)
}

/// A line of the finished note (the reference).
#[derive(Clone)]
struct Line {
    a: f64,
    b: f64,
    speaker: String,
    /// When its text shows in the live column (the piece holding its end).
    shown: f64,
}

fn reference(dir: &Path, track: &str, audio: &[f32]) -> anyhow::Result<Vec<Line>> {
    let mut cutter = PieceCutter::new(CutConfig::default());
    let mut ends = Vec::new();
    for c in audio.chunks(16_000) {
        for (at, p) in cutter.push(c) {
            ends.push((at + p.len()) as f64 / SR);
        }
    }
    if let Some((at, p)) = cutter.finish() {
        ends.push((at + p.len()) as f64 / SR);
    }
    let mut v = Vec::new();
    for l in std::fs::read_to_string(dir.join("segments.jsonl"))?.lines() {
        let s: serde_json::Value = serde_json::from_str(l)?;
        if s["track"] != track {
            continue;
        }
        let (a, b) = (
            s["start_ms"].as_f64().unwrap_or(0.0) / 1000.0,
            s["end_ms"].as_f64().unwrap_or(0.0) / 1000.0,
        );
        let shown = ends.iter().copied().find(|e| *e >= b - 0.05).unwrap_or(b) + ASR_S;
        v.push(Line {
            a,
            b,
            speaker: s["speaker_id"].as_str().unwrap_or("?").to_string(),
            shown,
        });
    }
    Ok(v)
}

/// A strategy's labels over time: per line, (time, label, quick?) whenever
/// its label changes.
type Timeline = Vec<Vec<(f64, String, bool)>>;

fn record(tl: &mut Timeline, i: usize, t: f64, label: Option<(String, bool)>) {
    let Some((l, q)) = label else { return };
    match tl[i].last() {
        Some((_, x, xq)) if *x == l && *xq == q => {}
        _ => tl[i].push((t, l, q)),
    }
}

/// Plays windows (and hops, with `quick`) in the order they'd be ready.
fn simulate(
    lines: &[Line],
    windows: &[Window],
    hops: Option<(&[HopRec], QuickConfig)>,
) -> Timeline {
    enum Ev<'a> {
        W(&'a Window),
        H(&'a HopRec),
    }
    let mut evs: Vec<(f64, Ev)> = Vec::new();
    // Windows run one after another on one thread.
    let mut free = 0.0f64;
    for w in windows {
        let at = free.max(w.b) + w.dt;
        free = at;
        evs.push((at, Ev::W(w)));
    }
    if let Some((hs, cfg)) = &hops {
        let mut free = 0.0f64;
        for h in hs.iter() {
            if h.rms < cfg.min_rms || h.emb.is_empty() {
                continue;
            }
            let at = free.max(h.b) + h.dt;
            free = at;
            evs.push((at, Ev::H(h)));
        }
    }
    evs.sort_by(|x, y| x.0.total_cmp(&y.0));
    let cfg = StitchConfig::default();
    let mut st = Stitcher::new(cfg);
    let mut spec: Option<&Window> = None;
    let mut q = QuickLabeler::new(hops.as_ref().map(|h| h.1).unwrap_or_default());
    let mut tl: Timeline = vec![Vec::new(); lines.len()];
    let mut heard = 0.0f64;
    for (t, ev) in evs {
        match ev {
            Ev::W(w) => {
                if w.kind == "spec" {
                    spec = Some(w);
                } else {
                    st.add_window(w.a, w.b, w.turns.clone(), w.kind == "last");
                    spec = None;
                }
                let mut view = st.clone();
                if let Some(s) = spec {
                    if Some(s.b) > view.last_end_s() {
                        view.add_window(s.a, s.b, s.turns.clone(), false);
                    }
                }
                let until = if w.kind == "last" {
                    f64::INFINITY
                } else {
                    view.committed_s()
                };
                q.set_view(view.turns(), until);
                heard = heard.max(w.b);
            }
            Ev::H(h) => {
                q.add_hop(Hop {
                    start_s: h.a,
                    end_s: h.b,
                    embedding: h.emb.clone(),
                });
                heard = heard.max(h.b);
            }
        }
        for (i, l) in lines.iter().enumerate() {
            if l.a < heard {
                let lab = q
                    .label_at(l.a, l.b.min(heard))
                    .map(|x| (x.speaker, x.sure == Sure::Quick));
                record(&mut tl, i, t, lab);
            }
        }
    }
    tl
}

/// Windows where they reach; after that the stream's speakers, each named
/// after the window speaker it shares most time with where both have
/// spoken (`quick_speakers::StreamLabeler` in the app).
fn simulate_hybrid(
    lines: &[Line],
    windows: &[Window],
    rec: &StreamRec,
    one_to_one: bool,
) -> Timeline {
    use meeting_core::quick_speakers::StreamLabeler;
    enum Ev<'a> {
        W(&'a Window),
        S(f64),
    }
    let mut evs: Vec<(f64, Ev)> = Vec::new();
    let mut free = 0.0f64;
    for w in windows {
        let at = free.max(w.b) + w.dt;
        free = at;
        evs.push((at, Ev::W(w)));
    }
    let mut free = rec.load_s;
    for (dt, end, processed_ms) in &rec.feeds {
        let at = free.max(*end) + dt;
        free = at;
        evs.push((at, Ev::S(*processed_ms as f64 / 1000.0)));
    }
    evs.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut st = Stitcher::new(StitchConfig::default());
    let mut spec: Option<&Window> = None;
    let mut q = StreamLabeler::new(one_to_one);
    let mut tl: Timeline = vec![Vec::new(); lines.len()];
    let mut heard = 0.0f64;
    for (t, ev) in evs {
        match ev {
            Ev::W(w) => {
                if w.kind == "spec" {
                    spec = Some(w);
                } else {
                    st.add_window(w.a, w.b, w.turns.clone(), w.kind == "last");
                    spec = None;
                }
                let mut view = st.clone();
                if let Some(s) = spec {
                    if Some(s.b) > view.last_end_s() {
                        view.add_window(s.a, s.b, s.turns.clone(), false);
                    }
                }
                let until = if w.kind == "last" {
                    f64::INFINITY
                } else {
                    view.committed_s()
                };
                q.set_view(view.turns(), until);
            }
            Ev::S(done) => {
                let segs: Vec<SpeakerTurn> = rec
                    .segments
                    .iter()
                    .filter(|x| x.0 < done)
                    .map(|x| SpeakerTurn {
                        start_s: x.0,
                        end_s: x.1.min(done),
                        speaker: format!("T{}", x.2),
                        embedding: None,
                    })
                    .collect();
                q.set_stream(segs, done);
                heard = heard.max(done);
            }
        }
        for (i, l) in lines.iter().enumerate() {
            if l.a < heard.max(q.view_until().min(1e9)) {
                let lab = q
                    .label_at(l.a, l.b)
                    .map(|x| (x.speaker, x.sure == Sure::Quick));
                record(&mut tl, i, t, lab);
            }
        }
    }
    tl
}

fn simulate_stream(lines: &[Line], rec: &StreamRec) -> Timeline {
    // When each moment of audio got its final label.
    let mut done_at: Vec<(f64, f64)> = Vec::new(); // (processed up to s, at wall s)
    let mut free = rec.load_s;
    for (dt, end, processed_ms) in &rec.feeds {
        let at = free.max(*end) + dt;
        free = at;
        done_at.push((*processed_ms as f64 / 1000.0, at));
    }
    let mut tl: Timeline = vec![Vec::new(); lines.len()];
    for (i, l) in lines.iter().enumerate() {
        let mut by: HashMap<i32, f64> = HashMap::new();
        for (a, b, s) in &rec.segments {
            let x = (b.min(l.b) - a.max(l.a)).max(0.0);
            if x > 0.0 {
                *by.entry(*s).or_default() += x;
            }
        }
        let Some((s, _)) = by.into_iter().max_by(|x, y| x.1.total_cmp(&y.1)) else {
            continue;
        };
        // Labelled once the stream's final output reaches past its middle.
        let mid = (l.a + l.b) / 2.0;
        if let Some((_, at)) = done_at.iter().find(|(p, _)| *p >= mid) {
            tl[i].push((*at, format!("T{s}"), false));
        }
    }
    tl
}

/// One-to-one map from a strategy's final labels to the reference speakers,
/// most shared time first.
fn mapping(lines: &[Line], tl: &Timeline) -> HashMap<String, String> {
    let mut pairs: HashMap<(String, String), f64> = HashMap::new();
    for (l, t) in lines.iter().zip(tl) {
        if let Some((_, lab, _)) = t.last() {
            *pairs.entry((lab.clone(), l.speaker.clone())).or_default() += l.b - l.a;
        }
    }
    let mut v: Vec<_> = pairs.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut m = HashMap::new();
    let mut used: Vec<String> = Vec::new();
    for ((lab, r), _) in v {
        if m.contains_key(&lab) || used.contains(&r) {
            continue;
        }
        used.push(r.clone());
        m.insert(lab, r);
    }
    m
}

#[derive(Serialize)]
struct Score {
    strategy: String,
    track: String,
    lines: usize,
    /// Share of lines with a speaker the moment their text shows.
    named_when_shown: f64,
    /// Seconds from the text showing to its first speaker: median, p90.
    wait_median_s: f64,
    wait_p90_s: f64,
    /// Seconds from the end of the speech to its first speaker: median.
    after_speech_median_s: f64,
    /// Share of lines whose first speaker is the finished note's.
    first_right: f64,
    /// Share whose speaker at the stop is the finished note's.
    final_right: f64,
    /// Share of lines whose speaker changed at least once.
    changed: f64,
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() - 1) as f64 * p).round() as usize]
}

fn score(strategy: &str, track: &str, lines: &[Line], tl: &Timeline) -> Score {
    let m = mapping(lines, tl);
    let right = |lab: &str, l: &Line| m.get(lab).is_some_and(|r| *r == l.speaker);
    let (mut named, mut first_ok, mut final_ok, mut changed) = (0, 0, 0, 0);
    let (mut wait, mut after) = (Vec::new(), Vec::new());
    for (l, t) in lines.iter().zip(tl) {
        let Some((t0, lab0, _)) = t.first() else {
            wait.push(f64::INFINITY);
            continue;
        };
        if *t0 <= l.shown {
            named += 1;
        }
        wait.push((t0 - l.shown).max(0.0));
        after.push(t0 - l.b);
        if right(lab0, l) {
            first_ok += 1;
        }
        if right(&t.last().unwrap().1, l) {
            final_ok += 1;
        }
        let mut labs: Vec<&str> = t.iter().map(|x| x.1.as_str()).collect();
        labs.dedup();
        if labs.len() > 1 {
            changed += 1;
        }
    }
    let n = lines.len().max(1) as f64;
    Score {
        strategy: strategy.into(),
        track: track.into(),
        lines: lines.len(),
        named_when_shown: named as f64 / n,
        wait_median_s: pct(&mut wait.clone(), 0.5),
        wait_p90_s: pct(&mut wait, 0.9),
        after_speech_median_s: pct(&mut after, 0.5),
        first_right: first_ok as f64 / n,
        final_right: final_ok as f64 / n,
        changed: changed as f64 / n,
    }
}

fn cached<T: Serialize + for<'de> Deserialize<'de>>(
    file: &Path,
    run: bool,
    f: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<Option<T>> {
    if let Ok(s) = std::fs::read_to_string(file) {
        return Ok(Some(serde_json::from_str(&s)?));
    }
    if !run {
        return Ok(None);
    }
    let v = f()?;
    std::fs::write(file, serde_json::to_string(&v)?)?;
    Ok(Some(v))
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(&args[0]);
    let out = PathBuf::from(&args[1]);
    let phase = args.get(2).cloned().unwrap_or_else(|| "all".into());
    let on = |p: &str| phase == "all" || phase == p;
    std::fs::create_dir_all(&out)?;
    let hop_s: f64 = std::env::var("HOP_S")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.0);
    if phase != "score" {
        transcribe_cpp::init_backends_default().map_err(|e| anyhow::anyhow!("backends: {e}"))?;
    }
    let tracks = tracks(&dir)?;
    let mut scores = Vec::new();
    let mut timelines = serde_json::Map::new();
    for (name, audio) in &tracks {
        let t0 = Instant::now();
        let windows = cached(
            &out.join(format!("windows_{name}.json")),
            on("windows"),
            || phase_windows(audio),
        )?;
        if on("windows") {
            eprintln!("{name}: windows {:.1}s", t0.elapsed().as_secs_f64());
        }
        let hops = cached(
            &out.join(format!("hops_{name}_{hop_s}.json")),
            on("hops"),
            || phase_hops(audio, hop_s),
        )?;
        let mut streams = Vec::new();
        for p in ["low", "high"] {
            let ph = format!("stream-{p}");
            if let Some(r) = cached(
                &out.join(format!("stream_{name}_{p}.json")),
                on(&ph),
                || phase_stream(audio, p),
            )? {
                streams.push(r);
            }
        }
        if !on("score") {
            continue;
        }
        let lines = reference(&dir, name, audio)?;
        let len = audio.len() as f64 / SR;
        let mut tls: Vec<(String, Timeline)> = Vec::new();
        if let Some(w) = &windows {
            tls.push(("windows".into(), simulate(&lines, w, None)));
            if let Some(h) = &hops {
                for sv in [0.4f32, 0.5, 0.6] {
                    let cfg = QuickConfig {
                        hop_s,
                        same_voice: sv,
                        ..Default::default()
                    };
                    tls.push((format!("quick-{sv}"), simulate(&lines, w, Some((h, cfg)))));
                }
            }
        }
        for r in &streams {
            tls.push((format!("stream-{}", r.preset), simulate_stream(&lines, r)));
            if let Some(w) = &windows {
                tls.push((
                    format!("hybrid-{}", r.preset),
                    simulate_hybrid(&lines, w, r, false),
                ));
                tls.push((
                    format!("hybrid1-{}", r.preset),
                    simulate_hybrid(&lines, w, r, true),
                ));
            }
        }
        let mut per = serde_json::Map::new();
        for (s, tl) in &tls {
            let sc = score(s, name, &lines, tl);
            println!("{}", serde_json::to_string(&sc)?);
            scores.push(sc);
            per.insert(s.clone(), serde_json::to_value(tl)?);
        }
        // Compute cost per audio minute.
        if let Some(w) = &windows {
            let spent: f64 = w.iter().map(|w| w.dt).sum();
            println!(
                "{{\"cost\":\"windows\",\"track\":\"{name}\",\"s_per_audio_min\":{:.2},\"n\":{}}}",
                spent / (len / 60.0),
                w.len()
            );
        }
        if let Some(h) = &hops {
            let spent: f64 = h.iter().map(|h| h.dt).sum();
            println!(
                "{{\"cost\":\"hops\",\"track\":\"{name}\",\"s_per_audio_min\":{:.2}}}",
                spent / (len / 60.0)
            );
        }
        for r in &streams {
            let spent: f64 = r.feeds.iter().map(|f| f.0).sum();
            println!(
                "{{\"cost\":\"stream-{}\",\"track\":\"{name}\",\"s_per_audio_min\":{:.2}}}",
                r.preset,
                spent / (len / 60.0)
            );
        }
        timelines.insert(
            name.clone(),
            serde_json::json!({
                "len_s": len,
                "lines": lines.iter().map(|l| serde_json::json!({"a": l.a, "b": l.b, "ref": l.speaker, "shown": l.shown})).collect::<Vec<_>>(),
                "labels": per,
            }),
        );
    }
    if on("score") {
        std::fs::write(
            out.join("timeline.json"),
            serde_json::to_string(&timelines)?,
        )?;
        std::fs::write(out.join("scores.json"), serde_json::to_string(&scores)?)?;
    }
    Ok(())
}
