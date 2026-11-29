//! Reads `{"day": "YYYY-MM-DD", "text": "…"}` lines on stdin and prints
//! each task's due date (crates/sokki-index/src/due.rs), for checking the
//! parser on real tasks without storing them:
//!
//!   sokki sql "SELECT substr(meeting_started_at,1,10) AS day, text FROM tasks" --json \
//!     | jq -c '.rows[]' | cargo run -q --example due_eval
use std::io::BufRead;

fn main() {
    let (mut n, mut found) = (0, 0);
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
        let (Some(day), Some(text)) = (v["day"].as_str(), v["text"].as_str()) else { continue };
        let Ok(day) = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d") else { continue };
        n += 1;
        match sokki_index::due::parse(text, day) {
            Some(d) => {
                found += 1;
                println!("{day} {:<3} -> {} {:<16} | {}", day.format("%a"), d.date, d.text, text);
            }
            None => println!("{day}        -                   | {text}"),
        }
    }
    eprintln!("{found} of {n} tasks with a due date");
}
