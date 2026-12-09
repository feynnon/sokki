//! `calendar.upcoming`: the person's hooks that run before a calendar
//! meeting, each its own `before` ahead of the start (HOOKS.md; Robin,
//! 2026-12-03: "If a meeting is in the calendar, we know who joins …
//! basically our showing the sokki starter to the meeting is a 'before
//! meeting' hook"). The reminder is the built-in one (`reminder.rs`); this
//! is the same calendar for the person's own.
//!
//! A watcher reads the calendar while a hook on the event is switched on,
//! and only with the access the person already gave (it never asks). Each
//! hook runs once per meeting; what ran is kept in
//! `<app data>/hooks/calendar-ran.json`, so a restart doesn't run it again.
//! A hook whose time passed while the Mac slept or Sokki was closed still
//! runs, as long as the meeting hasn't started.

use super::calendar::{self, CalendarAccess};
use meeting_mail::calendar::{meeting_links, CalendarEvent, Kind, Status};
use meeting_mail::reminder::{is_meeting, key, source_app, upcoming};
use sokki_engine::hooks::{self, event::CALENDAR_UPCOMING, CalendarInfo, HookEvent, Meta};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;
use tauri::AppHandle;

const TICK: Duration = Duration::from_secs(10);
const RAN_FILE: &str = "calendar-ran.json";

pub fn spawn(app: &AppHandle) {
    let app = app.clone();
    std::thread::Builder::new()
        .name("calendar-hooks".into())
        .spawn(move || {
            let mut ran = load(&app);
            let mut why = String::new();
            loop {
                let now = super::reminder::now_s();
                let note = tick(&app, now, &mut ran);
                if note != why {
                    log::info!("Calendar hooks: {note}");
                    why = note;
                }
                std::thread::sleep(TICK);
            }
        })
        .ok();
}

/// One look at the calendar. Returns what it is doing, for the log.
fn tick(app: &AppHandle, now: f64, ran: &mut HashMap<String, f64>) -> String {
    if !hooks::started() {
        return "off (hooks don't run)".into();
    }
    let cfg = match hooks::config::load(&hooks::default_config_dir()) {
        Ok(c) => c,
        // The runner shows the mistake as a notice.
        Err(_) => return "off (hooks.toml has a mistake)".into(),
    };
    let wanted: Vec<_> = cfg
        .hooks
        .iter()
        .filter(|h| h.enabled && h.on == CALENDAR_UPCOMING)
        .collect();
    if wanted.is_empty() {
        return "idle, no hook on calendar.upcoming".into();
    }
    let access = calendar::access();
    if access != CalendarAccess::Allowed {
        return format!("idle, no calendar access ({access:?})");
    }
    let longest = wanted
        .iter()
        .filter_map(|h| h.before)
        .max()
        .unwrap_or(hooks::config::DEFAULT_BEFORE)
        .as_secs_f64();
    let events = match calendar::fetch(now, now + longest + 30.0) {
        Ok(e) => e,
        Err(_) => return "idle, the calendar can't be read".into(),
    };
    let before = ran.len();
    ran.retain(|_, start| *start > now - 3600.0);
    let mut changed = ran.len() != before;
    let ctx = super::people_tags::ctx(app);
    for hook in wanted {
        let before_s = hook
            .before
            .unwrap_or(hooks::config::DEFAULT_BEFORE)
            .as_secs_f64();
        for e in upcoming(&events, now, before_s) {
            let k = format!("{}\u{1f}{}", hook.name, key(e));
            if ran.contains_key(&k) {
                continue;
            }
            ran.insert(k, e.start);
            changed = true;
            log::info!(
                "Calendar hooks: {} for a meeting in {:.0} s",
                hook.name,
                e.start - now
            );
            hooks::emit(event_for(&ctx, e, before_s, &hook.name));
        }
    }
    if changed {
        save(app, ran);
    }
    "watching the calendar".into()
}

/// The event one hook gets for one meeting.
pub fn event_for(
    ctx: &super::people_tags::Ctx,
    e: &CalendarEvent,
    before_s: f64,
    hook: &str,
) -> HookEvent {
    debug_assert!(is_meeting(e));
    let link = meeting_links(e).into_iter().next();
    let mut people = Vec::new();
    for a in
        e.organizer.iter().chain(e.attendees.iter()).filter(|a| {
            matches!(a.kind, Kind::Person | Kind::Unknown) && a.status != Status::Declined
        })
    {
        let name = a
            .name
            .as_deref()
            .filter(|n| !n.trim().is_empty())
            .or(a.email.as_deref())
            .unwrap_or_default()
            .trim();
        if name.is_empty() && !a.is_me {
            continue;
        }
        let p = ctx.attendee(name, a.email.as_deref(), a.is_me);
        if !people
            .iter()
            .any(|x: &hooks::PersonMeta| x.name.eq_ignore_ascii_case(&p.name))
        {
            people.push(p);
        }
    }
    let rfc = |t: f64| {
        chrono::DateTime::from_timestamp(t as i64, 0)
            .map(|d| {
                d.with_timezone(&chrono::Local)
                    .to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
            })
            .unwrap_or_default()
    };
    let meta = Meta {
        title: Some(e.title.clone()),
        started_at: Some(rfc(e.start)),
        duration_s: Some(e.end - e.start).filter(|d| *d > 0.0),
        app: link.as_ref().map(|(s, _)| source_app(*s).to_string()),
        participants: people.iter().map(|p| p.name.clone()).collect(),
        tags: super::people_tags::meeting_tags(&people),
        people,
        language: None,
    };
    let info = CalendarInfo {
        start: rfc(e.start),
        end: rfc(e.end),
        minutes_before: before_s / 60.0,
        link: link.map(|(_, l)| l),
        location: e.location.clone().filter(|l| !l.trim().is_empty()),
        account: e.account.clone(),
        invite: e.notes.clone().filter(|n| !n.trim().is_empty()),
    };
    HookEvent::calendar_upcoming(&key(e), meta, info, hook)
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    crate::hooks::state_dir(app).map(|d| d.join(RAN_FILE))
}

fn load(app: &AppHandle) -> HashMap<String, f64> {
    path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(app: &AppHandle, ran: &HashMap<String, f64>) {
    let Some(p) = path(app) else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(s) = serde_json::to_string(ran) {
        if let Err(e) = std::fs::write(&p, s) {
            log::warn!("Calendar hooks: can't save {}: {e}", p.display());
        }
    }
}
