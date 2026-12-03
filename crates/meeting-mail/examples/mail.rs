//! Try the parts by hand.
//!
//! ```text
//! cargo run --example mail -- preview <note.md> <title>
//! cargo run --example mail -- preview-html <note.md> <title> <out.html>
//! cargo run --example mail -- preview-raw <note.md> <title> <out.eml>  # the Gmail message
//! cargo run --example mail -- copy-link <s|t> <de|en> <text file>   # a copy button's link
//! cargo run --example mail -- match <events.json> <start_unix> <end_unix> [app]
//! cargo run --example mail -- accounts                     # asks Mail (macOS)
//! cargo run --example mail -- send <note.md> <title> <to>  # sends a real mail (macOS)
//! cargo run --example mail -- gmail-send <note.md> <title> <to|self> [<note.md> <title> …]
//! ```
//!
//! `gmail-send` reads `SOKKI_GOOGLE_CLIENT_ID` and `SOKKI_GOOGLE_CLIENT_SECRET`
//! from the environment, opens Google's consent page in the browser, sends
//! one mail through Gmail, then revokes the token again.
//!
//! `accounts` and `send` talk to Apple Mail: macOS asks once whether the
//! terminal may control Mail. Send only to your own test address.

use meeting_mail::calendar::{find_event, CalendarEvent};
use meeting_mail::compose::summary_mail;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).cloned().unwrap_or_else(|| usage());
    match args.first().map(String::as_str) {
        Some("preview") => {
            let md = std::fs::read_to_string(arg(1)).expect("note");
            match summary_mail(&md, &arg(2)) {
                Some(m) => println!("Subject: {}\n\n{}", m.subject, m.body),
                None => println!("(no summary: nothing to send)"),
            }
        }
        Some("preview-html") => {
            let md = std::fs::read_to_string(arg(1)).expect("note");
            let m = summary_mail(&md, &arg(2)).expect("the note has no summary");
            let when = meeting_mail::html::When {
                weekday: 2,
                day: 26,
                month: 11,
                hour: 10,
                minute: 0,
                minutes: 34,
            };
            let t = meeting_mail::compose::transcript_file(&md, &arg(2), "2026-11-26", m.language);
            let html = meeting_mail::html::notes_html(
                &md,
                &arg(2),
                m.language,
                Some(&when),
                t.as_ref().map(|a| a.content.as_str()),
            )
            .expect("html");
            std::fs::write(arg(3), &html).expect("write");
            println!("{} bytes", html.len());
        }
        Some("preview-raw") => {
            let md = std::fs::read_to_string(arg(1)).expect("note");
            let mail = app_mail(&md, &arg(2), "test@example.com");
            std::fs::write(arg(3), meeting_mail::gmail::rfc2822(&mail)).expect("write");
        }
        Some("copy-link") => {
            use meeting_mail::copy_link::{link, Kind};
            let kind = if arg(1) == "t" {
                Kind::Transcript
            } else {
                Kind::Summary
            };
            let text = std::fs::read_to_string(arg(3)).expect("text");
            match link(kind, &arg(2), &text) {
                Some(u) => println!("{u}"),
                None => println!("(too long for a link)"),
            }
        }
        Some("match") => {
            let events: Vec<CalendarEvent> =
                serde_json::from_str(&std::fs::read_to_string(arg(1)).expect("events"))
                    .expect("json");
            let start: f64 = arg(2).parse().expect("start");
            let end: f64 = arg(3).parse().expect("end");
            match find_event(&events, start, end, args.get(4).map(String::as_str)) {
                Some(e) => println!("{}", serde_json::to_string_pretty(e).unwrap()),
                None => println!("(no event)"),
            }
        }
        #[cfg(target_os = "macos")]
        Some("accounts") => {
            use meeting_mail::apple_mail::AppleMail;
            match AppleMail.accounts() {
                Ok(a) => a
                    .iter()
                    .for_each(|a| println!("{}\t{}", a.email, a.full_name)),
                Err(e) => eprintln!("{e}"),
            }
        }
        #[cfg(target_os = "macos")]
        Some("send") => {
            use meeting_mail::{apple_mail::AppleMail, Mail, MailSender, Recipient};
            let md = std::fs::read_to_string(arg(1)).expect("note");
            let m = summary_mail(&md, &arg(2)).expect("the note has no summary");
            let mail = Mail {
                from: None,
                to: vec![Recipient {
                    name: None,
                    email: arg(3),
                }],
                html: None,
                subject: m.subject,
                body: m.body,
                // The transcript as a file, as the app sends it with
                // `meetings.mail_transcript` on.
                attachments: meeting_mail::compose::transcript_file(
                    &md,
                    &arg(2),
                    "2026-01-01",
                    m.language,
                )
                .into_iter()
                .collect(),
            };
            let t = std::time::Instant::now();
            match AppleMail.send(&mail) {
                Ok(()) => println!("sent in {:.1} s", t.elapsed().as_secs_f32()),
                Err(e) => eprintln!("{e}"),
            }
        }
        Some("gmail-send") => {
            use meeting_mail::gmail::{self, Client, Gmail, TokenStore};
            use meeting_mail::MailSender;
            use std::sync::Mutex;
            struct Memory(Mutex<Option<String>>);
            impl TokenStore for Memory {
                fn get(&self) -> Option<String> {
                    self.0.lock().unwrap().clone()
                }
                fn set(&self, t: &str) -> Result<(), String> {
                    *self.0.lock().unwrap() = Some(t.into());
                    Ok(())
                }
                fn delete(&self) {
                    *self.0.lock().unwrap() = None;
                }
            }
            let client = Client {
                id: std::env::var("SOKKI_GOOGLE_CLIENT_ID").expect("SOKKI_GOOGLE_CLIENT_ID"),
                secret: std::env::var("SOKKI_GOOGLE_CLIENT_SECRET").unwrap_or_default(),
            };
            println!("Opening Google's consent page …");
            // As the app's "Connect Gmail" asks (send only). The page opens
            // in the default browser; SOKKI_PRINT_URL=1 prints it instead.
            let signed = gmail::sign_in_with(&client, &[], |url| {
                if std::env::var_os("SOKKI_PRINT_URL").is_some() {
                    println!("CONSENT_URL {url}");
                } else {
                    let _ = std::process::Command::new("open").arg(url).spawn();
                }
            })
            .unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1)
            });
            println!("Connected as {}", signed.email.as_deref().unwrap_or("?"));
            let store = Memory(Mutex::new(Some(signed.refresh_token.clone())));
            let g = Gmail::new(client, store, signed.email.clone());
            // One sign-in, then every <note> <title> pair: arg 1-2, then 4-5, 6-7, …
            let mut pairs = vec![(arg(1), arg(2))];
            let mut i = 4;
            while i + 1 < args.len() {
                pairs.push((args[i].clone(), args[i + 1].clone()));
                i += 2;
            }
            for (path, title) in pairs {
                let md = std::fs::read_to_string(&path).expect("note");
                // "self": to the account that just signed in.
                let to = match arg(3).as_str() {
                    "self" => signed.email.clone().expect("the account's address"),
                    a => a.to_string(),
                };
                let mail = app_mail(&md, &title, &to);
                let t = std::time::Instant::now();
                match g.send(&mail) {
                    Ok(()) => println!(
                        "sent \"{}\" in {:.1} s (html: {} bytes, attachments: {})",
                        mail.subject,
                        t.elapsed().as_secs_f32(),
                        mail.html.as_ref().map_or(0, |h| h.len()),
                        mail.attachments.len()
                    ),
                    Err(e) => eprintln!("{}: {e}", mail.subject),
                }
            }
            match gmail::revoke(&signed.refresh_token) {
                Ok(()) => println!("token revoked"),
                Err(e) => eprintln!("revoke: {e}"),
            }
        }
        _ => usage(),
    }
}

