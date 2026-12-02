# Vocabulary chat and automatic transcript repair (1 Dec 2026)

**Date:** 1 Dec 2026.

**Task (Robin, 1 Dec 2026):** Known names and terms in Vocabulary still appear misspelled across meeting transcripts and summaries (many phonetic variants per term). Investigate why today's machinery lets them through, outline 3–5 solution approaches covering both a Vocabulary chat (human-guided cleanup + permanent rules) and a fully automatic background flow (LLM scanning transcripts, summaries and known words), test them on Robin's local meetings (read-only copies, numbers only), recommend one approach, and design four UI versions per key screen.

All examples below use made-up names ("Kolibri" / "Colibrie", "Zentavo" / "Centavo"). Raw evaluation artifacts and private context checks live outside the repo in the vault (`reports/Sokki eval data/vocabulary-fixes/`).

## Short version

- **Why known words still come out wrong:** Parakeet takes no vocabulary prompt (`KNOWN_ISSUES.md` A6); today's post-ASR fuzzy swap (`apply_custom_words`) catches only **28.6 %** of misheard variants (30.0 % of occurrences) while corrupting **595 real-word occurrences** (10.3 % precision); `vocabulary_heard_as` only receives pairs from the 2-voice TTS hear test on auto-learned words (never manually added glossary terms); older notes are never updated when a word is added; and the summary LLM still copies distant mishearings into summaries (**13** verified summary/title occurrences).
- **Recommended approach (Hybrid — Approach 4):**
  1. **Automatic per new meeting (Approach 3b — Full-Text LLM pass)** after the summary, at low priority like Coach: **94.8 %** GT variant recall (**98.4 %** of occurrences) plus **75** additional distant mishearings found across the 10 richest meetings (93.5 % overall precision, median **26.6 s/meeting**, ~150 MB RAM via CLI).
  2. **Automatic archive backfill (Approach 3a — Two-Stage Phonetic Pre-Filter + LLM Verifier)** across existing meetings: **98.1 %** variant / **99.6 %** occurrence precision with Claude Sonnet (1 false positive across 50 meetings, `context_only`), **0 false positives (100.0 % precision)** in the Auto-Safe tier (`always_wrong` + `high` confidence + not in DE/EN lexicon + length-ratio guard), **183 s** for all 50 meetings.
  3. **Vocabulary Chat (Approach 2)** for instant human instructions ("always X, never Xa or Xb"): **100.0 % precision (0 false positives)** on Claude Sonnet across 6 target entities, finding **34** true variants (121 occurrences), median **29.5 s** per command, with preview, two-tier rule safety, and Undo.
  4. **Prevention:** Save verified `always_wrong` forms as exact `vocabulary_heard_as` pairs; guard `apply_custom_words` with the DE/EN lexicon and exclude inflected/ordinary words (eliminating ~90 % of current false-positive swaps); pass known `heard_as` aliases into the summary prompt.
- **Model choice:** Use the user's configured CLI/cloud model (`meeting_core::cli_llm` — Claude Sonnet wins clearly over Codex: 0–1 FPs vs 3–16 FPs). **On-device Gemma 4 E4B is ruled out** on both constraints: 4.4–5.6 GB resident memory (exceeding the 4 GB per-job cap) and 26 % real-word harm rate measured on Robin's data (`llm-word-judge-2026-11.md`).

## 1. Why known words still come out wrong today

Audited against the current codebase (`src-tauri/src/audio_toolkit/text.rs`, `src-tauri/src/managers/transcription.rs`, `src-tauri/src/learn_words.rs`, `src-tauri/src/meeting/process.rs`, `src-tauri/src/meeting/fix_word.rs`, `src-tauri/src/word_judge.rs`, `crates/meeting-core/src/summary.rs`) and Robin's 50 real meetings (**109,233** transcript words, **6,511** summary words, **40** unique vocabulary terms across glossary, custom words and learned words, **2** existing `heard_as` pairs):

