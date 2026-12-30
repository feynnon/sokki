//! "Feedback" in the sidebar (Robin, 14.12.2026, design B): the person
//! describes a problem or a wish and presses send. Sokki gathers what goes
//! with it in the background, step by step on screen; for a problem, the
//! language model on this computer then writes the report and picks the
//! log lines that belong to it. When all is together, Sokki asks once
//! ("Darf Sokki das senden?") and shows every line; what the person leaves
//! in goes to Sokki's counter (`POST /feedback`, EU, private), nothing else.
//!
//! What is never collected: transcripts, dictations, notes, meeting titles,
//! names, audio, file names. Log lines are scrubbed as for "Send error
//! reports" (`voice_data::scrub_line`). A cloud model never sees the data
//! before the yes: with one set up, the built-in model writes the report,
//! or none is written (docs/research/feedback-2026-12.md).
//!
//! The pure parts (prompt, reading the answer, the body) are in
//! `sokki_engine::feedback`.

use serde::{Deserialize, Serialize};
use sokki_engine::feedback::{self as fb, Kind, Part};
use specta::Type;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackPhase {
    #[default]
    Idle,
    Collecting,
    Ready,
    Sending,
    Sent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    Waiting,
    Running,
    Done,
    Skipped,
}

/// One step on the way, as the window shows it.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct FeedbackStep {
    /// "device", "setup", "settings", "notices", "log", "activity",
    /// "usage" or "report".
    pub key: String,
    pub state: StepState,
    /// How many lines it found, or for "report" the model that writes it.
    pub count: Option<u32>,
    pub detail: Option<String>,
}

/// A collected part, as shown and sent.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Type)]
pub struct FeedbackPart {
    pub key: String,
    pub lines: Vec<String>,
    /// How many of the first lines the model named as belonging to the
    /// problem (log only).
    pub relevant: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, Type)]
pub struct FeedbackReport {
    pub title: String,
    pub summary: String,
    pub steps: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct FeedbackSupporter {
    /// "supporter", "community" or "patron".
    pub tier: String,
    /// "YYYY-MM".
    pub since: String,
}

/// What a person who isn't a supporter shows instead (Robin 15.12.2026:
/// everyone gets a badge). Its numbers are the "usage" part's, and go out
/// only with it.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct FeedbackUser {
    /// "YYYY-MM" of the first start, or "" if unknown.
    pub since: String,
    pub meetings: u32,
    /// Hours recorded, meetings and dictations.
    pub hours: f64,
}

/// A bounty on the ticket just sent (Kopfgeld, Robin 16.12.2026), paid on
/// sokki.org/sponsor/ in the browser.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct FeedbackBounty {
    /// 2, 5 or 10.
    pub euros: u32,
    /// "paying" (the page is open, Sokki waits for the payment), "paid"
    /// or "failed" (nothing arrived within 20 minutes).
    pub phase: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, Type)]
pub struct FeedbackState {
    pub phase: FeedbackPhase,
    /// "bug" or "wish".
    pub kind: String,
    pub text: String,
    pub steps: Vec<FeedbackStep>,
    pub report: Option<FeedbackReport>,
    /// Why there is no report for a problem: "no_model" (none on this
    /// computer), "cloud" (only a cloud model, which sees nothing before
    /// the yes), "failed" (the model gave no usable answer).
    pub no_report: Option<String>,
    /// The model that wrote the report.
    pub written_by: String,
    pub parts: Vec<FeedbackPart>,
    pub supporter: Option<FeedbackSupporter>,
    pub user: Option<FeedbackUser>,
    /// Euro cents given to Sokki so far: the supporter code's tier value
    /// plus the bounty credit. The progress bar toward Patron shows it.
    pub given: u32,
    pub bounty: Option<FeedbackBounty>,
    /// The report's number at Sokki ("F-7K2QX"), once sent.
    pub sent_ref: Option<String>,
    /// Why sending failed, for the window.
    pub error: Option<String>,
}

struct Shared {
    run: u64,
    state: FeedbackState,
    /// The current bounty's random token and the page it opened; an older
    /// bounty's poll no longer changes the window.
    bounty_token: String,
    bounty_url: String,
}

static STATE: Mutex<Shared> = Mutex::new(Shared {
    run: 0,
    state: FeedbackState {
        phase: FeedbackPhase::Idle,
        kind: String::new(),
        text: String::new(),
        steps: Vec::new(),
        report: None,
        no_report: None,
        written_by: String::new(),
        parts: Vec::new(),
        supporter: None,
        user: None,
        given: 0,
        bounty: None,
        sent_ref: None,
        error: None,
    },
    bounty_token: String::new(),
    bounty_url: String::new(),
});

fn lock() -> std::sync::MutexGuard<'static, Shared> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Changes the state if `run` is still the current one (a new start or
/// "discard" ends an older run's say).
fn update(run: u64, f: impl FnOnce(&mut FeedbackState)) -> bool {
    let mut s = lock();
    if s.run != run {
        return false;
    }
    f(&mut s.state);
    true
}

