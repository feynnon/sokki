# Dictation: the X lost a dictation, and post-processing took 7–20 s

2 Dec 2026, Robin's Mac (M1 Pro, 32 GB), Sokki 0.2.97. Numbers only; no
dictation text.

**Task** (Robin, 2.12.): the X during "Verarbeite …" threw away a two-minute
dictation; it should paste the raw text. And processing takes far longer than
the ~2 s it used to.

## What the logs show (`~/Library/Logs/org.sokki.app/`, 2.12. evening, local time)

| Stop      | Audio     | 2nd transcription      | Cleanup at the stop                                      | Result                                             |
| --------- | --------- | ---------------------- | -------------------------------------------------------- | -------------------------------------------------- |
| 19:29     | 176 s     | 3.37 s (52× real time) | 433 words in 6 steps, 381 cleaned again                  | 20 s limit hit, raw pasted                         |
| 19:33     | 99 s      | 2.65 s                 | 44 words, 1 step                                         | 2.46 s                                             |
| 20:19     | 34 s      | 6.25 s (5.5×)          | 43 words, 1 step                                         | 2.28 s                                             |
| **20:28** | **147 s** | **28.27 s (5.2×)**     | 304 words in 5 steps (4.1–4.8 s each), 188 cleaned again | **X at 19 s into the cleanup: everything dropped** |
| 20:30     | 55 s      | 10.39 s (5.3×)         | 109 words, 2 steps                                       | 6.61 s                                             |

- **The lost dictation:** the X called the full cancel (`cancel_current_operation`),
  which discarded the result after transcription had finished. The WAV was saved,
  no history row was written. Recovered by transcribing the WAV again (443 words).
- **Cleanup at the stop:** each step is 2.7–4.8 s at ~50 tokens/s (Gemma 4 E4B,
  drafts accepted 85–91 %; normal). It is slow when many words are left at the
  stop: the live steps were rolled back ("cleaned again") because the live text
  changed, and the second transcription differs from what was cleaned live.
  The old 20 s limit let it run to 20 s.
- **Second transcription 10× slower from 20:17:** Parakeet's decoder took
  13–45 ms per step in the app (mean per minute), against 0.5–1.8 ms in the
  morning and at 19:26–19:33, and 1–2 ms for the same 147 s WAV run headless
  (`sokki transcribe`, 4.28 s) at 20:31. The worker was fresh (respawned at
  20:17:54 after the idle unload). At the time: 16.3 of 17.4 GB swap used,
  memory pressure level 2 (warning), a release build (rustc, 1.2 GB), headless
  Chrome capturing canvas shots, and at 20:41 a Gemma bench in the build queue.
  Not proven which one; memory pressure is the likeliest (the worker's model
  and Metal buffers paged out). KNOWN_ISSUES D-SLOW.

## What changed

1. **The X never drops a dictation once it has stopped.** After the stop it skips
   the processing (cleanup, Post Process, the user's hook) and pastes the
   transcript as it is; during transcription it waits for the transcript, then
   pastes it. History keeps the entry. The X while recording still discards.
   Tray "Cancel", `--cancel` and the local API's `dictation_cancel` do the same.
   Overlay: the X's tooltip says "Aufnahme verwerfen" while recording and "Ohne
   Aufbereitung einfügen" after the stop.
2. **Hard deadline for the cleanup: 3 s after the transcript**
   (`dictation_cleanup::STOP_DEADLINE`). Then the paragraphs cleaned so far go
   in, with the rest as transcribed, and no further step starts (the model is
   free for the next dictation). Earlier measurements (live-vs-final-2026-11):
   stop to paste median 2.58 s, max 6.4 s; a 60-word step takes 1.5–4.5 s. So
   most dictations still finish cleaned; long ones with many words left get
   their last part raw instead of waiting up to 20 s. No notice for a late or
   skipped cleanup (the wait was the problem); a failed cleanup still shows one.

## Tests

- Unit: `sokki-engine` cleanup (`a_stopped_finish_returns_what_is_cleaned_and_the_raw_rest`,
  `an_unstopped_finish_is_the_same_as_before`), src-tauri `actions`
  (`the_x_after_the_stop_skips_processing_instead_of_dropping_the_text`,
  `a_skipped_or_late_cleanup_still_pastes_text`).
- Sokki Test headless (made-up 179 s German dictation spoken by `say`, 480
  words, cleanup on): see "Sokki Test" below.

## Sokki Test

2.12.2026, 21:25–21:31, Sokki Test headless (`scripts/test-dictation.sh`,
`CLEANUP=1`), made-up 179 s German text spoken by `say` (480 words). The Mac
was busy (other sessions' Gemma benchmarks and builds), so the second
transcription ran at 17–23× real time instead of the usual 35–50×.

| Run | Setup                                                                       | Stop → text out | What happened                                                                                                                                                                                                                     |
| --- | --------------------------------------------------------------------------- | --------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | 179 s, live cleanup                                                         | 5.94 s          | 23 live steps; 16 words left at the stop, cleaned 1.73 s after the transcript (transcript ~4 s)                                                                                                                                   |
| 2   | 60 s, no live steps (`PIECE=1000`), `dictation_cancel` 0.3 s after the stop | 3.71 s          | X logged as skip; raw transcript (158 words) out 0.09 s after the transcript (3.62 s)                                                                                                                                             |
| 3   | 179 s, no live steps, no X                                                  | 10.92 s         | 471 words in 7 steps left; deadline hit at 3.00 s after the transcript (7.88 s), raw rest pasted; the step in flight ended, no further step started ("stopped with 1 of 7 steps done"). Before: 7 steps of ~4.3 s, the 20 s limit |

Not tested in the background: the real paste into a field and the click on
the pill's X. Night test `scripts/night/test-dictation-x.sh` (TextEdit,
speakers), announced for the night of 2–3 Dec 2026.

## Open

- The second transcription's slowdown under load (D-SLOW): no fix here.
- The X while recording still discards without a trace (by design).
