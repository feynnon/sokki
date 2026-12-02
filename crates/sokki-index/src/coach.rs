//! The coach's marks: moments where someone in a meeting showed a
//! conversation pattern (docs/research/coach-2026-11.md), each with a quote
//! code checked against the transcript.
//!
//! The truth is `coach.jsonl` next to the meeting's audio, one mark per
//! line, written once per meeting by the coach (`sokki_engine::coach`). An
//! empty file means the coach read the meeting and found nothing, so it is
//! not read again. The index copies the marks into `coach_marks` (and one
//! row per read meeting into `coach_runs`), so they survive a rebuild like
//! `items.jsonl` does. The person's "Trifft nicht zu" is kept on the mark
//! (`feedback`), in the file.
//!
//! Text only: what was said and who said it, never voice, emotion or a
//! score of a person.

use anyhow::{Context, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use crate::db::Index;

/// The marks of one meeting, next to its audio.
pub const COACH_FILE: &str = "coach.jsonl";

/// Every code the coach prompt knows, in the order the page lists them.
pub const CODES: [&str; 13] = [
    "takes_task",
    "steers",
    "hedged_point",
    "opinion_not_question",
    "defensiveness",
    "criticism",
    "harsh_startup",
    "contempt",
    "stonewalling",
    "delegates",
    "good_question",
    "turning_toward",
    "repair",
];

/// Codes shown as strengths.
pub const POSITIVE: [&str; 4] = ["repair", "turning_toward", "delegates", "good_question"];

/// A pattern is shown only once it was seen this often …
pub const MIN_MARKS: usize = 3;
/// … in this many meetings (one meeting is a moment, not a pattern).
pub const MIN_MEETINGS: usize = 2;
/// Quotes shown per pattern.
pub const EXAMPLES: usize = 3;

pub fn is_code(code: &str) -> bool {
    CODES.contains(&code)
}

pub fn is_positive(code: &str) -> bool {
    POSITIVE.contains(&code)
}

/// "Einmal anders": the code that shows the other way of doing it.
pub fn counter_code(code: &str) -> Option<&'static str> {
    Some(match code {
        "takes_task" => "delegates",
        "opinion_not_question" | "steers" => "good_question",
        "hedged_point" => "turning_toward",
        "criticism" | "contempt" | "defensiveness" | "harsh_startup" | "stonewalling" => "repair",
        _ => return None,
    })
}

/// "trifft zu" (the person agreed) or "trifft nicht zu" (hidden).
pub const FEEDBACK_FITS: &str = "fits";
pub const FEEDBACK_WRONG: &str = "wrong";

/// One line of [`COACH_FILE`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoachMark {
    pub code: String,
    /// Where the quote starts, from the meeting's start.
    pub at_ms: i64,
    /// The speaker's name in the note when the coach ran.
    pub speaker: String,
    /// `segments.jsonl`'s id ('s1'): stays when the speaker is renamed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_id: Option<String>,
    /// 'me', a name slug, or none for "Speaker 2".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<String>,
    pub quote: String,
    /// The language model that found it.
    pub model: String,
    /// RFC 3339.
    pub created_at: String,
    /// [`FEEDBACK_FITS`] or [`FEEDBACK_WRONG`], once the person said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback: Option<String>,
}

/// The marks in a meeting's folder; `None` when the coach never read it.
pub fn read_marks(dir: &Path) -> Option<Vec<CoachMark>> {
    let text = std::fs::read_to_string(dir.join(COACH_FILE)).ok()?;
    Some(
        text.lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect(),
    )
}

/// Whether the coach already read this meeting.
pub fn has_run(dir: &Path) -> bool {
    dir.join(COACH_FILE).is_file()
}

/// Writes the marks (all of them, replacing the file), atomically.
pub fn write_marks(dir: &Path, marks: &[CoachMark]) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut text = String::new();
    for m in marks {
        text.push_str(&serde_json::to_string(m)?);
        text.push('\n');
    }
    let tmp = dir.join(format!(".{COACH_FILE}.tmp"));
    std::fs::write(&tmp, text).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, dir.join(COACH_FILE))?;
    Ok(())
}

