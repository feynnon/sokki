//! Search windows and their vectors: the index behind "search by meaning".
//!
//! A meeting's transcript is cut into windows of about [`WINDOW`]
//! characters: a long turn at its sentences, short turns merged with the
//! next ones (a "Yeah." alone says nothing). A line of own notes and a
//! dictation are one window each. Every window gets a context line (title,
//! date, speakers) in front, and optionally a sentence a language model
//! wrote about it ([`set_context`]).
//!
//! The crate stays model-free: the host embeds the texts [`pending`] hands
//! out (EmbeddingGemma-300M in the app) and stores them with [`store`];
//! [`nearest`] ranks windows against a question's vector by brute force,
//! which takes ~11 ms for 100,000 windows on an M1 Pro (ask eval, 30.11.:
//! `docs/research/ask-meetings-eval-2026-11.md`, search lab).
//!
//! Vectors are kept by the hash of the text they were made from, so a
//! meeting indexed again keeps the vectors of its unchanged windows; a
//! vector no window uses any more is deleted ([`refresh`],
//! [`crate::Index::delete_source`]): it was made from the person's words.

use anyhow::Result;
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;
use std::sync::Mutex;

use crate::db::Index;

/// Target size of a transcript window, in characters. 600 beat 300, 900,
/// single turns, overlapping windows and two sizes at once (search lab,
/// 30.11.).
pub const WINDOW: usize = 600;

/// The prompt EmbeddingGemma expects in front of a question.
pub fn query_text(question: &str) -> String {
    format!("task: search result | query: {}", question.trim())
}

/// A window as the embedding model sees it: EmbeddingGemma's document
/// prompt with the context line as its title.
pub fn doc_text(context_line: &str, text: &str, context: Option<&str>) -> String {
    let body: String = text.chars().take(3000).collect();
    match context.filter(|c| !c.trim().is_empty()) {
        Some(c) => format!("title: {context_line} | text: {body}\n{c}"),
        None => format!("title: {context_line} | text: {body}"),
    }
}

/// A window waiting for its vector.
#[derive(Debug, Clone)]
pub struct Pending {
    pub hash: String,
    /// What to embed ([`doc_text`]).
    pub doc: String,
}

struct Seg {
    id: i64,
    speaker: Option<String>,
    text: String,
}

/// Splits after `.`, `!`, `?` or `…` followed by white space.
fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (k, &(_, c)) in chars.iter().enumerate() {
        if matches!(c, '.' | '!' | '?' | '…') {
            if let Some(&(j, n)) = chars.get(k + 1) {
                if n.is_whitespace() {
                    let s = text[start..j].trim();
                    if !s.is_empty() {
                        out.push(s);
                    }
                    start = j;
                }
            }
        }
    }
    let s = text[start..].trim();
    if !s.is_empty() {
        out.push(s);
    }
    out
}

struct Win {
    first: i64,
    last: i64,
    text: String,
}

/// Cuts transcript turns into windows (as `scripts/ask-eval/search_lab.py`
/// `units('win600')`, which the eval measured).
fn cut(segs: &[Seg], n: usize) -> Vec<Win> {
    let mut pieces: Vec<(i64, String)> = Vec::new();
    for s in segs {
        let mut buf = String::new();
        for sent in sentences(&s.text) {
            if !buf.is_empty() && buf.chars().count() + sent.chars().count() + 1 > n {
                pieces.push((s.id, std::mem::take(&mut buf)));
                buf = sent.to_string();
            } else {
                if !buf.is_empty() {
                    buf.push(' ');
                }
                buf.push_str(sent);
            }
        }
        if !buf.is_empty() {
            pieces.push((s.id, buf));
        }
    }
    let speaker_of: HashMap<i64, &str> = segs
        .iter()
        .filter_map(|s| {
            s.speaker
                .as_deref()
                .filter(|x| !x.is_empty())
                .map(|sp| (s.id, sp))
        })
        .collect();
    let mut out: Vec<Win> = Vec::new();
    for (id, piece) in pieces {
        let line = match speaker_of.get(&id) {
            Some(sp) => format!("{sp}: {piece}"),
            None => piece,
        };
        let len = line.chars().count();
        match out.last_mut() {
            Some(cur)
                if cur.text.chars().count() + len <= n && cur.text.chars().count() < n / 3 =>
            {
                cur.text.push('\n');
                cur.text.push_str(&line);
                cur.last = id;
            }
            _ => out.push(Win {
                first: id,
                last: id,
                text: line,
            }),
        }
    }
    out
}

