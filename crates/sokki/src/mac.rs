//! The `sokki` command on the Mac and on Windows: the app owns the models
//! and the data; this binary reads its files and talks to it over the local
//! socket. It replaces the old `scripts/sokki` (bash), with the same
//! `transcribe`, `ask` and `config`.
//!
//! Windows: the app's data is in `%APPDATA%\org.sokki.app`, the app is
//! `<install>\sokki.exe` and this binary `<install>\resources\bin\sokki.exe`
//! (the installer puts both in `%LOCALAPPDATA%\Sokki`).

use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
const INSTALLED_PLIST: &str = "/Applications/Sokki.app/Contents/Info.plist";

#[cfg(target_os = "macos")]
fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(windows)]
fn home() -> PathBuf {
    meeting_core::cli_llm::home_dir()
}

/// Windows: the installed app's version, from the entry its installer
/// writes for "Installed apps" (per user, else for everyone).
#[cfg(windows)]
fn installed_version() -> Option<String> {
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Sokki";
    ["HKCU", "HKLM"].iter().find_map(|root| {
        let out = Command::new("reg")
            .args(["query", &format!("{root}\\{KEY}"), "/v", "DisplayVersion"])
            .stderr(Stdio::null())
            .output()
            .ok()?;
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .find(|l| l.trim_start().starts_with("DisplayVersion"))
            .and_then(|l| l.split_whitespace().nth(2))
            .map(str::to_string)
    })
}

/// Windows: Tauri's log folder, `%LOCALAPPDATA%\<id>\logs`.
#[cfg(windows)]
fn logs_dir() -> PathBuf {
    env_path("LOCALAPPDATA")
        .unwrap_or_else(|| home().join("AppData").join("Local"))
        .join(sokki_api::MAC_APP_ID)
        .join("logs")
}

#[cfg(target_os = "macos")]
fn installed_version() -> Option<String> {
    plist("CFBundleShortVersionString")
}

