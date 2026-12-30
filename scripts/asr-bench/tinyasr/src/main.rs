//! Runs TinyASR over a list of clips, in the format of `crates/meeting-e2e/examples/asr_bench`,
//! so `scripts/asr-bench/score.py` scores it next to the GGUF models.
//!
//!   tinyasr-bench MODEL_DIR MANIFEST.jsonl OUT.jsonl
//!
//! MODEL_DIR holds the unpacked files: `fr-de.tzf`, `en-es-it-pt.tzf`, `silero_vad.onnx`,
//! `tinylid.bin`. TinyASR recognises in exactly one language per session: German clips go to
//! the fr-de model, English ones to en-es-it-pt.
//!
//! Env:
//! - `TINYASR_MODE`: `file` (default; full-context pass of a finished recording, as after a
//!   dictation) or `stream` (the live session, fed 100 ms at a time; text = its final commits).
//! - `TINYASR_THREADS`: threads (default 4 for file, 1 for stream).
//! - `TINYASR_BEAM`: beam width (default 4, the author's benchmark setting).
//! - `TINYASR_LID=1`: pick German or English per clip with tinylid instead of the manifest.
//! - `TINYASR_VOCAB=file`: one phrase per line as hotwords (`set_context_phrases`).
//!
//! Per clip: `{"id","hyp","audio_s","proc_s","cpu_s","lang","after_end_s"}`; `after_end_s` is the
//! time from the end of the audio to the last words (stream: after `finish`). Last line:
//! `{"summary": {...}}` with load time, real-time factor, CPU seconds per audio second, peak RSS.
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::time::Instant;

use tinyasr::{Event, Models, Options, Session, Transcription, Word};

#[repr(C)]
struct Rusage {
    utime: [i64; 2],
    stime: [i64; 2],
    maxrss: i64,
    _rest: [i64; 13],
}

unsafe extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

fn rusage() -> Rusage {
    let mut u: Rusage = unsafe { std::mem::zeroed() };
    unsafe { getrusage(0, &mut u) };
    u
}

/// CPU seconds (user + system) of the whole process so far.
fn cpu_s() -> f64 {
    let u = rusage();
    (u.utime[0] + u.stime[0]) as f64 + (u.utime[1] + u.stime[1]) as f64 / 1e6
}

fn peak_rss_mb() -> f64 {
    let m = rusage().maxrss as f64;
    if cfg!(target_os = "macos") { m / 1e6 } else { m / 1e3 }
}

/// 16-bit PCM mono 16 kHz WAV (the set's format) to f32.
fn read_wav(path: &str) -> Result<Vec<f32>, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err(format!("{path}: not a WAV"));
    }
    let mut i = 12;
    let (mut ch, mut rate, mut bits) = (0u16, 0u32, 0u16);
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let n = u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
        let body = &b[i + 8..(i + 8 + n).min(b.len())];
        if id == b"fmt " {
            ch = u16::from_le_bytes(body[2..4].try_into().unwrap());
            rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
            bits = u16::from_le_bytes(body[14..16].try_into().unwrap());
        } else if id == b"data" {
            if ch != 1 || rate != 16_000 || bits != 16 {
                return Err(format!("{path}: need 16 kHz mono 16-bit, got {rate} Hz {ch} ch {bits} bit"));
            }
            return Ok(body.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).collect());
        }
        i += 8 + n + (n & 1);
    }
    Err(format!("{path}: no data chunk"))
}

fn join(words: &[Word]) -> String {
    let mut s = String::new();
    for w in words {
        if !s.is_empty() && !w.join {
            s.push(' ');
        }
        s.push_str(&w.text);
    }
    s
}