/// Sets the person's feedback on the mark at `at_ms` with `code`. Returns
/// false when there is no such mark.
pub fn set_feedback(dir: &Path, at_ms: i64, code: &str, feedback: Option<&str>) -> Result<bool> {
    let Some(mut marks) = read_marks(dir) else {
        return Ok(false);
    };
    let Some(m) = marks
        .iter_mut()
        .find(|m| m.at_ms == at_ms && m.code == code)
    else {
        return Ok(false);
    };
    m.feedback = feedback.map(str::to_string);
    write_marks(dir, &marks)?;
    Ok(true)
}

/// Copies a meeting's marks into the index (inside the meeting's sync
/// transaction). `person_of` gives the current person id for a speaker id,
/// so a speaker named after the coach ran counts as that person.
pub(crate) fn index_marks(
    tx: &rusqlite::Transaction,
    source: &str,
    dir: &Path,
    person_of: &dyn Fn(&CoachMark) -> (String, Option<String>),
) -> Result<()> {
    tx.execute(
        "DELETE FROM coach_marks WHERE source_id=?1",
        params![source],
    )?;
    tx.execute("DELETE FROM coach_runs WHERE source_id=?1", params![source])?;
    let Some(marks) = read_marks(dir) else {
        return Ok(());
    };
    let model = marks.first().map(|m| m.model.clone());
    tx.execute(
        "INSERT INTO coach_runs(source_id, marks, model) VALUES (?1, ?2, ?3)",
        params![source, marks.len() as i64, model],
    )?;
    for (ord, m) in marks.iter().enumerate() {
        let (speaker, person) = person_of(m);
        tx.execute(
            "INSERT INTO coach_marks(source_id, ord, code, at_ms, speaker, speaker_id, person_id, quote, model, created_at, feedback)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                source,
                ord as i64,
                m.code,
                m.at_ms,
                speaker,
                m.speaker_id,
                person,
                m.quote,
                m.model,
                m.created_at,
                m.feedback
            ],
        )?;
    }
    Ok(())
}

// ------------------------------------------------------------- reading

/// One transcript turn as the index has it, for the coach's prompt.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnLine {
    pub start_ms: i64,
    pub end_ms: i64,
    pub speaker: String,
    pub speaker_id: Option<String>,
    pub person_id: Option<String>,
    pub text: String,
}