#[cfg(target_os = "macos")]
fn logs_dir() -> PathBuf {
    home().join("Library/Logs").join(app_id())
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[cfg(target_os = "macos")]
fn plist(key: &str) -> Option<String> {
    let out = Command::new("defaults")
        .args(["read", INSTALLED_PLIST, key])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
}

/// The installed app's bundle id, so this works before and after an update
/// that renamed it.
#[cfg(target_os = "macos")]
fn app_id() -> String {
    plist("CFBundleIdentifier").unwrap_or_else(|| sokki_api::MAC_APP_ID.to_string())
}

/// Windows: the folder Tauri keeps the app's data in, `%APPDATA%\<id>`.
#[cfg(windows)]
fn app_folder() -> PathBuf {
    env_path("APPDATA")
        .unwrap_or_else(|| {
            meeting_core::cli_llm::home_dir()
                .join("AppData")
                .join("Roaming")
        })
        .join(sokki_api::MAC_APP_ID)
}

#[cfg(target_os = "macos")]
fn app_folder() -> PathBuf {
    home().join("Library/Application Support").join(app_id())
}

/// `~/Library/Application Support/org.sokki.app`: `SOKKI_DATA_DIR` for
/// tests, else `SOKKI_APP_DATA` (set by the hooks runner, so a hook a test
/// app runs reads that app's data), else the installed app's.
pub fn data_dir() -> PathBuf {
    env_path("SOKKI_DATA_DIR")
        .or_else(|| env_path("SOKKI_APP_DATA"))
        .unwrap_or_else(app_folder)
}

pub fn settings_file() -> PathBuf {
    env_path("SOKKI_SETTINGS").unwrap_or_else(|| data_dir().join("settings_store.json"))
}

#[cfg(target_os = "macos")]
pub(crate) fn app_bin() -> PathBuf {
    env_path("SOKKI_APP_BIN").unwrap_or_else(|| {
        let exe = plist("CFBundleExecutable").unwrap_or_else(|| "sokki".into());
        PathBuf::from("/Applications/Sokki.app/Contents/MacOS").join(exe)
    })
}

/// Windows: the app next to this binary's `resources\bin`, else where the
/// installer puts it.
#[cfg(windows)]
pub(crate) fn app_bin() -> PathBuf {
    env_path("SOKKI_APP_BIN").unwrap_or_else(|| {
        let beside = std::env::current_exe().ok().and_then(|me| {
            let install = me.parent()?.parent()?.parent()?.to_path_buf();
            Some(install.join("sokki.exe")).filter(|p| p.is_file())
        });
        beside.unwrap_or_else(|| {
            env_path("LOCALAPPDATA")
                .unwrap_or_default()
                .join("Sokki")
                .join("sokki.exe")
        })
    })
}

/// The built-in model's server inside the app.
fn llama_server() -> Result<PathBuf> {
    let bin = app_bin();
    #[cfg(target_os = "macos")]
    let p = bin
        .parent()
        .and_then(Path::parent)
        .map(|contents| contents.join("Resources/resources/llm/llama-server"));
    #[cfg(windows)]
    let p = bin.parent().map(|install| {
        install
            .join("resources")
            .join("llm")
            .join("llama-server.exe")
    });
    p.context("no Sokki app found")
}

fn settings() -> Value {
    std::fs::read_to_string(settings_file())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .map(|v| v["settings"].clone())
        .unwrap_or(Value::Null)
}

/// What `sokki docs` says about this Mac: settings, consents, connections.
pub fn machine() -> crate::docs::Machine {
    let data_dir = data_dir();
    let choices = std::fs::read_to_string(data_dir.join("voice-data/config.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    let home = home();
    crate::docs::Machine {
        settings: settings(),
        settings_file: settings_file(),
        slack_connected: data_dir.join("slack_auth.json").exists(),
        choices,
        mcp: crate::mcp::programs(),
        hooks: crate::hooks::summary(),
        app_version: installed_version(),
        logs_dir: logs_dir(),
        data_dir,
        home,
    }
}

fn meeting_setting(s: &Value, key: &str, default: &str) -> String {
    s["meetings"][key]
        .as_str()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or(default)
        .to_string()
}

/// The app's tag rules, as Sokki's settings hold them.
fn tag_rules_from_settings(s: &Value) -> meeting_core::tags::TagRules {
    let mut domain_tags = std::collections::BTreeMap::new();
    if let Some(map) = s["meetings"]["domain_tags"].as_object() {
        for (d, v) in map {
            let tags: Vec<String> = v
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect();
            if let Some(d) = meeting_core::tags::normalize_domain(d) {
                domain_tags.insert(d, meeting_core::tags::normalize_tags(&tags));
            }
        }
    }
    meeting_core::tags::TagRules {
        internal_domains: internal_domains_from_settings(s),
        domain_tags,
    }
}

fn internal_domains_from_settings(s: &Value) -> Vec<String> {
    let mut accounts = Vec::new();
    if let Some(a) = s["meetings"]["gmail_address"].as_str() {
        accounts.push(a.to_string());
    }
    if let Some(arr) = s["meetings"]["google_calendars"].as_array() {
        for v in arr {
            if let Some(a) = v.as_str() {
                accounts.push(a.to_string());
            }
        }
    }
    let configured: Vec<String> = s["meetings"]["internal_domains"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    meeting_core::tags::derive_internal_domains(&accounts, &configured)
}

pub fn memory_env() -> Result<crate::memory::Env> {
    let data = data_dir();
    let s = settings();
    Ok(crate::memory::Env {
        paths: sokki_index::Paths {
            index: env_path("SOKKI_INDEX").unwrap_or_else(|| data.join("index.sqlite")),
            meetings_dir: data.join("meetings"),
            history_db: Some(data.join("history.db")),
            user_name: meeting_setting(&s, "user_name", "Ich"),
            voice_profiles: Some(data.join("voice-profiles.json")),
            tag_rules: tag_rules_from_settings(&s),
        },
        audit_log: data.join("agent-access.log"),
    })
}

fn meetings_index() -> PathBuf {
    env_path("SOKKI_MEETINGS_INDEX").unwrap_or_else(|| data_dir().join("meetings/index.json"))
}

/// A meeting records or is being processed. Then a transcription or a
/// question to the model waits: on 2026-11-24 eight transcriptions started
/// from another session ran during a call, and the call audio went dead for
/// the rest of the meeting.
pub fn meeting_busy() -> bool {
    let Ok(text) = std::fs::read_to_string(meetings_index()) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    let list = v
        .as_array()
        .cloned()
        .or_else(|| v["meetings"].as_array().cloned())
        .unwrap_or_default();
    list.iter().any(|m| {
        matches!(
            m["status"]["kind"].as_str().or(m["status"].as_str()),
            Some("recording" | "processing")
        )
    })
}

pub fn wait_for_meeting() {
    if !meeting_busy() {
        return;
    }
    eprintln!("sokki: Sokki is recording or processing a meeting; waiting until it is done…");
    let every = std::env::var("SOKKI_WAIT_EVERY_S")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10u64);
    let began = Instant::now();
    while meeting_busy() {
        std::thread::sleep(Duration::from_secs(every));
    }
    eprintln!(
        "sokki: the meeting is done after {} s; going on.",
        began.elapsed().as_secs()
    );
}

/// Any audio or video file to text with Sokki's speech model: ffmpeg
/// (sandboxed on macOS, file protocol and audio/video containers only,
/// [`crate::ffmpeg`]) to a 16 kHz mono WAV, then the installed app's
/// headless `--transcribe-file`.
pub fn transcribe(file: &str, json: bool) -> Result<()> {
    if !Path::new(file).is_file() {
        bail!("no such file: {file}");
    }
    let bin = app_bin();
    if !bin.is_file() {
        bail!("Sokki is not installed at {}", bin.display());
    }
    #[cfg(target_os = "macos")]
    let (ffmpeg, get) = (
        crate::ffmpeg::find("ffmpeg").unwrap_or_else(|| PathBuf::from("/opt/homebrew/bin/ffmpeg")),
        "brew install ffmpeg",
    );
    #[cfg(windows)]
    let (ffmpeg, get) = (
        crate::ffmpeg::find("ffmpeg.exe").unwrap_or_default(),
        "winget install Gyan.FFmpeg",
    );
    if !ffmpeg.is_file() {
        bail!("needs ffmpeg: {get}");
    }
    let tmp = std::env::temp_dir().join(format!("sokki-transcribe-{}", std::process::id()));
    // A folder left by an earlier run with the same process id starts empty.
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let wav = tmp.join("audio.wav");
    let result = (|| -> Result<()> {
        // Only the file itself, as a real audio or video container; on
        // macOS in a sandbox that reads the file and writes only into tmp.
        #[cfg(target_os = "macos")]
        let mut ff =
            crate::ffmpeg::command(&ffmpeg, Path::new(file), &tmp).context("preparing ffmpeg")?;
        #[cfg(windows)]
        let mut ff = {
            let mut c = Command::new(&ffmpeg);
            c.args(["-nostdin", "-hide_banner", "-loglevel", "error"])
                .args(crate::ffmpeg::input_args(Path::new(file)))
                .stdin(Stdio::null());
            c
        };
        let st = ff
            .args(["-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", "-y"])
            .arg(&wav)
            .stdout(Stdio::null())
            .output()
            .context("running ffmpeg")?;
        if !st.status.success() {
            return Err(crate::ffmpeg::failure(file, &st.stderr));
        }
        wait_for_meeting();
        let out = Command::new(&bin)
            .arg("--transcribe-file")
            .arg(&wav)
            .arg("--json")
            .stdin(Stdio::null())
            .output()
            .context("running Sokki")?;
        if !out.status.success() {
            let log = String::from_utf8_lossy(&out.stderr);
            let tail: Vec<&str> = log.lines().rev().take(3).collect();
            for l in tail.iter().rev() {
                eprintln!("{l}");
            }
            bail!("transcription failed");
        }
        let text = String::from_utf8_lossy(&out.stdout);
        if json {
            println!("{}", text.trim());
        } else {
            let v: Value =
                serde_json::from_str(text.trim()).context("unreadable answer from Sokki")?;
            println!("{}", v["text"].as_str().unwrap_or_default());
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

/// Asks the language model Sokki uses for summaries, through the same
/// call ([`sokki_engine::llm::ask`]): the person's Claude Code, Codex or
/// other CLI (the built-in model takes over when it fails, as for a
/// summary), the built-in model, Ollama or a cloud API, as set in Sokki.
/// `local`: always the built-in model, so nothing leaves the computer.
/// `think` lets an Ollama model think first. The prompt is the arguments,
/// with stdin appended after a blank line.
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
    let s = settings();
    let chosen = std::env::var("SOKKI_MODEL")
        .ok()
        .filter(|m| !m.trim().is_empty());
    let llm = ask_settings(&s, local, chosen.as_deref());
    use sokki_engine::llm;
    // The built-in model (asked, or standing in for a failed CLI) runs in
    // llama-server from the app bundle for this one answer and stops with
    // this process.
    llm::set_builtin_paths(llm::BuiltinPaths {
        server: llama_server().ok(),
        models_dir: Some(data_dir().join("meeting-models")),
    });
    if llm.provider == llm::BUILTIN && !llm::model_present(&llm::BUILTIN_MODEL) {
        bail!(
            "the built-in language model isn't downloaded yet: Sokki › Models › Language model{}",
            if local {
                ""
            } else {
                " (or set SOKKI_MODEL to an Ollama model)"
            }
        );
    }
    if think && (llm.provider != "local" || !llm::is_ollama(llm.base_url.trim_end_matches('/'))) {
        eprintln!("sokki: --think works with Ollama models only; asking without it");
    }
    wait_for_meeting();
    let user = meeting_setting(&s, "user_name", "Ich");
    match llm::ask(&llm, &user, &prompt, think) {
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
                bail!("{}", llm::cli_fix(cli));
            }
            if llm.provider == "local" && llm::is_ollama(llm.base_url.trim_end_matches('/')) {
                let base = llm.base_url.trim_end_matches('/');
                return Err(e.context(format!(
                    "the language model at {base} didn't answer (is Ollama running, \
                     with model {}?)",
                    llm.model
                )));
            }
            Err(e)
        }
    }
}

/// The language-model settings `sokki ask` uses: Sokki's own (as the
/// summaries use them), the built-in model with `local`, or the Ollama
/// model named in SOKKI_MODEL.
fn ask_settings(s: &Value, local: bool, chosen: Option<&str>) -> sokki_engine::llm::LlmSettings {
    use sokki_engine::llm;
    let m = &s["meetings"];
    let text = |key: &str| m[key].as_str().unwrap_or_default().trim().to_string();
    let defaults = llm::LlmSettings::default();
    let mut out = llm::LlmSettings {
        provider: meeting_setting(s, "llm_provider", llm::DEFAULT_PROVIDER),
        cloud_model: text("cloud_model"),
        base_url: meeting_setting(s, "llm_base_url", &defaults.base_url),
        model: meeting_setting(s, "llm_model", &defaults.model),
        keys: s["post_process_api_keys"]
            .as_object()
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default(),
        cli_model: text("cli_model"),
        cli_path: text("cli_path"),
        claude_config_dirs: m["cli_claude_config_dirs"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
    };
    if local {
        out.provider = llm::BUILTIN.into();
    } else if let Some(model) = chosen {
        out.provider = "local".into();
        out.model = model.trim().to_string();
    }
    out
}

/// Tells the engine where the app's llama-server and the models are.
fn find_builtin() -> Result<()> {
    sokki_engine::llm::set_builtin_paths(sokki_engine::llm::BuiltinPaths {
        server: Some(llama_server()?),
        models_dir: Some(data_dir().join("meeting-models")),
    });
    Ok(())
}

/// Longest one part of `cleanup` may take, the model's start included.
const CLEANUP_PART_TIMEOUT: Duration = Duration::from_secs(180);

/// Longest part of a transcript cleaned in one go, in characters: about 280
/// words, or 1,800 Chinese characters. Its reply fits the model's output
/// limit even without a single full stop, and a part usually takes about
/// 10 s, after which a meeting that has started gets the computer.
const CLEANUP_PART_CHARS: usize = 1_800;

/// `text` in parts of at most `max` characters: cut after the last sentence
/// that fits, else at the last space, else anywhere. With each part, what
/// stands between it and the next one; `None` for the last.
fn parts(text: &str, max: usize) -> Vec<(&str, Option<&'static str>)> {
    let mut out = Vec::new();
    let mut rest = text.trim();
    while let Some((limit, _)) = rest.char_indices().nth(max) {
        // With the character after the limit, so a sentence may end there.
        let window: Vec<(usize, char)> = rest.char_indices().take(max + 1).collect();
        // As the cleanup itself cuts: "3. Mai" and "Warte... ja" stay whole;
        // and so does "Dr. Krause", with every full stop after a short word:
        // the sentence before does as well.
        let long = |end: usize| {
            let word = rest[..end].rsplit(char::is_whitespace).next();
            word.is_some_and(|w| w.chars().count() > 3)
        };
        let sentence = window.windows(3).rev().find_map(|w| {
            let (before, mark, after) = (w[0].1, w[1].1, w[2]);
            let ends = matches!(mark, '。' | '！' | '？')
                || (matches!(mark, '.' | '!' | '?' | '…')
                    && after.1.is_whitespace()
                    && !before.is_ascii_digit()
                    && before != '.'
                    && (mark != '.' || long(w[1].0)));
            ends.then_some((after.0, "\n\n"))
        });
        let space = || {
            let at = window.iter().rev().find(|(_, c)| c.is_whitespace())?.0;
            Some((at, " "))
        };
        let (at, gap) = sentence.or_else(space).unwrap_or((limit, ""));
        out.push((rest[..at].trim_end(), Some(gap)));
        rest = rest[at..].trim_start();
    }
    if !rest.is_empty() {
        out.push((rest, None));
    }
    out
}

/// The person's Claude Code, with the model that cleans dictations.
fn claude_code(s: &Value) -> Option<sokki_engine::cleanup::CliCleanup> {
    use sokki_engine::llm;
    let binary = llm::find_cli(
        meeting_core::cli_llm::CliKind::Claude,
        s["meetings"]["cli_path"].as_str().unwrap_or(""),
    )?;
    // Its other logins too, so a used-up subscription hands over.
    llm::sync_claude_dirs(&ask_settings(s, false, None));
    let model = match s["dictation_cleanup_cli_model"].as_str().map(str::trim) {
        None | Some("") => "sonnet",
        Some(m) => m,
    };
    Some(sokki_engine::cleanup::CliCleanup {
        binary,
        model: model.to_string(),
    })
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|w| w.as_str().map(str::to_string))
        .collect()
}

/// The built-in cleanup model, ready to start.
fn cleanup_engine() -> Result<std::sync::Arc<sokki_engine::cleanup::Engine>> {
    use sokki_engine::llm;
    find_builtin()?;
    if !llm::model_present(&llm::CLEANUP_MODEL) {
        bail!("the built-in language model isn't downloaded yet: Sokki › Models › Language model");
    }
    if !llm::builtin_server_available() {
        bail!(
            "this computer can't run the built-in language model; \"Clean up with Claude\" \
             (Sokki › Models, needs Claude Code) works without it"
        );
    }
    Ok(sokki_engine::cleanup::Engine::new(
        llm::CLEANUP_MODEL,
        Duration::from_secs(60),
    ))
}

/// Longest text `--web` checks in one request, in characters (about seven
/// minutes of speech), and how long that may take: a search adds 5–8 s
/// (docs/research/summary-name-check-2026-12.md).
const WEB_PART_CHARS: usize = 6_000;
const WEB_TIMEOUT: Duration = Duration::from_secs(180);

/// The misheard words in `part`, found by Claude Code, which looks up names
/// on the web ([`meeting_core::misheard`]).
fn misheard_in(
    part: &str,
    claude: &sokki_engine::cleanup::CliCleanup,
    system: &str,
) -> Result<Vec<meeting_core::misheard::Misheard>> {
    use meeting_core::{cli_llm, misheard};
    let answer = cli_llm::run(&cli_llm::CliRequest {
        kind: cli_llm::CliKind::Claude,
        binary: &claude.binary,
        model: &claude.model,
        system,
        prompt: part,
        schema: Some(&misheard::schema()),
        timeout: WEB_TIMEOUT,
        background: false,
        agent: None,
        session: None,
        web_search: true,
    })?;
    misheard::parse(&answer.text)
}

/// `text` with the misheard words `find` names put right, part by part.
/// From a part that fails on, everything stays as heard, and the error
/// comes along: an hour of transcript isn't lost to one slow search.
fn put_right(
    text: &str,
    people: &[String],
    mut find: impl FnMut(&str) -> Result<Vec<meeting_core::misheard::Misheard>>,
) -> (meeting_core::misheard::Checked, Option<anyhow::Error>) {
    let mut all = meeting_core::misheard::Checked::default();
    let (mut done, mut error) = (0, None);
    for (part, _) in parts(text, WEB_PART_CHARS) {
        let found = match find(part) {
            Ok(f) => f,
            Err(e) => {
                error = Some(e);
                break;
            }
        };
        let checked = meeting_core::misheard::apply(part, &found, people);
        // What stands between two parts stays as it is.
        let start = part.as_ptr() as usize - text.as_ptr() as usize;
        all.text.push_str(&text[done..start]);
        all.text.push_str(&checked.text);
        done = start + part.len();
        for (list, new) in [
            (&mut all.fixes, checked.fixes),
            (&mut all.maybe, checked.maybe),
        ] {
            for f in new {
                if !list.contains(&f) {
                    list.push(f);
                }
            }
        }
    }
    all.text.push_str(&text[done..]);
    (all, error)
}

/// `cleaned` goes on in the middle of a sentence: its first word in small
/// letters again, if `raw` has it only so and `cleaned` has it so elsewhere:
/// a name or a German noun keeps its capital.
fn small_start(raw: &str, cleaned: &str) -> String {
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    };
    let mut rest = cleaned.chars();
    let small: String = match rest.next() {
        Some(c) => c.to_lowercase().chain(rest).collect(),
        None => return String::new(),
    };
    let (raw, all) = (words(raw), words(cleaned));
    let first = words(&small).into_iter().next().unwrap_or_default();
    match raw.contains(&first) && all.contains(&first) && !raw.contains(&all[0]) {
        true => small,
        false => cleaned.to_string(),
    }
}

const CLEANUP_HELP: &str =
    "usage: sokki cleanup [--local | --web] [--names \"A, B\"] [--json] < transcript.txt
  Raw speech-to-text in, readable text out: no fillers, paragraphs, lists, misheard words
  put right where the sentence makes them clear. Without a flag it runs where your
  dictations are cleaned up: on this computer, or in Claude Code if you turned that on.
  --local   always on this computer
  --web     your Claude Code first finds the words that were misheard and looks up names
            on the web, as after a meeting; what it isn't sure of stays as heard
  --names   people the text is from, to or about, spelled right; never searched for
  --json    {\"text\", \"fixes\": [{\"heard\", \"meant\", \"kind\", \"searched\"}], \"maybe\": [...]},
            and \"web_error\" if the search for misheard words stopped before the end,
            \"incomplete\" (and exit code 1) if the text ends early because the rest failed
  Words put right are listed on stderr (heard, then meant); \"maybe\": not sure, not changed.";

/// Raw speech-to-text on stdin, readable text on stdout: the dictation
/// cleanup (same prompt, dictionary and steps) for text from anywhere, such
/// as `sokki transcribe`. It goes to the model dictations go to: the built-in
/// one, or the person's Claude Code (`dictation_cleanup_cli`), with the
/// built-in one going on where Claude fails. `--local`: always the built-in
/// one, for text that must stay on this computer. `--web`: Claude Code, which
/// first puts misheard words right ([`put_right`]).
///
/// Part by part, each printed when it is done: a long transcript never waits
/// for one long run, and between parts a meeting gets the computer.
pub fn cleanup(words: &[&str]) -> Result<()> {
    use sokki_engine::cleanup::{Claude, Engine, Live};
    if words.contains(&"--help") || words.contains(&"-h") {
        println!("{CLEANUP_HELP}");
        return Ok(());
    }
    // Strict, so a misspelled --local can't send the text to Claude.
    let args = crate::args::Args::parse(
        "cleanup",
        words,
        &["--names"],
        &["--local", "--web", "--json"],
    )?;
    let (local, web, json) = (args.on("--local"), args.on("--web"), args.on("--json"));
    if local && web {
        bail!("--local keeps the text on this computer, --web sends it to Claude Code: pick one");
    }
    let mut text = String::new();
    if !std::io::stdin().is_terminal() {
        std::io::stdin().read_to_string(&mut text)?;
    }
    if text.trim().is_empty() || !args.pos.is_empty() {
        bail!("{CLEANUP_HELP}");
    }
    let s = settings();
    let people: Vec<String> = args
        .get("--names")
        .unwrap_or("")
        .split(',')
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .collect();
    let mut dictionary = match s["custom_words"].is_array() {
        true => strings(&s["custom_words"]),
        // What the app starts with.
        false => vec!["Sokki".to_string()],
    };
    let failed = |e: &anyhow::Error| {
        eprintln!("sokki: Claude Code failed ({e:#}); the built-in model goes on")
    };
    // With the cleanup off, no dictation goes to Claude either.
    let dictations_there = s["dictation_cleanup_cli"].as_bool() == Some(true)
        && s["dictation_cleanup_enabled"].as_bool() != Some(false);
    let cli = (web || (dictations_there && !local))
        .then(|| claude_code(&s))
        .flatten();
    let mut checked = meeting_core::misheard::Checked::default();
    let mut web_error = None;
    match &cli {
        Some(cli) if web => {
            let system = meeting_core::misheard::system(&people, &dictionary);
            (checked, web_error) =
                put_right(&text, &people, |part| misheard_in(part, cli, &system));
            text = std::mem::take(&mut checked.text);
            if let Some(e) = &web_error {
                eprintln!(
                    "sokki: the search for misheard words stopped ({e:#}); \
                     the words it didn't get to stay as heard"
                );
            }
        }
        None if web => bail!("--web needs Claude Code, and Sokki doesn't find it"),
        None if dictations_there && !local => eprintln!(
            "sokki: \"Clean up with Claude\" is on, but Sokki doesn't find Claude Code; \
             the built-in model cleans"
        ),
        _ => {}
    }
    dictionary.extend(people);
    // One Claude for all parts; dropped at the end, with its waiting processes.
    let mut claude = cli.and_then(|cli| {
        Claude::new(cli, Live::new(&dictionary).system())
            .inspect_err(failed)
            .ok()
    });
    let mut engine: Option<std::sync::Arc<Engine>> = None;
    let (mut all, mut before, mut gap) = (String::new(), String::new(), "");
    let mut incomplete = None;
    for (part, next_gap) in parts(&text, CLEANUP_PART_CHARS) {
        if meeting_busy() {
            // Frees the model's memory; this part starts it again.
            if let Some(e) = &engine {
                e.stop();
            }
            wait_for_meeting();
        }
        let live = || Live::new(&dictionary).after(&before);
        let by_claude = claude.as_ref().map(|c| live().finish(c, part));
        let cleaned = match by_claude {
            Some(Ok(t)) => t,
            other => {
                if let Some(Err(e)) = other {
                    failed(&e);
                    claude = None;
                }
                let by_builtin = match &mut engine {
                    Some(e) => Ok(&*e),
                    none => cleanup_engine().map(|e| &*none.insert(e)),
                }
                .and_then(|e| {
                    e.begin_with(live(), "sokki cleanup", || {})
                        .finish(part, CLEANUP_PART_TIMEOUT)
                });
                match by_builtin {
                    Ok(t) => t,
                    Err(e) if all.is_empty() => return Err(e),
                    Err(e) => {
                        incomplete = Some(e);
                        break;
                    }
                }
            }
        };
        let mut cleaned = cleaned.trim().to_string();
        // Cut in a sentence: it goes on from the part before …
        let marks = ['.', '…', '。'];
        if !all.is_empty() && gap != "\n\n" && !all.ends_with(marks) && !all.ends_with(['!', '?']) {
            cleaned = small_start(part, &cleaned);
        }
        // … and in the next one; only a question or an exclamation is over.
        if matches!(next_gap, Some("" | " ")) && !part.ends_with(marks) {
            cleaned.truncate(cleaned.trim_end_matches(marks).len());
        }
        // A list starts on its own line, also after a cut.
        let piece = match cleaned.starts_with("- ") && !all.is_empty() {
            true => format!("\n\n{cleaned}"),
            false => format!("{gap}{cleaned}"),
        };
        if !json {
            print!("{piece}");
            std::io::stdout().flush()?;
        }
        for (heard, meant) in meeting_core::misheard::replaced(part, &cleaned) {
            let fixed = meeting_core::misheard::Fixed {
                heard,
                meant,
                kind: "word".into(),
                searched: false,
            };
            if !checked.fixes.contains(&fixed) {
                checked.fixes.push(fixed);
            }
        }
        all.push_str(&piece);
        before = cleaned;
        gap = next_gap.unwrap_or("");
    }
    // Left out or put right by the cleanup: nothing to decide any more.
    checked
        .maybe
        .retain(|m| meeting_core::fix_word::count(&all, &m.heard) > 0);
    let done = |e: Option<anyhow::Error>| match e {
        Some(e) => Err(e.context("the text is NOT complete, the rest failed")),
        None => Ok(()),
    };
    if json {
        let mut out =
            serde_json::json!({ "text": all, "fixes": checked.fixes, "maybe": checked.maybe });
        if let Some(e) = &web_error {
            out["web_error"] = format!("{e:#}").into();
        }
        if let Some(e) = &incomplete {
            out["incomplete"] = format!("{e:#}").into();
        }
        println!("{out}");
        return done(incomplete);
    }
    println!();
    for f in &checked.fixes {
        let how = if f.searched { " (looked up)" } else { "" };
        eprintln!("put right: {} → {}{how}", f.heard, f.meant);
    }
    for f in &checked.maybe {
        eprintln!("not sure, left as heard: {} → {}?", f.heard, f.meant);
    }
    done(incomplete)
}

fn secret(key: &str) -> bool {
    let k = key.to_lowercase();
    ["key", "token", "secret", "password"]
        .iter()
        .any(|w| k.contains(w))
}

fn shown(key: &str, v: &Value) -> String {
    let empty = v.is_null()
        || v.as_str() == Some("")
        || v.as_object().is_some_and(|o| o.is_empty())
        || v.as_array().is_some_and(|a| a.is_empty());
    if secret(key) && !empty {
        return "\"(hidden)\"".into();
    }
    v.to_string()
}

fn flat(prefix: &str, v: &Value, out: &mut Vec<(String, Value)>) {
    match v.as_object() {
        Some(o) if !o.is_empty() && !secret(prefix) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            for k in keys {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flat(&key, &o[k], out);
            }
        }
        _ => out.push((prefix.to_string(), v.clone())),
    }
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Bool(_) => "true or false",
        Value::Number(_) => "a number",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
        Value::Null => "empty",
    }
}

/// `sokki config [KEY [VALUE]]`: every setting, one, or a change. Only
/// keys that exist, with the type they have; keys, tokens and passwords
/// never print. The running app applies a change within a second
/// (`src-tauri/src/config_watch.rs`).
pub fn config(args: &[&str]) -> Result<()> {
    if args.len() > 2 {
        bail!("usage: sokki config [KEY [VALUE]]");
    }
    let path = settings_file();
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("no settings yet at {} (start Sokki once)", path.display()))?;
    let mut store: Value = serde_json::from_str(&text).context("the settings file is not JSON")?;
    if !store["settings"].is_object() {
        bail!("the settings file has no settings");
    }
    let mut all = Vec::new();
    flat("", &store["settings"], &mut all);
    let Some(key) = args.first() else {
        for (k, v) in &all {
            println!("{k} = {}", shown(k, v));
        }
        return Ok(());
    };
    let parts: Vec<&str> = key.split('.').collect();
    let mut node = &mut store["settings"];
    for p in &parts[..parts.len() - 1] {
        node = node
            .get_mut(*p)
            .filter(|n| n.is_object())
            .with_context(|| missing(key, &all))?;
    }
    let last = parts[parts.len() - 1];
    let parent = node.as_object_mut().with_context(|| missing(key, &all))?;
    let old = parent
        .get(last)
        .cloned()
        .with_context(|| missing(key, &all))?;
    let Some(raw) = args.get(1) else {
        println!("{}", shown(key, &old));
        return Ok(());
    };
    let mut value: Value =
        serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.to_string()));
    if !old.is_null() && kind(&old) != kind(&value) {
        if kind(&old) == "text" && !value.is_object() && !value.is_array() {
            value = Value::String(raw.to_string());
        } else {
            bail!("{key} takes {}, not {raw:?}", kind(&old));
        }
    }
    if old.is_i64() || old.is_u64() {
        if let Some(f) = value.as_f64().filter(|_| value.is_f64()) {
            if f.fract() != 0.0 {
                bail!("{key} takes a whole number, not {raw:?}");
            }
            value = Value::from(f as i64);
        }
        if old.is_u64() && value.as_i64().is_some_and(|n| n < 0) {
            bail!("{key} takes a non-negative whole number, not {raw:?}");
        }
    }
    parent.insert(last.to_string(), value.clone());
    let tmp = path.with_file_name(format!(".settings-{}", std::process::id()));
    std::fs::write(&tmp, serde_json::to_string_pretty(&store)?)?;
    std::fs::rename(&tmp, &path)?;
    println!("{key} = {}  (was {})", shown(key, &value), shown(key, &old));
    Ok(())
}