fn set_step(run: u64, key: &str, state: StepState, count: Option<u32>, detail: Option<String>) {
    update(run, |s| {
        if let Some(st) = s.steps.iter_mut().find(|x| x.key == key) {
            st.state = state;
            st.count = count;
            st.detail = detail;
        }
    });
}

fn step_keys(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Bug => &[
            "device", "setup", "settings", "notices", "log", "activity", "usage", "report",
        ],
        Kind::Wish => &["device", "setup", "usage"],
    }
}

#[tauri::command]
#[specta::specta]
pub fn feedback_state() -> FeedbackState {
    lock().state.clone()
}

/// Starts gathering; returns at once. A run already going is replaced.
#[tauri::command]
#[specta::specta]
pub fn feedback_start(app: AppHandle, kind: String, text: String) -> FeedbackState {
    let kind = Kind::parse(&kind);
    let run = {
        let mut s = lock();
        s.run += 1;
        s.state = FeedbackState {
            phase: FeedbackPhase::Collecting,
            kind: kind.as_str().into(),
            text: fb::cut(text.trim(), fb::MAX_TEXT),
            steps: step_keys(kind)
                .iter()
                .map(|k| FeedbackStep {
                    key: (*k).into(),
                    state: StepState::Waiting,
                    count: None,
                    detail: None,
                })
                .collect(),
            ..Default::default()
        };
        s.run
    };
    log::info!("Feedback: gathering for a {} started", kind.as_str());
    let snapshot = lock().state.clone();
    std::thread::Builder::new()
        .name("feedback".into())
        .spawn(move || {
            let t0 = std::time::Instant::now();
            gather(&app, run, kind, &text);
            log::info!(
                "Feedback: ready to ask after {:.1} s",
                t0.elapsed().as_secs_f64()
            );
        })
        .ok();
    snapshot
}

/// Back to nothing: the window was closed with "Nicht senden", or after
/// "sent". A run still gathering stops having a say.
#[tauri::command]
#[specta::specta]
pub fn feedback_reset() {
    let mut s = lock();
    s.run += 1;
    s.state = FeedbackState::default();
    // A bounty still being paid keeps waiting in the background and stores
    // its code, but no longer changes the window.
    s.bounty_token.clear();
    s.bounty_url.clear();
}

/// Sends what the person left in. Returns the report's number at Sokki.
#[tauri::command]
#[specta::specta]
pub async fn feedback_send(
    app: AppHandle,
    text: String,
    report: Option<FeedbackReport>,
    parts: Vec<FeedbackPart>,
) -> Result<String, String> {
    let (run, kind, written_by, supporter) = {
        let mut s = lock();
        if s.state.phase != FeedbackPhase::Ready {
            return Err("nothing to send".into());
        }
        s.state.phase = FeedbackPhase::Sending;
        s.state.error = None;
        (
            s.run,
            Kind::parse(&s.state.kind),
            s.state.written_by.clone(),
            s.state.supporter.clone(),
        )
    };
    let version = app.package_info().version.to_string();
    let ui_language = crate::settings::get_settings(&app).app_language;
    let parts: Vec<Part> = parts
        .into_iter()
        .map(|p| Part {
            key: p.key,
            lines: p.lines,
        })
        .collect();
    let report = report.map(|r| fb::Report {
        title: r.title,
        summary: r.summary,
        steps: r.steps,
    });
    // Always sent (Robin 15.12.2026: "nicht optional machen"), so a
    // supporter's report counts.
    let badge = supporter.map(|s| fb::SupporterBadge {
        tier: s.tier,
        since: s.since,
    });
    let body = fb::Body {
        kind,
        text: &text,
        report: report.as_ref(),
        parts: &parts,
        supporter: badge.as_ref(),
        version: &version,
        ui_language: &ui_language,
        written_by: if report.is_some() { &written_by } else { "" },
    }
    .json();
    let sent = {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || send(&app, body))
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| format!("{e:#}")))
    };
    match sent {
        Ok(r) => {
            log::info!("Feedback: {} sent as {r}", kind.as_str());
            update(run, |s| {
                s.phase = FeedbackPhase::Sent;
                s.sent_ref = Some(r.clone());
            });
            Ok(r)
        }
        Err(e) => {
            log::warn!("Feedback: not sent: {e}");
            update(run, |s| {
                s.phase = FeedbackPhase::Ready;
                s.error = Some(e.clone());
            });
            Err(e)
        }
    }
}