/// A meeting's transcript turns, in order.
pub fn meeting_turns(ix: &Index, meeting_id: &str) -> Result<Vec<TurnLine>> {
    let mut st = ix.conn.prepare(
        "SELECT s.start_ms, coalesce(s.end_ms, s.start_ms), coalesce(s.speaker, '?'), s.speaker_id, s.person_id, s.text
           FROM segments s WHERE s.source_id = ?1 AND s.section = 'transcript'
          ORDER BY s.start_ms, s.ord",
    )?;
    let rows = st.query_map(params![format!("m:{meeting_id}")], |r| {
        Ok(TurnLine {
            start_ms: r.get::<_, Option<i64>>(0)?.unwrap_or(0),
            end_ms: r.get::<_, Option<i64>>(1)?.unwrap_or(0),
            speaker: r.get(2)?,
            speaker_id: r.get(3)?,
            person_id: r.get(4)?,
            text: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A meeting the profile reads (`sokki_engine::profile`).
#[derive(Debug, Clone, PartialEq)]
pub struct RecentMeeting {
    pub id: String,
    pub title: Option<String>,
    pub started_ms: Option<i64>,
}

/// The newest `limit` indexed meetings in which the person ('me') spoke,
/// newest first. The index leaves the sample meeting out.
pub fn recent_meetings(ix: &Index, limit: usize) -> Result<Vec<RecentMeeting>> {
    let mut st = ix.conn.prepare(
        "SELECT src.ref, src.title, src.started_ms FROM sources src
          WHERE src.kind = 'meeting'
            AND EXISTS (SELECT 1 FROM segments s WHERE s.source_id = src.id
                         AND s.section = 'transcript' AND s.person_id = 'me')
          ORDER BY src.started_ms DESC LIMIT ?1",
    )?;
    let rows = st.query_map(params![limit as i64], |r| {
        Ok(RecentMeeting {
            id: r.get(0)?,
            title: r.get(1)?,
            started_ms: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Indexed meetings the coach has not read yet, newest first.
pub fn unread_meetings(ix: &Index) -> Result<Vec<String>> {
    let mut st = ix.conn.prepare(
        "SELECT src.ref FROM sources src
          WHERE src.kind = 'meeting'
            AND NOT EXISTS (SELECT 1 FROM coach_runs c WHERE c.source_id = src.id)
            AND EXISTS (SELECT 1 FROM segments s WHERE s.source_id = src.id AND s.section = 'transcript')
          ORDER BY src.started_ms DESC",
    )?;
    let rows = st.query_map([], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A moment, as the page shows it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CoachMoment {
    pub meeting_id: String,
    pub meeting_title: Option<String>,
    /// The meeting's start (Unix ms).
    pub meeting_started_ms: Option<f64>,
    pub code: String,
    /// From the meeting's start.
    pub at_ms: f64,
    pub speaker: String,
    pub person_id: Option<String>,
    pub quote: String,
    /// What someone else said just before, for context.
    pub before_speaker: Option<String>,
    pub before_text: Option<String>,
    pub feedback: Option<String>,
}

/// One pattern of one person.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CoachPattern {
    pub code: String,
    pub positive: bool,
    pub count: u32,
    pub meetings: u32,
    /// Seen often enough to call it a pattern ([`MIN_MARKS`], [`MIN_MEETINGS`]).
    pub shown: bool,
    /// Newest first, at most [`EXAMPLES`].
    pub examples: Vec<CoachMoment>,
    /// A moment the person did it the other way ([`counter_code`]).
    pub counter: Option<CoachMoment>,
}

/// Someone the person shares meetings with.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CoachPersonOption {
    pub person_id: String,
    pub name: String,
    /// Meetings with both, read by the coach.
    pub shared: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CoachOverview {
    pub patterns: Vec<CoachPattern>,
    /// Meetings in the period the coach has read.
    pub meetings_read: u32,
    /// Meetings (any time) still to read.
    pub unread: u32,
    pub people: Vec<CoachPersonOption>,
}

/// One pattern of the person, with someone vs everyone else.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CoachPairPattern {
    pub code: String,
    pub positive: bool,
    /// In meetings with them.
    pub with_count: u32,
    pub with_meetings: u32,
    /// In the other read meetings.
    pub else_count: u32,
    pub else_meetings: u32,
    pub examples: Vec<CoachMoment>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CoachPersonView {
    pub person_id: String,
    pub name: String,
    /// Read meetings with both of you, and without them.
    pub shared_meetings: u32,
    pub other_meetings: u32,
    /// Your patterns, with them vs otherwise.
    pub mine: Vec<CoachPairPattern>,
    /// Their own marks in your shared meetings.
    pub theirs: Vec<CoachPattern>,
}

/// A mark in one meeting, for the margin notes.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CoachMarkRow {
    pub code: String,
    pub positive: bool,
    pub at_ms: f64,
    pub speaker: String,
    pub person_id: Option<String>,
    pub is_me: bool,
    pub quote: String,
    pub feedback: Option<String>,
}

struct Row {
    source_id: String,
    meeting_id: String,
    title: Option<String>,
    started_ms: Option<i64>,
    code: String,
    at_ms: i64,
    speaker: String,
    person_id: Option<String>,
    quote: String,
    feedback: Option<String>,
}

/// Marks in read meetings since `since_ms`, hidden ones left out, newest
/// meeting first.
fn rows(ix: &Index, since_ms: Option<i64>) -> Result<Vec<Row>> {
    let mut st = ix.conn.prepare(
        "SELECT c.source_id, src.ref, src.title, src.started_ms, c.code, c.at_ms, coalesce(c.speaker, ''), c.person_id, c.quote, c.feedback
           FROM coach_marks c JOIN sources src ON src.id = c.source_id
          WHERE (?1 IS NULL OR src.started_ms >= ?1) AND c.feedback IS NOT 'wrong'
          ORDER BY src.started_ms DESC, c.at_ms",
    )?;
    let rows = st.query_map(params![since_ms], |r| {
        Ok(Row {
            source_id: r.get(0)?,
            meeting_id: r.get(1)?,
            title: r.get(2)?,
            started_ms: r.get(3)?,
            code: r.get(4)?,
            at_ms: r.get(5)?,
            speaker: r.get(6)?,
            person_id: r.get(7)?,
            quote: r.get(8)?,
            feedback: r.get(9)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What someone else said last before `at_ms` (within a minute).
fn before(
    ix: &Index,
    source_id: &str,
    at_ms: i64,
    speaker: &str,
) -> Result<Option<(String, String)>> {
    Ok(ix
        .conn
        .query_row(
            "SELECT coalesce(speaker, '?'), text FROM segments
              WHERE source_id = ?1 AND section = 'transcript' AND start_ms < ?2 AND start_ms >= ?2 - 60000
                AND coalesce(speaker, '') != ?3
              ORDER BY start_ms DESC LIMIT 1",
            params![source_id, at_ms, speaker],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?)
}

fn moment(ix: &Index, r: &Row) -> Result<CoachMoment> {
    let b = before(ix, &r.source_id, r.at_ms, &r.speaker)?;
    Ok(CoachMoment {
        meeting_id: r.meeting_id.clone(),
        meeting_title: r.title.clone(),
        meeting_started_ms: r.started_ms.map(|v| v as f64),
        code: r.code.clone(),
        at_ms: r.at_ms as f64,
        speaker: r.speaker.clone(),
        person_id: r.person_id.clone(),
        quote: r.quote.clone(),
        before_speaker: b.as_ref().map(|b| b.0.clone()),
        before_text: b.map(|b| b.1),
        feedback: r.feedback.clone(),
    })
}

/// Read meetings since `since_ms`: source id → meeting id.
fn read_meetings(ix: &Index, since_ms: Option<i64>) -> Result<Vec<String>> {
    let mut st = ix.conn.prepare(
        "SELECT c.source_id FROM coach_runs c JOIN sources src ON src.id = c.source_id
          WHERE (?1 IS NULL OR src.started_ms >= ?1)",
    )?;
    let rows = st.query_map(params![since_ms], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The people of each read meeting.
fn people_by_meeting(ix: &Index, sources: &[String]) -> Result<HashMap<String, HashSet<String>>> {
    let mut out: HashMap<String, HashSet<String>> = HashMap::new();
    let mut st = ix.conn.prepare(
        "SELECT person_id FROM source_people WHERE source_id = ?1 AND person_id IS NOT NULL",
    )?;
    for s in sources {
        let ids = st.query_map(params![s], |r| r.get::<_, String>(0))?;
        out.insert(s.clone(), ids.collect::<rusqlite::Result<_>>()?);
    }
    Ok(out)
}

fn pattern(ix: &Index, code: &str, marks: &[&Row], counter: Option<&Row>) -> Result<CoachPattern> {
    let meetings: HashSet<&str> = marks.iter().map(|r| r.source_id.as_str()).collect();
    let shown = marks.len() >= MIN_MARKS && meetings.len() >= MIN_MEETINGS;
    Ok(CoachPattern {
        code: code.to_string(),
        positive: is_positive(code),
        count: marks.len() as u32,
        meetings: meetings.len() as u32,
        shown,
        examples: marks
            .iter()
            .take(EXAMPLES)
            .map(|r| moment(ix, r))
            .collect::<Result<_>>()?,
        counter: counter.map(|r| moment(ix, r)).transpose()?,
    })
}

/// The patterns of `person` (usually 'me') in `rows`, in [`CODES`] order;
/// codes never seen are left out.
fn patterns_of(ix: &Index, rows: &[Row], person: &str) -> Result<Vec<CoachPattern>> {
    let mut by_code: BTreeMap<usize, Vec<&Row>> = BTreeMap::new();
    for r in rows
        .iter()
        .filter(|r| r.person_id.as_deref() == Some(person))
    {
        if let Some(k) = CODES.iter().position(|c| *c == r.code) {
            by_code.entry(k).or_default().push(r);
        }
    }
    let mut out = Vec::new();
    for (k, marks) in &by_code {
        let code = CODES[*k];
        let counter = counter_code(code).and_then(|cc| {
            rows.iter()
                .find(|r| r.code == cc && r.person_id.as_deref() == Some(person))
        });
        out.push(pattern(ix, code, marks, counter)?);
    }
    Ok(out)
}

/// The person's patterns over the marks since `since_ms`, and who they
/// share read meetings with.
pub fn overview(ix: &Index, since_ms: Option<i64>) -> Result<CoachOverview> {
    let rows = rows(ix, since_ms)?;
    let patterns = patterns_of(ix, &rows, "me")?;
    let read = read_meetings(ix, since_ms)?;
    let unread = unread_meetings(ix)?.len() as u32;
    let people = shared_people(ix, &read)?;
    Ok(CoachOverview {
        patterns,
        meetings_read: read.len() as u32,
        unread,
        people,
    })
}

/// People in read meetings that the person was in too, most shared first.
fn shared_people(ix: &Index, read: &[String]) -> Result<Vec<CoachPersonOption>> {
    let by_meeting = people_by_meeting(ix, read)?;
    let mut shared: HashMap<String, u32> = HashMap::new();
    for ids in by_meeting.values().filter(|ids| ids.contains("me")) {
        for id in ids.iter().filter(|id| *id != "me") {
            *shared.entry(id.clone()).or_default() += 1;
        }
    }
    let mut out = Vec::new();
    for (person_id, n) in shared {
        let name: Option<String> = ix
            .conn
            .query_row(
                "SELECT name FROM people WHERE person_id = ?1",
                params![person_id],
                |r| r.get(0),
            )
            .optional()?;
        out.push(CoachPersonOption {
            name: name.unwrap_or_else(|| person_id.clone()),
            person_id,
            shared: n,
        });
    }
    out.sort_by(|a, b| b.shared.cmp(&a.shared).then(a.name.cmp(&b.name)));
    Ok(out)
}

/// The person and one other: the person's patterns in meetings with them
/// vs in the others, and their own marks in the shared meetings.
pub fn person(ix: &Index, person_id: &str, since_ms: Option<i64>) -> Result<CoachPersonView> {
    let rows = rows(ix, since_ms)?;
    let read = read_meetings(ix, since_ms)?;
    let by_meeting = people_by_meeting(ix, &read)?;
    let shared: HashSet<&str> = by_meeting
        .iter()
        .filter(|(_, ids)| ids.contains("me") && ids.contains(person_id))
        .map(|(s, _)| s.as_str())
        .collect();
    let other: HashSet<&str> = by_meeting
        .iter()
        .filter(|(_, ids)| ids.contains("me") && !ids.contains(person_id))
        .map(|(s, _)| s.as_str())
        .collect();
    let mut mine = Vec::new();
    for code in CODES {
        let (with, other_marks): (Vec<&Row>, Vec<&Row>) = rows
            .iter()
            .filter(|r| r.code == code && r.person_id.as_deref() == Some("me"))
            .filter(|r| {
                shared.contains(r.source_id.as_str()) || other.contains(r.source_id.as_str())
            })
            .partition(|r| shared.contains(r.source_id.as_str()));
        if with.is_empty() && other_marks.is_empty() {
            continue;
        }
        let count_meetings = |v: &[&Row]| {
            v.iter()
                .map(|r| r.source_id.as_str())
                .collect::<HashSet<_>>()
                .len() as u32
        };
        mine.push(CoachPairPattern {
            code: code.to_string(),
            positive: is_positive(code),
            with_count: with.len() as u32,
            with_meetings: count_meetings(&with),
            else_count: other_marks.len() as u32,
            else_meetings: count_meetings(&other_marks),
            examples: with
                .iter()
                .take(EXAMPLES)
                .map(|r| moment(ix, r))
                .collect::<Result<_>>()?,
        });
    }
    let in_shared: Vec<Row> = rows
        .into_iter()
        .filter(|r| shared.contains(r.source_id.as_str()))
        .collect();
    let theirs = patterns_of(ix, &in_shared, person_id)?;
    let name: Option<String> = ix
        .conn
        .query_row(
            "SELECT name FROM people WHERE person_id = ?1",
            params![person_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(CoachPersonView {
        person_id: person_id.to_string(),
        name: name.unwrap_or_else(|| person_id.to_string()),
        shared_meetings: shared.len() as u32,
        other_meetings: other.len() as u32,
        mine,
        theirs,
    })
}

/// A meeting's marks, hidden ones left out, in transcript order.
pub fn meeting_marks(ix: &Index, meeting_id: &str) -> Result<Vec<CoachMarkRow>> {
    let mut st = ix.conn.prepare(
        "SELECT code, at_ms, coalesce(speaker, ''), person_id, quote, feedback FROM coach_marks
          WHERE source_id = ?1 AND feedback IS NOT 'wrong' ORDER BY at_ms, ord",
    )?;
    let rows = st.query_map(params![format!("m:{meeting_id}")], |r| {
        let code: String = r.get(0)?;
        let person_id: Option<String> = r.get(3)?;
        Ok(CoachMarkRow {
            positive: is_positive(&code),
            is_me: person_id.as_deref() == Some("me"),
            code,
            at_ms: r.get::<_, i64>(1)? as f64,
            speaker: r.get(2)?,
            person_id,
            quote: r.get(4)?,
            feedback: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(code: &str, at_ms: i64, quote: &str) -> CoachMark {
        CoachMark {
            code: code.into(),
            at_ms,
            speaker: "Mara".into(),
            speaker_id: Some("s2".into()),
            person_id: Some("mara".into()),
            quote: quote.into(),
            model: "fake".into(),
            created_at: "2026-11-30T10:00:00+01:00".into(),
            feedback: None,
        }
    }

    #[test]
    fn coach_file_round_trips_and_keeps_feedback() {
        let dir = std::env::temp_dir().join(format!("sokki-coach-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(read_marks(&dir).is_none());
        assert!(!has_run(&dir));
        // An empty run: read, nothing found.
        write_marks(&dir, &[]).unwrap();
        assert!(has_run(&dir));
        assert_eq!(read_marks(&dir).unwrap(), vec![]);
        let marks = vec![
            mark(
                "takes_task",
                12_000,
                "Mach ich, ich hab ja eh die Druckerei.",
            ),
            mark("good_question", 40_000, "Was brauchst du von mir dafür?"),
        ];
        write_marks(&dir, &marks).unwrap();
        assert_eq!(read_marks(&dir).unwrap(), marks);
        assert!(set_feedback(&dir, 12_000, "takes_task", Some(FEEDBACK_WRONG)).unwrap());
        assert!(!set_feedback(&dir, 99_000, "takes_task", Some(FEEDBACK_WRONG)).unwrap());
        let back = read_marks(&dir).unwrap();
        assert_eq!(back[0].feedback.as_deref(), Some(FEEDBACK_WRONG));
        assert_eq!(back[1].feedback, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_code_has_a_place() {
        for c in POSITIVE {
            assert!(is_code(c));
        }
        for c in CODES {
            if let Some(cc) = counter_code(c) {
                assert!(is_positive(cc), "{c} → {cc}");
            }
        }
        assert_eq!(counter_code("takes_task"), Some("delegates"));
        assert_eq!(counter_code("opinion_not_question"), Some("good_question"));
    }
}