/// Who changes the prompt from here: `SOKKI_BY`, else "Claude" inside a
/// Claude Code session (it sets `CLAUDECODE`), else "Terminal".
fn prompt_by() -> String {
    if let Some(by) = std::env::var("SOKKI_BY")
        .ok()
        .filter(|b| !b.trim().is_empty())
    {
        return by.trim().to_string();
    }
    if std::env::var_os("CLAUDECODE").is_some() {
        return "Claude".into();
    }
    "Terminal".into()
}

/// A prompt the person can replace from the command line, stored in the
/// meetings settings as `<key>`, `<key>_by` and `<key>_at_ms`.
pub struct OwnPrompt {
    /// The name in `sokki prompt` ("coach", "coach-week", "tasks").
    pub id: &'static str,
    /// What it is, for `sokki prompt list` and the app.
    pub title: &'static str,
    /// The settings key in `meetings` ("coach_profile_prompt").
    pub key: &'static str,
    /// What the prompt is for ("Coach prompt"), for messages.
    pub name: &'static str,
    /// Sokki's text for the app language ("de", "en", …), used while the
    /// key is empty.
    pub default: fn(&str) -> &'static str,
    /// What happens after a change, for the message.
    pub next: &'static str,
    /// The whole prompt as the model gets it, Sokki's fixed frame included
    /// (`get --full`), from the text and the meetings settings.
    pub full: fn(&str, &serde_json::Map<String, Value>) -> String,
}

