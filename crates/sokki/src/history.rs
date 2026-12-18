//! The dictation history on Linux: `~/.local/share/sokki/history.db`.
//!
//! The same `transcription_history` table the Mac app keeps, so search,
//! `sokki get d:<id>` and agents (MCP) find Linux dictations the same way
//! (`sokki_index::Paths::history_db`). Only on this computer; `sokki history
//! clear` and `dictation.history = false` (sokki.toml) are the off switches.

use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Words a minute the average person types: 52 in Aalto University's study
/// of 168,000 typists (Dhakal et al., CHI 2018,
/// https://aalto.fi/en/news/the-traits-of-fast-typists-discovered-by-analysing-136-million-keystrokes).
/// "Time saved" is typing the same words at this pace, minus the speaking.
pub const TYPING_WPM: f64 = 52.0;

pub fn path() -> PathBuf {
    crate::paths::data_dir().join("history.db")
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub id: i64,
    /// Unix time in ms.
    pub at_ms: i64,
    pub text: String,
    /// How long the person spoke, in ms.
    pub audio_ms: i64,
    /// From the stop to the text in the window, in ms (0: not measured).
    pub ms_to_text: i64,
}

impl Entry {
    pub fn words(&self) -> u64 {
        words(&self.text)
    }
}

pub fn words(text: &str) -> u64 {
    text.split_whitespace().count() as u64
}

fn open(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if !path.exists() {
        // What was said is private: only this user reads it, from the
        // first byte on.
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(path)
            .with_context(|| format!("creating {}", path.display()))?;
    }
    let conn = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
    conn.busy_timeout(Duration::from_secs(5))?;
    // A deleted dictation is overwritten on disk, not only unlisted.
    conn.execute_batch("PRAGMA secure_delete = ON;")?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS transcription_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            timestamp INTEGER NOT NULL,
            transcription_text TEXT NOT NULL,
            language TEXT,
            timestamp_ms INTEGER NOT NULL DEFAULT 0,
            audio_ms INTEGER NOT NULL DEFAULT 0,
            ms_to_text INTEGER NOT NULL DEFAULT 0
        );",
    )?;
    Ok(conn)
}

/// Keeps one dictation; returns its id (`d:<id>` in search).
pub fn add(
    path: &Path,
    text: &str,
    at_ms: i64,
    audio_ms: i64,
    ms_to_text: i64,
    language: Option<&str>,
) -> Result<i64> {
    let conn = open(path)?;
    conn.execute(
        "INSERT INTO transcription_history
           (timestamp, transcription_text, language, timestamp_ms, audio_ms, ms_to_text)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![at_ms / 1000, text, language, at_ms, audio_ms, ms_to_text],
    )?;
    Ok(conn.last_insert_rowid())
}