/// Posts the body to the counter. In test mode it goes into
/// `feedback-test-sent.json` in the app's data folder instead.
fn send(app: &AppHandle, body: serde_json::Value) -> anyhow::Result<String> {
    if crate::test_mic::active() {
        let dir = crate::portable::app_data_dir(app)?;
        std::fs::write(
            dir.join("feedback-test-sent.json"),
            serde_json::to_vec_pretty(&body)?,
        )?;
        log::info!("Test mode: feedback written to feedback-test-sent.json (not sent)");
        return Ok("F-TEST".into());
    }
    let answer = crate::voice_data::send_feedback(body)?;
    Ok(answer
        .get("ref")
        .and_then(|r| r.as_str())
        .unwrap_or("")
        .to_string())
}

// ----- Bounty (Kopfgeld) -----

/// The amounts a bounty may have (Robin 16.12.2026: "ab 2 Euro, 5 Euro,
/// 10 Euro"); sokki.org/sponsor/ has one Paddle price for each. Offered
/// after every sent ticket, to everyone ("nein, immer").
const BOUNTY_EUROS: [u32; 3] = [2, 5, 10];
const BOUNTY_POLL: std::time::Duration = std::time::Duration::from_secs(3);
const BOUNTY_WAIT: std::time::Duration = std::time::Duration::from_secs(20 * 60);
const BOUNTY_API: &str = "https://sokki.org/api/supporter/bounty";
const MERGE_API: &str = "https://sokki.org/api/supporter/merge";

fn bounty_allowed(euros: u32) -> bool {
    BOUNTY_EUROS.contains(&euros)
}

/// Whether a bounty of `euros` may start now: right after sending, one at
/// a time.
fn may_start_bounty(s: &FeedbackState, euros: u32) -> Result<(), &'static str> {
    if !bounty_allowed(euros) {
        return Err("amount");
    }
    if s.phase != FeedbackPhase::Sent {
        return Err("not sent");
    }
    if s.bounty.as_ref().is_some_and(|b| b.phase != "failed") {
        return Err("already");
    }
    Ok(())
}

/// 32 url-safe random characters: the checkout carries it, and only this
/// app knows it, so only this app picks the bounty's code up.
fn bounty_token() -> String {
    use base64::Engine;
    let bytes = sokki_link::new_secret().to_bytes();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&bytes[..24])
}

/// The page that takes the bounty. Everything rides in the fragment, which
/// never reaches a server log or analytics.
fn bounty_page(euros: u32, ticket: &str, token: &str) -> String {
    format!("https://sokki.org/sponsor/#bounty={euros}&ticket={ticket}&t={token}")
}

fn stored_given(app: &AppHandle) -> u32 {
    let m = crate::settings::get_settings(app).meetings;
    sokki_engine::supporter::given(&m.supporter_code, &m.supporter_credit)
}

/// Puts a bounty of `euros` on the ticket just sent: opens sokki.org's page
/// for paying it and waits, in the background, for the payment to arrive.
#[tauri::command]
#[specta::specta]
pub fn feedback_bounty_start(app: AppHandle, euros: u32) -> Result<(), String> {
    let token = bounty_token();
    let url = {
        let mut s = lock();
        may_start_bounty(&s.state, euros)?;
        let ticket = s.state.sent_ref.clone().unwrap_or_default();
        let url = bounty_page(euros, &ticket, &token);
        s.state.bounty = Some(FeedbackBounty {
            euros,
            phase: "paying".into(),
        });
        s.bounty_token = token.clone();
        s.bounty_url = url.clone();
        url
    };
    log::info!("Feedback: bounty of {euros} € started");
    if crate::test_mic::active() {
        let dir = crate::portable::app_data_dir(&app).map_err(|e| e.to_string())?;
        std::fs::write(
            dir.join("feedback-test-bounty.json"),
            serde_json::to_vec_pretty(&serde_json::json!({ "url": url, "euros": euros }))
                .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        log::info!("Test mode: bounty page written to feedback-test-bounty.json (not opened)");
        // Paid after 1 s, as if sokki.org had merged it; nothing is stored.
        let given = stored_given(&app) + euros * 100;
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(1));
            bounty_done(&token, Some(given));
        });
        return Ok(());
    }
    open_page(&app, &url)?;
    std::thread::Builder::new()
        .name("feedback-bounty".into())
        .spawn(move || wait_for_bounty(&app, &token))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Opens the bounty's page again (closed by mistake, or a second try).
#[tauri::command]
#[specta::specta]
pub fn feedback_bounty_reopen(app: AppHandle) -> Result<(), String> {
    let url = lock().bounty_url.clone();
    if url.is_empty() || crate::test_mic::active() {
        return Ok(());
    }
    open_page(&app, &url)
}