/// The prompt of the coach's page "Who you are" (every four weeks).
pub const COACH_PROMPT: OwnPrompt = OwnPrompt {
    id: "coach",
    title: "Coach: Who you are",
    key: "coach_profile_prompt",
    name: "Coach prompt \"Who you are\"",
    default: |_| sokki_engine::profile::DEFAULT_PROMPT,
    next:
        "The next page uses it; \"Neu schreiben\" or `sokki coach profile --again` writes one now.",
    full: |text, _| {
        format!(
            "{}\n\n[Sokki adds your last 20 meetings and the vocabulary numbers here.]",
            text.trim_end()
        )
    },
};

/// The prompt of the coach's page "This week" (every Monday).
pub const COACH_WEEK_PROMPT: OwnPrompt = OwnPrompt {
    id: "coach-week",
    title: "Coach: This week",
    key: "coach_week_prompt",
    name: "Coach prompt \"This week\"",
    default: |_| sokki_engine::profile::DEFAULT_WEEK_PROMPT,
    next: "The next page uses it; \"Neu schreiben\" or `sokki coach profile --week --again` writes one now.",
    full: |text, _| {
        format!(
            "{}\n\n[Sokki adds the last seven days' meetings and their numbers against the usual here.]",
            text.trim_end()
        )
    },
};

