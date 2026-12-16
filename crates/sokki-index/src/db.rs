//! The schema. The index is derived, so a schema change needs no
//! migration: an index with another [`SCHEMA`] is emptied and rebuilt.

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Bump when a table changes; older indexes are rebuilt.
pub const SCHEMA: i64 = 6;

const TABLES: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT
);

-- One meeting, its own notes, or one dictation.
CREATE TABLE IF NOT EXISTS sources (
    id          TEXT PRIMARY KEY,      -- 'm:<meeting id>', 'n:<meeting id>', 'd:<history id>'
    kind        TEXT NOT NULL,         -- meeting | notes | dictation
    ref         TEXT NOT NULL,         -- the meeting id or the history id
    title       TEXT,
    started_at  TEXT,                  -- RFC 3339, local
    started_ms  INTEGER,
    duration_s  REAL,
    app         TEXT,                  -- the call app, or the app a dictation went into
    path        TEXT,                  -- the note's file
    has_audio   INTEGER,
    online      INTEGER,               -- someone spoke on the call track
    fingerprint TEXT NOT NULL,         -- sizes and times of its files: unchanged = not read again
    indexed_ms  INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS sources_kind_time ON sources(kind, started_ms);

-- Every citable piece of a source: one speaker turn of a transcript, one
-- bullet of a summary or of the own notes, one section line a hook added,
-- one dictation.
CREATE TABLE IF NOT EXISTS segments (
    id             INTEGER PRIMARY KEY,
    source_id      TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    ord            INTEGER NOT NULL,
    section        TEXT NOT NULL,      -- transcript | summary | decisions | tasks | notes | dictation | <heading>
    start_ms       INTEGER,            -- from the meeting's start
    end_ms         INTEGER,
    speaker        TEXT,               -- the name in the note now
    speaker_id     TEXT,               -- 's1', 's2' (segments.jsonl): stays when renamed
    person_id      TEXT,               -- 'me', or the name as a slug ('jana-beispiel'); NULL for 'Speaker 2'
    name_confirmed INTEGER,            -- 1 only when the user gave or accepted the name, or it is the user; 0 for Sokki's guesses and placeholders
    channel        TEXT,               -- mic (this computer's person) | system (the call) | NULL
    text           TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS segments_source ON segments(source_id, ord);
CREATE INDEX IF NOT EXISTS segments_person ON segments(person_id);

-- Words (unicode61, accents folded) and three-letter pieces (trigram, for
-- German compounds: 'vertrag' finds 'Rahmenvertrag'). Both read the text
-- from `segments`; secure-delete removes a deleted row's words from the
-- index itself, not only from the table.
CREATE VIRTUAL TABLE IF NOT EXISTS segments_fts USING fts5(
    text, content='segments', content_rowid='id',
    tokenize='unicode61 remove_diacritics 2'
);
CREATE VIRTUAL TABLE IF NOT EXISTS segments_tri USING fts5(
    text, content='segments', content_rowid='id',
    tokenize='trigram remove_diacritics 1'
);
CREATE TRIGGER IF NOT EXISTS segments_ai AFTER INSERT ON segments BEGIN
    INSERT INTO segments_fts(rowid, text) VALUES (new.id, new.text);
    INSERT INTO segments_tri(rowid, text) VALUES (new.id, new.text);
END;
CREATE TRIGGER IF NOT EXISTS segments_ad AFTER DELETE ON segments BEGIN
    INSERT INTO segments_fts(segments_fts, rowid, text) VALUES ('delete', old.id, old.text);
    INSERT INTO segments_tri(segments_tri, rowid, text) VALUES ('delete', old.id, old.text);
END;

-- Search windows (windows.rs): a transcript cut into pieces of about 600
-- characters (long turns at sentences, short turns merged), one per line of
-- own notes or dictation. What the vector search ranks. `hash` names the
-- exact text a vector was made from.
CREATE TABLE IF NOT EXISTS windows (
    id          INTEGER PRIMARY KEY,
    source_id   TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    ord         INTEGER NOT NULL,
    first_seg   INTEGER NOT NULL,      -- segments.id of its first and last turn
    last_seg    INTEGER NOT NULL,
    text        TEXT NOT NULL,         -- 'Speaker: text' lines
    context     TEXT,                  -- a sentence a language model wrote about it, if any
    hash        TEXT NOT NULL          -- of the text the vector is made from
);
CREATE INDEX IF NOT EXISTS windows_source ON windows(source_id, ord);
CREATE INDEX IF NOT EXISTS windows_hash ON windows(hash);
-- Which version of a source its windows were cut from.
CREATE TABLE IF NOT EXISTS window_sources (
    source_id   TEXT PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE,
    indexed_ms  INTEGER NOT NULL
);
-- One vector per window text and model (int8, unit length × 127). Kept by
-- hash, so a meeting indexed again keeps the vectors of unchanged windows;
-- a vector no window uses any more is deleted with it.
CREATE TABLE IF NOT EXISTS vectors (
    hash        TEXT NOT NULL,
    model       TEXT NOT NULL,
    vec         BLOB NOT NULL,
    PRIMARY KEY (hash, model)
);

-- Who spoke in which meeting.
CREATE TABLE IF NOT EXISTS source_people (
    source_id      TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    person_id      TEXT,
    speaker        TEXT NOT NULL,
    speaker_id     TEXT,
    channel        TEXT,
    name_confirmed INTEGER NOT NULL,   -- 1: the user gave or accepted the name, or it is the user
    named_by       TEXT,               -- user | me | voice | call_app | guest_list; NULL: a placeholder, or unknown (before 2026-12-16)
    talk_ms        INTEGER NOT NULL,
    PRIMARY KEY (source_id, speaker)
);

-- People across meetings, made from source_people after each sync.
CREATE TABLE IF NOT EXISTS people (
    person_id     TEXT PRIMARY KEY,
    name          TEXT NOT NULL,
    is_me         INTEGER NOT NULL,
    meetings      INTEGER NOT NULL,
    talk_ms       INTEGER NOT NULL,
    first_ms      INTEGER,
    last_ms       INTEGER,
    email         TEXT                 -- the first address Sokki knows for them
);

-- Every address Sokki knows per person: the voice profiles' addresses
-- (Sprecher page, guest lists), by the profile's name as a person id.
CREATE TABLE IF NOT EXISTS person_emails (
    person_id     TEXT NOT NULL,
    email         TEXT NOT NULL,
    PRIMARY KEY (person_id, email)
);
CREATE INDEX IF NOT EXISTS person_emails_email ON person_emails(email);

-- Every tag Sokki knows per person: manual tags from voice-profiles.json
-- (`source = 'manual'`) and auto-derived `internal`/`external` from email
-- domains (`source = 'auto'`).
CREATE TABLE IF NOT EXISTS person_tags (
    person_id     TEXT NOT NULL,
    tag           TEXT NOT NULL,
    source        TEXT NOT NULL,       -- manual | auto
    PRIMARY KEY (person_id, tag)
);
CREATE INDEX IF NOT EXISTS person_tags_tag ON person_tags(tag);

-- The meeting's calendar event (`event.json` next to its audio).
CREATE TABLE IF NOT EXISTS events (
    source_id     TEXT PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE,
    title         TEXT,
    start_ms      INTEGER,
    end_ms        INTEGER,
    series_id     TEXT,                -- the same for every occurrence of a repeating event
    url           TEXT,
    location      TEXT,
    agenda        TEXT,                -- the event's notes
    organizer     TEXT,                -- the organizer's address
    account       TEXT
);
CREATE INDEX IF NOT EXISTS events_series ON events(series_id);

-- Who was invited to the meeting (the event's organizer and attendees,
-- rooms left out).
CREATE TABLE IF NOT EXISTS invitees (
    source_id     TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    ord           INTEGER NOT NULL,
    name          TEXT,
    email         TEXT,
    name_person_id TEXT,               -- the name as a person id; the view prefers the address's person
    is_me         INTEGER NOT NULL,
    is_organizer  INTEGER NOT NULL,
    status        TEXT,                -- accepted | declined | tentative | pending | …
    PRIMARY KEY (source_id, ord)
);

CREATE TABLE IF NOT EXISTS dictations (
    source_id   TEXT PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE,
    history_id  INTEGER NOT NULL,
    at          TEXT,                  -- RFC 3339, local
    at_ms       INTEGER NOT NULL,
    target_app  TEXT,
    raw         TEXT NOT NULL,
    cleaned     TEXT,
    language    TEXT
);

-- Tasks and decisions from the summary, and items hooks added
-- ('custom:<name>'). evidence_ms and evidence_quote point into the
-- transcript; quote_verified says code found the quote there.
CREATE TABLE IF NOT EXISTS items (
    id              INTEGER PRIMARY KEY,
    source_id       TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    ord             INTEGER NOT NULL,
    kind            TEXT NOT NULL,     -- task | decision | custom:<name>
    text            TEXT NOT NULL,
    owner           TEXT,
    owner_person_id TEXT,
    status          TEXT,              -- open | done (tasks)
    evidence_ms     INTEGER,
    evidence_quote  TEXT,
    quote_verified  INTEGER NOT NULL DEFAULT 0,
    evidence_origin TEXT,              -- comment (<!-- t= -->) | match (code found the turn) | hook
    added_by        TEXT,              -- summary | hook name | cli
    due_date        TEXT,              -- YYYY-MM-DD, from the task's words and the meeting's day (due.rs)
    due_text        TEXT               -- those words: 'bis Freitag', 'tomorrow'
);
CREATE INDEX IF NOT EXISTS items_kind ON items(kind, status);

-- The coach's marks (`coach.jsonl` next to the meeting's audio, coach.rs):
-- a moment someone showed a conversation pattern, with a quote checked
-- against the transcript. person_id is the speaker's now (renames follow).
CREATE TABLE IF NOT EXISTS coach_marks (
    id          INTEGER PRIMARY KEY,
    source_id   TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    ord         INTEGER NOT NULL,
    code        TEXT NOT NULL,         -- takes_task | delegates | steers | … (coach::CODES)
    at_ms       INTEGER NOT NULL,      -- from the meeting's start
    speaker     TEXT,
    speaker_id  TEXT,
    person_id   TEXT,                  -- 'me', a name slug, NULL for 'Speaker 2'
    quote       TEXT NOT NULL,
    model       TEXT,
    created_at  TEXT,
    feedback    TEXT                   -- fits | wrong (hidden) | NULL
);
CREATE INDEX IF NOT EXISTS coach_marks_person ON coach_marks(person_id, code);
CREATE INDEX IF NOT EXISTS coach_marks_source ON coach_marks(source_id, at_ms);

-- Meetings the coach has read (a `coach.jsonl`, maybe empty).
CREATE TABLE IF NOT EXISTS coach_runs (
    source_id   TEXT PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE,
    marks       INTEGER NOT NULL,
    model       TEXT
);

-- Views for reading with SQL (CLI.md, "SQL"). Within a schema version
-- (`meta.schema`) tables and views keep their columns; a new version may
-- add some. `cite` is what `sokki get` takes.
CREATE VIEW IF NOT EXISTS meetings AS
SELECT src.ref AS id, 'm:' || src.ref AS cite, src.title, src.started_at, src.started_ms, src.duration_s,
       src.app, src.path AS note_path, src.has_audio, src.online,
       e.title AS calendar_title, e.series_id, e.agenda
  FROM sources src LEFT JOIN events e ON e.source_id = src.id
 WHERE src.kind = 'meeting';

CREATE VIEW IF NOT EXISTS turns AS
SELECT s.id AS segment_id, src.ref AS meeting_id,
       'm:' || src.ref || '@' || (CASE WHEN (s.start_ms + 500) / 1000 >= 3600
            THEN printf('%d:%02d:%02d', (s.start_ms + 500) / 3600000, ((s.start_ms + 500) / 60000) % 60, ((s.start_ms + 500) / 1000) % 60)
            ELSE printf('%02d:%02d', (s.start_ms + 500) / 60000, ((s.start_ms + 500) / 1000) % 60) END) AS cite,
       s.start_ms, s.end_ms, src.started_ms + s.start_ms AS at_ms,
       s.speaker, s.speaker_id, s.person_id, s.name_confirmed, s.channel, s.text,
       src.title AS meeting_title, src.started_at AS meeting_started_at, src.app
  FROM segments s JOIN sources src ON src.id = s.source_id
 WHERE src.kind = 'meeting' AND s.section = 'transcript';

CREATE VIEW IF NOT EXISTS tasks AS
SELECT i.id AS item_id, src.ref AS meeting_id, src.title AS meeting_title,
       src.started_at AS meeting_started_at, i.text, i.owner, i.owner_person_id, i.status,
       i.evidence_ms, i.evidence_quote, i.quote_verified, i.evidence_origin,
       i.due_date, i.due_text
  FROM items i JOIN sources src ON src.id = i.source_id WHERE i.kind = 'task';

CREATE VIEW IF NOT EXISTS decisions AS
SELECT i.id AS item_id, src.ref AS meeting_id, src.title AS meeting_title,
       src.started_at AS meeting_started_at, i.text,
       i.evidence_ms, i.evidence_quote, i.quote_verified, i.evidence_origin
  FROM items i JOIN sources src ON src.id = i.source_id WHERE i.kind = 'decision';

CREATE VIEW IF NOT EXISTS hook_items AS
SELECT i.id AS item_id, src.ref AS meeting_id, i.kind, i.text, i.owner,
       i.evidence_ms, i.evidence_quote, i.quote_verified, i.added_by
  FROM items i JOIN sources src ON src.id = i.source_id WHERE i.kind LIKE 'custom:%';

CREATE VIEW IF NOT EXISTS own_notes AS
SELECT s.id AS segment_id, src.ref AS meeting_id, s.ord AS line, s.start_ms,
       s.person_id IS 'me' AS typed, s.text
  FROM segments s JOIN sources src ON src.id = s.source_id WHERE src.kind = 'notes';

-- Who spoke in which meeting, keyed by meeting_id like the other views
-- (source_people is keyed by sources.id, 'm:<id>').
CREATE VIEW IF NOT EXISTS meeting_people AS
SELECT src.ref AS meeting_id, src.title AS meeting_title, src.started_at AS meeting_started_at,
       sp.speaker, sp.speaker_id, sp.person_id, sp.person_id IS 'me' AS is_me,
       sp.channel, sp.name_confirmed, sp.named_by, sp.talk_ms
  FROM source_people sp JOIN sources src ON src.id = sp.source_id
 WHERE src.kind = 'meeting';

-- Who was invited to which meeting, and whether they spoke. person_id is
-- the person whose address it is, else the name's.
CREATE VIEW IF NOT EXISTS meeting_invitees AS
SELECT src.ref AS meeting_id, src.title AS meeting_title, src.started_at AS meeting_started_at,
       i.name, i.email,
       CASE WHEN i.is_me THEN 'me'
            ELSE coalesce((SELECT pe.person_id FROM person_emails pe WHERE pe.email = i.email LIMIT 1),
                          i.name_person_id) END AS person_id,
       i.is_me, i.is_organizer, i.status,
       EXISTS (SELECT 1 FROM source_people sp WHERE sp.source_id = i.source_id
                  AND sp.person_id = CASE WHEN i.is_me THEN 'me'
                      ELSE coalesce((SELECT pe.person_id FROM person_emails pe WHERE pe.email = i.email LIMIT 1),
                                    i.name_person_id) END) AS spoke
  FROM invitees i JOIN sources src ON src.id = i.source_id
 WHERE src.kind = 'meeting';

-- Effective tags per meeting (union of all participants' tags).
CREATE VIEW IF NOT EXISTS meeting_tags AS
SELECT DISTINCT src.ref AS meeting_id, pt.tag
  FROM source_people sp
  JOIN sources src ON src.id = sp.source_id
  JOIN person_tags pt ON pt.person_id = sp.person_id
 WHERE src.kind = 'meeting';
"#;

/// Keeps the `-wal` and `-shm` files when the last connection closes.
/// Without them a read-only reader (`sqlite3 -readonly`, `sokki sql`) can't
/// open a WAL database at all ("unable to open database file"), and the app
/// opens the index only for a moment, so that is the usual state.
fn persist_wal(conn: &Connection) {
    let mut on: std::os::raw::c_int = 1;
    // SAFETY: a valid open handle, the "main" schema, and a pointer to an
    // int, as SQLITE_FCNTL_PERSIST_WAL expects.
    unsafe {
        rusqlite::ffi::sqlite3_file_control(
            conn.handle(),
            c"main".as_ptr(),
            rusqlite::ffi::SQLITE_FCNTL_PERSIST_WAL,
            &mut on as *mut std::os::raw::c_int as *mut std::ffi::c_void,
        );
    }
}

/// An open index.
pub struct Index {
    pub conn: Connection,
    pub path: PathBuf,
}

impl Index {
    /// Opens (or creates) the index. An index from another schema is
    /// emptied, so the next sync builds it again.
    pub fn open(path: &Path) -> Result<Index> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let conn = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(10))?;
        // secure_delete: deleted rows are overwritten, not just unlinked.
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA secure_delete = ON;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;",
        )?;
        persist_wal(&conn);
        let index = Index {
            conn,
            path: path.to_path_buf(),
        };
        index.ensure_schema()?;
        Ok(index)
    }

    /// The index in memory, for tests.
    pub fn in_memory() -> Result<Index> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA secure_delete = ON; PRAGMA foreign_keys = ON;")?;
        let index = Index {
            conn,
            path: PathBuf::from(":memory:"),
        };
        index.ensure_schema()?;
        Ok(index)
    }

    fn ensure_schema(&self) -> Result<()> {
        let has_meta: bool = self
            .conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='meta'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)?;
        let version: Option<i64> = if has_meta {
            self.conn
                .query_row("SELECT value FROM meta WHERE key='schema'", [], |r| {
                    r.get::<_, String>(0)
                })
                .optional()?
                .and_then(|v| v.parse().ok())
        } else {
            None
        };
        if has_meta && version != Some(SCHEMA) {
            log::info!("index.sqlite has schema {version:?}, not {SCHEMA}: building it again");
            self.drop_all()?;
        }
        self.conn.execute_batch(TABLES)?;
        self.conn.execute_batch(
            "INSERT INTO segments_fts(segments_fts, rank) VALUES('secure-delete', 1);",
        )?;
        self.conn.execute_batch(
            "INSERT INTO segments_tri(segments_tri, rank) VALUES('secure-delete', 1);",
        )?;
        self.conn.execute(
            "INSERT OR REPLACE INTO meta(key, value) VALUES ('schema', ?1)",
            params![SCHEMA.to_string()],
        )?;
        Ok(())
    }

    fn drop_all(&self) -> Result<()> {
        self.conn.execute_batch(
            "DROP VIEW IF EXISTS meetings;
             DROP VIEW IF EXISTS turns;
             DROP VIEW IF EXISTS tasks;
             DROP VIEW IF EXISTS decisions;
             DROP VIEW IF EXISTS hook_items;
             DROP VIEW IF EXISTS own_notes;
             DROP VIEW IF EXISTS meeting_people;
             DROP VIEW IF EXISTS meeting_invitees;
             DROP TABLE IF EXISTS invitees;
             DROP TABLE IF EXISTS events;
             DROP TABLE IF EXISTS person_emails;
             DROP TRIGGER IF EXISTS segments_ai;
             DROP TRIGGER IF EXISTS segments_ad;
             DROP TABLE IF EXISTS segments_fts;
             DROP TABLE IF EXISTS segments_tri;
             DROP TABLE IF EXISTS coach_marks;
             DROP TABLE IF EXISTS coach_runs;
             DROP TABLE IF EXISTS items;
             DROP TABLE IF EXISTS dictations;
             DROP TABLE IF EXISTS people;
             DROP TABLE IF EXISTS source_people;
             DROP TABLE IF EXISTS vectors;
             DROP TABLE IF EXISTS window_sources;
             DROP TABLE IF EXISTS windows;
             DROP TABLE IF EXISTS segments;
             DROP TABLE IF EXISTS sources;
             DROP TABLE IF EXISTS meta;",
        )?;
        Ok(())
    }

    /// Empties every table (for `sokki index rebuild`).
    pub fn clear(&self) -> Result<()> {
        self.drop_all()?;
        self.ensure_schema()?;
        self.vacuum();
        Ok(())
    }

    /// Writes deleted pages out of the write-ahead log and the file.
    pub fn vacuum(&self) {
        if self.path.as_os_str() != ":memory:" {
            let _ = self.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }

    pub fn meta(&self, key: &str) -> Option<String> {
        self.conn
            .query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| {
                r.get::<_, Option<String>>(0)
            })
            .optional()
            .ok()
            .flatten()
            .flatten()
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO meta(key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    /// Deletes a source and every row made from it (one transaction).
    pub fn delete_source(&self, id: &str) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM segments WHERE source_id=?1", params![id])?;
        tx.execute("DELETE FROM items WHERE source_id=?1", params![id])?;
        tx.execute("DELETE FROM coach_marks WHERE source_id=?1", params![id])?;
        tx.execute("DELETE FROM coach_runs WHERE source_id=?1", params![id])?;
        tx.execute("DELETE FROM source_people WHERE source_id=?1", params![id])?;
        tx.execute("DELETE FROM dictations WHERE source_id=?1", params![id])?;
        tx.execute("DELETE FROM windows WHERE source_id=?1", params![id])?;
        tx.execute("DELETE FROM window_sources WHERE source_id=?1", params![id])?;
        // A vector is made from the text: it goes with its last window.
        tx.execute(
            "DELETE FROM vectors WHERE hash NOT IN (SELECT hash FROM windows)",
            [],
        )?;
        tx.execute("DELETE FROM sources WHERE id=?1", params![id])?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deleted_source_leaves_nothing_searchable() {
        let ix = Index::in_memory().unwrap();
        ix.conn
            .execute(
                "INSERT INTO sources(id, kind, ref, fingerprint, indexed_ms) VALUES ('m:a','meeting','a','x',0)",
                [],
            )
            .unwrap();
        ix.conn
            .execute(
                "INSERT INTO segments(source_id, ord, section, text) VALUES ('m:a', 0, 'transcript', 'Der Rahmenvertrag läuft')",
                [],
            )
            .unwrap();
        let hits = |table: &str, q: &str| -> i64 {
            ix.conn
                .query_row(
                    &format!("SELECT count(*) FROM {table} WHERE {table} MATCH ?1"),
                    params![q],
                    |r| r.get(0),
                )
                .unwrap()
        };
        assert_eq!(hits("segments_fts", "rahmenvertrag"), 1);
        assert_eq!(
            hits("segments_fts", "vertrag"),
            0,
            "words don't match inside compounds"
        );
        assert_eq!(hits("segments_tri", "vertrag"), 1, "trigrams do");
        assert_eq!(hits("segments_fts", "lauft"), 1, "accents folded");
        ix.delete_source("m:a").unwrap();
        assert_eq!(hits("segments_fts", "rahmenvertrag"), 0);
        assert_eq!(hits("segments_tri", "vertrag"), 0);
        let rows: i64 = ix
            .conn
            .query_row("SELECT count(*) FROM segments", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 0);
    }

    #[test]
    fn another_schema_is_rebuilt() {
        let dir = std::env::temp_dir().join(format!("sokki-index-schema-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("index.sqlite");
        {
            let ix = Index::open(&path).unwrap();
            ix.set_meta("schema", "0").unwrap();
            ix.conn
                .execute(
                    "INSERT INTO sources(id, kind, ref, fingerprint, indexed_ms) VALUES ('m:a','meeting','a','x',0)",
                    [],
                )
                .unwrap();
        }
        let ix = Index::open(&path).unwrap();
        let n: i64 = ix
            .conn
            .query_row("SELECT count(*) FROM sources", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
        assert_eq!(
            ix.meta("schema").as_deref(),
            Some(SCHEMA.to_string().as_str())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
