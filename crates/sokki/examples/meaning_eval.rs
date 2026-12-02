//! Search by meaning, end to end through the shipped code (eval only):
//! builds an index from a meetings folder into a scratch file, cuts the
//! windows, embeds them with EmbeddingGemma through the bundled
//! llama-server (`sokki_engine::embed`), then runs each question through
//! `passages::search` twice, by words and by meaning, and prints the
//! passages and the times. Reads the source folders, writes only the index.
//!
//!     SOKKI_LLAMA_SERVER=… cargo run --release --example meaning_eval -- \
//!       <scratch index.sqlite> <app data dir> <models dir> < questions.jsonl > out.jsonl
//!
//! A question line: `{"id", "question"}`. `<models dir>/llm/` must hold
//! `embeddinggemma-300M-Q8_0.gguf`.

use serde_json::json;
use sokki_index::passages::{self, PassageQuery};
use sokki_index::windows;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let index = PathBuf::from(&args[1]);
    let data = PathBuf::from(&args[2]);
    let models = PathBuf::from(&args[3]);
    sokki_engine::llm::set_builtin_paths(sokki_engine::llm::BuiltinPaths {
        server: None,
        models_dir: Some(models),
    });
    let paths = sokki_index::Paths {
        index: index.clone(),
        meetings_dir: data.join("meetings"),
        history_db: Some(data.join("history.db")).filter(|p| p.exists()),
        user_name: std::env::var("SOKKI_USER_NAME").unwrap_or_else(|_| "Ich".into()),
        voice_profiles: Some(data.join("voice-profiles.json")).filter(|p| p.exists()),
        tag_rules: Default::default(),
    };
    let ix = sokki_index::Index::open(&index)?;
    let t = Instant::now();
    let r = sokki_index::sync(&ix, &paths)?;
    eprintln!(
        "sync: {} sources in {} ms",
        r.added + r.updated,
        t.elapsed().as_millis()
    );
    let t = Instant::now();
    let w = windows::refresh(&ix)?;
    eprintln!(
        "windows: {} from {} sources in {} ms",
        w.windows,
        w.sources,
        t.elapsed().as_millis()
    );
    let t = Instant::now();
    let mut n = 0;
    loop {
        let batch = windows::pending(&ix, sokki_engine::embed::MODEL_ID, 8)?;
        if batch.is_empty() {
            break;
        }
        let docs: Vec<String> = batch.iter().map(|b| b.doc.clone()).collect();
        let vecs = sokki_engine::embed::embed(&docs)?;
        n += vecs.len();
        windows::store(
            &ix,
            sokki_engine::embed::MODEL_ID,
            &batch
                .into_iter()
                .map(|b| b.hash)
                .zip(vecs)
                .collect::<Vec<_>>(),
        )?;
    }
    eprintln!("embedded {n} windows in {:.1} s", t.elapsed().as_secs_f64());
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let q: serde_json::Value = serde_json::from_str(&line)?;
        let text = q["question"].as_str().unwrap_or("").to_string();
        let mut row = json!({"id": q["id"]});
        for mode in ["words", "meaning"] {
            let t = Instant::now();
            let vector = if mode == "meaning" {
                let v = sokki_engine::embed::embed(&[windows::query_text(&text)])?;
                v.into_iter()
                    .next()
                    .map(|v| (sokki_engine::embed::MODEL_ID.to_string(), v))
            } else {
                None
            };
            let embed_ms = t.elapsed().as_secs_f64() * 1000.0;
            let pq = PassageQuery {
                query: text.clone(),
                limit: 20,
                vector,
                ..Default::default()
            };
            let r = passages::search(&ix, &pq)?;
            let ps: Vec<serde_json::Value> = r
                .passages
                .iter()
                .map(|p| json!({"ref": p.source_ref, "kind": p.kind, "start_ms": p.start_ms, "cite": p.cite}))
                .collect();
            row[mode] = json!({"embed_ms": embed_ms, "search_ms": r.took_ms, "total_ms": t.elapsed().as_secs_f64() * 1000.0, "passages": ps});
        }
        writeln!(out, "{row}")?;
    }
    Ok(())
}