fn open_page(app: &AppHandle, url: &str) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// Asks sokki.org every 3 s for the bounty's code, up to 20 minutes. Keeps
/// going after the window closes, so a payment made later still counts.
/// sokki.org stores the code when Paddle reports the payment, even if the
/// page never claims it.
fn wait_for_bounty(app: &AppHandle, token: &str) {
    let agent = agent();
    let t0 = std::time::Instant::now();
    while t0.elapsed() < BOUNTY_WAIT {
        std::thread::sleep(BOUNTY_POLL);
        let Ok(mut res) = agent
            .post(BOUNTY_API)
            .send_json(serde_json::json!({ "t": token }))
        else {
            continue;
        };
        if res.status().as_u16() != 200 {
            continue;
        }
        let body: serde_json::Value = res.body_mut().read_json().unwrap_or_default();
        let code = body["code"].as_str().unwrap_or("").to_string();
        let Some(credit) = sokki_engine::supporter::credit(&code) else {
            log::warn!("Feedback: sokki.org gave no valid bounty code");
            bounty_done(token, None);
            return;
        };
        log::info!(
            "Feedback: bounty paid ({} €) after {:.0} s",
            credit.paid / 100,
            t0.elapsed().as_secs_f64()
        );
        add_bounty(app, &agent, &code, t0);
        bounty_done(token, Some(stored_given(app)));
        return;
    }
    log::info!("Feedback: no bounty payment within 20 minutes");
    bounty_done(token, None);
}

/// Bounties add up to a tier (Robin 16.12.2026: "zählt zu den Supporter
/// tiers"): sokki.org takes the stored supporter code, the stored credit and
/// the new one, and answers with the highest tier they pay for and the
/// credit left over. Tried for as long as the bounty's wait lasts; if
/// sokki.org stays unreachable, the new credit is kept when there is room.
fn add_bounty(app: &AppHandle, agent: &ureq::Agent, new_credit: &str, t0: std::time::Instant) {
    use sokki_engine::supporter::{credit, verify};
    let m = crate::settings::get_settings(app).meetings;
    let code = Some(m.supporter_code.trim().to_string()).filter(|c| verify(c).is_some());
    let mut credits: Vec<String> = [m.supporter_credit.trim(), new_credit]
        .into_iter()
        .filter(|c| credit(c).is_some())
        .map(str::to_owned)
        .collect();
    credits.dedup();
    while t0.elapsed() < BOUNTY_WAIT && !credits.is_empty() {
        let mut body = serde_json::json!({ "credits": credits });
        if let Some(c) = &code {
            body["code"] = c.clone().into();
        }
        match agent.post(MERGE_API).send_json(body) {
            Ok(mut res) if res.status().as_u16() == 200 => {
                let a: serde_json::Value = res.body_mut().read_json().unwrap_or_default();
                let mut s = crate::settings::get_settings(app);
                let (code, credit) = merged_codes(
                    &s.meetings.supporter_code,
                    a["code"].as_str().unwrap_or(""),
                    a["credit"].as_str().unwrap_or(""),
                );
                s.meetings.supporter_code = code;
                s.meetings.supporter_credit = credit;
                crate::settings::write_settings(app, s);
                log::info!(
                    "Feedback: bounties merged, {} € given in total",
                    a["total"].as_u64().unwrap_or(0) / 100
                );
                return;
            }
            Ok(mut res) if res.status().as_u16() == 409 => {
                // A credit counted already (another computer, or a tier
                // bought with it): leave it out and ask again.
                let a: serde_json::Value = res.body_mut().read_json().unwrap_or_default();
                let gone: Vec<&str> = a["merged"]
                    .as_array()
                    .map(|v| v.iter().filter_map(|c| c.as_str()).collect())
                    .unwrap_or_default();
                credits.retain(|c| !gone.contains(&c.as_str()));
                if credits.iter().all(|c| c != new_credit) {
                    return;
                }
                if gone.is_empty() {
                    break;
                }
            }
            Ok(res) => log::warn!(
                "Feedback: merging bounties: sokki.org answered {}",
                res.status()
            ),
            Err(e) => log::warn!("Feedback: merging bounties: {e}"),
        }
        std::thread::sleep(BOUNTY_POLL);
    }
    let mut s = crate::settings::get_settings(app);
    if credit(&s.meetings.supporter_credit).is_none() {
        s.meetings.supporter_credit = new_credit.to_string();
        crate::settings::write_settings(app, s);
    } else {
        log::warn!("Feedback: bounties not merged, the new credit is not stored");
    }
}

/// What to store after a merge: sokki.org's code only if it is a valid
/// supporter code of a higher tier than the one stored (never a step down),
/// and its credit, or none.
fn merged_codes(stored: &str, code: &str, credit: &str) -> (String, String) {
    use sokki_engine::supporter::{credit as read_credit, tier_cents, verify};
    let worth = |c: &str| verify(c).map(|s| tier_cents(&s.tier));
    let code = if takes_new_code(worth(stored), worth(code)) {
        code.to_string()
    } else {
        stored.to_string()
    };
    let credit = if read_credit(credit).is_some() {
        credit.to_string()
    } else {
        String::new()
    };
    (code, credit)
}

fn takes_new_code(stored: Option<u32>, new: Option<u32>) -> bool {
    match (stored, new) {
        (_, None) => false,
        (None, Some(_)) => true,
        (Some(a), Some(b)) => b > a,
    }
}

