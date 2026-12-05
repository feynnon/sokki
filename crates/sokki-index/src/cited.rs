//! Transcript passages behind everything else: a summary line, a task or a
//! decision was written by a language model, so whoever answers from it gets
//! the turn where it was said, with its cite (`m:<id>@mm:ss`). Summaries
//! only help find the passage (Robin, 29.11.). The MCP server (`sokki mcp`)
//! answers this way. Also the newest dictations, which a keyword search
//! alone can't list.

use anyhow::Result;
use rusqlite::{params, params_from_iter};
use serde_json::{json, Value};

use crate::db::Index;
use crate::items::{self, TurnRef};

/// One speaker turn of a meeting's transcript.
#[derive(Debug, Clone)]
pub struct Turn {
    pub meeting: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub speaker: Option<String>,
    pub person_id: Option<String>,
    pub name_confirmed: Option<bool>,
    pub channel: Option<String>,
    pub text: String,
}

impl Turn {
    pub fn cite(&self) -> String {
        crate::cite("m", &self.meeting, Some(self.start_ms))
    }

    pub fn json(&self) -> Value {
        json!({
            "cite": self.cite(),
            "at": crate::mmss(self.start_ms),
            "speaker": self.speaker,
            "person_id": self.person_id,
            "name_confirmed": self.name_confirmed,
            "channel": self.channel,
            "text": self.text,
        })
    }
}

