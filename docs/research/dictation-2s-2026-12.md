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