/// The newest `limit` dictations, newest first.
pub fn list(path: &Path, limit: usize) -> Result<Vec<Entry>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let conn = open(path)?;
    let mut stmt = conn.prepare(
        "SELECT id, CASE WHEN timestamp_ms > 0 THEN timestamp_ms ELSE timestamp * 1000 END,
                transcription_text, audio_ms, ms_to_text
         FROM transcription_history ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit as i64], |r| {
        Ok(Entry {
            id: r.get(0)?,
            at_ms: r.get(1)?,
            text: r.get(2)?,
            audio_ms: r.get(3)?,
            ms_to_text: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Deletes one dictation; false when there was none with this id.
pub fn delete(path: &Path, id: i64) -> Result<bool> {
    if !path.exists() {
        return Ok(false);
    }
    Ok(open(path)?.execute("DELETE FROM transcription_history WHERE id = ?1", [id])? > 0)
}

/// Deletes every dictation; returns how many.
pub fn clear(path: &Path) -> Result<usize> {
    if !path.exists() {
        return Ok(0);
    }
    let conn = open(path)?;
    let n = conn.execute("DELETE FROM transcription_history", [])?;
    // The text is gone from the file too, not only from the table.
    let _ = conn.execute_batch("VACUUM");
    Ok(n)
}

/// What the Usage tab shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Usage {
    pub dictations: u64,
    pub words: u64,
    /// Time spent speaking, in ms.
    pub audio_ms: u64,
    /// Typing the same words at `TYPING_WPM`, minus the speaking, in ms.
    pub saved_ms: u64,
    /// Words a minute while speaking.
    pub speaking_wpm: u64,
    /// The hour of the day (0–23) with the most words, local time.
    pub busiest_hour: Option<u32>,
    /// Words per local day ("2026-12-16"), oldest first.
    pub days: BTreeMap<String, u64>,
}

/// Adds up `entries`; `local` turns a Unix time in ms into the local date
/// and hour (a parameter so tests don't depend on the time zone).
pub fn usage(entries: &[Entry], local: impl Fn(i64) -> (String, u32)) -> Usage {
    let mut u = Usage::default();
    let mut hours = [0u64; 24];
    for e in entries {
        let w = e.words();
        u.dictations += 1;
        u.words += w;
        u.audio_ms += e.audio_ms.max(0) as u64;
        let (day, hour) = local(e.at_ms);
        *u.days.entry(day).or_default() += w;
        hours[(hour as usize).min(23)] += w;
    }
    let typing_ms = u.words as f64 / TYPING_WPM * 60_000.0;
    u.saved_ms = (typing_ms - u.audio_ms as f64).max(0.0) as u64;
    if u.audio_ms > 0 {
        u.speaking_wpm = (u.words as f64 / (u.audio_ms as f64 / 60_000.0)).round() as u64;
    }
    u.busiest_hour = hours
        .iter()
        .enumerate()
        .filter(|(_, w)| **w > 0)
        .max_by_key(|(h, w)| (**w, std::cmp::Reverse(*h)))
        .map(|(h, _)| h as u32);
    u
}

/// A duration as `sokki usage` and the Usage tab show it: seconds under a
/// minute, then whole minutes, then hours and minutes.
pub fn duration_text(ms: u64) -> String {
    // Rounded first, then the unit picked: 59.6 s is "1 min", 59 min 40 s
    // "1 h 0 min".
    let secs = (ms + 500) / 1000;
    if secs < 60 {
        return format!("{secs} s");
    }
    let mins = (secs + 30) / 60;
    if mins < 60 {
        return format!("{mins} min");
    }
    format!("{} h {} min", mins / 60, mins % 60)
}

/// When a dictation was, in local time, as every Sokki list shows it.
pub fn when_text(at_ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(at_ms)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// Every dictation, for `usage`.
pub fn all(path: &Path) -> Result<Vec<Entry>> {
    list(path, i64::MAX as usize)
}

/// Local date and hour of a Unix time in ms.
pub fn local_day_hour(at_ms: i64) -> (String, u32) {
    use chrono::{Local, TimeZone, Timelike};
    match Local.timestamp_millis_opt(at_ms).single() {
        Some(t) => (t.format("%Y-%m-%d").to_string(), t.hour()),
        None => ("1970-01-01".into(), 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sokki-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("history.db")
    }

    #[test]
    fn keeps_lists_and_deletes_dictations() {
        let p = temp("crud");
        assert!(list(&p, 10).unwrap().is_empty());
        let a = add(
            &p,
            "Note for the team: the launch moves to Monday.",
            1_000_000,
            4_000,
            900,
            Some("en"),
        )
        .unwrap();
        let b = add(&p, "Second one", 2_000_000, 1_000, 0, None).unwrap();
        let got = list(&p, 10).unwrap();
        assert_eq!(got.iter().map(|e| e.id).collect::<Vec<_>>(), [b, a]);
        assert_eq!(got[1].at_ms, 1_000_000);
        assert_eq!(got[1].words(), 9);
        assert_eq!(list(&p, 1).unwrap().len(), 1);
        assert_eq!(got[1].ms_to_text, 900);
        assert!(delete(&p, a).unwrap());
        assert!(!delete(&p, a).unwrap());
        assert_eq!(clear(&p).unwrap(), 1);
        assert!(list(&p, 10).unwrap().is_empty());
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    /// The index reads this file as it reads the Mac app's history.db.
    #[test]
    fn the_index_finds_linux_dictations() {
        let p = temp("index");
        add(
            &p,
            "Order more coffee filters",
            1_700_000_000_000,
            2_000,
            0,
            Some("en"),
        )
        .unwrap();
        let conn = Connection::open(&p).unwrap();
        let (ts, text): (i64, String) = conn
            .query_row(
                "SELECT timestamp, transcription_text FROM transcription_history WHERE transcription_text != ''",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(ts, 1_700_000_000);
        assert_eq!(text, "Order more coffee filters");
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    #[test]
    fn usage_adds_up_words_time_and_hours() {
        let e = |id, at_ms, text: &str, audio_ms| Entry {
            id,
            at_ms,
            text: text.into(),
            audio_ms,
            ms_to_text: 0,
        };
        // 104 words spoken in 40 s: typing them at 52 wpm takes 120 s.
        let long = vec!["word"; 104].join(" ");
        let entries = [e(1, 0, &long, 40_000), e(2, 3_600_000, "two words", 1_000)];
        let u = usage(&entries, |ms| {
            ("2026-12-16".into(), (ms / 3_600_000) as u32)
        });
        assert_eq!(u.dictations, 2);
        assert_eq!(u.words, 106);
        assert_eq!(u.audio_ms, 41_000);
        // 106 words at 52 wpm = 122.3 s, minus 41 s speaking.
        assert_eq!(u.saved_ms / 1000, 81);
        assert_eq!(u.busiest_hour, Some(0));
        assert_eq!(u.days["2026-12-16"], 106);
        assert_eq!(usage(&[], |_| (String::new(), 0)), Usage::default());
    }
}