1. **No decode-time biasing on Parakeet.** `parakeet-ultra-Q8_0.gguf` does not advertise `Feature::Vocabulary` (`transcription.rs:1630`, `KNOWN_ISSUES.md` A6). Every out-of-vocabulary name is output as raw phonetic guesses; a single 7-letter company name appeared in **18+ distinct misheard spellings** across the 50 meetings (and 30+ when including distant multi-word/homophone distortions).
2. **English ASCII Soundex + 0.18 Levenshtein misses most real mishearings.** `apply_custom_words` (`text.rs:79–134`):
   - Soundex keeps the first letter verbatim, so `K↔C`, `S↔X`, `T↔F`, `B↔D`, `S↔Z` never get the `0.3×` phonetic boost and fail the 0.18 threshold (`0.25–0.43 > 0.18`).
   - `swap_words` (`text.rs:237`) excludes all vocabulary and learned terms under 6 letters (missing 3–5 letter names and acronyms).
   - `is_supported_fuzzy_key` (`text.rs:58`) skips any word containing non-ASCII characters (umlauts `ä/ö/ü/ß`).
3. **Collateral damage from `apply_custom_words` on non-name vocabulary entries.** `word_judge.rs` and `learn_words.rs` add ordinary/inflected words and anglicisms to `meetings.glossary` and `vocabulary_learned`. `swap_words` feeds every 6+ letter entry into `apply_custom_words`, where Soundex's `0.3×` boost collapses normalized Levenshtein up to `0.59` below `0.18`. On the 50-meeting corpus, today's exact `apply_custom_words` rule would corrupt **595 real-word occurrences** across **244 distinct tokens** (10.3 % precision), and real corrupted words already appear in shipped notes and summaries (e.g. a common verb/noun overwritten by an inflected glossary entry, and an English adjective overwritten by a 6-letter brand name sharing a Soundex code).
4. **Thin `vocabulary_heard_as` coverage.** The TTS hear test (`learn_words.rs`) runs only on auto-learned journal words, never on words the user adds manually to Vocabulary, and uses only two synthetic macOS voices (`Anna`, `Samantha`), missing real speakers' accents and call-audio artifacts. Robin's settings held only **2** `heard_as` entries against **40** vocabulary words.
5. **No retroactive cleanup and leaky summaries.** Adding a word to Vocabulary never updates older transcripts or summaries (only manual in-meeting `fix_word` does, one spelling at a time). Although `meetings.glossary` is listed in the summary prompt (`summary.rs:708`), distant mishearings still propagated into **13** verified summary/title locations across the 50 meetings.

## 2. Corpus and ground truth (counts only)

Read-only copy of 50 real meetings (`~/Library/Application Support/org.sokki.app/meetings/`, excluding sample/note-only entries):

| Metric | Count |
|---|---|
| Meetings analyzed | 50 |
| Transcript words | 109,233 |
| Summary + title words | 6,511 |
| Unique lowercase tokens | 9,484 |
| Vocabulary terms (glossary 33, custom 1, learned 6; unique) | 40 |
| Existing `heard_as` pairs | 2 |
| Initial hand-verified ground truth (16 affected entities) | **63** distinct variants, **227** occurrences (**13** in summaries/titles) |
| … Tier A (unambiguous non-dictionary distortions) | **51** variants, **113** occurrences (9 in summaries) |
| … Tier B (real DE/EN words or common names misheard in context) | **12** variants, **114** occurrences (4 in summaries) |
| Updated GT after hand-checking extra LLM discoveries (Part 2) | **73** distinct variants, **237** occurrences |
| Top 10 richest meetings subset (used for Approach 3b) | **78,575** words, **58** GT variants, **193** GT occurrences |

## 3. Solution approaches evaluated

