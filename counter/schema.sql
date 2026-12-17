-- One row per counted install (either choice on): a random id, never a name.
CREATE TABLE IF NOT EXISTS installs (
  id TEXT PRIMARY KEY,
  clips INTEGER NOT NULL,
  seconds TEXT NOT NULL,   -- JSON: {"de": 3600.5, "en": 120}
  updated INTEGER NOT NULL, -- unix seconds
  donate INTEGER NOT NULL DEFAULT 0 -- 1: supports Sokki & Open Source
);

-- The total, computed at most every 10 minutes (so /total reads one row).
CREATE TABLE IF NOT EXISTS cache (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated INTEGER NOT NULL
);

-- "Help improve Sokki": one report per install and day (UTC).
CREATE TABLE IF NOT EXISTS usage (
  id TEXT NOT NULL,
  day TEXT NOT NULL,       -- "2026-11-18"
  report TEXT NOT NULL,    -- JSON, see the app's voice_data.rs usage_report
  received INTEGER NOT NULL,
  PRIMARY KEY (id, day)
);

-- "I'm interested" answers to a buyer message.
CREATE TABLE IF NOT EXISTS interest (
  id TEXT NOT NULL,
  notice INTEGER NOT NULL, -- the message's notice_id
  language TEXT NOT NULL,
  hours INTEGER NOT NULL,
  received INTEGER NOT NULL,
  PRIMARY KEY (id, notice)
);

-- "Share all my recordings": one row per uploaded recording; the audio
-- itself is in Workers KV under <id>/<clip>.flac.
CREATE TABLE IF NOT EXISTS donations (
  id TEXT NOT NULL,
  clip TEXT NOT NULL,      -- "dictation-20261118-174633123-ab12"
  language TEXT NOT NULL,
  source TEXT NOT NULL,    -- "dictation" or "meeting"
  seconds REAL NOT NULL,
  bytes INTEGER NOT NULL,  -- FLAC size
  text TEXT NOT NULL,      -- the transcript, unchanged
  received INTEGER NOT NULL,
  PRIMARY KEY (id, clip)
);

-- The donations whose audio is Ogg Opus (<id>/<clip>.opus): "Also the
-- sound of my dictations" (since 5 Dec 2026). Every other donation with
-- audio is FLAC (<id>/<clip>.flac).
CREATE TABLE IF NOT EXISTS opus_clips (
  id TEXT NOT NULL,
  clip TEXT NOT NULL,
  PRIMARY KEY (id, clip)
);

-- "Tell me about paid recording tasks": who ticked it, and the languages
-- of their own recordings (a task could be offered in those).
CREATE TABLE IF NOT EXISTS tasks (
  id TEXT PRIMARY KEY,
  languages TEXT NOT NULL, -- JSON: ["de", "en"]
  updated INTEGER NOT NULL
);

-- Views of sokki.org pages per day, page and link tag (?s=note, ?s=mac-card;
-- "" without one). Nothing about the visitor.
CREATE TABLE IF NOT EXISTS visits (
  day TEXT NOT NULL,       -- "2026-11-19"
  page TEXT NOT NULL,      -- "/get/"
  source TEXT NOT NULL,    -- "note", or ""
  views INTEGER NOT NULL,
  PRIMARY KEY (day, page, source)
);

-- "Delete what was shared" for PostHog: ids whose events there still have
-- to be deleted (needs the secret POSTHOG_PERSONAL_KEY; retried hourly).
CREATE TABLE IF NOT EXISTS posthog_forget (
  id TEXT PRIMARY KEY,
  received INTEGER NOT NULL
);

-- "Delete what was shared": audio files in Workers KV still to delete,
-- within the day's budget of KV deletes (kv_ops); the hourly run goes on
-- until none is left. The rest of the install's rows are deleted at once.
CREATE TABLE IF NOT EXISTS forget_audio (
  key TEXT NOT NULL,       -- "<id>/<clip>.flac"
  id TEXT NOT NULL,
  bytes INTEGER NOT NULL,  -- still counted in the store until deleted
  received INTEGER NOT NULL,
  store TEXT NOT NULL DEFAULT 'kv', -- "kv" (Workers KV) or "r2"
  PRIMARY KEY (key, store)
);
CREATE INDEX IF NOT EXISTS forget_audio_id ON forget_audio (id);

-- Ids whose KV prefix gets one last listing once their queue is empty, for
-- files D1 never knew (an upload cut off halfway); `touched`: last delete.
CREATE TABLE IF NOT EXISTS forget_sweep (
  id TEXT PRIMARY KEY,
  received INTEGER NOT NULL,
  touched INTEGER NOT NULL
);

-- Storage operations per UTC day and kind: Workers KV's "write", "delete",
-- "list" (free plan: 1,000 a day each, budgets KV_*_BUDGET) and R2's
-- "r2_write" (R2_WRITE_BUDGET).
CREATE TABLE IF NOT EXISTS kv_ops (
  day TEXT NOT NULL,       -- "2026-11-25"
  kind TEXT NOT NULL,
  n INTEGER NOT NULL,
  PRIMARY KEY (day, kind)
);

-- "Share my typos": a slip as typed, the word meant, the words around it (dictionary words
-- only; never a sentence), what decided it (the word judge, a fix kept, a fix undone, a fix
-- known but not made), the language and keyboard layout. One row per pair and day.
CREATE TABLE IF NOT EXISTS typos (
  id TEXT NOT NULL,
  day TEXT NOT NULL,
  typed TEXT NOT NULL,
  meant TEXT NOT NULL,
  kind TEXT NOT NULL,      -- swap, missing, extra, wrong, space, case, umlaut, several, same
  source TEXT NOT NULL,    -- judge, fixed, undone, missed
  lang TEXT NOT NULL,
  layout TEXT NOT NULL,    -- qwertz, qwerty, … ("" unknown)
  before TEXT NOT NULL,    -- "" when not a plain dictionary word
  after TEXT NOT NULL,
  n INTEGER NOT NULL,
  received INTEGER NOT NULL,
  PRIMARY KEY (id, day, typed, meant, source, before, after)
);

-- "Feedback" in the app: a problem or wish with the lines the person saw and
-- left in (JSON, see the app's feedback.rs). Under a fresh random id each
-- time, so nothing links it to an install. Deleted after 90 days.
CREATE TABLE IF NOT EXISTS feedback (
  ref TEXT PRIMARY KEY,    -- "F-7K2QX", shown to the person
  kind TEXT NOT NULL,      -- bug, wish
  report TEXT NOT NULL,
  received INTEGER NOT NULL
);
