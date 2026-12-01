//! Search for the ask eval (`scripts/ask-eval/`): reads one JSON object per
//! line on stdin, `{"id", "queries": [..], "k", "since_ms"?, "until_ms"?,
//! "person"?}`, runs each query through `passages::search` (what the
//! Search page runs), fuses the lists by reciprocal rank (k = 60) and
//! prints `{"id", "ms", "passages": [..]}` per line.
//!
//!     cargo run --release --example ask_eval_search -- <index.sqlite> < in.jsonl > out.jsonl

use serde_json::{json, Value};
use sokki_index::passages::{self, PassageQuery};
use std::collections::HashMap;
use std::io::{BufRead, Write};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("index.sqlite");
    let ix = sokki_index::Index::open(std::path::Path::new(&path))?;
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let q: Value = serde_json::from_str(&line)?;
        let k = q["k"].as_u64().unwrap_or(20) as usize;
        let t = std::time::Instant::now();
        let mut score: HashMap<String, f64> = HashMap::new();
        let mut keep: HashMap<String, Value> = HashMap::new();
        for item in q["queries"].as_array().into_iter().flatten() {
            // A query is a string, or {"q": .., "w": weight} (default 1).
            let (text, weight) = match item {
                Value::Object(o) => (o.get("q").and_then(Value::as_str).unwrap_or(""), o.get("w").and_then(Value::as_f64).unwrap_or(1.0)),
                v => (v.as_str().unwrap_or(""), 1.0),
            };
            let pq = PassageQuery {
                query: text.into(),
                kinds: vec![],
                since_ms: q["since_ms"].as_i64(),
                until_ms: q["until_ms"].as_i64(),
                person: q["person"].as_str().map(String::from),
                limit: k,
                vector: None,
            };
            let r = passages::search(&ix, &pq)?;
            for (rank, p) in r.passages.into_iter().enumerate() {
                *score.entry(p.cite.clone()).or_default() += weight / (60.0 + rank as f64 + 1.0);
                keep.entry(p.cite.clone()).or_insert(serde_json::to_value(&p)?);
            }
        }
        let mut ranked: Vec<(String, f64)> = score.into_iter().collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let passages: Vec<Value> = ranked.into_iter().take(k).map(|(c, _)| keep.remove(&c).unwrap()).collect();
        writeln!(out, "{}", json!({"id": q["id"], "ms": t.elapsed().as_secs_f64() * 1000.0, "passages": passages}))?;
    }
    Ok(())
}
