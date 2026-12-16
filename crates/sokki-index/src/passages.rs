//! Search for the app: what someone half remembers, as passages. Each result
//! is one place something was said or written (a transcript turn, a line of
//! the own notes, a dictation) with its source, date, minute, speaker and
//! cite, the turn before and after, and the matched words marked. No model:
//! the same word and trigram search as `sokki search` ([`crate::query`]).
//!
//! [`thread`] lays one topic out across meetings in date order: the first
//! mention, the mentions in each later meeting, and the decisions and tasks
//! the notes list for it, each with its cite.
//!
//! Only transcripts, own notes and dictations are searched; summaries are an
//! index of the transcript, not the record (Robin, 29.11.: answers are cited
//! passages).

use anyhow::Result;
use rusqlite::params;
use rusqlite::types::Value as Sql;
use serde::Serialize;
use std::collections::HashMap;

use crate::db::Index;
use crate::query::{fused, person_value, search_where, terms, Filters, Mode, Where};

/// What the search field sends.
#[derive(Debug, Clone, Default)]
pub struct PassageQuery {
    pub query: String,
    /// `meeting`, `notes`, `dictation`; empty = all three.
    pub kinds: Vec<String>,
    /// From the meeting's start, ms since the epoch.
    pub since_ms: Option<i64>,
    pub until_ms: Option<i64>,
    /// A name or a person id (`me` for the person at this computer).
    pub person: Option<String>,
    /// Results to return; 0 = 50.
    pub limit: usize,
    /// The question's vector and the model that made it (from
    /// [`crate::windows::query_text`]); without one the search is by words
    /// only.
    pub vector: Option<(String, Vec<f32>)>,
}

/// A piece of a passage's text: `hit` marks a matched word, so a wrong hit
/// ("rat" in "Beratung") is plain to see.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Part {
    pub text: String,
    pub hit: bool,
}

/// The turn next to a hit, for context.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Near {
    pub speaker: Option<String>,
    pub start_ms: Option<i64>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Passage {
    /// `m:<id>@mm:ss`, `n:<id>@mm:ss`, `d:<id>`: what `sokki get` opens.
    pub cite: String,
    /// `meeting`, `notes` or `dictation`.
    pub kind: String,
    /// The meeting id (also for own notes), or the dictation's history id.
    pub source_ref: String,
    pub title: Option<String>,
    /// The source's start, RFC 3339 local.
    pub date: Option<String>,
    pub started_ms: Option<i64>,
    pub app: Option<String>,
    /// From the meeting's start.
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
    pub speaker: Option<String>,
    pub person_id: Option<String>,
    /// `true` only when the user gave or accepted the name, or it is the
    /// user; `false` for a placeholder like "Speaker 2" and for a name
    /// Sokki guessed (a known voice, the call app, the guest list).
    pub name_confirmed: Option<bool>,
    /// The recording was kept when the index last saw the meeting.
    pub has_audio: Option<bool>,
    /// Only `start_ms` from the note, no exact times (notes before 26.11.,
    /// KNOWN_ISSUES IX4): a jump lands near, not on, the minute.
    pub approx_time: bool,
    pub parts: Vec<Part>,
    pub before: Option<Near>,
    pub after: Option<Near>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Passages {
    pub query: String,
    pub passages: Vec<Passage>,
    /// All hits before `limit`.
    pub total: usize,
    /// Distinct sources among them.
    pub sources: usize,
    pub took_ms: f64,
    /// For no results: which filter to drop, or what to type instead.
    pub hint: Option<String>,
}

/// A person for the person filter.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PersonOption {
    pub person_id: String,
    pub name: String,
    pub is_me: bool,
    pub meetings: i64,
}

fn where_for(
    q: &PassageQuery,
    person: Option<&str>,
    since: Option<i64>,
    until: Option<i64>,
) -> Where {
    let f = Filters {
        person,
        tag: None,
        since,
        until,
        app: None,
        kind: None,
        section: None,
    };
    let mut w = search_where(&f);
    let kinds: Vec<&str> = if q.kinds.is_empty() {
        vec!["meeting", "notes", "dictation"]
    } else {
        q.kinds.iter().map(String::as_str).collect()
    };
    let mut ors = Vec::new();
    let mut args = Vec::new();
    for k in kinds {
        match k {
            "meeting" => ors.push("(src.kind = 'meeting' AND s.section = 'transcript')"),
            "notes" => ors.push("src.kind = 'notes'"),
            "dictation" => ors.push("src.kind = 'dictation'"),
            _ => continue,
        }
    }
    if ors.is_empty() {
        ors.push("0");
    }
    w.add(
        &format!("({})", ors.join(" OR ")),
        std::mem::take(&mut args),
    );
    w
}