- **Approach 0 — Today's Sokki baseline:** `apply_heard_as` (2 pairs) + `apply_custom_words` (`swap_words` ≥ 6 letters, ASCII Soundex `0.3×`, Levenshtein `< 0.18`).
- **Approach 1 — Heuristic-only (No LLM):** Kölner Phonetik + Levenshtein (`≤ 0.25`, or `≤ 0.45` with Kölner match) + 348k DE/EN lexicon guard (`crates/sokki-typos/data/`). Fast local baseline and candidate generator.
- **Approach 2 — Vocabulary Chat (Human-guided):** User writes a plain-language rule ("It's always Kolibri, never Colibrie or Kolibry"). Local phonetic + consonant-skeleton + bigram recall scans all meetings in `< 0.5 s` and extracts up to 3 real context snippets per candidate; one structured LLM call (`meeting_core::cli_llm` flags, no tools, no temperature override) classifies each candidate into `always_wrong` (safe global `heard_as` + replace everywhere), `context_only` (replace matching old places, no blind global rule), or `not_a_match`. Preview → 1-click apply via `meeting_core::fix_word` → Undo.
- **Approach 3a — Automatic Background Audit (Two-Stage):** No user prompt. Local phonetic/edit pre-filter scans all 40 vocabulary terms across all 50 meetings (up to 12 candidates/term → 266 pairs in 30.8 s in Python; `< 1 s` in Rust), batched into 6 structured LLM verification calls.
- **Approach 3b — Automatic Full-Text LLM Scan:** Feeds each meeting's full title, summary and transcript (chunked at 24k chars) plus the 40-word vocabulary list directly to the LLM without any phonetic pre-filter, catching distant homophones and severe ASR distortions. Tested on the 10 richest meetings.
- **Approach 4 — Hybrid (Recommended):** Combines Approach 3b per new meeting (background, after summary) + Approach 3a for fast archive backfill + Approach 2 (Vocabulary Chat) for direct user commands, with **two-tier gating**:
  - **Auto-Safe tier** (`always_wrong` + `high` confidence + not in DE/EN lexicon + token length ratio `0.65–1.5×` to avoid truncating compounds): applied automatically with Undo log and saved as `heard_as`.
  - **1-Tap Review tier** (`context_only`, dictionary word, or compound): never applied silently or turned into a global rule; proposed as a 1-click card with quote snippet.

## 4. Benchmark results on real meetings

All CLI runs used `taskpolicy -b` and `meeting_core::cli_llm`'s headless flags (`--tools "" --strict-mcp-config --setting-sources "" --no-session-persistence --disable-slash-commands --json-schema`), with **no temperature set** and local RAM under **200 MB** (well below the 4 GB cap). Every candidate flagged outside the initial GT was manually verified against its transcript/summary context.

### Full 50-meeting corpus (40 vocabulary words)

| Approach / Model | True variants found | True occurrences | False positives (vars / occ) | Precision (vars / occ) | Time (50 mtgs) | Est. API cost* | Local RAM |
|---|---:|---:|---:|---:|---:|---:|---:|
| **0. Today's Sokki** (Soundex + 0.18 Lev) | 18 / 63 (28.6 %) | 68 / 227 (30.0 %) | **244 / 595** | 6.9 % / 10.3 % | 15.6 s (Py) | $0 | <20 MB |
| **1. Heuristic-only** (Kölner + 348k lexicon) | 22 / 63 (34.9 %) | 60 / 227 (26.4 %) | 19 / 57 | 53.7 % / 51.3 % | 1.6 s (Py) | $0 | <40 MB |
| **3a. Auto Two-Stage — Claude Sonnet** (ALL verdicts) | **53** (incl. 10 new TPs) | **232** | **1 / 1** (`context_only`) | **98.1 % / 99.6 %** | 183 s (6 calls) | $0.31 | ~150 MB |
| **4. Hybrid Auto-Safe tier — Claude Sonnet** | 15 (Tier A high-conf) | 49 | **0 / 0** | **100.0 % / 100.0 %** | *(subset of 3a)* | *(incl.)* | ~150 MB |
| **3a. Auto Two-Stage — Codex** (ALL verdicts) | 49 | 194 | 16 / 20 | 75.4 % / 90.7 % | 239 s (6 calls) | $0 (sub) | ~150 MB |
| **4. Hybrid Auto-Safe tier — Codex** | 23 | 58 | 1 / 1 | 95.8 % / 98.3 % | *(subset of 3a)* | *(incl.)* | ~150 MB |

*\*API cost is Claude Code's reported `total_cost_usd`; on a Claude Pro/Max or ChatGPT subscription there is no extra API charge.*

### Vocabulary Chat (Approach 2 — 6 targeted user commands across 50 meetings)

Six real targets covering 39 initial GT variants (162 occurrences):

| Model | True variants found | True occurrences | False positives (vars / occ) | Precision (vars / occ) | Real words wrongly made global rules | Median time / turn | Total cost* |
|---|---:|---:|---:|---:|---:|---:|---:|
| **Claude Sonnet (`claude -p`)** | **34** (29 GT + 5 new TPs) | **121** | **0 / 0** | **100.0 % / 100.0 %** | **0** | 29.5 s | $0.28 (6 turns) |
| **Codex (`codex exec`)** | 28 (25 GT + 3 new TPs) | 101 | 3 / 4 | 90.3 % / 96.2 % | **0** | **18.5 s** | $0 (sub) |