/// The mail as the app builds it (`src-tauri/src/meeting/mail.rs::plan`),
/// with the transcript attached when the note has one and a fixed date.
fn app_mail(md: &str, title: &str, to: &str) -> meeting_mail::Mail {
    let m = summary_mail(md, title).expect("the note has no summary");
    let attachment = meeting_mail::compose::transcript_file(md, title, "2026-11-26", m.language);
    let m = if attachment.is_some() {
        meeting_mail::compose::with_transcript_line(m)
    } else {
        m
    };
    let when = meeting_mail::html::When {
        weekday: 2,
        day: 26,
        month: 11,
        hour: 10,
        minute: 0,
        minutes: 34,
    };
    meeting_mail::Mail {
        from: None,
        to: vec![meeting_mail::Recipient {
            name: None,
            email: to.into(),
        }],
        html: meeting_mail::html::notes_html(
            md,
            title,
            m.language,
            Some(&when),
            attachment.as_ref().map(|a| a.content.as_str()),
        ),
        subject: m.subject,
        body: m.body,
        attachments: attachment.into_iter().collect(),
    }
}

fn usage() -> ! {
    eprintln!("usage: mail preview <note.md> <title> | match <events.json> <start> <end> [app] | accounts | send <note.md> <title> <to> | gmail-send <note.md> <title> <to> [<note.md> <title> …]");
    std::process::exit(2)
}