/// Ranked hits: the word and trigram lists fused, as `sokki search` does;
/// with a question vector, the windows closest to it first and the word
/// hits merged in at a third of the weight, so an exact name or number
/// still comes up (search lab, 30.11.: vectors alone 83 % answer in the top
/// 5 against 53 % for words; words at 0.3 kept that and keep exact hits).
fn hits(ix: &Index, q: &PassageQuery) -> Result<Vec<i64>> {
    let w = where_for(q, q.person.as_deref(), q.since_ms, q.until_ms);
    let query = searchable(&q.query);
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    let words = rerank(ix, fused(ix, &query, Mode::Both, &w)?, &q.query)?;
    let Some((model, vector)) = q.vector.as_ref() else {
        return Ok(words);
    };
    let dense = by_meaning(ix, model, vector, &q.query, &w)?;
    if dense.is_empty() {
        return Ok(words);
    }
    let mut score: HashMap<i64, f64> = HashMap::new();
    for (weight, list) in [(1.0, &dense), (WORDS_WEIGHT, &words)] {
        for (rank, id) in list.iter().take(200).enumerate() {
            *score.entry(*id).or_default() += weight / (60.0 + rank as f64 + 1.0);
        }
    }
    let mut ids: Vec<i64> = score.keys().copied().collect();
    ids.sort_by(|a, b| score[b].total_cmp(&score[a]).then(a.cmp(b)));
    // Word hits past the fused top stay findable, after it.
    let seen: std::collections::HashSet<i64> = ids.iter().copied().collect();
    ids.extend(words.into_iter().filter(|id| !seen.contains(id)));
    Ok(ids)
}

/// The word list's weight next to the vector list.
const WORDS_WEIGHT: f64 = 0.3;

/// How many windows the vector search hands on.
const NEAREST: usize = 150;

/// Segments by meaning: the windows closest to the question, each as the
/// turn in it with most of the question's words (its first turn when none),
/// filtered like the word search.
fn by_meaning(
    ix: &Index,
    model: &str,
    vector: &[f32],
    question: &str,
    w: &Where,
) -> Result<Vec<i64>> {
    let near = crate::windows::nearest(ix, model, vector, NEAREST)?;
    if near.is_empty() {
        return Ok(vec![]);
    }
    let ids: Vec<i64> = near.iter().map(|n| n.window).collect();
    let info = crate::windows::info(ix, &ids)?;
    let words = terms(&searchable(question));
    let mut segs: Vec<i64> = Vec::new();
    let mut st = ix.conn.prepare(
        "SELECT id, coalesce(speaker || ': ', '') || text FROM segments
         WHERE source_id = ?1 AND id BETWEEN ?2 AND ?3 AND (section = 'transcript' OR ?2 = ?3) ORDER BY ord",
    )?;
    for id in &ids {
        let Some(win) = info.get(id) else { continue };
        let rows: Vec<(i64, String)> = st
            .query_map(params![win.source_id, win.first_seg, win.last_seg], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let best = rows
            .iter()
            .enumerate()
            .max_by_key(|(i, (_, text))| {
                let found = mark(text, &words).iter().filter(|p| p.hit).count();
                (found, std::cmp::Reverse(*i))
            })
            .map(|(_, (sid, _))| *sid);
        if let Some(sid) = best {
            if !segs.contains(&sid) {
                segs.push(sid);
            }
        }
    }
    if segs.is_empty() {
        return Ok(segs);
    }
    // The filters (kind, person, dates), as the word search applies them.
    let list = segs
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let sql = format!(
        "SELECT s.id FROM segments s JOIN sources src ON src.id = s.source_id \
         WHERE ?1 = ?1 AND s.id IN ({list}){}",
        w.sql
    );
    let mut args = vec![Sql::Integer(1)];
    args.extend(w.args.iter().cloned());
    let mut stmt = ix.conn.prepare(&sql)?;
    let allowed: std::collections::HashSet<i64> = stmt
        .query_map(rusqlite::params_from_iter(args), |r| r.get::<_, i64>(0))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(segs.into_iter().filter(|id| allowed.contains(id)).collect())
}

/// What goes to the word lists: no single letters ("L" of "L-Bank" would
/// match every word starting with l; the eval's 503 hits, 30.11.).
fn searchable(q: &str) -> String {
    let words: Vec<&str> = q
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() > 1)
        .collect();
    if words.is_empty() {
        q.to_string()
    } else {
        words.join(" ")
    }
}

