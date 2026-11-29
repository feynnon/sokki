//! Which channel a huddle is in, from the Slack Mac app's own log.
//!
//! Slack's API gives the call id of the person's huddle
//! (`users.profile.get` → `huddle_state_call_id`) but not its channel:
//! `huddle_state_channel_id`, listed in Slack's user-object reference, stayed
//! empty in a real huddle (2026-11-24), and `calls.info` answers
//! `internal_error` for a huddle's id. The Slack app, though, opens a
//! window named after the channel when the person joins a huddle and logs
//! it in `webapp-console.log`:
//!
//! ```text
//! [11/24/26, 21:58:02:239] info: [WINDOW-MGR] Created huddle_C0EXAMPLE01 child window
//! ```
//!
//! Joining also logs the channel in its own line, seconds later:
//!
//! ```text
//! [11/29/26, 10:05:42:262] info: [HUDDLES] Marking huddle as STARTING [T0TEAM, D0EXAMPLE02]
//! ```
//!
//! Slack starts a new `webapp-console.log` now and then and keeps the one
//! before as `webapp-console1.log`. On 2026-11-29 that happened two seconds
//! after the window line, so Sokki reads the end of both, older first.
//!
//! Sokki reads only the end of these files, only while it records a Slack
//! call, and keeps nothing from them but the channel id. The call id from the
//! profile then confirms it: the huddle's message in that channel carries
//! the same id (`room.id`).

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// How much of the log's end to read: the window line is written when the
/// person joins, seconds before Sokki starts recording.
const TAIL_BYTES: u64 = 2 * 1024 * 1024;

/// Where the Slack Mac app logs: the direct download and the App Store
/// version. Each is the current log, after the one before it if Slack
/// kept one.
pub fn log_files(home: &Path) -> Vec<Vec<PathBuf>> {
    let direct = home.join("Library/Application Support/Slack/logs/default");
    let store = home.join(
        "Library/Containers/com.tinyspeck.slackmacgap/Data/Library/Application Support/Slack/logs/default",
    );
    [direct, store]
        .into_iter()
        .filter(|d| d.join("webapp-console.log").is_file())
        .map(|d| {
            ["webapp-console1.log", "webapp-console.log"]
                .into_iter()
                .map(|f| d.join(f))
                .filter(|p| p.is_file())
                .collect()
        })
        .collect()
}

/// The channel of the huddle joined last, from the end of the log.
pub fn current_huddle_channel(home: &Path) -> Option<String> {
    log_files(home)
        .iter()
        .filter_map(|files| {
            let text: String = files
                .iter()
                .filter_map(|p| tail(p, TAIL_BYTES).ok())
                .collect::<Vec<_>>()
                .join("\n");
            let current = files.last()?;
            let modified = std::fs::metadata(current).and_then(|m| m.modified()).ok();
            huddle_channel(&text).map(|c| (modified, c))
        })
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, c)| c)
}

fn tail(path: &Path, bytes: u64) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(bytes)))?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// The channel (`C…`, `G…` or a DM's `D…`) of the last huddle the log
/// shows being joined: its window created, or the huddle starting.
pub fn huddle_channel(log: &str) -> Option<String> {
    log.lines()
        .rev()
        .find_map(|line| window_channel(line).or_else(|| starting_channel(line)))
}

/// `Created huddle_<id> child window`
fn window_channel(line: &str) -> Option<String> {
    let rest = line.split("Created huddle_").nth(1)?;
    let id: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    (rest[id.len()..].starts_with(" child window") && is_conversation_id(&id)).then_some(id)
}

/// `Marking huddle as STARTING [<team>, <id>]`
fn starting_channel(line: &str) -> Option<String> {
    let rest = line.split("Marking huddle as STARTING [").nth(1)?;
    let (_, id) = rest.split_once(']')?.0.split_once(", ")?;
    is_conversation_id(id).then(|| id.to_string())
}

fn is_conversation_id(id: &str) -> bool {
    id.len() >= 9
        && matches!(id.as_bytes()[0], b'C' | b'G' | b'D')
        && id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "\
[11/24/26, 21:40:01:100] info: [WINDOW-MGR] Created huddle_C0AAAAAAAA1 child window
[11/24/26, 21:45:00:000] info: [WIN-RESTORE] Cleaning up window with Id huddle_C0AAAAAAAA1 due to it being closed
[11/24/26, 21:58:02:056] info: [WIN-OPEN] (T0TEAM) Opening managed window {\"windowId\":\"huddle_D0BBBBBBBB2\"}
[11/24/26, 21:58:02:239] info: [WINDOW-MGR] Created huddle_D0BBBBBBBB2 child window
[11/24/26, 21:58:02:242] info: [WINDOW-MGR] huddle_D0BBBBBBBB2 doctype ensured
[11/24/26, 21:58:08:391] info: [HUDDLE-SDK] (T0TEAM) Call ID: R0CCCCCCCC3
";

    #[test]
    fn the_last_huddle_window_names_the_channel() {
        assert_eq!(huddle_channel(LOG).as_deref(), Some("D0BBBBBBBB2"));
        assert_eq!(
            huddle_channel(&LOG[..LOG.find("[11/24/26, 21:45").unwrap()]).as_deref(),
            Some("C0AAAAAAAA1")
        );
        assert_eq!(
            huddle_channel("info: Created huddle_lowercase child window"),
            None
        );
        assert_eq!(huddle_channel(""), None);
    }

    #[test]
    fn the_starting_line_names_the_channel_too() {
        let log = "\
[11/29/26, 10:05:42:262] info: [HUDDLES] updateActiveHuddleReference huddleState NOT_STARTED
[11/29/26, 10:05:42:262] info: [HUDDLES] Marking huddle as STARTING [T0TEAM, D0DDDDDDDD4]
";
        assert_eq!(huddle_channel(log).as_deref(), Some("D0DDDDDDDD4"));
        assert_eq!(
            huddle_channel("Marking huddle as STARTING [T0TEAM, lower]"),
            None
        );
    }

    /// 2026-11-29: Slack started a new log two seconds after the huddle's
    /// window line, before the starting line was written.
    #[test]
    fn the_log_before_the_current_one_is_read_too() {
        let dir = std::env::temp_dir().join(format!("sokki-slack-rot-{}", std::process::id()));
        let logs = dir.join("Library/Application Support/Slack/logs/default");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(
            logs.join("webapp-console1.log"),
            "[11/29/26, 10:05:39:977] info: [WINDOW-MGR] Created huddle_D0EEEEEEEE5 child window\n",
        )
        .unwrap();
        std::fs::write(
            logs.join("webapp-console.log"),
            "[11/29/26, 10:05:40:548] info: [HUDDLES] Joining Huddle\n",
        )
        .unwrap();
        assert_eq!(current_huddle_channel(&dir).as_deref(), Some("D0EEEEEEEE5"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_end_of_a_long_log_is_read() {
        let dir = std::env::temp_dir().join(format!("sokki-slack-log-{}", std::process::id()));
        let logs = dir.join("Library/Application Support/Slack/logs/default");
        std::fs::create_dir_all(&logs).unwrap();
        let filler = "x".repeat(1024) + "\n";
        let mut text = String::from("Created huddle_C0OLDOLDOLD child window\n");
        for _ in 0..(TAIL_BYTES / 1024 + 10) {
            text.push_str(&filler);
        }
        text.push_str(LOG);
        std::fs::write(logs.join("webapp-console.log"), text).unwrap();
        assert_eq!(current_huddle_channel(&dir).as_deref(), Some("D0BBBBBBBB2"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
