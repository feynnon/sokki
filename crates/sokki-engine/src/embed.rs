//! The embedding model behind search by meaning: EmbeddingGemma-300M (Q8,
//! 334 MB), run by the same bundled llama-server as the summary model.
//!
//! Chosen on the ask eval over the person's own meetings (30.11.2026,
//! `docs/research/ask-meetings-eval-2026-11.md`, search lab): it beat
//! Qwen3-Embedding-0.6B at half the size, and with it the answer is among
//! the first five results for 83–92 % of the questions, against 53 % for
//! the word search. A question takes ~11 ms on an M1 Pro, ~0.4 GB RAM.
//! Licence: Gemma Terms of Use (google/embeddinggemma-300m).
//!
//! One server, started when first needed ([`warm`] when the search opens),
//! stopped after [`IDLE`] without use. Two requests at a time, so a
//! question doesn't wait behind a batch of windows being indexed.

use anyhow::{bail, Context, Result};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::llm::{self, Band, ModelFile, PullProgress, Server};

/// Stored with every vector; a new model means new vectors.
pub const MODEL_ID: &str = "embeddinggemma-300m-q8";

/// EmbeddingGemma-300M, Q8_0 as converted by ggml-org, pinned to one
/// revision.
pub const EMBED_MODEL: ModelFile = ModelFile {
    file: "embeddinggemma-300M-Q8_0.gguf",
    url: "https://huggingface.co/ggml-org/embeddinggemma-300M-GGUF/resolve/0f741b5a6585bd53aeb15cd1372c56f2a0f65e12/embeddinggemma-300M-Q8_0.gguf",
    sha256: "b5ce9d77a3fc4b3b39ccb5643c36777911cc4eb46a66962eadfa3f5f60490d63",
    size: 333_590_944,
};

/// Unused this long, the server stops and frees its memory.
pub const IDLE: Duration = Duration::from_secs(10 * 60);

/// Whether the model file is downloaded.
pub fn present() -> bool {
    llm::file_path(EMBED_MODEL.file)
        .and_then(|p| std::fs::metadata(p).ok())
        .is_some_and(|m| m.len() == EMBED_MODEL.size)
}

/// Whether this build can run it (it ships llama-server).
pub fn available() -> bool {
    llm::builtin_server().is_some_and(|p| p.exists())
}

/// Downloads the model, resuming a partial download; checks its SHA-256.
pub fn download(mut progress: impl FnMut(PullProgress)) -> Result<()> {
    let dest = llm::file_path(EMBED_MODEL.file).context("No folder for the model")?;
    llm::download_file(&EMBED_MODEL, &dest, &mut progress)
}

struct Running {
    server: Server,
    last: Instant,
}

static SERVER: Mutex<Option<Running>> = Mutex::new(None);
static REAPER: std::sync::Once = std::sync::Once::new();

fn slot() -> std::sync::MutexGuard<'static, Option<Running>> {
    SERVER.lock().unwrap_or_else(|e| e.into_inner())
}

/// The server's URL and key, starting it if needed.
fn endpoint() -> Result<(String, String)> {
    let mut s = slot();
    if let Some(r) = s.as_mut() {
        if r.server.running() {
            r.last = Instant::now();
            return Ok((r.server.base_url(), r.server.key().to_string()));
        }
        log::warn!("Embedding model stopped; starting it again");
        *s = None;
    }
    if !present() {
        bail!("The embedding model is not downloaded");
    }
    let bin = llm::builtin_server().context("This build of Sokki has no llama-server")?;
    let model = llm::file_path(EMBED_MODEL.file).context("No folder for the model")?;
    let args: Vec<std::ffi::OsString> = vec![
        "--model".into(),
        model.into(),
        "--embedding".into(),
        // A window is at most ~3,000 characters (~1,000 tokens).
        "--ctx-size".into(),
        "8192".into(),
        "--batch-size".into(),
        "4096".into(),
        "--ubatch-size".into(),
        "4096".into(),
        "--parallel".into(),
        "2".into(),
        "--no-ui".into(),
    ];
    let server = Server::spawn(&bin, MODEL_ID, args, Band::Normal)?;
    let out = (server.base_url(), server.key().to_string());
    *s = Some(Running {
        server,
        last: Instant::now(),
    });
    REAPER.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("embed-idle".into())
            .spawn(|| loop {
                std::thread::sleep(Duration::from_secs(30));
                let mut s = slot();
                if s.as_ref().is_some_and(|r| r.last.elapsed() > IDLE) {
                    *s = None; // dropping the server stops it
                    log::info!(
                        "Embedding model stopped after {} min unused",
                        IDLE.as_secs() / 60
                    );
                }
            });
    });
    Ok(out)
}

/// Whether the server is running now (a question gets its vector at once).
pub fn ready() -> bool {
    slot().as_mut().is_some_and(|r| r.server.running())
}

/// Starts the server in the background, so the next question doesn't wait
/// for it (~1 s). Does nothing when it runs or the model is missing.
pub fn warm() {
    if ready() || !present() || !available() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("embed-warm".into())
        .spawn(|| {
            if let Err(e) = endpoint() {
                log::warn!("Embedding model did not start: {e:#}");
            }
        });
}

/// Stops the server now (e.g. before a meeting's summary needs the memory).
pub fn stop() {
    *slot() = None;
}

/// Vectors for `texts`, in order. Starts the server when needed.
pub fn embed(texts: &[String]) -> Result<Vec<Vec<f32>>> {
    if texts.is_empty() {
        return Ok(vec![]);
    }
    let (base, key) = endpoint()?;
    let body = serde_json::json!({ "input": texts, "model": MODEL_ID });
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    // One agent keeps the connection open between questions.
    let resp: serde_json::Value = AGENT
        .get_or_init(|| llm::quick_agent(120))
        .post(&format!("{base}/embeddings"))
        .header("Authorization", &format!("Bearer {key}"))
        .send_json(&body)
        .context("embedding request")?
        .body_mut()
        .read_json()
        .context("embedding response")?;
    let data = resp["data"]
        .as_array()
        .context("no data in the embedding response")?;
    let mut out: Vec<(usize, Vec<f32>)> = data
        .iter()
        .map(|d| {
            let i = d["index"].as_u64().unwrap_or(0) as usize;
            let v = d["embedding"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_f64())
                        .map(|x| x as f32)
                        .collect()
                })
                .unwrap_or_default();
            (i, v)
        })
        .collect();
    out.sort_by_key(|(i, _)| *i);
    if out.len() != texts.len() {
        bail!("{} vectors for {} texts", out.len(), texts.len());
    }
    if let Some(r) = slot().as_mut() {
        r.last = Instant::now();
    }
    Ok(out.into_iter().map(|(_, v)| v).collect())
}