/// How many of the top hits get looked at again.
const RERANK: usize = 400;

/// The fused lists rank by each word alone, so a turn with one word many
/// times beats one with all of them. Re-sorts the top hits by how many of
/// the different words they contain (a word of 3+ letters anywhere, as the
/// marking does; a shorter one at a word's start), and puts a turn with
/// the words as typed together ("L-Bank", "Tech Provider") first. Ties
/// keep the fused order (ask eval, 30.11.).
fn rerank(ix: &Index, ids: Vec<i64>, query: &str) -> Result<Vec<i64>> {
    let words: Vec<String> = terms(&searchable(query))
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    if words.len() < 2 && !query.contains(|c: char| !c.is_alphanumeric()) {
        return Ok(ids);
    }
    let head: Vec<i64> = ids.iter().take(RERANK).copied().collect();
    let texts = texts_of(ix, &head)?;
    let phrase: String = query.trim().chars().map(fold).collect();
    let mut scored: Vec<(usize, i64, usize)> = head
        .iter()
        .enumerate()
        .map(|(rank, id)| {
            let text = texts.get(id).map(String::as_str).unwrap_or("");
            let parts = mark(text, &words);
            let folded: String = text.chars().map(fold).collect();
            let found = words
                .iter()
                .filter(|w| {
                    let w: String = w.chars().map(fold).collect();
                    parts
                        .iter()
                        .any(|p| p.hit && p.text.chars().map(fold).collect::<String>().contains(&w))
                })
                .count();
            let together = usize::from(phrase.chars().count() > 3 && folded.contains(&phrase));
            (found + together * words.len(), *id, rank)
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.cmp(&b.2)));
    let mut out: Vec<i64> = scored.into_iter().map(|(_, id, _)| id).collect();
    out.extend(ids.into_iter().skip(RERANK));
    Ok(out)
}

/// Each segment's text, in one query.
fn texts_of(ix: &Index, ids: &[i64]) -> Result<HashMap<i64, String>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    // The speaker counts as part of the turn: "Was hielt Lena von …" finds
    // Lena's turns (ask eval, 30.11.).
    let mut st = ix.conn.prepare(&format!(
        "SELECT id, coalesce(speaker || ': ', '') || text FROM segments WHERE id IN ({list})"
    ))?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<std::result::Result<HashMap<_, _>, _>>()?;
    Ok(rows)
}

/// Each segment's source, in one query.
fn source_of(ix: &Index, ids: &[i64]) -> Result<HashMap<i64, String>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let mut st = ix.conn.prepare(&format!(
        "SELECT id, source_id FROM segments WHERE id IN ({list})"
    ))?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<std::result::Result<HashMap<_, _>, _>>()?;
    Ok(rows)
}

/// The search field's search. `total` stops counting at 500 per word list,
/// so "500" or more reads "500+".
pub fn search(ix: &Index, q: &PassageQuery) -> Result<Passages> {
    let t = std::time::Instant::now();
    if terms(&q.query).is_empty() {
        return Ok(Passages {
            query: q.query.clone(),
            passages: vec![],
            total: 0,
            sources: 0,
            took_ms: 0.0,
            hint: None,
        });
    }
    let ids = hits(ix, q)?;
    let total = ids.len();
    let limit = if q.limit == 0 { 50 } else { q.limit };
    let words = terms(&searchable(&q.query));
    let sources = source_of(ix, &ids)?
        .into_values()
        .collect::<std::collections::HashSet<_>>();
    let mut passages = Vec::new();
    for id in ids.iter().take(limit) {
        passages.push(passage(ix, *id, &words)?);
    }
    let hint = if total == 0 {
        Some(zero_hint(ix, q)?)
    } else {
        None
    };
    Ok(Passages {
        query: q.query.clone(),
        passages,
        total,
        sources: sources.len(),
        took_ms: t.elapsed().as_secs_f64() * 1000.0,
        hint,
    })
}