/// A meeting's transcript, in order. `meeting` is the folder name.
pub fn turns(ix: &Index, meeting: &str) -> Result<Vec<Turn>> {
    let mut stmt = ix.conn.prepare(
        "SELECT start_ms, end_ms, speaker, person_id, name_confirmed, channel, text
           FROM segments WHERE source_id = ?1 AND section = 'transcript' ORDER BY ord",
    )?;
    let rows = stmt
        .query_map(params![format!("m:{meeting}")], |r| {
            let start: i64 = r.get::<_, Option<i64>>(0)?.unwrap_or(0);
            Ok(Turn {
                meeting: meeting.to_string(),
                start_ms: start,
                end_ms: r.get::<_, Option<i64>>(1)?.unwrap_or(start),
                speaker: r.get(2)?,
                person_id: r.get(3)?,
                name_confirmed: r.get(4)?,
                channel: r.get(5)?,
                text: r.get(6)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The turn at `ms`: one that starts in that second (what a cite names, and
/// the turn before may still be running then), else the one spoken then, else
/// the one that starts closest.
pub fn at(turns: &[Turn], ms: i64) -> Option<&Turn> {
    quoted_at(turns, ms, "")
}

/// [`at`], preferring among the turns that start in that second the one that
/// has `quote` in it (two people can start in the same second).
pub fn quoted_at<'a>(turns: &'a [Turn], ms: i64, quote: &str) -> Option<&'a Turn> {
    let quote = items::normalize(quote);
    let same: Vec<&Turn> = turns
        .iter()
        .filter(|t| t.start_ms / 1000 == ms / 1000)
        .collect();
    same.iter()
        .find(|t| !quote.is_empty() && items::normalize(&t.text).contains(&quote))
        .or_else(|| same.first())
        .copied()
        .or_else(|| {
            turns
                .iter()
                .find(|t| t.start_ms <= ms && ms < t.end_ms.max(t.start_ms + 1))
        })
        .or_else(|| turns.iter().min_by_key(|t| (t.start_ms - ms).abs()))
}

/// Where the task, decision or hook item written as `line` (its line in the
/// note, which may start with the owner) was said, if the index knows.
pub fn item_at(ix: &Index, meeting: &str, line: &str) -> Result<Option<i64>> {
    let mut stmt = ix.conn.prepare(
        "SELECT evidence_ms FROM items WHERE source_id = ?1 AND evidence_ms IS NOT NULL
            AND instr(?2, text) > 0 ORDER BY length(text) DESC LIMIT 1",
    )?;
    let mut rows = stmt.query(params![format!("m:{meeting}"), line])?;
    Ok(match rows.next()? {
        Some(r) => Some(r.get(0)?),
        None => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(start_ms: i64, end_ms: i64, text: &str) -> Turn {
        Turn {
            meeting: "meeting-x".into(),
            start_ms,
            end_ms,
            speaker: None,
            person_id: None,
            name_confirmed: None,
            channel: None,
            text: text.into(),
        }
    }

    #[test]
    fn a_cite_finds_its_turn_while_the_one_before_still_runs() {
        let t = [
            turn(0, 9_000, "Wir reden lange weiter."),
            turn(5_400, 8_000, "Das Angebot kommt Freitag."),
            turn(5_700, 8_500, "Nein, Montag."),
        ];
        // "00:05" is 5000 ms; the first turn is still running then.
        assert_eq!(at(&t, 5_000).unwrap().text, "Das Angebot kommt Freitag.");
        assert_eq!(
            quoted_at(&t, 5_000, "nein montag").unwrap().text,
            "Nein, Montag."
        );
        assert_eq!(at(&t, 2_000).unwrap().start_ms, 0);
        assert_eq!(at(&t, 60_000).unwrap().text, "Nein, Montag.");
        assert!(at(&[], 0).is_none());
    }
}

/// The turn that shares the most words with `line` (a summary bullet): a
/// pointer for the reader, not proof. `None` when no turn shares enough
/// (the same rule as for tasks and decisions, [`items::evidence`]).
pub fn closest<'a>(turns: &'a [Turn], line: &str) -> Option<&'a Turn> {
    let refs: Vec<TurnRef> = turns
        .iter()
        .map(|t| TurnRef {
            start_ms: t.start_ms,
            end_ms: t.end_ms,
            text: &t.text,
        })
        .collect();
    let found = items::evidence(&refs, line, None)?;
    turns.iter().find(|t| t.start_ms == found.at_ms)
}

/// Which dictations to list.
#[derive(Debug, Clone, Default)]
pub struct DictationOpts {
    pub since_ms: Option<i64>,
    pub until_ms: Option<i64>,
    /// The app the text went into (part of its name).
    pub app: Option<String>,
    /// Only dictations containing this text.
    pub text: Option<String>,
    pub n: usize,
    pub cursor: usize,
}

/// The dictations, newest first, and the cursor for the next page.
pub fn dictations(ix: &Index, o: &DictationOpts) -> Result<(Vec<Value>, Option<usize>)> {
    let mut sql = String::from(
        "SELECT history_id, at, target_app, raw, cleaned, language FROM dictations WHERE 1 = 1",
    );
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    let mut add = |cond: &str, v: rusqlite::types::Value| {
        args.push(v);
        sql.push_str(&format!(
            " AND {}",
            cond.replace('?', &format!("?{}", args.len()))
        ));
    };
    if let Some(t) = o.since_ms {
        add("at_ms >= ?", t.into());
    }
    if let Some(t) = o.until_ms {
        add("at_ms <= ?", t.into());
    }
    if let Some(a) = &o.app {
        add(
            "lower(target_app) LIKE ?",
            format!("%{}%", a.to_lowercase()).into(),
        );
    }
    if let Some(t) = &o.text {
        add(
            "lower(coalesce(cleaned, raw)) LIKE ?",
            format!("%{}%", t.to_lowercase()).into(),
        );
    }
    // One more than asked for says whether there is a next page.
    sql.push_str(&format!(
        " ORDER BY at_ms DESC, history_id DESC LIMIT {} OFFSET {}",
        o.n + 1,
        o.cursor
    ));
    let mut stmt = ix.conn.prepare(&sql)?;
    let mut rows = stmt
        .query_map(params_from_iter(args), |r| {
            let raw: String = r.get(3)?;
            let cleaned: Option<String> = r.get(4)?;
            Ok(json!({
                "cite": format!("d:{}", r.get::<_, i64>(0)?),
                "at": r.get::<_, String>(1)?,
                "target_app": r.get::<_, Option<String>>(2)?,
                "text": cleaned.unwrap_or(raw),
                "language": r.get::<_, Option<String>>(5)?,
            }))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let more = rows.len() > o.n;
    rows.truncate(o.n);
    let next = more.then_some(o.cursor + rows.len());
    Ok((rows, next))
}