/// Ends the bounty with `token`: paid (`Some(cents given in total)`) or
/// failed. Changes the window only if it is still the current bounty.
fn bounty_done(token: &str, given: Option<u32>) {
    let mut s = lock();
    if token.is_empty() || s.bounty_token != token {
        return;
    }
    if let Some(b) = s.state.bounty.as_mut() {
        b.phase = if given.is_some() { "paid" } else { "failed" }.into();
    }
    if let Some(g) = given {
        s.state.given = g;
    }
}

/// Where the feedback sheet and the sidebar send someone who wants to
/// support Sokki. `source` says where from (`?s=`, counted on sokki.org);
/// the bounty credit and the supporter code ride in the fragment, so what
/// was given comes off the tiers above.
#[tauri::command]
#[specta::specta]
pub fn sponsor_url(app: AppHandle, source: String) -> String {
    let m = crate::settings::get_settings(&app).meetings;
    sponsor_link(&source, &m.supporter_code, &m.supporter_credit)
}

fn sponsor_link(source: &str, code: &str, credit: &str) -> String {
    let source: String = source
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(24)
        .collect();
    let clean = |c: &str| -> String { c.chars().filter(|c| !c.is_whitespace()).collect() };
    let mut parts = vec![];
    if sokki_engine::supporter::credit(credit).is_some() {
        parts.push(format!("credit={}", clean(credit)));
    }
    if sokki_engine::supporter::verify(code).is_some() {
        parts.push(format!("code={}", clean(code)));
    }
    let mut url = format!("https://sokki.org/sponsor/?s={source}");
    if !parts.is_empty() {
        url.push('#');
        url.push_str(&parts.join("&"));
    }
    url
}

// ----- Gathering -----

fn gather(app: &AppHandle, run: u64, kind: Kind, text: &str) {
    let mut parts: Vec<Part> = Vec::new();
    for key in step_keys(kind).iter().filter(|k| **k != "report") {
        set_step(run, key, StepState::Running, None, None);
        let lines = match *key {
            "device" => device_lines(app),
            "setup" => setup_lines(app),
            "settings" => settings_lines(app),
            "notices" => notice_lines(app),
            "log" => {
                crate::voice_data::problem_lines(app, chrono::Utc::now().timestamp() - 24 * 3600)
            }
            "activity" => activity_lines(app),
            "usage" => usage_lines(app),
            _ => vec![],
        };
        set_step(run, key, StepState::Done, Some(lines.len() as u32), None);
        parts.push(Part {
            key: (*key).into(),
            lines,
        });
    }
    let m = crate::settings::get_settings(app).meetings;
    let supporter = fb::supporter_badge(&m.supporter_code).map(|b| FeedbackSupporter {
        tier: b.tier,
        since: b.since,
    });
    let given = sokki_engine::supporter::given(&m.supporter_code, &m.supporter_credit);
    let user = Some(user_badge(app));
    let mut report = None;
    let mut no_report = None;
    let mut written_by = String::new();
    let mut relevant = 0u32;
    if kind == Kind::Bug {
        match write_report(app, run, text, &parts) {
            Ok((r, lines, model)) => {
                if let Some(log) = parts.iter_mut().find(|p| p.key == "log") {
                    let (ordered, n) = fb::relevant_first(&log.lines, &lines);
                    log.lines = ordered;
                    relevant = n as u32;
                }
                set_step(run, "report", StepState::Done, None, Some(model.clone()));
                written_by = model;
                report = Some(FeedbackReport {
                    title: r.title,
                    summary: r.summary,
                    steps: r.steps,
                });
            }
            Err(why) => {
                set_step(run, "report", StepState::Skipped, None, Some(why.clone()));
                no_report = Some(why);
            }
        }
    }
    update(run, |s| {
        s.parts = parts
            .into_iter()
            .map(|p| FeedbackPart {
                relevant: if p.key == "log" { relevant } else { 0 },
                key: p.key,
                lines: p.lines,
            })
            .collect();
        s.supporter = supporter;
        s.user = user;
        s.given = given;
        s.report = report;
        s.no_report = no_report;
        s.written_by = written_by;
        s.phase = FeedbackPhase::Ready;
    });
}