fn zero_hint(ix: &Index, q: &PassageQuery) -> Result<String> {
    let mut tips = Vec::new();
    if q.person.is_some() {
        let n = fused(
            ix,
            &q.query,
            Mode::Both,
            &where_for(q, None, q.since_ms, q.until_ms),
        )?
        .len();
        if n > 0 {
            tips.push(format!("person:{n}"));
        }
    }
    if q.since_ms.is_some() || q.until_ms.is_some() {
        let n = fused(
            ix,
            &q.query,
            Mode::Both,
            &where_for(q, q.person.as_deref(), None, None),
        )?
        .len();
        if n > 0 {
            tips.push(format!("date:{n}"));
        }
    }
    if !q.kinds.is_empty() {
        let all = PassageQuery {
            kinds: vec![],
            ..q.clone()
        };
        let n = hits(ix, &all)?.len();
        if n > 0 {
            tips.push(format!("kind:{n}"));
        }
    }
    // Codes, not sentences: the app words them in the person's language.
    Ok(if tips.is_empty() {
        "no_match".into()
    } else {
        format!("relax {}", tips.join(" "))
    })
}

type Row = (
    String,
    String,
    String,
    String,
    Option<i64>,
    Option<i64>,
    Option<String>,
    Option<String>,
    Option<bool>,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<String>,
    Option<bool>,
    i64,
);

fn passage(ix: &Index, id: i64, words: &[String]) -> Result<Passage> {
    let r: Row = ix.conn.query_row(
        "SELECT s.source_id, src.kind, src.ref, s.section, s.start_ms, s.end_ms, s.speaker, s.person_id,
                s.name_confirmed, s.channel, s.text, src.title, src.started_at, src.started_ms, src.app,
                src.has_audio, s.ord
           FROM segments s JOIN sources src ON src.id = s.source_id WHERE s.id = ?1",
        params![id],
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
                r.get(11)?,
                r.get(12)?,
                r.get(13)?,
                r.get(14)?,
                r.get(15)?,
                r.get(16)?,
            ))
        },
    )?;
    let (
        source,
        kind,
        rf,
        section,
        start,
        end,
        speaker,
        pid,
        confirmed,
        channel,
        text,
        title,
        date,
        started_ms,
        app,
        has_audio,
        ord,
    ) = r;
    let near = |o: i64| -> Result<Option<Near>> {
        let mut st = ix.conn.prepare(
            "SELECT speaker, start_ms, text FROM segments WHERE source_id = ?1 AND section = ?2 AND ord = ?3",
        )?;
        let mut rows = st.query(params![source, section, o])?;
        Ok(match rows.next()? {
            Some(r) => Some(Near {
                speaker: r.get(0)?,
                start_ms: r.get(1)?,
                text: r.get(2)?,
            }),
            None => None,
        })
    };
    let (before, after) = if kind == "dictation" {
        (None, None)
    } else {
        (near(ord - 1)?, near(ord + 1)?)
    };
    Ok(Passage {
        cite: crate::query::unit_cite(&kind, &rf, &section, start),
        kind: kind.clone(),
        source_ref: rf,
        title,
        date,
        started_ms,
        app,
        start_ms: start,
        end_ms: end,
        speaker,
        person_id: pid,
        name_confirmed: confirmed,
        has_audio,
        approx_time: kind == "meeting" && channel.is_none(),
        parts: mark(&text, words),
        before,
        after,
    })
}

/// One character folded for matching: lower case, accents off ("Ä" → "a"),
/// as the full-text tables fold them. Always one char, so positions hold.
fn fold(c: char) -> char {
    let l = c.to_lowercase().next().unwrap_or(c);
    match l {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        _ => l,
    }
}