fn hash(s: &str) -> String {
    // FNV-1a 64 over the bytes, twice with different seeds: no crypto
    // needed, only "is this the same text".
    let mut a: u64 = 0xcbf29ce484222325;
    let mut b: u64 = 0x84222325cbf29ce4;
    for &x in s.as_bytes() {
        a = (a ^ x as u64).wrapping_mul(0x100000001b3);
        b = (b ^ x as u64).wrapping_mul(0x100000001b3).rotate_left(5);
    }
    format!("{a:016x}{b:016x}")
}

/// The context line of a source: title · date · speakers.
fn context_line(ix: &Index, source_id: &str, speakers: &[String]) -> Result<String> {
    let (title, started): (Option<String>, Option<String>) = ix.conn.query_row(
        "SELECT title, started_at FROM sources WHERE id=?1",
        params![source_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let date: String = started.unwrap_or_default().chars().take(10).collect();
    Ok(format!(
        "{} · {} · {}",
        title.unwrap_or_default(),
        date,
        speakers.join(", ")
    ))
}

fn speakers_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some((sp, _)) = line.split_once(": ") {
            if sp.chars().count() <= 60 && !out.iter().any(|x| x == sp) {
                out.push(sp.to_string());
            }
        }
    }
    out
}

/// What [`refresh`] did.
#[derive(Debug, Default, Clone, Copy)]
pub struct Refreshed {
    pub sources: usize,
    pub windows: usize,
    pub vectors_dropped: usize,
}