/// The report from the model on this computer: (report, log lines it
/// named, model name), or why there is none ("no_model", "cloud",
/// "failed").
fn write_report(
    app: &AppHandle,
    run: u64,
    text: &str,
    parts: &[Part],
) -> Result<(fb::Report, Vec<usize>, String), String> {
    use sokki_engine::llm;
    let s = crate::settings::get_settings(app);
    let mut ls = crate::meeting::process::llm_settings(&s.meetings, &s.post_process_api_keys);
    if llm::leaves_device(&ls.provider) {
        // Nothing reaches a cloud model before the person's yes.
        if !llm::model_present(&llm::BUILTIN_MODEL) {
            return Err("cloud".into());
        }
        ls.provider = llm::BUILTIN.into();
    }
    if !llm::is_ready(&ls, &s.meetings.user_name) {
        return Err("no_model".into());
    }
    if crate::meeting::process::busy() {
        set_step(
            run,
            "report",
            StepState::Running,
            None,
            Some("waiting".into()),
        );
    }
    let _turn = crate::meeting::process::take_turn();
    if lock().run != run {
        return Err("failed".into());
    }
    let model = llm::open_with(
        &ls,
        &s.meetings.user_name,
        crate::meeting::priority::recording(),
    )
    .map_err(|e| {
        log::warn!("Feedback: no model for the report: {e:#}");
        "no_model".to_string()
    })?;
    let cfg = model.config();
    let name = if cfg.model.is_empty() {
        ls.provider.clone()
    } else {
        cfg.model.clone()
    };
    set_step(run, "report", StepState::Running, None, Some(name.clone()));
    let log_lines = parts
        .iter()
        .find(|p| p.key == "log")
        .map(|p| p.lines.len())
        .unwrap_or(0);
    let (system, user) = fb::prompt(text, parts, language_name(&s.app_language));
    let t0 = std::time::Instant::now();
    let raw = meeting_core::summary::LlmSummarizer::new(cfg.clone())
        .chat_plain(&system, &user)
        .map_err(|e| {
            log::warn!("Feedback: the model failed: {e:#}");
            "failed".to_string()
        })?;
    drop(model);
    log::info!(
        "Feedback: report written by {name} in {:.1} s",
        t0.elapsed().as_secs_f64()
    );
    let (r, lines) = fb::parse_report(&raw, log_lines).ok_or_else(|| {
        log::warn!("Feedback: the model's answer held no report");
        "failed".to_string()
    })?;
    Ok((r, lines, name))
}

fn language_name(code: &str) -> &'static str {
    match code.split(['-', '_']).next().unwrap_or("") {
        "de" => "German",
        "fr" => "French",
        "es" => "Spanish",
        "it" => "Italian",
        "pt" => "Portuguese",
        "nl" => "Dutch",
        "ja" => "Japanese",
        "zh" => "Chinese",
        "ru" => "Russian",
        _ => "English",
    }
}

/// The computer and Sokki: model, chip, memory, disk, OS, app version.
fn device_lines(app: &AppHandle) -> Vec<String> {
    let d = crate::machine::device();
    let s = crate::settings::get_settings(app);
    let mut out = vec![format!("Sokki {}", app.package_info().version)];
    let os = match d["os"].as_str() {
        Some("macos") => "macOS",
        Some("windows") => "Windows",
        Some("linux") => "Linux",
        Some(o) => o,
        None => "",
    };
    out.push(
        format!("{os} {}", d["os_version"].as_str().unwrap_or(""))
            .trim()
            .to_string(),
    );
    if let Some(m) = d["model"].as_str() {
        out.push(format!("Model: {m}"));
    }
    if let Some(c) = d["chip"].as_str() {
        out.push(format!("Chip: {c}"));
    }
    if let (Some(c), Some(r)) = (d["cores"].as_u64(), d["ram_gb"].as_f64()) {
        out.push(format!("{c} cores, {r} GB memory"));
    }
    if let (Some(size), Some(free)) = (d["disk_gb"]["size"].as_f64(), d["disk_gb"]["free"].as_f64())
    {
        out.push(format!("Disk: {free:.0} of {size:.0} GB free"));
    }
    out.push(format!("Speech model: {}", s.selected_model));
    out.push(format!("Dictation language: {}", s.selected_language));
    out.push(format!("App language: {}", s.app_language));
    out
}

/// How Sokki is set up: the language model, dictation cleanup, what is
/// connected. Names of providers only; never keys, addresses or paths.
fn setup_lines(app: &AppHandle) -> Vec<String> {
    let s = crate::settings::get_settings(app);
    let m = &s.meetings;
    let ls = crate::meeting::process::llm_settings(m, &s.post_process_api_keys);
    let yes = |b: bool| if b { "yes" } else { "no" };
    let mut out = vec![
        format!("Language model: {}", sokki_engine::llm::model_key(&ls)),
        format!(
            "Runs: {}",
            if sokki_engine::llm::leaves_device(&m.llm_provider) {
                "in the cloud"
            } else {
                "on this computer"
            }
        ),
        format!("Summaries: {}", yes(m.summary_enabled)),
        format!(
            "Dictation cleanup: {}",
            if !s.dictation_cleanup_enabled {
                "off".to_string()
            } else if s.dictation_cleanup_cli {
                format!("CLI ({})", s.dictation_cleanup_cli_model)
            } else {
                "on this computer".to_string()
            }
        ),
        format!(
            "Post-processing: {}",
            if s.post_process_enabled {
                s.post_process_provider_id.clone()
            } else {
                "off".into()
            }
        ),
        format!("Gmail connected: {}", yes(m.gmail_address.is_some())),
        format!(
            "Calendar: {}",
            yes(!m.google_calendars.is_empty()
                || m.outlook_calendar
                || !m.own_calendars.is_empty())
        ),
        format!("Phone link: {}", yes(m.phone_link_enabled)),
        format!("Coding CLIs found: {}", {
            let found: Vec<String> = sokki_engine::llm::found_clis()
                .into_iter()
                .map(|c| c.provider)
                .collect();
            if found.is_empty() {
                "none".to_string()
            } else {
                found.join(", ")
            }
        }),
    ];
    // What readiness.json lists (codes only, `readiness`): what keeps Sokki
    // from working, as `sokki doctor` says it.
    #[cfg(any(target_os = "macos", windows))]
    out.push(format!("Not ready: {}", {
        let r = crate::readiness::current(app);
        let codes: Vec<&str> = r.problems.iter().map(|p| p.code.as_str()).collect();
        if codes.is_empty() {
            "nothing (ready)".to_string()
        } else {
            codes.join(", ")
        }
    }));
    out.retain(|l| !l.ends_with(": "));
    out
}

