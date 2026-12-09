//! Live check of Google Calendar with Sokki's own client and code path:
//! the same sign-in (`gmail::sign_in_for` with `gcal::SCOPES`) and read
//! (`gcal::fetch`) the app uses, without the app's window.
//!
//!   set -a; . ~/.config/sokki/google-oauth.env; set +a
//!   cargo run --example gcal_live -- <file for the sign-in URL>
//!
//! It writes Google's consent URL to the file (open it in a browser), waits
//! for the answer on the loopback, then reads today and tomorrow. It prints
//! only counts, times and whether an event has a call link: no titles, no
//! names, no addresses. The token stays in memory and is not saved.
use std::sync::Mutex;

use meeting_mail::gcal;
use meeting_mail::gmail::{self, Client, Gmail, TokenStore};

#[derive(Default)]
struct Memory(Mutex<Option<String>>);

impl TokenStore for Memory {
    fn get(&self) -> Option<String> {
        self.0.lock().unwrap().clone()
    }
    fn set(&self, t: &str) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(t.to_string());
        Ok(())
    }
    fn delete(&self) {
        *self.0.lock().unwrap() = None;
    }
}

fn main() {
    let url_file = std::env::args()
        .nth(1)
        .expect("usage: gcal_live <url-file>");
    let client = Client {
        id: std::env::var("SOKKI_GOOGLE_CLIENT_ID").expect("SOKKI_GOOGLE_CLIENT_ID"),
        secret: std::env::var("SOKKI_GOOGLE_CLIENT_SECRET").unwrap_or_default(),
    };
    let signed = match gmail::sign_in_for(&client, gcal::SCOPES, |url| {
        std::fs::write(&url_file, url).expect("write the URL file");
        eprintln!("consent URL written to {url_file}");
    }) {
        Ok(s) => s,
        Err(e) => {
            println!("sign-in: FAILED ({e})");
            std::process::exit(1);
        }
    };
    let calendar = gcal::grants_calendar(&signed.scopes);
    let email = signed.email.clone().unwrap_or_default();
    let kind = if email.ends_with("@gmail.com") {
        "a gmail.com account"
    } else {
        "a Workspace account"
    };
    println!("sign-in: OK, {kind}, calendar scope granted: {calendar}");
    let store = Memory::default();
    store.set(&signed.refresh_token).unwrap();
    let api = Gmail::new(client, store, Some(email.clone()));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    match gcal::fetch(&api, &email, now - 6.0 * 3600.0, now + 36.0 * 3600.0) {
        Ok(events) => {
            let timed: Vec<_> = events.iter().filter(|e| !e.all_day).collect();
            println!(
                "read: {} event(s), {} with a time, {} with a call link, {} with guests",
                events.len(),
                timed.len(),
                timed.iter().filter(|e| e.url.is_some()).count(),
                timed.iter().filter(|e| !e.attendees.is_empty()).count(),
            );
            // Invitations: someone else organizes, the account is a guest.
            let invited: Vec<_> = timed
                .iter()
                .filter(|e| e.organizer.as_ref().is_some_and(|o| !o.is_me))
                .collect();
            println!(
                "invitations from others: {}, with guests: {}, with a call link: {}",
                invited.len(),
                invited.iter().filter(|e| !e.attendees.is_empty()).count(),
                invited.iter().filter(|e| e.url.is_some()).count(),
            );
            for e in timed.iter().filter(|e| e.start > now).take(5) {
                println!(
                    "  starts in {:>5.0} min, {:>3.0} min long, call link: {}, guests: {}",
                    (e.start - now) / 60.0,
                    (e.end - e.start) / 60.0,
                    e.url.is_some(),
                    e.attendees.len()
                );
            }
        }
        Err(e) => {
            println!("read: FAILED ({e})");
            std::process::exit(1);
        }
    }
}
