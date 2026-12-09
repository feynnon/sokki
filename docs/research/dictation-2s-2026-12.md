# Dictation done ≤ 2 s after the stop, also on a busy Mac

2–3 Dec 2026, Robin's Mac (M1 Pro, 10 cores, 32 GB), Parakeet Ultra (Q8_0, Metal).
Numbers only; no dictation text.

**Task** (Robin, 2.12.): "Ist jetzt die Transcription schon wieder schnell auf dem Mac?"
Earlier: a two-minute dictation should be "fully done within like two seconds max", also
while the Mac is busy (builds, Gemma benchmarks). KNOWN_ISSUES D-SLOW.

## Short version

- **Two causes.**
  1. **Every dictation was transcribed twice.** Parakeet Ultra keeps its accuracy on long audio,
     so the policy (`LiveDecode::Preview`) decoded chunks while Robin spoke only for the live
     text, threw them away at the stop and ran the whole recording again: 2.3–7.8 s for 2–3
     minutes on an idle Mac, 16–33 s under load.
  2. **On a busy Mac, the decoder waits for 8 threads at every step.** Parakeet's predictor and
     joint run on the CPU as tiny graphs, one per output token, on 8 threads that meet at a
     barrier each step. When the cores are full, one descheduled thread holds up the rest: a
     step took 20–45 ms instead of 0.6 ms. That is the "13–45 ms per step" in D-SLOW.
- **What changed.**
  1. A dictation keeps the chunks decoded while it is recorded; after the stop only the last
     chunk is decoded (`policy::live_decode` → `Chunked` whenever long-form chunking is on).
  2. Dictation chunks are about 15 s (at most 20 s) instead of 30 s, so at most 24 s is left at
     the stop (`ChunkSizes::DICTATION`). Files and history entries keep whole runs / 30 s chunks.
  3. No live-text preview is decoded once the stop is pressed (`StreamRouter::mark_stopping`).
  4. The speech session uses 1 CPU thread when the model runs on the GPU
     (`worker::session_threads`); on the CPU it keeps the library default.
- **Result (made-up 2-minute dictation, stop → text ready, transcription only):**

  | Mac | Before | After |
  |---|---|---|
  | idle | 2.3–5.8 s | 0.33–0.61 s |
  | Gemma generating non-stop on the GPU | 4.5–4.7 s | 0.50–0.53 s |
  | every core busy (10 × `yes`) | 16.3–33.1 s | 0.36–0.38 s |

  Four of Robin's real dictations (99–176 s), idle: 2.8–7.8 s before, 0.36–0.87 s after.
- **Accuracy:** 15–20 s chunks cost little (0.2–1.0 points more words differing from two
  reference models than whole runs, about as much as 30–40 s chunks); 10 s chunks cost 1.2–2.1
  points, so they were not taken.
- **Tried and dropped:** raising the speech worker to the "user initiated" QoS class: no
  measurable effect (CPU load, 1 thread: 0.35 s with and 0.36 s without). Not kept.

## How it was measured

- **Speed:** `scripts/bench-dictation-speed.sh` plays a WAV as the microphone of a test app in
  test mode (`scripts/test-dictation.sh`, headless, nothing pasted) and reads "Transcription
  completed" and "Test mode, not pasted (… after the stop)" from its log. Robin's settings
  (Parakeet Ultra, live overlay, long-form chunking on), cleanup off unless stated.
  - Set `dictation-2s` (`docs/evals.md`): a made-up German text of 317 words spoken by `say`,
    121.9 s. Word error rate against its script: 0.3–0.6 % for every variant.
  - Loads (each inside the build queue, so nothing else heavy ran): `idle`; `cpu` = one `yes`
    per core; `gpu` = Sokki's Gemma 4 E4B in its own llama-server generating without pause.
  - "Before" = the shared test app "Sokki Test" built from `meetings` the same evening
    (whole second run); "after" variants = "Sokki Test Fast" with `SOKKI_TEST_CHUNK_S` /
    `SOKKI_TEST_DECODE_THREADS` to switch single changes off.