### Full-Text LLM Scan (Approach 3b — 10 richest meetings, 78,575 words, Claude Sonnet)

| Metric | Result |
|---|---|
| GT variants found (on 10 meetings) | **55 / 58 (94.8 %)** |
| GT occurrences found (on 10 meetings) | **190 / 193 (98.4 %)** |
| Additional real mishearings found beyond GT (distant homophones, multi-word distortions) | **+70** standalone + **+5** German compounds (**+75** real errors!) |
| False positives (all verdicts) | **8** (`context_only`) + **1** borderline (`always_wrong`) |
| Combined precision (all findings) | **130 / 139 (93.5 %)** |
| Auto-Safe false positives (`always_wrong`, non-dictionary, with length-ratio guard) | **1** borderline single-occurrence token (0 of 4 compound truncations once length-ratio guard `0.65–1.5×` is applied) |
| Wall-clock time | Median **26.6 s / meeting** (range 11.3–100.4 s; 335 s for 10 meetings) |
| API cost equivalent | $1.20 for 10 meetings (~$0.12 / meeting; $0 extra on subscription) |

### Why on-device Gemma 4 E4B was not selected

- **Memory cap:** Gemma 4 E4B Q4_K_M uses **4.4 GB** resident without the draft model (`llm-word-judge-2026-11.md`) and **5.6 GB** with it (`ARCHITECTURE.md`), exceeding the **4 GB per-job memory cap**. (During this eval, a live meeting was recording and 5 heavy jobs were queued on `build-slot`, so no local model run was started.)
- **Accuracy:** In `llm-word-judge-2026-11.md` (1 Dec 2026), Gemma 4 E4B harmed **26 % of real words** (15/58 vs 0.5 % for Sonnet/Opus) and added **8 % of typos** to Vocabulary. In `KNOWN_ISSUES.md` F2, dictionary-only correction with Gemma 4 E4B took **91 s and 10 GB** on 2 calls (14/34 fixed).
- **Fallback for local-only users:** Consistent with `src-tauri/src/word_judge.rs` (`JUDGE_ON_DEVICE = false`), LLM-backed automatic cleanup and chat require a configured CLI or cloud model (`claude_cli`, `codex_cli`, or cloud API). Users on local-only Gemma still get exact `heard_as` rules, manual in-meeting `fix_word`, and can run Heuristic-only (Approach 1) in preview-only mode without silent auto-edits.

## 5. Key findings that shaped the recommendation

1. **Pre-filter bottleneck in 3a is easy to fix.** In 3a, capping candidates at 12 per vocabulary word dropped 6+ valid variants on the highest-error entity, and requiring Levenshtein `≤ 1` on 3-letter words missed a 4-letter `C↔K` spelling variant (34 occurrences). Raising the cap to 30 for proper nouns and matching Kölner codes on 3-letter names closes most of the recall gap between 3a and 3b for archive backfills.
2. **Full-text scanning (3b) unlocks errors no phonetic matcher can see.** Across 10 meetings, 3b discovered **75 additional genuine mishearings** where ASR turned a proper noun into an unrelated ordinary word or split phrase (homophones, 2-word misparses, compound words). Running 3b once after each new meeting (~26 s, async, low priority) gives near-complete recall; running 3a once for a 50-meeting backfill finishes in ~2–3 minutes instead of ~15–20 minutes.
3. **Two-tier gating is essential.** Real words misheard in context (`Tier B`, **114 of 227** GT occurrences — half of all errors!) must NEVER become blind global `heard_as` rules. Separating `always_wrong` (non-dictionary + high confidence + length-ratio `0.65–1.5×`) from `context_only` (dictionary word or compound → 1-tap review, per-meeting replacement only) achieved **0 false positives** in Auto-Safe on Sonnet while still surfacing all ambiguous fixes safely.
4. **German compound guard.** In 3b, 4 of the `always_wrong` items were German compounds containing a misheard name prefix. Whole-word replacement of a 15-letter compound with a 6-letter name would delete the compound's tail. A simple length-ratio guard (`0.65 ≤ len(wrong)/len(target) ≤ 1.5`) routes compounds to the review tier or prefix-aware replacement.
5. **Fixing `apply_custom_words` prevents future regressions.** Removing dictionary/inflected words from `swap_words` and gating fuzzy replacement on `!in_lexicon(token)` drops false positives by >10× immediately, even before any LLM runs.