/// The prompt of "Aufgaben abarbeiten lassen" (Workflows): a template with
/// `{{ich}} {{titel}} {{zeit}} {{teilnehmer}} {{aufgaben}} {{notiz}}`
/// (`sokki_engine::workflows::tasks`).
pub const TASKS_PROMPT: OwnPrompt = OwnPrompt {
    id: "tasks",
    title: "Workflow: get my tasks done",
    key: "tasks_prompt",
    name: "Tasks prompt",
    default: sokki_engine::workflows::tasks::default_prompt,
    next: "The next meeting's tasks use it.",
    full: |text, m| {
        use sokki_engine::workflows::tasks;
        let flags = |kind, key: &str| {
            m.get(key)
                .and_then(Value::as_str)
                .filter(|f| !f.trim().is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| {
                    meeting_core::cli_llm::default_agent_flags(kind, &tasks::READ_COMMANDS)
                })
        };
        // `--model` only when Sokki names one (Codex runs its own default).
        let model = |kind| {
            let m = sokki_engine::llm::default_cli_model(kind);
            if m.is_empty() {
                String::new()
            } else {
                format!(" --model {m}")
            }
        };
        format!(
            "{}\n\n[Sokki fills in the variables: {}. Then it adds the answer format, as the system prompt:]\n\n{}\n\n[In the meeting's folder, with the person's own subscription:]\nclaude -p{} {} < prompt\ncodex exec{} {} - < prompt",
            text.trim_end(),
            tasks::VARIABLES
                .iter()
                .map(|(de, en)| format!("{{{{{de}}}}}/{{{{{en}}}}}"))
                .collect::<Vec<_>>()
                .join(" "),
            tasks::answer_format(),
            model(meeting_core::cli_llm::CliKind::Claude),
            flags(meeting_core::cli_llm::CliKind::Claude, "tasks_flags_claude"),
            model(meeting_core::cli_llm::CliKind::Codex),
            flags(meeting_core::cli_llm::CliKind::Codex, "tasks_flags_codex"),
        )
    },
};