- **Accuracy of chunk lengths:** `crates/meeting-e2e/examples/reference_transcripts.rs` with
  `PIECE_S` = whole, 40, 20, 15, 10 (cut at the quietest half second in the last
  min(15, PIECE_S/2) s) on the 34 private dictations of `dictation-live-vs-final` (2,591 words),
  scored against its Whisper large-v3 and Canary 1B v2 references (lower-cased, punctuation
  and fillers removed). The cuts are by energy, not Silero pauses as in the app, so read this
  as "how long may a piece be", not as the app's exact numbers.

## Speed, run by run (stop → text ready, seconds)

Transcription only, 2-minute made-up dictation.

| Variant | idle | Gemma on GPU | all cores busy |
|---|---|---|---|
| Before (whole second run) | 2.53, 4.27, 2.80, 5.77, 2.36 | 4.48, 4.72 | 18.1, 33.1, 28.1, 16.3 |
| Chunks kept, 30 s chunks, 8 threads | 1.16, 0.82 | 1.19, 1.10 | 10.5, 9.3 |
| Chunks kept, 10 s chunks, 8 threads | 0.61, 0.33, 2.67¹ | 0.51, 0.53 | 6.2, 4.9, 4.4, 5.3 |
| Chunks kept, 15 s chunks, 8 threads | 0.34 | | 4.2, 4.4 |
| Chunks kept, 15 s chunks, 2 threads | 0.34 | | 6.1, 0.72 |
| **Shipped: 15 s chunks, 1 thread** | **0.37, 0.39²** | | **0.38, 0.36, 0.38²** |

¹ another process loaded the Mac during that run (previews took 2.5 s instead of 0.5 s).
² the final build, merged with `meetings` (3.12., 03:10).

- Under CPU load with 8 threads, each decoder step took 20–45 ms (log: `decoder: … per_iter`),
  previews of a 15 s piece 1.3–3.8 s. With 1 thread the steps stay under 1 ms.
- With 30 s chunks the piece left at the stop was 34 s (the chunker only cuts once 45 s are
  waiting); with 10–15 s chunks two short pieces were left (8–9 s each).

Real dictations (private, idle, one run each):

| Audio | Before | After (10 s chunks, 8 threads) |
|---|---|---|
| 120.6 s | 7.22 s | 0.38 s |
| 146.5 s | 3.66 s | 0.43 s |
| 99.1 s | 2.83 s | 0.36 s |
| 176.3 s | 7.82 s | 0.87 s |

With the cleanup on (`CLEANUP=1`), see "With the cleanup" below.

## Accuracy by piece length (34 real dictations, % words differing)

| Pieces of at most | vs Whisper large-v3 | vs Canary 1B v2 | vs whole run |
|---|---|---|---|
| whole recording | 10.10 | 10.61 | 0 |
| 40 s | 10.45 | 11.20 | 0.89 |
| 20 s | 10.29 | 11.52 | 3.40 |
| 15 s | 10.41 | 11.56 | 4.59 |
| 10 s | 11.26 | 12.69 | 6.18 |

- The references differ from each other by about 11 %, mostly spelling, numbers and compound
  words (`live-vs-final-2026-11.md`), so only the differences between rows count.
- The whole run is the most accurate; 15–40 s are within a point of it and of each other; 10 s
  is clearly worse. The app's dictation chunks (cut at pauses near 15 s, 4–20 s long) sit
  between the 15 s and 20 s rows.
- The second run used to buy those 0.2–1.0 points for 2–8 s (idle) to 33 s (busy). Robin's
  priority is the 2 s (2.12.2026), so it is dropped for dictation. Files and history entries
  ("Transcribe again") still run whole.

## With the cleanup

Same dictation, cleanup on (Gemma 4 E4B, `CLEANUP=1`), one run each, 3.12.:

| Mac | Before | After | of which transcription | of which the last cleanup step |
|---|---|---|---|---|
| idle | 3.61 s | 2.91 s | 0.33 s | 2.54 s (64 words) |
| every core busy | 52.93 s | 3.16 s | 0.33 s | 2.79 s (64 words) |

- After the change the transcription is no longer the wait; the cleanup's last step is. Of 317
  words, 253 were cleaned while speaking (9–11 live steps); the open last paragraph (64 words)
  is cleaned at the stop, one step of 2.5–2.8 s (153 tokens at 55–66/s).
