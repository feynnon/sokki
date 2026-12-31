//! Lab test of giving the dictation's field the focus back (`mac::FocusAtStart`), in a real
//! app that need not be in front, the way Sokki does it: at the start keep the app's focused
//! text field (`wait_for`, which asks Chrome and Electron to show their fields, no wake
//! beforehand), wait for the driver to move the focus (29 Dec 2026: a button in T3 Code),
//! then restore it (the stop) and say what the app has focused afterwards.
//! `refocus <pid> <signal file> <out file> [off]`, started from the lab bundle
//! (`scripts/autocorrect-lab.sh refocus …`) so it runs with the lab's Accessibility grant.
//! Also `refocus depth <pid> <out>` and `refocus trace <pid> <bundle id> <out>` (night run).
//! `off`: what Sokki did before the fix (nothing), to see the test fail.
//! The driver creates the signal file once the focus has moved. Prints roles only, no text.
use std::time::{Duration, Instant};

use sokki_autocorrect::mac;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    // `depth <pid> <out file>`: how deep the focused element sits under its page, and how
    // long the walk takes (the night run in T3 Code; reads only)
    if a[1] == "depth" {
        let pid = a[2].parse::<i32>().unwrap();
        let mut log = String::new();
        for _ in 0..3 {
            log.push_str(&mac::page_depth(pid));
            log.push('\n');
        }
        std::fs::write(&a[3], log).unwrap();
        return;
    }
    // `trace <pid> <bundle id> <out file>`: what the app shows as focused, try by try, while
    // `wait_for` would wait (Electron's placeholders on a first ask; reads only)
    if a[1] == "trace" {
        let pid = a[2].parse::<i32>().unwrap();
        let t = Instant::now();
        let mut log = String::new();
        while t.elapsed() < Duration::from_millis(3000) {
            let found = mac::FocusAtStart::now((pid, a[3].clone()), true);
            log.push_str(&format!(
                "{} ms: focused {:?}, field {}\n",
                t.elapsed().as_millis(),
                mac::focused_role(pid),
                found
                    .as_ref()
                    .map_or("none".into(), |f| f.role().to_string())
            ));
            if found.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        std::fs::write(&a[4], log).unwrap();
        return;
    }
    let (pid, signal, out) = (a[1].parse::<i32>().unwrap(), &a[2], &a[3]);
    let mut log = String::new();
    let t = Instant::now();
    let field = mac::FocusAtStart::wait_for(
        (
            pid,
            // the app's bundle id as Sokki sees it (`BUNDLE`, e.g. Chrome for Testing's)
            std::env::var("BUNDLE").unwrap_or_else(|_| "com.google.Chrome".into()),
        ),
        true,
        Instant::now()
            + Duration::from_millis(
                std::env::var("WAIT_MS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(2500),
            ),
        &|| true,
    );
    let Some(field) = field else {
        log.push_str(&format!(
            "start: no text field focused ({:?}) after {} ms\n",
            mac::focused_role(pid),
            t.elapsed().as_millis()
        ));
        std::fs::write(out, log).unwrap();
        return;
    };
    log.push_str(&format!(
        "start: {} after {} ms\n",
        field.role(),
        t.elapsed().as_millis()
    ));
    std::fs::write(out, &log).unwrap();
    let until = Instant::now() + Duration::from_secs(30);
    while !std::path::Path::new(signal).exists() {
        if Instant::now() > until {
            log.push_str("no signal\n");
            std::fs::write(out, log).unwrap();
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let t = Instant::now();
    let r = match a.get(4).map(String::as_str) {
        Some("off") => mac::Refocus::Kept,
        _ => field.restore(),
    };
    log.push_str(&format!(
        "restore: {r:?} in {} ms\nafter: {:?}\n",
        t.elapsed().as_millis(),
        mac::focused_role(pid)
    ));
    std::fs::write(out, log).unwrap();
}