fn env_usize(k: &str, d: usize) -> usize {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        return Err("usage: tinyasr-bench MODEL_DIR MANIFEST.jsonl OUT.jsonl".into());
    }
    let dir = std::path::Path::new(&args[0]);
    let stream = std::env::var("TINYASR_MODE").is_ok_and(|v| v == "stream");
    let threads = env_usize("TINYASR_THREADS", if stream { 1 } else { 4 });
    let beam = env_usize("TINYASR_BEAM", 4);
    let use_lid = std::env::var("TINYASR_LID").is_ok_and(|v| v == "1");
    let vocab: Vec<String> = match std::env::var("TINYASR_VOCAB") {
        Ok(p) if !p.is_empty() => std::fs::read_to_string(&p)
            .map_err(|e| format!("{p}: {e}"))?
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect(),
        _ => Vec::new(),
    };
    let phrases: Vec<&str> = vocab.iter().map(String::as_str).collect();

    let t0 = Instant::now();
    let vad = dir.join("silero_vad.onnx");
    let mut models: HashMap<&str, Models> = HashMap::new();
    for (lang, file) in [("de", "fr-de.tzf"), ("en", "en-es-it-pt.tzf")] {
        let mut m = Models::load_file(dir.join(file), &vad).map_err(|e| format!("{file}: {e}"))?;
        m.set_threads(threads);
        models.insert(lang, m);
    }
    let lid = if use_lid {
        let mut l = tinyasr::lid::Model::from_file(dir.join("tinylid.bin")).map_err(|e| format!("tinylid: {e}"))?;
        l.set_vad(&std::fs::read(&vad).map_err(|e| e.to_string())?).map_err(|e| format!("tinylid vad: {e}"))?;
        l.set_threads(threads);
        Some(l)
    } else {
        None
    };
    let load_s = t0.elapsed().as_secs_f64();

    let manifest = std::io::BufReader::new(std::fs::File::open(&args[1]).map_err(|e| e.to_string())?);
    let mut out = std::fs::File::create(&args[2]).map_err(|e| e.to_string())?;
    let (mut audio_total, mut proc_total, mut cpu_total, mut n) = (0.0, 0.0, 0.0, 0usize);
    let (mut lid_right, mut lid_n) = (0usize, 0usize);
    for line in manifest.lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let clip: serde_json::Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        let id = clip["id"].as_str().unwrap_or_default().to_string();
        let wav = clip["wav"].as_str().unwrap_or_default();
        let want = clip["lang"].as_str().unwrap_or("de");
        let samples = read_wav(wav)?;
        let audio_s = samples.len() as f64 / 16_000.0;

        let start = Instant::now();
        let c0 = cpu_s();
        let lang: String = match &lid {
            Some(l) => {
                lid_n += 1;
                let got = l.detect(&samples, &["de", "en"]).map(|(c, _)| c).unwrap_or_else(|| "de".into());
                let got = if got.starts_with("en") { "en".to_string() } else { "de".to_string() };
                lid_right += usize::from(got == want);
                got
            }
            None => if want == "en" { "en".into() } else { "de".into() },
        };
        let m = &models[lang.as_str()];
        let (hyp, after_end_s) = if stream {
            let opt = Options { beam, ..Options::default() };
            let mut s = Session::new(m, &lang, opt)?;
            if !phrases.is_empty() {
                s.set_context_phrases(&phrases, 0.0);
            }
            let mut done: Vec<Word> = Vec::new();
            let apply = |evs: Vec<Event>, done: &mut Vec<Word>| {
                for e in evs {
                    match e {
                        Event::Commit(w) => done.extend(w),
                        Event::Replace(w) => *done = w,
                        _ => {}
                    }
                }
            };
            for chunk in samples.chunks(1_600) {
                let evs = s.push(chunk);
                apply(evs, &mut done);
            }
            let t_end = Instant::now();
            let evs = s.finish();
            apply(evs, &mut done);
            (join(&done), t_end.elapsed().as_secs_f64())
        } else {
            let mut t = Transcription::new(m, &lang, beam)?;
            if !phrases.is_empty() {
                t.set_context_phrases(&phrases, 0.0);
            }
            let mut words: Vec<Word> = Vec::new();
            t.push(&samples);
            t.finish();
            let t_end = Instant::now();
            for w in t.by_ref() {
                words.extend(w);
            }
            (join(&words), t_end.elapsed().as_secs_f64())
        };
        let proc_s = start.elapsed().as_secs_f64();
        let cpu = cpu_s() - c0;
        audio_total += audio_s;
        proc_total += proc_s;
        cpu_total += cpu;
        n += 1;
        let row = serde_json::json!({"id": id, "hyp": hyp, "audio_s": audio_s, "proc_s": proc_s,
            "cpu_s": cpu, "lang": lang, "after_end_s": after_end_s});
        writeln!(out, "{row}").map_err(|e| e.to_string())?;
    }
    let summary = serde_json::json!({"summary": {
        "model": format!("tinyasr {}", if stream { "stream" } else { "file" }), "clips": n,
        "load_s": load_s, "audio_s": audio_total, "proc_s": proc_total,
        "rtfx": audio_total / proc_total.max(1e-9), "cpu_per_audio_s": cpu_total / audio_total.max(1e-9),
        "threads": threads, "beam": beam, "peak_rss_mb": peak_rss_mb(),
        "lid": use_lid, "lid_right": lid_right, "lid_n": lid_n, "vocab_terms": vocab.len(),
    }});
    writeln!(out, "{summary}").map_err(|e| e.to_string())?;
    eprintln!("{summary}");
    Ok(())
}