/// Switches and fixed choices (`usage::settings_snapshot`): never text,
/// paths, names, keys, words or prompts.
fn settings_lines(app: &AppHandle) -> Vec<String> {
    match crate::usage::settings_snapshot(app) {
        serde_json::Value::Object(m) => m
            .into_iter()
            .map(|(k, v)| match v {
                serde_json::Value::String(s) => format!("{k}: {s}"),
                v => format!("{k}: {v}"),
            })
            .collect(),
        _ => vec![],
    }
}

/// Sokki's notices now open, with their raw detail scrubbed.
fn notice_lines(app: &AppHandle) -> Vec<String> {
    let store = app.state::<crate::notices::NoticeStore>();
    crate::notices::get_active_notices(store)
        .into_iter()
        .map(|n| {
            let mut l = format!("{:?} · {:?} · {:?}", n.level, n.source, n.code);
            if let Some(d) = n.detail.filter(|d| !d.trim().is_empty()) {
                l.push_str(": ");
                l.push_str(&crate::voice_data::scrub_line(&d));
            }
            l
        })
        .collect()
}

/// The last week's meetings: day, length, speakers, app, how processing
/// ended. Never titles or names.
#[cfg(meetings)]
fn activity_lines(app: &AppHandle) -> Vec<String> {
    use crate::meeting::store::{MeetingStatus, MeetingStore};
    let Some(store) = app.try_state::<std::sync::Arc<MeetingStore>>() else {
        return vec![];
    };
    let week_ago = chrono::Utc::now().timestamp() - 7 * 86_400;
    store
        .list()
        .into_iter()
        .filter(|m| {
            chrono::DateTime::parse_from_rfc3339(&m.started_at)
                .map(|t| t.timestamp() >= week_ago)
                .unwrap_or(false)
        })
        .take(15)
        .map(|m| {
            let status = match m.status {
                MeetingStatus::Recording => "recording",
                MeetingStatus::Processing { .. } => "processing",
                MeetingStatus::Done => "done",
                MeetingStatus::Failed { .. } => "failed",
            };
            let mut l = format!(
                "Meeting {} · {} min · {} speakers · {} · {}",
                m.started_at.get(..16).unwrap_or("").replace('T', " "),
                (m.duration_s / 60.0).round(),
                m.speakers.len(),
                m.source_app.as_deref().unwrap_or("no app"),
                status
            );
            if !m.warnings.is_empty() {
                l.push_str(&format!(" · {} warnings", m.warnings.len()));
            }
            l
        })
        .collect()
}

#[cfg(not(meetings))]
fn activity_lines(_app: &AppHandle) -> Vec<String> {
    vec![]
}

/// How much Sokki is used: since when, meetings, hours, words dictated.
fn user_badge(app: &AppHandle) -> FeedbackUser {
    let t = crate::milestones::totals(app);
    let first = crate::usage::first_start(app);
    let since = chrono::DateTime::from_timestamp(first, 0)
        .filter(|_| first > 0)
        .map(|d| d.format("%Y-%m").to_string())
        .unwrap_or_default();
    FeedbackUser {
        since,
        meetings: t.meetings,
        hours: (t.seconds / 360.0).round() / 10.0,
    }
}

