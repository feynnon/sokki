//! `sokki transcribe` and `sokki ask`: Sokki's speech model and language
//! model for scripts and local agents, the same two commands as the Mac's
//! `scripts/sokki`. Neither needs the service running.

use anyhow::{bail, Context, Result};
use std::io::{IsTerminal, Read};

use std::time::Instant;

use crate::config::Config;

/// Any audio or video file to text: ffmpeg to 16 kHz mono (file protocol
/// and audio/video containers only, under Landlock: [`crate::ffmpeg`]),
/// then Parakeet.
/// `json` prints `{"text", "audio_secs", "model", "load_ms", ...}` like the
/// Mac command.
pub fn transcribe(file: &str, json: bool) -> Result<()> {
    if !std::path::Path::new(file).is_file() {
        bail!("no such file: {file}");
    }
    let ffmpeg = crate::ffmpeg::find("ffmpeg").context("needs ffmpeg (sudo pacman -S ffmpeg)")?;
    let input = std::path::Path::new(file);
    // Only the file itself, as a real audio or video container, under
    // Landlock where the kernel has it (crate::ffmpeg).
    let out = crate::ffmpeg::command(&ffmpeg, input)
        .context("preparing ffmpeg")?
        .args(["-vn", "-ac", "1", "-ar", "16000", "-f", "f32le", "-"])
        .output()
        .context("running ffmpeg")?;
    if !out.status.success() {
        return Err(crate::ffmpeg::failure(file, &out.stderr));
    }
    let samples = crate::audio::read_f32(&out.stdout[..]);
    let audio_secs = samples.len() as f64 / 16_000.0;

    let model = &crate::models::PARAKEET;
    if !crate::models::present(model) {
        bail!("the speech model is not downloaded yet: sokki models install");
    }
    let cfg = Config::load(&crate::paths::config_file())?;
    let t = Instant::now();
    let mut transcriber = sokki_engine::asr::LocalTranscriber::load(&crate::models::path(model))?;
    let lang = cfg.dictation.language.trim();
    if !lang.is_empty() {
        transcriber.set_language(Some(lang.to_string()));
    }
    let load_ms = t.elapsed().as_millis() as u64;
    let t = Instant::now();
    let text = transcriber.transcribe_long(&samples)?;
    let ms = t.elapsed().as_millis() as u64;

    if json {
        let model_id = model.path.trim_end_matches(".gguf");
        println!(
            "{}",
            serde_json::json!({
                "model": model_id,
                "audio_secs": audio_secs,
                "load_ms": load_ms,
                "transcribe_ms": [ms],
                "best_ms": ms,
                "text": text,
            })
        );
    } else {
        println!("{text}");
    }
    Ok(())
}

/// Asks the language model Sokki uses for summaries, through the same call
/// ([`sokki_engine::llm::ask`]): Ollama (thinking off unless `think`), an
/// OpenAI-style server, a cloud API or a coding CLI, as set in sokki.toml.
/// `local`: the local server (Ollama) even when a CLI or cloud API is set,
/// so nothing leaves the computer. The prompt is the arguments, with stdin
/// appended after a blank line.
pub fn ask(words: &[&str], think: bool, local: bool) -> Result<()> {
    let mut prompt = words.join(" ");
    if !std::io::stdin().is_terminal() {
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input)?;
        if !input.trim().is_empty() {
            prompt = if prompt.is_empty() {
                input
            } else {
                format!("{prompt}\n\n{input}")
            };
        }
    }
    if prompt.trim().is_empty() {
        bail!("usage: sokki ask [--local] PROMPT   (or pipe text in)");
    }
    let cfg = Config::load(&crate::paths::config_file())?;
    let mut llm = cfg.llm.clone();
    if local && sokki_engine::llm::leaves_device(&llm.provider) {
        llm.provider = "local".into();
    }
    if local && !sokki_engine::llm::on_this_computer(&llm.base_url) {
        bail!(
            "--local needs the language model on this computer, but base_url is {}",
            llm.base_url
        );
    }
    if let Some(model) = std::env::var("SOKKI_MODEL")
        .ok()
        .filter(|m| !m.trim().is_empty())
    {
        llm.provider = "local".into();
        llm.model = model.trim().to_string();
    }
    if think
        && (llm.provider != "local"
            || !sokki_engine::llm::is_ollama(llm.base_url.trim().trim_end_matches('/')))
    {
        eprintln!("sokki: --think works with Ollama models only; asking without it");
    }
    if llm.provider == "local"
        && sokki_engine::llm::is_ollama(llm.base_url.trim().trim_end_matches('/'))
        && sokki_engine::llm::check(&llm, &cfg.meetings.user_name, false).state == "not_running"
    {
        // A local Ollama that is installed but stopped is started first.
        let _ = sokki_engine::llm::start_ollama(&llm);
    }
    match sokki_engine::llm::ask(&llm, &cfg.meetings.user_name, &prompt, think) {
        Ok((answer, cli_fix)) => {
            if let Some(fix) = cli_fix {
                eprintln!("sokki: {fix}; the built-in model answered instead");
            }
            println!("{answer}");
            Ok(())
        }
        Err(e) => {
            if let Some(cli) = e
                .chain()
                .find_map(|c| c.downcast_ref::<meeting_core::cli_llm::CliError>())
            {
                bail!("{}", sokki_engine::llm::cli_fix(cli));
            }
            if llm.provider == "local"
                && sokki_engine::llm::is_ollama(llm.base_url.trim().trim_end_matches('/'))
            {
                let base = llm.base_url.trim().trim_end_matches('/');
                return Err(e.context(format!(
                    "the language model at {base} didn't answer (is Ollama running, with model {}?)",
                    llm.model
                )));
            }
            Err(e)
        }
    }
}
