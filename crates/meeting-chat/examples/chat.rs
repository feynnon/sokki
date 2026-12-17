//! Try the chat from a terminal (needs a process with Accessibility):
//!
//!   cargo run --example chat -- dump zoom          # the app's tree
//!   cargo run --example chat -- post chrome "Hi"   # post one line
//!   cargo run --example chat -- watch zoom "Hi"    # post, then wait for "stop"
//!   cargo run --example chat -- roster chrome      # who the call shows, 15 s
//!
//! `MEETING_CHAT_PID=<pid>` (debug builds) reads that process (a browser on a test stage)
//! instead of the first one with the app's bundle id.

use meeting_chat::{dump, post, SpeakerWatch, Target};

/// Prints the crate's log lines to stderr, so a test sees each step.
struct Stderr;
impl log::Log for Stderr {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            eprintln!("[{}] {}", r.level(), r.args());
        }
    }
    fn flush(&self) {}
}

fn main() {
    let _ = log::set_logger(&Stderr).map(|()| log::set_max_level(log::LevelFilter::Info));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, app) = (args.first().map(String::as_str), args.get(1).map(String::as_str));
    let Some(target) = app.and_then(Target::for_app) else {
        eprintln!("usage: chat dump|post|watch zoom|teams|chrome|arc|edge|brave [text]");
        std::process::exit(2);
    };
    let text = args.get(2).cloned().unwrap_or_else(|| "Test from Sokki".into());
    match cmd {
        Some("dump") => match dump(target, 20_000) {
            Ok(s) => print!("{s}"),
            Err(e) => eprintln!("{e}"),
        },
        Some("post") | Some("watch") => match post(target, &text) {
            Ok(mut chat) => {
                println!("posted");
                if cmd == Some("watch") {
                    loop {
                        match chat.stop_requested() {
                            Some(true) => {
                                println!("stop seen");
                                let _ = chat.reply("OK, stopped.");
                                break;
                            }
                            Some(false) => {}
                            None => {
                                println!("chat gone");
                                break;
                            }
                        }
                        std::thread::sleep(std::time::Duration::from_secs(2));
                    }
                }
            }
            Err(e) => eprintln!("not posted: {e}"),
        },
        Some("roster") => match SpeakerWatch::new(target) {
            Ok(mut w) => {
                println!("meeting code: {:?}", w.meet_code());
                for _ in 0..30 {
                    if let Some(r) = w.roster() {
                        println!("roster: {r:?}");
                    }
                    let speaking = w.poll();
                    if !speaking.is_empty() {
                        println!("speaking: {speaking:?}");
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            }
            Err(e) => eprintln!("{e}"),
        },
        _ => eprintln!("unknown command"),
    }
}