## 6. How comparable apps handle this (web research, 1 Dec 2026)

- **Fireflies & Otter:** Static custom vocabulary lists (settings → add company/product names) for future calls; no conversational or automatic retrospective archive repair across past meetings.
- **Granola:** Supports plain-English edits on a *single* note ("fix the spelling of Niall") and learns spelling fixes after dictation (capped at 300 terms), but does not sweep an archive of past transcripts or synthesize permanent ASR replacement rules.
- **Wispr Flow & Superwhisper:** Dictionary + static text-replacement rules (Superwhisper) or field-edit learning (Wispr Flow); focused on live dictation rather than retrospective multi-meeting transcript & summary cleanup.
- **Takeaway:** Combining automatic post-meeting discovery, archive-wide retrospective repair with Undo, safe two-tier `heard_as` rule synthesis, and a natural-language Vocabulary command bar is genuinely differentiated.

## 7. Recommendation

Ship **Approach 4 (Hybrid)** in three incremental pieces:

1. **Immediate safety fix (small, zero LLM):** Guard `apply_custom_words` with the DE/EN lexicon (don't overwrite known words), exclude non-proper-noun / inflected words from fuzzy swap, and pass known `heard_as` aliases into `summary.rs`'s glossary line.
2. **Vocabulary Chat (Approach 2):** Command input at the top of the Vocabulary page (`claude_cli` / `codex_cli` / cloud API via `meeting_core::cli_llm`) → local phonetic+bigram scan → LLM classification → two-tier preview card (`always_wrong` vs `context_only`) → apply via `meeting_core::fix_word` + `vocabulary_heard_as` + re-index `index.sqlite` + Undo `⌘Z`.
3. **Automatic Background Discovery (Approach 3b per new meeting + 3a backfill):** Runs asynchronously after each meeting (same priority queue as Coach, never during recording), auto-applies only Tier-1 Auto-Safe fixes (with Undo log on the Vocabulary page), and queues Tier-2 ambiguous/context-only matches as 1-tap confirmation cards.

## 8. Interface designs (pending Robin's pick)

Four full-window versions per key screen (12 full-app mockups total, dark theme, real `SokkiMark`, `docs/design/` contrast & `Kbd` norms, made-up examples only) in the Obsidian vault (`Sokki/Vokabular-Chat-Entwürfe.html`):

- **Screen 1 (Wörterbuch-Seite mit Chat & Auto-Funden):** **A (Empfehlung)** Befehlszeile + kompakte Funde-Karte oben; B Geteilter Bildschirm (Chat rechts); C Aufgaben-Tabs (`Aufräumen · Wörter · Tippen`); D Schmale Statusleiste + Chat-Sheet.
- **Screen 2 (Chat-Vorschau, Bestätigung & Rückgängig):** **A (Empfehlung)** Zweigeteilte Prüfkarte (Sicher + Regel vs. Echte Wörter nur im Kontext) mit 1-Klick-Übernahme und Rückgängig; B Meeting-für-Meeting Diff; C Sofort anwenden + Rückgängig-Protokoll; D Zweispaltiger Tabellen-Konfigurator.
- **Screen 3 (Automatischer Hintergrund-Flow):** **A (Empfehlung)** Zweistufige Karte im Wörterbuch („Automatisch bereinigt“ mit Rückgängig + „Bitte kurz prüfen“ mit 1-Klick); B Reiner Posteingang (nichts automatisch); C Inline-Banner im Meeting + Log; D Wöchentlicher Bericht.

## 9. Built: the guarded swap (Recommendation step 1, 1–2 Dec 2026)

**Task:** stop `apply_custom_words` from corrupting real words (section 1, point 3) without a new feature: guard it with the DE/EN lexicon, exclude ordinary or inflected entries as targets, add a token length-ratio guard, keep the name fixes. Check where it runs.

**Where it runs:** dictation and meetings alike. Both go through `post_process_transcription_text` (`managers/transcription.rs`): dictation via `transcribe_recording`, meetings via `transcribe_in_chunks` and the word-timed `Polisher` (`managers/transcription/job.rs`). One fix covers both.

**What changed (`audio_toolkit/text.rs`, `word_lists.rs`):**

- A heard word (or every word of an n-gram) that the DE/EN word lists (`crates/sokki-typos/data`, 370k entries) know is never replaced. Two exceptions: only its spelling changes (same letters), or a name of several words where one word is already right and the others sound alike by Soundex ("Cloud Code" → "Claude Code", not "Claude kann").
- No swap target: an entry all in lower case, an entry whose words are all ordinary dictionary words (spelled lower case there), and an unknown entry that is a known word plus an ending (`-s -es -n -en -e -er -in -innen -t -et`). 16 of the 31 swap words in this corpus stayed targets.
- Length ratio: a heard key must be 0.65–1.5× the target's length.
- Kölner Phonetik as a second phonetic match, for single heard words only (Soundex keeps the first letter, so K/C never matched). Across n-grams it only added wrong swaps (harness: +4 wrong, +0 right), so it is off there.
- The word lists load once in the background at start (163 ms, under 50 MB peak for the whole test process). Until then, or if they can't be read, the fuzzy swap is skipped; exact `heard_as` pairs still apply.

**Results, 50 real meetings, same ground truth (63 variants, 227 occurrences):**

| Measurement | Before | After |
|---|---:|---:|
| Research token harness (`eval_part1_local.py` + `eval_guard.py`): wrong swaps (variants / occurrences) | 244 / 595 | **8 / 8** |
| … right fixes (variants / occurrences) | 18 / 68 | 18 / **82** |
| … precision (occurrences) | 10.3 % | **91.1 %** |
| Replay of the real Rust function over all transcript, summary and title lines (`replay`, `replay_score.py`): wrong swaps (variants / occurrences) | 198 / 413 | **6 / 7** |
| … right fixes (variants / occurrences) | 17 / 64 | 16 / **75** |
| … Tier A (non-dictionary) right fixes (variants / occurrences) | 13 / 28 | **15 / 43** |
| … precision (occurrences) | 13.4 % | **91.5 %** |

- The replay runs on the stored notes, which already went through the old swap, so its "before" is lower than the token harness's.
- Fixes lost on purpose: two real-word mishearings (Tier B forms, 3 places), one compound brand form whose entry is all ordinary words (1 place), one two-word form with no word right (1 place). Tier B forms are real words and belong to the reviewed tiers of Approaches 2–4, never to a blind swap.
- The 7 remaining wrong swaps: unknown inflected or slang forms near a 6-letter name (4), a plural of a brand (1), a three-word span ending in a short name (2 places).
- Run time of the swap on all 50 meetings: well under a second either way; loading the word lists takes 163 ms once, off the main thread.

**Sources:** vault `reports/Sokki eval data/vocabulary-fixes/guard-2026-12-02/` (`eval_guard.py`, `replay_score.py`, the replay crate, results JSON; no transcript text here). Unit tests in `text.rs` use made-up words.

## Sources

1. Own measurements on read-only copy of 50 real meetings (1 Dec 2026), scripts and raw JSON in vault `reports/Sokki eval data/vocabulary-fixes/` (`eval_part1_local.py`, `eval_part2_llm.py`, `eval_part3_fulltext.py`).
2. `docs/research/fix-word-in-meeting-2026-11.md` (Parakeet 18 % → 72 % with exact `heard_as` + fuzzy swap; `meeting_core::fix_word`).
3. `docs/research/llm-word-judge-2026-11.md` (Gemma 4 E4B 26 % real-word harm, 4.4 GB vs Sonnet/Opus 0.5 %).
4. `docs/research/cli-llm-provider-2026-11.md` (`meeting_core::cli_llm` headless flags, privacy, latency).
5. `docs/research/word-learning-2026-11.md` (fuzzy swap false positives, 6-letter rule, FluidAudio / NeMo boosting).
6. Competitor references (read 1 Dec 2026): Granola natural-language note edits (https://www.useluminix.com/reports/industry-analysis/ai-meeting-notes-comparison-granola-vs-otter-vs-fireflies-vs-fathom-2026), Fireflies custom vocabulary (https://www.youtube.com/watch?v=Dh-PnFdrMPE), Superwhisper & Wispr Flow custom dictionaries (https://www.blipai.app/blog/wispr-flow-vs-superwhisper, https://lumevoice.com/blog/custom-vocabulary-dictation).