/// Cuts windows for every source whose windows are missing or older than
/// the source, and deletes vectors no window uses any more. Cheap when
/// nothing changed (one query).
pub fn refresh(ix: &Index) -> Result<Refreshed> {
    let stale: Vec<(String, String, i64)> = {
        let mut st = ix.conn.prepare(
            "SELECT s.id, s.kind, s.indexed_ms FROM sources s
             LEFT JOIN window_sources w ON w.source_id = s.id
             WHERE w.indexed_ms IS NULL OR w.indexed_ms <> s.indexed_ms",
        )?;
        let rows = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        rows
    };
    let mut done = Refreshed::default();
    for (source, kind, indexed) in stale {
        let tx = ix.conn.unchecked_transaction()?;
        // Contexts written for this source's windows survive a re-cut when
        // the window's text is the same.
        let contexts: HashMap<String, String> = {
            let mut st = tx.prepare(
                "SELECT text, context FROM windows WHERE source_id=?1 AND context IS NOT NULL",
            )?;
            let rows = st
                .query_map(params![source], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?
                .collect::<std::result::Result<HashMap<_, _>, _>>()?;
            rows
        };
        tx.execute("DELETE FROM windows WHERE source_id=?1", params![source])?;
        let section = if kind == "meeting" { "transcript" } else { "%" };
        let segs: Vec<Seg> = {
            let mut st = tx.prepare(
                "SELECT id, speaker, text FROM segments WHERE source_id=?1 AND section LIKE ?2 ORDER BY ord",
            )?;
            let rows = st
                .query_map(params![source, section], |r| {
                    Ok(Seg {
                        id: r.get(0)?,
                        speaker: r.get(1)?,
                        text: r.get(2)?,
                    })
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            rows
        };
        let wins = if kind == "meeting" {
            cut(&segs, WINDOW)
        } else {
            segs.iter()
                .map(|s| Win {
                    first: s.id,
                    last: s.id,
                    text: s.text.clone(),
                })
                .collect()
        };
        for (ord, w) in wins.iter().enumerate() {
            let line = context_line(ix, &source, &speakers_in(&w.text))?;
            let context = contexts.get(&w.text).cloned();
            let h = hash(&doc_text(&line, &w.text, context.as_deref()));
            tx.execute(
                "INSERT INTO windows(source_id, ord, first_seg, last_seg, text, context, hash) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![source, ord as i64, w.first, w.last, w.text, context, h],
            )?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO window_sources(source_id, indexed_ms) VALUES (?1, ?2)",
            params![source, indexed],
        )?;
        tx.commit()?;
        done.sources += 1;
        done.windows += wins.len();
    }
    done.vectors_dropped = ix.conn.execute(
        "DELETE FROM vectors WHERE hash NOT IN (SELECT hash FROM windows)",
        [],
    )?;
    if done.sources > 0 || done.vectors_dropped > 0 {
        bump(ix)?;
    }
    Ok(done)
}

/// Windows without a vector from `model`, oldest source first, at most
/// `limit`.
pub fn pending(ix: &Index, model: &str, limit: usize) -> Result<Vec<Pending>> {
    let mut st = ix.conn.prepare(
        "SELECT w.hash, w.source_id, w.text, w.context FROM windows w
         JOIN sources s ON s.id = w.source_id
         WHERE NOT EXISTS (SELECT 1 FROM vectors v WHERE v.hash = w.hash AND v.model = ?1)
         GROUP BY w.hash
         ORDER BY s.started_ms DESC, w.ord LIMIT ?2",
    )?;
    let rows: Vec<(String, String, String, Option<String>)> = st
        .query_map(params![model, limit as i64], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    for (h, source, text, context) in rows {
        let line = context_line(ix, &source, &speakers_in(&text))?;
        out.push(Pending {
            hash: h,
            doc: doc_text(&line, &text, context.as_deref()),
        });
    }
    Ok(out)
}

/// How many windows there are, and how many have a vector from `model`.
pub fn coverage(ix: &Index, model: &str) -> Result<(usize, usize)> {
    let total: i64 = ix
        .conn
        .query_row("SELECT count(*) FROM windows", [], |r| r.get(0))?;
    let with: i64 = ix.conn.query_row(
        "SELECT count(*) FROM windows w WHERE EXISTS (SELECT 1 FROM vectors v WHERE v.hash = w.hash AND v.model = ?1)",
        params![model],
        |r| r.get(0),
    )?;
    Ok((total as usize, with as usize))
}

/// Unit length, then int8 (×127).
pub fn quantize(v: &[f32]) -> Vec<i8> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    v.iter()
        .map(|x| ((x / n) * 127.0).round().clamp(-127.0, 127.0) as i8)
        .collect()
}

/// Stores vectors (one per [`Pending::hash`]) from `model`.
pub fn store(ix: &Index, model: &str, items: &[(String, Vec<f32>)]) -> Result<()> {
    let tx = ix.conn.unchecked_transaction()?;
    for (h, v) in items {
        let q = quantize(v);
        let bytes: Vec<u8> = q.iter().map(|&x| x as u8).collect();
        tx.execute(
            "INSERT OR REPLACE INTO vectors(hash, model, vec) VALUES (?1, ?2, ?3)",
            params![h, model, bytes],
        )?;
    }
    tx.commit()?;
    bump(ix)
}

/// A meeting whose windows have no context sentence yet ([`needs_context`]).
#[derive(Debug, Clone)]
pub struct NeedsContext {
    pub source_id: String,
    /// "title · date", for the model's prompt.
    pub heading: String,
    /// Every window of the meeting in order: id and text.
    pub windows: Vec<(i64, String)>,
}

/// The newest meeting with a window nobody wrote a context sentence for
/// yet (`context IS NULL`; an empty sentence counts as written), with all
/// its windows. Only meeting transcripts: that is what the sentences were
/// measured on (`docs/research/ask-meetings-eval-2026-11.md`), and a
/// dictation or note line would cost one model call each.
pub fn needs_context(ix: &Index) -> Result<Option<NeedsContext>> {
    let found: Option<(String, Option<String>, Option<String>)> = ix
        .conn
        .query_row(
            "SELECT s.id, s.title, s.started_at FROM sources s
             WHERE s.kind = 'meeting'
               AND EXISTS (SELECT 1 FROM windows w WHERE w.source_id = s.id AND w.context IS NULL)
             ORDER BY s.started_ms DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((source_id, title, started)) = found else {
        return Ok(None);
    };
    let mut st = ix
        .conn
        .prepare("SELECT id, text FROM windows WHERE source_id=?1 ORDER BY ord")?;
    let windows = st
        .query_map(params![source_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let date: String = started.unwrap_or_default().chars().take(10).collect();
    Ok(Some(NeedsContext {
        heading: format!("{} · {}", title.unwrap_or_default(), date),
        source_id,
        windows,
    }))
}

/// Sets the sentence a language model wrote about a window; its vector is
/// made again (the hash changes).
pub fn set_context(ix: &Index, window_id: i64, context: &str) -> Result<()> {
    let (source, text): (String, String) = ix.conn.query_row(
        "SELECT source_id, text FROM windows WHERE id=?1",
        params![window_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let line = context_line(ix, &source, &speakers_in(&text))?;
    let h = hash(&doc_text(&line, &text, Some(context)));
    ix.conn.execute(
        "UPDATE windows SET context=?1, hash=?2 WHERE id=?3",
        params![context, h, window_id],
    )?;
    ix.conn.execute(
        "DELETE FROM vectors WHERE hash NOT IN (SELECT hash FROM windows)",
        [],
    )?;
    bump(ix)
}

fn bump(ix: &Index) -> Result<()> {
    let g: i64 = ix
        .meta("vectors_gen")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    ix.set_meta("vectors_gen", &(g + 1).to_string())
}

/// All vectors of one model in memory, as one flat int8 array.
struct Loaded {
    key: (std::path::PathBuf, String, String),
    dims: usize,
    ids: Vec<i64>,
    data: Vec<i8>,
}

static CACHE: Mutex<Option<Loaded>> = Mutex::new(None);

/// One window and how close it is to the question (cosine, −1…1).
#[derive(Debug, Clone, Copy)]
pub struct Near {
    pub window: i64,
    pub score: f32,
}

/// The `k` windows closest to `query` (a vector from `model`, any length:
/// normalised here). Loads the vectors once and again only when they
/// changed.
pub fn nearest(ix: &Index, model: &str, query: &[f32], k: usize) -> Result<Vec<Near>> {
    let gen = ix.meta("vectors_gen").unwrap_or_default();
    let key = (ix.path.clone(), model.to_string(), gen);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if cache.as_ref().map(|c| &c.key) != Some(&key) || ix.path.as_os_str() == ":memory:" {
        let mut st = ix.conn.prepare(
            "SELECT w.id, v.vec FROM windows w JOIN vectors v ON v.hash = w.hash AND v.model = ?1",
        )?;
        let mut ids = Vec::new();
        let mut data: Vec<i8> = Vec::new();
        let mut dims = 0;
        let rows = st.query_map(params![model], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?))
        })?;
        for row in rows {
            let (id, bytes) = row?;
            if dims == 0 {
                dims = bytes.len();
            }
            if bytes.len() != dims {
                continue;
            }
            ids.push(id);
            data.extend(bytes.iter().map(|&b| b as i8));
        }
        *cache = Some(Loaded {
            key,
            dims,
            ids,
            data,
        });
    }
    let c = cache.as_ref().expect("just loaded");
    if c.dims == 0 || query.len() < c.dims {
        return Ok(vec![]);
    }
    let n = query[..c.dims]
        .iter()
        .map(|x| x * x)
        .sum::<f32>()
        .sqrt()
        .max(1e-12);
    let q: Vec<f32> = query[..c.dims].iter().map(|x| x / n / 127.0).collect();
    let mut scored: Vec<Near> = c
        .data
        .chunks_exact(c.dims)
        .zip(&c.ids)
        .map(|(row, &id)| Near {
            window: id,
            score: row.iter().zip(&q).map(|(&a, &b)| a as f32 * b).sum(),
        })
        .collect();
    let k = k.min(scored.len());
    if k == 0 {
        return Ok(vec![]);
    }
    scored.select_nth_unstable_by(k - 1, |a, b| b.score.total_cmp(&a.score));
    scored.truncate(k);
    scored.sort_by(|a, b| b.score.total_cmp(&a.score));
    Ok(scored)
}

/// A window's place: its source and the turns it spans.
#[derive(Debug, Clone)]
pub struct WindowInfo {
    pub id: i64,
    pub source_id: String,
    pub first_seg: i64,
    pub last_seg: i64,
    pub text: String,
}

pub fn info(ix: &Index, ids: &[i64]) -> Result<HashMap<i64, WindowInfo>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let mut st = ix.conn.prepare(&format!(
        "SELECT id, source_id, first_seg, last_seg, text FROM windows WHERE id IN ({list})"
    ))?;
    let rows = st
        .query_map([], |r| {
            Ok(WindowInfo {
                id: r.get(0)?,
                source_id: r.get(1)?,
                first_seg: r.get(2)?,
                last_seg: r.get(3)?,
                text: r.get(4)?,
            })
        })?
        .map(|r| r.map(|w| (w.id, w)))
        .collect::<std::result::Result<HashMap<_, _>, _>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(id: i64, sp: &str, text: &str) -> Seg {
        Seg {
            id,
            speaker: Some(sp.into()),
            text: text.into(),
        }
    }

    #[test]
    fn short_turns_merge_and_long_ones_split_at_sentences() {
        let long = "Das ist ein Satz über das Budget. ".repeat(40);
        let segs = vec![
            seg(1, "Lena", "Ja."),
            seg(2, "Tom", "Okay, gut."),
            seg(3, "Lena", long.trim()),
            seg(4, "Tom", "Passt."),
        ];
        let w = cut(&segs, 600);
        assert_eq!(w[0].first, 1);
        assert!(w[0].text.starts_with("Lena: Ja.\nTom: Okay, gut."));
        assert!(w.iter().all(|x| x.text.chars().count() <= 600 + 10));
        assert!(
            w.iter().filter(|x| x.first == 3).count() >= 2,
            "the long turn is cut"
        );
        assert!(w
            .iter()
            .filter(|x| x.first == 3)
            .all(|x| x.text.starts_with("Lena: ")));
    }

    #[test]
    fn nearest_finds_the_closest_vector() {
        let ix = Index::in_memory().unwrap();
        ix.conn
            .execute_batch(
                "INSERT INTO sources(id, kind, ref, title, started_at, fingerprint, indexed_ms)
                 VALUES ('m:a', 'meeting', 'a', 'Budget', '2026-11-20T10:00:00+01:00', 'x', 1);
                 INSERT INTO segments(id, source_id, ord, section, speaker, text) VALUES
                 (1, 'm:a', 0, 'transcript', 'Lena', 'Wir nehmen das kleinere Budget, weil das große zu viel kostet und wir erst sehen wollen, ob die Kampagne überhaupt läuft. Danach reden wir noch einmal darüber, wie viel wir im nächsten Quartal ausgeben.'),
                 (2, 'm:a', 1, 'transcript', 'Tom', 'Die Reise nach Wien ist gebucht.');",
            )
            .unwrap();
        let r = refresh(&ix).unwrap();
        assert_eq!(r.sources, 1);
        let p = pending(&ix, "t", 10).unwrap();
        assert_eq!(p.len(), 2);
        assert!(p[0].doc.starts_with("title: Budget · 2026-11-20 · "));
        let vecs: Vec<(String, Vec<f32>)> = p
            .iter()
            .map(|x| {
                (
                    x.hash.clone(),
                    if x.doc.contains("kleinere Budget") {
                        vec![1.0, 0.0]
                    } else {
                        vec![0.0, 1.0]
                    },
                )
            })
            .collect();
        store(&ix, "t", &vecs).unwrap();
        assert_eq!(coverage(&ix, "t").unwrap(), (2, 2));
        let n = nearest(&ix, "t", &[0.9, 0.1], 1).unwrap();
        let w = info(&ix, &[n[0].window]).unwrap();
        assert!(w[&n[0].window].text.contains("kleinere Budget"));
        // Nothing changed: nothing to cut again.
        assert_eq!(refresh(&ix).unwrap().sources, 0);
    }

    #[test]
    fn a_deleted_meeting_takes_its_vectors_along() {
        let ix = Index::in_memory().unwrap();
        ix.conn
            .execute_batch(
                "INSERT INTO sources(id, kind, ref, title, fingerprint, indexed_ms) VALUES ('m:a', 'meeting', 'a', 'X', 'x', 1);
                 INSERT INTO segments(id, source_id, ord, section, speaker, text) VALUES (1, 'm:a', 0, 'transcript', 'Lena', 'Geheim.');",
            )
            .unwrap();
        refresh(&ix).unwrap();
        let p = pending(&ix, "t", 10).unwrap();
        store(&ix, "t", &[(p[0].hash.clone(), vec![1.0, 0.0])]).unwrap();
        ix.delete_source("m:a").unwrap();
        let n: i64 = ix
            .conn
            .query_row("SELECT count(*) FROM vectors", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn needs_context_gives_the_newest_meeting_until_every_window_has_one() {
        let ix = Index::in_memory().unwrap();
        ix.conn
            .execute_batch(
                "INSERT INTO sources(id, kind, ref, title, started_at, started_ms, fingerprint, indexed_ms) VALUES
                   ('m:old', 'meeting', 'old', 'Alt', '2026-11-01T10:00:00+01:00', 1, 'x', 1),
                   ('m:new', 'meeting', 'new', 'Neu', '2026-11-20T10:00:00+01:00', 2, 'x', 1),
                   ('d:1', 'dictation', '1', NULL, '2026-11-21T10:00:00+01:00', 3, 'x', 1);
                 INSERT INTO segments(id, source_id, ord, section, speaker, text) VALUES
                   (1, 'm:old', 0, 'transcript', 'Lena', 'Der Vertrag endet im März.'),
                   (2, 'm:new', 0, 'transcript', 'Ben', 'Wir kündigen ihn.'),
                   (3, 'd:1', 0, 'transcript', NULL, 'Einkaufen gehen.');",
            )
            .unwrap();
        refresh(&ix).unwrap();
        let n = needs_context(&ix).unwrap().unwrap();
        assert_eq!(n.source_id, "m:new");
        assert_eq!(n.heading, "Neu · 2026-11-20");
        assert_eq!(n.windows.len(), 1);
        let before = pending(&ix, "t", 10).unwrap();
        store(&ix, "t", &[(before[0].hash.clone(), vec![1.0, 0.0])]).unwrap();
        set_context(&ix, n.windows[0].0, "Ben will den Vertrag kündigen.").unwrap();
        // The sentence goes into the embedded text, so the window is embedded again.
        let again = pending(&ix, "t", 10).unwrap();
        assert!(again
            .iter()
            .any(|p| p.doc.ends_with("\nBen will den Vertrag kündigen.")));
        // An empty sentence counts as done; dictations never need one.
        let old = needs_context(&ix).unwrap().unwrap();
        assert_eq!(old.source_id, "m:old");
        set_context(&ix, old.windows[0].0, "").unwrap();
        assert!(needs_context(&ix).unwrap().is_none());
        // A meeting cut again keeps its sentences.
        ix.conn
            .execute("UPDATE sources SET indexed_ms = 99 WHERE id = 'm:new'", [])
            .unwrap();
        refresh(&ix).unwrap();
        assert!(needs_context(&ix).unwrap().is_none());
    }

    #[test]
    fn sentences_split_after_stops() {
        assert_eq!(
            sentences("Ja. Nein! Wirklich? Gut…  Ende"),
            vec!["Ja.", "Nein!", "Wirklich?", "Gut…", "Ende"]
        );
        assert_eq!(sentences("v1.2 bleibt"), vec!["v1.2 bleibt"]);
    }
}