/// Splits `text` into plain and matched parts. A word of three letters or
/// more matches anywhere (as the trigram table does: "vertrag" in
/// "Rahmenvertrag"); a shorter one only at the start of a word.
pub fn mark(text: &str, words: &[String]) -> Vec<Part> {
    let chars: Vec<char> = text.chars().collect();
    let folded: Vec<char> = chars.iter().map(|c| fold(*c)).collect();
    let mut hit = vec![false; chars.len()];
    for w in words {
        let w: Vec<char> = w.chars().map(fold).collect();
        if w.is_empty() || w.len() > folded.len() {
            continue;
        }
        let short = w.len() < 3;
        for i in 0..=folded.len() - w.len() {
            if folded[i..i + w.len()] != w[..] {
                continue;
            }
            if short && i > 0 && folded[i - 1].is_alphanumeric() {
                continue;
            }
            let mut j = i + w.len();
            if short {
                // A prefix match marks the rest of the word too.
                while j < folded.len() && folded[j].is_alphanumeric() {
                    j += 1;
                }
            }
            for h in &mut hit[i..j] {
                *h = true;
            }
        }
    }
    let mut parts: Vec<Part> = Vec::new();
    for (c, h) in chars.into_iter().zip(hit) {
        match parts.last_mut() {
            Some(p) if p.hit == h => p.text.push(c),
            _ => parts.push(Part {
                text: c.to_string(),
                hit: h,
            }),
        }
    }
    parts
}