- So with the cleanup on, a two-minute dictation is done about 3 s after the stop, not 2. To be
  under 2 s the last step would have to be cut short (the paragraph pasted raw) or start before
  the stop. That is Robin's call (board card `dictation-2s`); nothing changed here.
- Where Sokki can edit the field (instant paste, C13) the raw text is in the field 0.4 s after
  the stop and the cleaned paragraph replaces it when it is ready.

## Not changed

- The cleanup's own deadline (3 s after the transcript, `dictation_cleanup::STOP_DEADLINE`,
  0.99): untouched.
- The model unload after 5 idle minutes: the model is loaded again as the recording starts
  (0.24–0.98 s in Robin's logs, 1.–3.12.), long before a two-minute dictation stops. Only a dictation
  shorter than the load waits for it.
- build-slot (Robin's Mac-wide queue): not edited. Proposal in the handover: run queued jobs
  in macOS's utility band (`taskpolicy -c utility`) so builds and benchmarks yield to
  whatever Robin does. Not needed for dictation any more (the 1-thread decoder holds up under
  full CPU load), so it is only a nice-to-have.

## Sources

- Logs: `~/Library/Logs/org.sokki.app/` (2.12., 20:17–20:56), test apps' logs in
  `~/Library/Logs/org.sokki.test*/`.
- Runs: `$SOKKI_EVALS/runs/dictation-speed/` (20261202-*, 20261203-*; real dictations and
  chunk lengths in the `*-private` folders).
- transcribe.cpp 0.4.2, `src/arch/parakeet/decoder.cpp`: "The predictor LSTM, encoder
  projection, and joint network all run as ggml backend graphs on a single shared CPU backend
  + persistent threadpool", threads = `n_threads` of the session, default min(8, cores).

## 3 Dec: the raw text at once, and Claude for the cleanup?

**Task** (Robin, 3.12.): use Claude through the CLI for the cleanup, cleaning during the
dictation so that only the last part is left; and have the text appear as typed text as soon as
the transcript is ready, with the last paragraph's cleanup changing only the end afterwards.
What does that mean for the timing?

**The raw text at once already exists: instant paste** (`instant-paste-2026-11.md`), but only
where Sokki can read and select the field through Accessibility.
- Robin's log, 2.12. (0.2.97–0.2.99, 8 dictations with the cleanup): the draft was pasted
  3.7–10.7 s after the stop in 5 (it waited for the second run over the whole recording, gone
  in 0.2.107); 3 were "not here (no readable text field in front)" and waited for the cleanup.
- T3 Code, checked in the background (3.12., `AXFocusedUIElement` of the app in front): the
  composer shows as `AXGroup` with an empty value and a selection range that can't be set, so
  instant paste can't edit it and falls back to one paste after the cleanup.
- Sokki Test with instant paste on (`INSTANT=1 CLEANUP=1`, made-up 2-minute dictation, 0.2.107
  code, Gemma 4 E4B):

  | Mac | Raw text in the field | Cleaned end replaced | Words left at the stop |
  |---|---|---|---|
  | idle | 0.36 s | 2.35 s | 30 |
  | all cores busy | 0.38 s | 3.43 s (3 s deadline hit, raw end stayed) | 64 |
  | all cores busy | 1.57 s¹ | 3.13 s | 30 |

  ¹ a live cleanup step was still running at the stop; the draft waits for it.

**Claude through the CLI as the cleanup model** (same system prompt "v4", made-up German pieces
of 30–64 words, 3.12., Claude Code 2.1.332, flags as in `cli-llm-provider-2026-11.md`):

| | Last piece (~64 words, 145–205 tokens) | Earlier pieces |
|---|---|---|
| Claude Haiku, process started with the recording (`--input-format stream-json`) | 1.15 s (first token 0.72 s) | 1.0–1.6 s |
| Claude Sonnet, same | 1.23–1.45 s (first token 0.47–0.81 s) | 0.9–1.6 s |
| Claude Opus, same | 1.53–2.09 s | 1.0–1.9 s |
| `claude -p` per step (CLI starts each time) | Haiku 2.2 s, Sonnet 2.6–2.7 s, Opus 3.4 s | – |
| Gemma 4 E4B on the Mac (Sokki today) | 2.5–2.8 s | 1.5–4.5 s |

- With a warm Sonnet the last step ends about 1.2–1.5 s after the transcript, so the cleaned
  dictation would be complete ~1.6–1.9 s after the stop, with or without instant paste. Live
  steps of ~1 s also keep up with speech better than Gemma's 2.5 s, so fewer words should be left
  at the stop (not measured).
- Against it: the dictation text goes to Anthropic under the person's account (until now
  "Dictations stay on the Mac", 30.11.); each dictation makes ~5–12 requests, which counts
  against the plan's limits and is the terms' grey zone ("ordinary, individual usage");
  offline or a slow network needs the Gemma fallback (exists for summaries: `run_job`,
  `cli-subscription-limits-2026-12.md`).
- Others: Wispr Flow targets < 700 ms from stop to text including cloud formatting
  (https://wisprflow.ai/post/technical-challenges); a competitor measured 1.8 s
  (https://lumevoice.com/blog/lumevoice-vs-wispr-flow). Superwhisper pastes after its hosted
  polish step; users asked for the raw text first and the polished text after
  (https://feedback.superwhisper.com/board/p/paste-the-improved-text-after-the-llm-post-processing).

Runs: `$SOKKI_EVALS/runs/dictation-speed/` (instant paste: build-slot job 1203-124509-43178);
Claude timings from `claude_bench.py` (scratch, made-up text only).

## 3 Dec: built — Claude Code as the cleanup, raw text first in every field

Robin (3.12.): "1. Genau wie du sagst, aufbereiten möglich wenn man CLI hinterlegt … 2. Ja
gerne … wenn man dann 'processing' sieht und das x drückt, dann sollte das wirklich nur das
processing killen. NIEMALS sollte das transcript verloren gehen."

**Built.**
- Settings › Diktat › "Mit Claude aufräumen" (`dictation_cleanup_cli`, off by default, shown
  only with Claude Code found and signed in). Model `dictation_cleanup_cli_model`, default
  Sonnet: `dictation-cleanup-claude-2026-12.md` (Sonnet: 0 of 15 real dictations with a meaning
  error, Haiku 5, Gemma 8; Haiku thinks before answering and was slower on real dictations).
- Each step is one Claude Code process started ahead and waiting on stdin
  (`cli_llm::Waiting`, `--input-format stream-json`); the next one starts as soon as a step is
  sent. One request per process: no step sees another's text. Started ahead: 1.2–1.3 s for a
  ~64-word piece of made-up text; started with the request: 1.65 s.
- Claude fails (signed out, limit, timeout of 20 s per step): the built-in model takes over for
  the rest of that dictation (`Session::fall_back`). The built-in model isn't started while
  Claude cleans (its 5 GB stay free).
- Instant paste in fields Sokki can't read (`Mode::Blind`): the draft is pasted, then its
  changed end is selected with Shift+Left (one press per grapheme) and the cleaned end pasted
  over it. Only while the same app is in front, no key went down and no mouse button was
  clicked since the paste, and only when the selected part has no line break
  (`tail::blind_tail`). Not in terminals or code editors. The field can't be checked afterwards.
- In such a field the draft's part still to be swapped (the open paragraph and the rest) goes in
  on one line (`Draft::text_one_line_rest`): the first build pasted it with its blank line and
  list breaks, so the change almost always lay behind a line break and the end stayed raw
  ("left the draft: the change spans a line break", Sokki Test 3.12.). After the fix: raw text
  0.42 s after the stop, end swapped 2.64 s after (180 characters), Sonnet.
- The X after the stop: a draft that arrives after the X already sent the transcript is not
  pasted any more (`instant_paste::claim_for_draft`; before, the text could go in twice). The
  cleanup also hands no draft once it was skipped.

**Measured in Sokki Test** (made-up 2-minute dictation, already clean text, 3.12., one run each
unless noted; stop → raw text in the field / → cleaned end in):

| Setup | Raw text | Cleaned | Last step |
|---|---|---|---|
| Sonnet, idle (2 runs) | 0.35–0.38 s | 2.8–2.9 s | 2.45–2.52 s |
| Sonnet, live pieces of 15 words (2 runs) | 0.38–0.46 s | 2.7–2.9 s | 2.38–2.54 s (47 words left) |
| Sonnet, all cores busy | 0.37 s | 3.1 s | 2.73 s |
| Sonnet, idle, later run | 0.37 s | 3 s deadline hit | 3.83 s |
| Haiku, idle | 0.38 s | 3 s deadline hit | > 3 s |
| Gemma 4 E4B, idle | 0.63 s | 2.75 s | 2.11 s |
| Gemma 4 E4B, all cores busy | 0.37 s | 3 s deadline hit | 3.06 s |

- **Claude isn't faster than Gemma on an idle Mac in the app.** The single-call bench (1.2–1.5 s)
  used a short made-up piece without context; the app's last step sends the context of cleaned
  text plus the open paragraph and the rest (here 64 words, ~195 tokens written), and Sonnet's
  API time varied 1.5–2.2 s for the same request within minutes. Claude's gains are accuracy
  and that a busy Mac doesn't slow it.
- **The raw text is in the field 0.35–0.46 s after the stop**, now also where Sokki can't read
  the field. The cleaned end follows ~2.4–3 s later; the 3 s deadline leaves it raw when the
  last step is slower.
- Smaller live pieces don't help much: the open last paragraph is cleaned at the stop anyway.
- **Parallel last step (built 3.12., Robin: "ja gerne"):** with Claude, a last step of 90 words
  or more (open paragraph and rest) is cut at sentence ends into 2–3 groups of ≥ 25 words, sent
  at the same time to processes started ahead (`Claude::clean_many`, 3 kept waiting), and
  joined; prose on both sides of a cut becomes one paragraph (`join_groups`). Quality check on
  real dictations (`dictation-cleanup-claude-2026-12.md`, "Parallel last step"): at ~64 words
  it saved only 0.16 s (1.95 → 1.80 s warm) and lost a paragraph break at 4 of 24 joins, so it
  starts at 90 words; ~100 words 2.44 → 1.94 s, ~150 words 3.22 → 2.11 s. A typical two-minute
  dictation leaves ~64 words at the stop, so the cleaned end there still comes ~2–3 s after the
  stop; the raw text is in the field at 0.4 s.
  In Sokki Test (3.12., made-up 2-minute dictation, Sonnet): the normal run (64 words left plus
  the open paragraph → 2 parts) cleaned 2.27 and 2.47 s after the transcript, no better than
  one request (2.4–2.9 s): Claude's own variance is larger than the gain. With the whole text
  left for the stop (317 words, no live steps): 3 parts 3.03–3.13 s, 5 parts 3.08 s (four parts
  2.2–2.5 s, one 3.07 s) — the slowest part decides, and at the 3 s deadline nothing of the
  parallel step counts yet (sequential steps of 60 words would have taken ~12 s). Kept: it
  costs nothing when a last step is short and helps long ones. Open: let finished parts count
  at the deadline.

Night test, not run yet: `scripts/night/test-blind-paste.sh` (TextEdit and a Chrome
contenteditable field: draft, Shift+Left edit, Cmd+Z twice).

## 9 Dec: the draft waited for a live step (Robin's log)

Robin's log, 9.12. (Sokki 0.2.11x, Gemma, instant paste, two Mac dictations of 119 s and 70 s):
transcript 0.31–0.95 s after the stop, but the draft in the field only 1.6–1.9 s after it. The
draft was made on the cleanup's own thread, which first finished the live step it was in
(Gemma steps take 1–4 s). In the 70 s dictation that delay also used up the 3 s deadline.

Fix: the draft is built at once on the host from what is cleaned so far
(`View::draft`: final paragraphs, then the open paragraph and the rest as transcribed) and
pasted before the cleanup thread gets the final transcript. Sokki Test, made-up 2-minute
dictation, Gemma: draft 0.56 s after the stop with a live step still running at the stop
(4.39 s step), 0.39 s and 0.35 s (blind field) otherwise.

Not seen in Robin's logs yet: a dictation into a field Sokki can't read (the blind mode); the
logs kept cover only 7.–9.12. with three Mac dictations.
