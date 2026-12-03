//! One summary of a note's transcript through Sokki's own summary code.
//! sumbench NOTE.md TARGET OUT.json SETTINGS.json
//! TARGET: a llama-server base URL (configured like the built-in provider:
//! OpenAI-compatible, 16k context, no sampling sent), or `cli:claude:MODEL`
//! (Claude Code, as the `claude_cli` provider runs it). Glossary and user
//! name come from the app settings, as `process.rs` passes them.
//! Prints numbers only; the summary goes to OUT (private, outside the repo).
use meeting_core::cli_llm::CliKind;
use meeting_core::summary::{LlmConfig, LlmSummarizer};
use std::time::Instant;
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let md = std::fs::read_to_string(&a[1])?;
    let t = meeting_core::note::transcript_from_note(&md);
    let s: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[4])?)?;
    let m = &s["settings"]["meetings"];
    let mut cfg = if let Some(model) = a[2].strip_prefix("cli:claude:") {
        let bin = std::env::var("CLAUDE_BIN").unwrap_or_else(|_| "claude".into());
        LlmConfig::cli(CliKind::Claude, bin, model)
    } else {
        let mut c = LlmConfig::openai_compatible(a[2].clone(), "bench", None);
        c.context_tokens = 16_384;
        // As the built-in provider configures it (sokki_engine::llm).
        c.speaker_turns = std::env::var("SPEAKER_TURNS").as_deref() != Ok("0");
        c
    };
    cfg.keep_alive = None;
    cfg.user_name = m["user_name"].as_str().map(String::from);
    cfg.glossary = m["glossary"]
        .as_array()
        .map(|v| {
            v.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let llm = LlmSummarizer::new(cfg);
    let t0 = Instant::now();
    let (sum, st) = llm.summarize_with_stats(&t)?;
    let secs = t0.elapsed().as_secs_f64();
    std::fs::write(&a[3], serde_json::to_string_pretty(&sum)?)?;
    println!("{{\"segments\":{},\"est_tokens\":{},\"secs\":{:.1},\"requests\":{},\"chunks\":{},\"decisions\":{},\"tasks\":{},\"summary_chars\":{}}}",
        t.segments.len(), st.estimated_tokens, secs, st.requests, st.chunks, sum.decisions.len(), sum.action_items.len(), sum.summary.len());
    Ok(())
}
