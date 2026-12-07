//! One coach profile from made-up meetings with a real language model, as
//! the app writes it (`profile::write`: the default prompt, the vocabulary,
//! citation checks). For checking the prompt by eye:
//!
//! cargo run --example profile_run -- tests/fixtures/coach-profile-meetings.json claude_cli OUT.html [who|week]
//!
//! The meetings file: `[{id, title, started_ms, lines: [[start_s, speaker,
//! is_me, text], …]}]`, made up (never real meetings). A path ending in
//! `.sqlite` is a search index instead (a copy of a test app's or your own,
//! for checking a prompt on real meetings; the output stays on the Mac and
//! never goes into the repo): every meeting with the person, as the app
//! reads them ("Wer du bist" reads the newest `profile::MEETINGS`, "Diese
//! Woche" the last seven days; the numbers count over all).
use anyhow::Result;
use meeting_core::summary::LlmSummarizer;
use serde::Deserialize;
use sokki_engine::coach::turns;
use sokki_engine::llm::{self, LlmSettings};
use sokki_engine::profile::{self, MeetingText};
use sokki_index::coach::{RecentMeeting, TurnLine};
use std::time::Instant;

#[derive(Deserialize)]
struct M {
    id: String,
    title: String,
    started_ms: i64,
    lines: Vec<(i64, String, bool, String)>,
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let (file, provider, out) = (&args[1], &args[2], &args[3]);
    let kind = args
        .get(4)
        .and_then(|k| profile::Kind::parse(k))
        .unwrap_or_default();
    let meetings: Vec<MeetingText> = if file.ends_with(".sqlite") {
        let ix = sokki_index::Index::open(std::path::Path::new(file))?;
        profile::read_meetings(&ix, profile::ALL_MEETINGS)?
    } else {
        from_json(file)?
    };
    run(&meetings, provider, out, kind)
}

fn from_json(file: &str) -> Result<Vec<MeetingText>> {
    let ms: Vec<M> = serde_json::from_slice(&std::fs::read(file)?)?;
    Ok(ms
        .into_iter()
        .map(|m| {
            let lines: Vec<TurnLine> = m
                .lines
                .iter()
                .map(|(s, sp, me, text)| TurnLine {
                    start_ms: s * 1000,
                    end_ms: s * 1000 + 4_000,
                    speaker: sp.clone(),
                    speaker_id: Some(format!("s-{sp}")),
                    person_id: Some(if *me { "me".into() } else { sp.to_lowercase() }),
                    text: text.clone(),
                })
                .collect();
            MeetingText {
                meeting: RecentMeeting {
                    id: m.id,
                    title: Some(m.title),
                    started_ms: Some(m.started_ms),
                },
                turns: turns(&lines),
            }
        })
        .collect())
}

fn run(meetings: &[MeetingText], provider: &str, out: &str, kind: profile::Kind) -> Result<()> {
    let mut settings = LlmSettings {
        provider: provider.to_string(),
        ..Default::default()
    };
    if let Ok(m) = std::env::var("SOKKI_CLI_MODEL") {
        settings.cli_model = m;
    }
    let model = llm::open(&settings, "Ich")?;
    let cfg = model.config();
    let llm = LlmSummarizer::new(cfg.clone());
    let mut chat = |system: &str, user: &str| llm.chat_plain(system, user);
    let t0 = Instant::now();
    let p = profile::write(
        meetings,
        profile::Writer {
            chat: &mut chat,
            budget_tokens: 150_000,
            model: &cfg.model,
            provider,
            prompt: "",
            kind,
        },
        chrono::Local::now(),
    )?;
    std::fs::write(out, &p.html)?;
    eprintln!(
        "{:.0} s, {} bytes of HTML, cites {} kept, {} moved, {} not in the transcript, scripts {}",
        t0.elapsed().as_secs_f64(),
        p.html.len(),
        p.cites.kept,
        p.cites.moved,
        p.cites.unverified,
        p.html.matches("<script").count()
    );
    Ok(())
}
