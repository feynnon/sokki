//! Runs one speech model over a list of clips, for `scripts/asr-bench/`.
//!
//! cargo run --release --example asr_bench -- MODEL.gguf MANIFEST.jsonl OUT.jsonl
//!
//! MANIFEST: one JSON object per line, `{"id": "...", "wav": "/abs/16k-mono.wav",
//! "lang": "de"}`. OUT: one line per clip, `{"id", "hyp", "audio_s", "proc_s"}`,
//! then a last line `{"summary": {...}}` with load time, total real-time factor
//! and peak memory. Clips longer than 30 s are read in 30 s pieces, like
//! `transcribe_wav`.
//!
//! `ASR_BENCH_LANG=1` passes each clip's `lang` as a hint (Sokki's default is
//! auto). `ASR_BENCH_VOCAB=file` passes one term per line as the model's
//! vocabulary, where the model supports it.
use std::io::{BufRead, Write};
use std::time::Instant;

use meeting_e2e::{read_wav_16k_mono, EngineTranscriber};

fn peak_rss_mb() -> f64 {
    // macOS reports ru_maxrss in bytes, Linux in kilobytes.
    let mut u: libc_rusage = unsafe { std::mem::zeroed() };
    unsafe { getrusage(0, &mut u) };
    if cfg!(target_os = "macos") {
        u.ru_maxrss as f64 / 1e6
    } else {
        u.ru_maxrss as f64 / 1e3
    }
}

#[repr(C)]
struct libc_rusage {
    ru_utime: [i64; 2],
    ru_stime: [i64; 2],
    ru_maxrss: i64,
    _rest: [i64; 13],
}

extern "C" {
    fn getrusage(who: i32, usage: *mut libc_rusage) -> i32;
}

#[derive(serde::Deserialize)]
struct Clip {
    id: String,
    wav: String,
    #[serde(default)]
    lang: Option<String>,
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        anyhow::bail!("usage: asr_bench MODEL.gguf MANIFEST.jsonl OUT.jsonl");
    }
    let t0 = Instant::now();
    let t = EngineTranscriber::load(std::path::Path::new(&args[0]))?;
    let load_s = t0.elapsed().as_secs_f64();
    let lang_hint = std::env::var("ASR_BENCH_LANG").is_ok_and(|v| v == "1");
    let vocab: Vec<String> = match std::env::var("ASR_BENCH_VOCAB") {
        Ok(p) if !p.is_empty() => std::fs::read_to_string(p)?
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect(),
        _ => Vec::new(),
    };

    let manifest = std::io::BufReader::new(std::fs::File::open(&args[1])?);
    let mut out = std::fs::File::create(&args[2])?;
    let (mut audio_total, mut proc_total, mut n) = (0.0, 0.0, 0usize);
    for line in manifest.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let clip: Clip = serde_json::from_str(&line)?;
        let samples = read_wav_16k_mono(std::path::Path::new(&clip.wav))?;
        let mut opts = t.run_options().clone();
        if lang_hint {
            opts.language = clip.lang.clone();
        }
        opts.vocabulary = vocab.clone();
        let start = Instant::now();
        let mut parts = Vec::new();
        for chunk in samples.chunks(16_000 * 30) {
            if chunk.len() < 1_600 {
                continue;
            }
            let r = t.run_with(chunk, &opts);
            parts.push(match r {
                Ok(tr) => tr.text.trim().to_string(),
                Err(e) => {
                    eprintln!("{}: {e}", clip.id);
                    String::new()
                }
            });
        }
        let proc_s = start.elapsed().as_secs_f64();
        let audio_s = samples.len() as f64 / 16_000.0;
        audio_total += audio_s;
        proc_total += proc_s;
        n += 1;
        writeln!(
            out,
            "{}",
            serde_json::json!({"id": clip.id, "hyp": parts.join(" "), "audio_s": audio_s, "proc_s": proc_s})
        )?;
    }
    let summary = serde_json::json!({"summary": {
        "model": args[0], "clips": n, "load_s": load_s, "audio_s": audio_total,
        "proc_s": proc_total, "rtfx": audio_total / proc_total.max(1e-9),
        "peak_rss_mb": peak_rss_mb(), "lang_hint": lang_hint, "vocab_terms": vocab.len(),
    }});
    writeln!(out, "{summary}")?;
    eprintln!("{summary}");
    Ok(())
}
