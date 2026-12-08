//! Which calendar events get a reminder right now: three minutes before an
//! event starts, until it ends (Robin, 2026-11-27: "these meeting reminders
//! 1 minute before a meeting starts in order to join the call"; design 1N,
//! 2026-11-29; three minutes since Robin, 2026-12-03: "lass es uns auf 3 min
//! setzen per default"), at most until 20 minutes into it ([`LATE_S`]). Pure; the host reads the events and draws the row
//! (`src-tauri/src/meeting/reminder.rs`).

use crate::calendar::{meeting_links, CalendarEvent, Kind, Service, Status};
use serde::Serialize;

/// How long before the start the reminder comes.
pub const LEAD_S: f64 = 180.0;

/// How long after the start it may still come. Later, the person is in the
/// meeting or skipped it (Robin 2026-12-08: "don't show the reminder after
/// 20 min into the meeting anymore"; a restart at 81 min had brought it
/// back).
pub const LATE_S: f64 = 1200.0;

/// One row of the reminder.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reminder {
    /// Stays the same for the event's occurrence; closing it remembers this.
    pub key: String,
    pub title: String,
    /// Unix seconds.
    pub start: f64,
    pub end: f64,
    /// The service's short name for the button ("Zoom", "Meet", "Teams").
    /// `None`: no call link, the button only records.
    pub service: Option<String>,
    pub link: Option<String>,
}

/// The short name the button shows.
pub fn service_name(service: Service) -> &'static str {
    match service {
        Service::Zoom => "Zoom",
        Service::Meet => "Meet",
        Service::Teams => "Teams",
        Service::Webex => "Webex",
        Service::Slack => "Slack",
        Service::GoTo => "GoTo",
        Service::Chime => "Chime",
        Service::Whereby => "Whereby",
    }
}

/// The app name a recording started from the reminder carries, so the
/// recording finds its event (`calendar::app_services`) and its call.
pub fn source_app(service: Service) -> &'static str {
    match service {
        Service::Meet => "Google Meet",
        Service::Teams => "Microsoft Teams",
        other => service_name(other),
    }
}

/// The reminders due at `now` (unix seconds), earliest first.
///
/// An event is due from [`LEAD_S`] before its start until its end. Left out:
/// all-day events, events the person declined, and events without a call
/// link that have nobody else in them: a focus block or a lunch in the
/// calendar is no meeting to record. An event with a call link counts even
/// alone (someone may join who isn't invited).
pub fn due(events: &[CalendarEvent], now: f64) -> Vec<Reminder> {
    let mut out: Vec<Reminder> = events
        .iter()
        .filter(|e| !e.all_day && e.start - LEAD_S <= now && now < e.end && now < e.start + LATE_S)
        .filter(|e| !declined(e))
        .filter_map(|e| {
            let link = meeting_links(e).into_iter().next();
            if link.is_none() && !has_others(e) {
                return None;
            }
            Some(Reminder {
                key: format!("{}|{}", e.start as i64, e.title),
                title: e.title.clone(),
                start: e.start,
                end: e.end,
                service: link.as_ref().map(|(s, _)| service_name(*s).to_string()),
                link: link.map(|(_, l)| l),
            })
        })
        .collect();
    out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.title.cmp(&b.title)));
    out.dedup_by(|a, b| a.key == b.key);
    out
}

fn declined(e: &CalendarEvent) -> bool {
    e.attendees
        .iter()
        .any(|a| a.is_me && a.status == Status::Declined)
}

fn has_others(e: &CalendarEvent) -> bool {
    e.attendees
        .iter()
        .any(|a| !a.is_me && matches!(a.kind, Kind::Person | Kind::Unknown))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::tests::event;
    use crate::calendar::Attendee;

    const T: f64 = 1_764_000_000.0;

    #[test]
    fn comes_three_minutes_before_and_stays_until_the_end() {
        let e = vec![event("Weekly", T, T + 1800.0, Some("https://zoom.us/j/1"))];
        assert!(due(&e, T - 181.0).is_empty());
        let r = due(&e, T - 180.0);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].service.as_deref(), Some("Zoom"));
        assert_eq!(r[0].link.as_deref(), Some("https://zoom.us/j/1"));
        assert_eq!(due(&e, T + 180.0).len(), 1, "still there while it runs");
        assert_eq!(due(&e, T + 1199.0).len(), 1);
        assert!(due(&e, T + 1200.0).is_empty(), "not 20 min into it");
        let short = vec![event("Kurz", T, T + 600.0, Some("https://zoom.us/j/2"))];
        assert!(due(&short, T + 600.0).is_empty(), "gone at the end");
    }

    #[test]
    fn two_events_at_once_come_in_order() {
        let e = vec![
            event(
                "Wochenplanung",
                T,
                T + 1800.0,
                Some("https://meet.google.com/abc-defg-hij"),
            ),
            event("Design-Review", T, T + 3600.0, Some("https://zoom.us/j/1")),
        ];
        let r = due(&e, T - 30.0);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].title, "Design-Review");
        assert_eq!(r[1].service.as_deref(), Some("Meet"));
    }

    #[test]
    fn without_a_link_only_with_other_people() {
        let with_people = event("Kaffee", T, T + 1800.0, None);
        let mut alone = event("Fokuszeit", T, T + 1800.0, None);
        alone.attendees.clear();
        let mut only_room = event("Raum geblockt", T, T + 1800.0, None);
        only_room.attendees = vec![Attendee {
            name: Some("Raum".into()),
            email: None,
            is_me: false,
            status: Status::Accepted,
            kind: Kind::Room,
        }];
        let r = due(&[with_people, alone, only_room], T);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].title, "Kaffee");
        assert_eq!(r[0].service, None, "the button only records");
    }

    #[test]
    fn a_link_counts_even_alone() {
        let mut e = event(
            "Sprechstunde",
            T,
            T + 1800.0,
            Some("https://meet.google.com/x"),
        );
        e.attendees.clear();
        assert_eq!(due(&[e], T).len(), 1);
    }

    #[test]
    fn all_day_and_declined_events_are_left_out() {
        let mut all_day = event("Urlaub", T, T + 86400.0, Some("https://zoom.us/j/1"));
        all_day.all_day = true;
        let mut declined = event("Abgesagt", T, T + 1800.0, Some("https://zoom.us/j/2"));
        declined.attendees.push(Attendee {
            name: None,
            email: None,
            is_me: true,
            status: Status::Declined,
            kind: Kind::Person,
        });
        assert!(due(&[all_day, declined], T).is_empty());
    }

    #[test]
    fn the_key_stays_the_same_for_an_event() {
        let e = vec![event("Weekly", T, T + 1800.0, Some("https://zoom.us/j/1"))];
        assert_eq!(due(&e, T - 60.0)[0].key, due(&e, T + 600.0)[0].key);
    }

    #[test]
    fn a_recording_from_the_reminder_finds_its_event() {
        use crate::calendar::{app_services, find_event};
        for s in [Service::Zoom, Service::Meet, Service::Teams] {
            let app = source_app(s);
            // `None`: any service (Meet runs in a browser).
            assert!(app_services(app).is_none_or(|l| l.contains(&s)), "{app}");
        }
        let e = vec![
            event("zoom", T, T + 1800.0, Some("https://zoom.us/j/1")),
            event(
                "teams",
                T,
                T + 1800.0,
                Some("https://teams.microsoft.com/l/x"),
            ),
        ];
        assert_eq!(
            find_event(&e, T, T + 900.0, Some(source_app(Service::Teams)))
                .unwrap()
                .title,
            "teams"
        );
    }
}