/// The prompt for meeting notes (Sokki's: `meeting_core::summary::DEFAULT_PROMPT`).
pub const SUMMARY_PROMPT: OwnPrompt = OwnPrompt {
    id: "summary",
    title: "Meeting notes",
    key: "summary_prompt",
    name: "Summary prompt",
    default: |_| meeting_core::summary::DEFAULT_PROMPT,
    next: "The next summary uses it.",
    full: |text, _| {
        let own = if text.trim() == meeting_core::summary::DEFAULT_PROMPT.trim() {
            ""
        } else {
            text
        };
        format!(
            "{}\n\n[Sokki fills in the speakers and your dictionary, adds one more rule for the built-in Gemma; the transcript follows as the next message.]",
            meeting_core::summary::full_prompt(own, meeting_core::lang::Language::German)
        )
    },
};

/// Every prompt the person can replace, in one place: `sokki prompt list`
/// and the app's hints read this table.
pub const PROMPTS: [&OwnPrompt; 4] = [
    &SUMMARY_PROMPT,
    &COACH_PROMPT,
    &COACH_WEEK_PROMPT,
    &TASKS_PROMPT,
];

/// The prompt called `name` in `sokki prompt`.
pub fn find_prompt(name: &str) -> Result<&'static OwnPrompt> {
    PROMPTS
        .iter()
        .copied()
        .find(|p| p.id == name)
        .with_context(|| {
            format!(
                "no prompt \"{name}\"; there are: {}",
                PROMPTS.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")
            )
        })
}