/// The people for the person filter, most meetings first; the person at
/// this computer first of all.
pub fn people(ix: &Index) -> Result<Vec<PersonOption>> {
    let mut st = ix
        .conn
        .prepare("SELECT person_id, name, is_me, meetings FROM people ORDER BY is_me DESC, meetings DESC, name")?;
    let rows = st
        .query_map([], |r| {
            Ok(PersonOption {
                person_id: r.get(0)?,
                name: r.get(1)?,
                is_me: r.get(2)?,
                meetings: r.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

// ------------------------------------------------------------ the thread

/// One step of a topic's thread.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Step {
    /// `first` (the earliest mention), `mention`, `decision`, `task`.
    pub role: String,
    pub passage: Passage,
    /// For a decision or task: its line in the notes.
    pub item: Option<String>,
    /// The decision's or task's turn was found by word matching, not
    /// confirmed (KNOWN_ISSUES IX1): a pointer to look at, not proof.
    pub pointer: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Thread {
    pub query: String,
    pub steps: Vec<Step>,
    /// Meetings the steps come from.
    pub meetings: usize,
    pub took_ms: f64,
}

/// Mentions per meeting in the thread: enough to follow, not every turn.
const PER_MEETING: usize = 2;
/// Meetings in the thread, the best matching ones: a topic that runs
/// through every meeting is no thread to read.
const MAX_MEETINGS: usize = 12;

/// One topic across meetings, oldest first.
pub fn thread(ix: &Index, q: &PassageQuery) -> Result<Thread> {
    let t = std::time::Instant::now();
    let words = terms(&searchable(&q.query));
    let mut steps: Vec<Step> = Vec::new();
    if words.is_empty() {
        return Ok(Thread {
            query: q.query.clone(),
            steps,
            meetings: 0,
            took_ms: 0.0,
        });
    }
    let only_meetings = PassageQuery {
        kinds: vec!["meeting".into()],
        ..q.clone()
    };
    // The best hits per meeting, by rank.
    let ids = hits(ix, &only_meetings)?;
    let src = source_of(ix, &ids)?;
    let mut per: HashMap<&str, usize> = HashMap::new();
    let mut picked: Vec<Passage> = Vec::new();
    for id in &ids {
        let Some(s) = src.get(id) else { continue };
        if !per.contains_key(s.as_str()) && per.len() >= MAX_MEETINGS {
            continue;
        }
        let n = per.entry(s.as_str()).or_default();
        if *n >= PER_MEETING {
            continue;
        }
        *n += 1;
        picked.push(passage(ix, *id, &words)?);
    }
    // Decisions and tasks whose text has one of the words.
    let mut w = Where::new();
    let mut conds = Vec::new();
    let mut args = Vec::new();
    for word in &words {
        if word.chars().count() < 3 {
            continue;
        }
        conds.push("lower(i.text) LIKE ?");
        args.push(Sql::Text(format!("%{word}%")));
    }
    let mut items: Vec<(
        String,
        String,
        String,
        Option<i64>,
        Option<String>,
        Option<i64>,
    )> = Vec::new();
    if !conds.is_empty() {
        w.add(&format!("({})", conds.join(" OR ")), args);
        if let Some(p) = &q.person {
            let (pid, like) = person_value(p);
            w.add(
                "src.id IN (SELECT source_id FROM source_people WHERE person_id = ? OR lower(speaker) LIKE ?)",
                vec![Sql::Text(pid), Sql::Text(like)],
            );
        }
        if let Some(s) = q.since_ms {
            w.add("src.started_ms >= ?", vec![Sql::Integer(s)]);
        }
        if let Some(u) = q.until_ms {
            w.add("src.started_ms <= ?", vec![Sql::Integer(u)]);
        }
        let sql = format!(
            "SELECT i.kind, i.text, src.id, i.evidence_ms, i.evidence_origin, src.started_ms
               FROM items i JOIN sources src ON src.id = i.source_id
              WHERE i.kind IN ('decision', 'task'){}",
            w.sql
        );
        // `Where` numbers from ?2 (for a MATCH in ?1); shift down by one.
        let sql = renumber(&sql);
        let mut st = ix.conn.prepare(&sql)?;
        items = st
            .query_map(rusqlite::params_from_iter(w.args.iter()), |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
    }
    for (kind, text, source, ev_ms, origin, _) in items {
        // The decision's turn, as a passage; without one, the line alone.
        let seg: Option<i64> = match ev_ms {
            Some(ms) => ix
                .conn
                .query_row(
                    "SELECT id FROM segments WHERE source_id = ?1 AND section = 'transcript'
                      AND start_ms <= ?2 ORDER BY start_ms DESC LIMIT 1",
                    params![source, ms],
                    |r| r.get(0),
                )
                .ok(),
            None => None,
        };
        let seg = match seg {
            Some(s) => Some(s),
            None => ix
                .conn
                .query_row(
                    "SELECT id FROM segments WHERE source_id = ?1 AND section = ?2 AND text = ?3 LIMIT 1",
                    params![source, if kind == "decision" { "decisions" } else { "tasks" }, text],
                    |r| r.get(0),
                )
                .ok(),
        };
        let Some(seg) = seg else { continue };
        let p = passage(ix, seg, &words)?;
        // The same turn already picked as a mention becomes the decision.
        picked.retain(|m| m.cite != p.cite);
        steps.push(Step {
            role: kind,
            passage: p,
            item: Some(text),
            pointer: origin.as_deref() == Some("match"),
        });
    }
    for p in picked {
        steps.push(Step {
            role: "mention".into(),
            passage: p,
            item: None,
            pointer: false,
        });
    }
    // A decision or task with no turn found (its line in the notes, no
    // time) closes its meeting rather than opening it.
    let key = |s: &Step| {
        (
            s.passage.started_ms.unwrap_or(0),
            s.passage.start_ms.unwrap_or(i64::MAX),
        )
    };
    steps.sort_by_key(key);
    if let Some(first) = steps.iter_mut().find(|s| s.role == "mention") {
        first.role = "first".into();
    }
    let meetings = steps
        .iter()
        .map(|s| s.passage.source_ref.clone())
        .collect::<std::collections::HashSet<_>>()
        .len();
    Ok(Thread {
        query: q.query.clone(),
        steps,
        meetings,
        took_ms: t.elapsed().as_secs_f64() * 1000.0,
    })
}

/// `?2`, `?3`… → `?1`, `?2`…
fn renumber(sql: &str) -> String {
    let mut out = String::new();
    let mut it = sql.chars().peekable();
    while let Some(c) = it.next() {
        if c == '?' {
            let mut n = String::new();
            while let Some(d) = it.peek().filter(|d| d.is_ascii_digit()) {
                n.push(*d);
                it.next();
            }
            let k: usize = n.parse().unwrap_or(2);
            out.push_str(&format!("?{}", k.saturating_sub(1).max(1)));
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hits(parts: &[Part]) -> Vec<&str> {
        parts
            .iter()
            .filter(|p| p.hit)
            .map(|p| p.text.as_str())
            .collect()
    }

    #[test]
    fn marks_compound_parts_and_folds_umlauts() {
        let p = mark(
            "Der Rahmenvertrag läuft, Kündigung bis März.",
            &["vertrag".into(), "kundigung".into()],
        );
        assert_eq!(hits(&p), vec!["vertrag", "Kündigung"]);
        let joined: String = p.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(joined, "Der Rahmenvertrag läuft, Kündigung bis März.");
    }

    #[test]
    fn short_words_match_only_at_a_word_start() {
        let p = mark("Ab Montag im Abo", &["ab".into()]);
        assert_eq!(hits(&p), vec!["Ab", "Abo"]);
    }
}