fn usage_lines(app: &AppHandle) -> Vec<String> {
    let t = crate::milestones::totals(app);
    let mut out = vec![];
    let first = crate::usage::first_start(app);
    if first > 0 {
        let days = (chrono::Utc::now().timestamp() - first) / 86_400;
        if let Some(d) = chrono::DateTime::from_timestamp(first, 0) {
            out.push(format!(
                "Using Sokki since {} ({days} days)",
                d.format("%Y-%m-%d")
            ));
        }
    }
    out.push(format!("Meetings: {}", t.meetings));
    out.push(format!("Recorded: {:.1} hours", t.seconds / 3600.0));
    out.push(format!("Words dictated: {}", t.words));
    out.push(format!(
        "Accessibility allowed: {}",
        if crate::accessibility::trusted() {
            "yes"
        } else {
            "no"
        }
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_gets_a_report_step_a_wish_none() {
        assert_eq!(step_keys(Kind::Bug).last(), Some(&"report"));
        assert!(!step_keys(Kind::Wish).contains(&"report"));
        assert!(step_keys(Kind::Wish).contains(&"usage"));
    }

    /// The tests that touch the one shared state run one after another.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn an_old_run_cannot_change_a_newer_one() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let run = {
            let mut s = lock();
            s.run += 1;
            s.state.phase = FeedbackPhase::Collecting;
            s.run
        };
        feedback_reset();
        assert!(!update(run, |s| s.phase = FeedbackPhase::Ready));
        assert_eq!(feedback_state().phase, FeedbackPhase::Idle);
    }

    #[test]
    fn a_bounty_is_2_5_or_10_euros() {
        for e in [2, 5, 10] {
            assert!(bounty_allowed(e), "{e}");
        }
        for e in [0, 1, 3, 15, 100, u32::MAX] {
            assert!(!bounty_allowed(e), "{e}");
        }
    }

    #[test]
    fn the_bounty_page_carries_everything_in_the_fragment() {
        let token = bounty_token();
        assert_eq!(token.len(), 32);
        assert!(token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_ne!(token, bounty_token());
        let url = bounty_page(5, "F-7K2QX", &token);
        assert_eq!(
            url,
            format!("https://sokki.org/sponsor/#bounty=5&ticket=F-7K2QX&t={token}")
        );
        assert!(!url.contains('?'));
    }

    #[test]
    fn the_sponsor_page_gets_only_valid_codes() {
        assert_eq!(
            sponsor_link("feedback", "", ""),
            "https://sokki.org/sponsor/?s=feedback"
        );
        assert_eq!(
            sponsor_link("side bar&x=1", "junk", "sokki-a.b"),
            "https://sokki.org/sponsor/?s=sidebarx1"
        );
    }

    #[test]
    fn a_merge_never_steps_a_tier_down() {
        assert!(takes_new_code(None, Some(1500)));
        assert!(takes_new_code(Some(1500), Some(2900)));
        assert!(!takes_new_code(Some(2900), Some(1500)));
        assert!(!takes_new_code(Some(2900), Some(2900)));
        assert!(!takes_new_code(Some(1500), None));
        assert!(!takes_new_code(None, None));
        // Junk from the network keeps what is stored, and no credit.
        assert_eq!(
            merged_codes("stored", "junk", "junk"),
            ("stored".to_string(), String::new())
        );
    }

    #[test]
    fn a_bounty_after_every_sent_ticket_one_at_a_time() {
        let state = |phase, bounty: Option<&str>| FeedbackState {
            phase,
            bounty: bounty.map(|p| FeedbackBounty {
                euros: 5,
                phase: p.into(),
            }),
            ..Default::default()
        };
        use FeedbackPhase::*;
        // Everyone, supporters too (Robin 16.12.2026: "nein, immer").
        let mut supporter = state(Sent, None);
        supporter.supporter = Some(FeedbackSupporter {
            tier: "community".into(),
            since: "2026-11".into(),
        });
        supporter.given = 2900;
        assert_eq!(may_start_bounty(&supporter, 5), Ok(()));
        assert_eq!(may_start_bounty(&state(Sent, None), 3), Err("amount"));
        assert_eq!(may_start_bounty(&state(Ready, None), 5), Err("not sent"));
        assert_eq!(
            may_start_bounty(&state(Sent, Some("paying")), 5),
            Err("already")
        );
        assert_eq!(may_start_bounty(&state(Sent, Some("failed")), 10), Ok(()));
    }

    #[test]
    fn an_older_bounty_leaves_the_current_one_alone() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        {
            let mut s = lock();
            s.state = FeedbackState {
                phase: FeedbackPhase::Sent,
                bounty: Some(FeedbackBounty {
                    euros: 5,
                    phase: "paying".into(),
                }),
                ..Default::default()
            };
            s.bounty_token = "new".into();
        }
        bounty_done("old", Some(200));
        assert_eq!(feedback_state().bounty.unwrap().phase, "paying");
        bounty_done("new", Some(2000));
        let st = feedback_state();
        assert_eq!(st.bounty.unwrap().phase, "paid");
        assert_eq!(st.given, 2000);
        // Closed: a late answer changes nothing on screen.
        feedback_reset();
        bounty_done("new", Some(2000));
        assert_eq!(feedback_state().given, 0);
    }

    #[test]
    fn languages_are_named_for_the_model() {
        assert_eq!(language_name("de"), "German");
        assert_eq!(language_name("pt-BR"), "Portuguese");
        assert_eq!(language_name(""), "English");
    }
}