/// The app's language ("de", "en", …) from its settings.
fn app_language(settings: &Value) -> String {
    settings["app_language"].as_str().unwrap_or("").to_string()
}

/// `sokki prompt list [--json]`: every prompt, whose text it is, who
/// changed it last and when.
pub fn prompt_list(json: bool) -> Result<()> {
    let store = settings();
    let m = store["meetings"].as_object().cloned().unwrap_or_default();
    let field = |p: &OwnPrompt, suffix: &str| m.get(&format!("{}{suffix}", p.key)).cloned();
    let rows: Vec<(&OwnPrompt, bool, String, i64)> = PROMPTS
        .iter()
        .map(|p| {
            let own = field(p, "")
                .and_then(|v| v.as_str().map(|s| !s.trim().is_empty()))
                .unwrap_or(false);
            let by = field(p, "_by")
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default();
            let at = field(p, "_at_ms").and_then(|v| v.as_i64()).unwrap_or(0);
            (*p, own, by, at)
        })
        .collect();
    if json {
        let v: Vec<Value> = rows
            .iter()
            .map(|(p, own, by, at)| {
                serde_json::json!({"name": p.id, "title": p.title, "own": own, "by": by, "at_ms": at, "editable": true})
            })
            .collect();
        println!("{}", Value::Array(v));
        return Ok(());
    }
    for (p, own, by, at) in rows {
        let when = chrono::DateTime::from_timestamp_millis(at)
            .filter(|_| at > 0)
            .map(|d| {
                d.with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        let by = if by == "app" { "Sokki".to_string() } else { by };
        println!(
            "{:<10} {:<6} {:<10} {:<16} {}",
            p.id,
            if own { "own" } else { "sokki" },
            by,
            when,
            p.title
        );
    }
    Ok(())
}

/// `sokki prompt get|set|reset NAME` and `sokki coach prompt …`: shows the
/// prompt (the person's own, else Sokki's), replaces it with what comes in
/// on stdin, or goes back to Sokki's. Writes the key with who and when, in
/// the settings file the app watches; the line under the prompt in the app
/// shows who.
pub fn own_prompt(p: &OwnPrompt, set: bool, reset: bool, json: bool, full: bool) -> Result<()> {
    use std::io::{IsTerminal, Read};
    let path = settings_file();
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("no settings yet at {} (start Sokki once)", path.display()))?;
    let mut store: Value = serde_json::from_str(&text).context("the settings file is not JSON")?;
    let default = (p.default)(&app_language(&store["settings"]));
    let m = store["settings"]["meetings"]
        .as_object_mut()
        .context("the settings file has no meetings settings")?;
    if set || reset {
        let new = if reset {
            String::new()
        } else {
            if std::io::stdin().is_terminal() {
                bail!(
                    "give the prompt on stdin: sokki prompt set {} < prompt.md",
                    p.id
                );
            }
            let mut t = String::new();
            std::io::stdin().read_to_string(&mut t)?;
            if t.trim().is_empty() {
                bail!(
                    "the prompt on stdin is empty (sokki prompt reset {} goes back to Sokki's)",
                    p.id
                );
            }
            // Sokki's own text, unchanged, is no prompt of one's own.
            if t.trim() == default.trim() {
                String::new()
            } else {
                // Without the line break `echo` or an editor leaves at the end.
                t.trim_end().to_string()
            }
        };
        let by = prompt_by();
        m.insert(p.key.into(), Value::String(new.clone()));
        m.insert(format!("{}_by", p.key), Value::String(by.clone()));
        m.insert(
            format!("{}_at_ms", p.key),
            Value::from(chrono::Utc::now().timestamp_millis()),
        );
        let tmp = path.with_file_name(format!(".settings-{}", std::process::id()));
        std::fs::write(&tmp, serde_json::to_string_pretty(&store)?)?;
        std::fs::rename(&tmp, &path)?;
        if new.is_empty() {
            eprintln!("{}: back to Sokki's (by {by}). {}", p.name, p.next);
        } else {
            eprintln!(
                "{}: replaced, {} characters (by {by}). {}",
                p.name,
                new.chars().count(),
                p.next
            );
        }
        return Ok(());
    }
    let own = m
        .get(p.key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let by = m
        .get(&format!("{}_by", p.key))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let at = m
        .get(&format!("{}_at_ms", p.key))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let is_own = !own.trim().is_empty();
    let prompt = if is_own { own } else { default.to_string() };
    let prompt = if full { (p.full)(&prompt, m) } else { prompt };
    if json {
        println!(
            "{}",
            serde_json::json!({"name": p.id, "prompt": prompt, "own": is_own, "by": by, "at_ms": at, "default": default})
        );
        return Ok(());
    }
    println!("{}", prompt.trim_end());
    let when = chrono::DateTime::from_timestamp_millis(at).map(|d| {
        d.with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string()
    });
    let changed = match (by.as_str(), when) {
        ("", _) | (_, None) => String::new(),
        ("app", Some(w)) => format!(", last changed in Sokki, {w}"),
        (b, Some(w)) => format!(", last changed by {b}, {w}"),
    };
    if std::io::stdout().is_terminal() || std::io::stderr().is_terminal() {
        eprintln!(
            "\n({}{changed}. Replace: sokki prompt set {} < FILE · back to Sokki's: sokki prompt reset {})",
            if is_own {
                "your own prompt"
            } else {
                "Sokki's prompt"
            },
            p.id,
            p.id
        );
    }
    Ok(())
}

/// What "Aufgaben abarbeiten lassen" runs with, from the app's settings:
/// the prompt template (the person's own, else Sokki's for the app
/// language) and the agent's flags (empty: Sokki's). Own flags exist for
/// Claude Code and Codex only; OpenCode and Antigravity always run with
/// Sokki's config (`cli_llm::default_agent_flags`), never with another
/// CLI's flags.
pub fn tasks_setup(kind: meeting_core::cli_llm::CliKind) -> (String, String) {
    let s = settings();
    let own = s["meetings"]["tasks_prompt"].as_str().unwrap_or("");
    let template = if own.trim().is_empty() {
        sokki_engine::workflows::tasks::default_prompt(&app_language(&s)).to_string()
    } else {
        own.to_string()
    };
    let flags = sokki_engine::workflows::tasks::flags_key(kind)
        .and_then(|k| s["meetings"][k].as_str())
        .unwrap_or("")
        .to_string();
    (template, flags)
}

fn missing(key: &str, all: &[(String, Value)]) -> String {
    let last = key.rsplit('.').next().unwrap_or(key);
    // Keys that contain the typed name, or start like it (a typo near the end).
    let close = |k: &str| {
        let tail = k.rsplit('.').next().unwrap_or(k);
        let common = tail
            .chars()
            .zip(last.chars())
            .take_while(|(a, b)| a == b)
            .count();
        k.contains(last) || common >= 5.min(last.chars().count())
    };
    let near: Vec<&str> = all
        .iter()
        .map(|(k, _)| k.as_str())
        .filter(|k| close(k))
        .take(8)
        .collect();
    let hint = if near.is_empty() {
        String::new()
    } else {
        format!("; did you mean: {}", near.join(", "))
    };
    format!("no setting {key}{hint}. `sokki config` lists them all.")
}

/// Opens a meeting's note in the default Markdown app.
pub fn open_path(path: &str) -> Result<()> {
    #[cfg(windows)]
    let mut open = {
        // Explorer opens a file with the app Windows has for its type.
        let mut c = Command::new("explorer.exe");
        c.arg(Path::new(path));
        c
    };
    #[cfg(target_os = "macos")]
    let mut open = {
        let mut c = Command::new("open");
        c.arg(path);
        c
    };
    open.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("opening the note")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_that_stops_keeps_what_it_found_and_the_rest_as_heard() {
        use meeting_core::misheard::Misheard;
        let line = "Das Lied kostet  zu viel. ";
        let text = line.repeat(WEB_PART_CHARS * 2 / line.len());
        let fix = || Misheard {
            quote: "Das Lied kostet".into(),
            heard: "Lied".into(),
            meant: "Lead".into(),
            kind: "word".into(),
            searched: false,
            sure: true,
        };
        let (all, e) = put_right(&text, &[], |_| Ok(vec![fix()]));
        assert!(e.is_none());
        assert_eq!(all.text, text.replace("Lied", "Lead"), "spaces stay");
        assert_eq!(all.fixes.len(), 1, "once, not per part");

        let mut calls = 0;
        let (all, e) = put_right(&text, &[], |_| {
            calls += 1;
            match calls {
                1 => Ok(vec![fix()]),
                _ => bail!("too slow"),
            }
        });
        assert_eq!((calls, e.unwrap().to_string().as_str()), (2, "too slow"));
        assert_eq!(all.text.replace("Lead", "Lied"), text, "nothing is lost");
        assert!(
            all.text.starts_with("Das Lead")
                && all.text.trim_end().ends_with("Lied kostet  zu viel.")
        );
    }

    #[test]
    fn a_part_that_goes_on_in_a_sentence_starts_small() {
        assert_eq!(
            small_start(
                "ähm wir gehen wenn wir da sind",
                "Wir gehen, wenn wir da sind."
            ),
            "wir gehen, wenn wir da sind."
        );
        assert_eq!(small_start("Lea kommt", "Lea kommt"), "Lea kommt");
        assert_eq!(small_start("- a", "- a"), "- a");
        assert_eq!(small_start("a", ""), "");
        // All in small letters: a name is one all the same.
        assert_eq!(
            small_start("thorben meinte das", "Thorben meinte das."),
            "Thorben meinte das."
        );
    }

    #[test]
    fn a_transcript_is_cut_at_sentences_then_spaces_and_loses_nothing() {
        const P: Option<&str> = Some("\n\n");
        assert_eq!(parts("  Kurz. ", 100), [("Kurz.", None)]);
        assert!(parts(" \n ", 100).is_empty());
        // The sentence that ends exactly at the limit still fits.
        assert_eq!(
            parts("Eins zwei. Drei vier fünf.", 10),
            [("Eins zwei.", P), ("Drei vier", Some(" ")), ("fünf.", None)]
        );
        assert_eq!(
            parts("Ja genau. Am 3. Mai.", 16),
            [("Ja genau.", P), ("Am 3. Mai.", None)]
        );
        assert_eq!(
            parts("Ja genau. Bei Dr. Krause.", 19),
            [("Ja genau.", P), ("Bei Dr. Krause.", None)]
        );
        // Speech models without punctuation, and text without spaces.
        assert_eq!(
            parts("eins zwei drei vier", 9),
            [("eins zwei", Some(" ")), ("drei vier", None)]
        );
        assert_eq!(
            parts("你好。今天很好。", 5),
            [("你好。", P), ("今天很好。", None)]
        );
        assert_eq!(
            parts("äöüäöüäö", 3),
            [("äöü", Some("")), ("äöü", Some("")), ("äö", None)]
        );

        let long = "Das ist ein Satz, der nie aufhört und ".repeat(400);
        let cut = parts(&long, CLEANUP_PART_CHARS);
        assert!(cut
            .iter()
            .all(|(p, _)| p.chars().count() <= CLEANUP_PART_CHARS));
        let whole: String = cut
            .iter()
            .map(|(p, gap)| format!("{p}{}", gap.unwrap_or("")))
            .collect();
        assert_eq!(whole, long.trim());
    }
}
