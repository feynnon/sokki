# Dictation cleanup: cleaned text sooner after the stop (2026-12-29)

**Task** (Robin, 29.12.2026): "Würde gerne fertig formatiert innerhalb von 0,5–0,8 s
erreichen, quasi immer." The built-in Gemma 4 E4B cleans the dictation (Claude Code
only when the person turns it on). Numbers only; no dictation text.

## Setup

- Robin's Mac (M1 Pro, 32 GB), busy with other sessions' jobs between runs; every run
  inside the build queue. Test app in test mode (own bundle id), Parakeet Ultra, live
  text on, cleanup on, Robin's dictionary.
- 10 dictations of set `dictation-live-vs-final` (14–177 words, 8–64 s), played back to
  back into one warm app through the local API (`dictation_start`/`dictation_stop`), after
  one warm-up take. Time = the app's "paste outcome … ms after the stop" (stop → cleaned
  text in). Bench script and outputs: `$SOKKI_EVALS/runs/dictation-cleanup-fast/`.

## Where the time goes

- Stop → final transcript: 0.23–0.25 s (150–250× real time).
- Then the cleanup's last step: the open paragraph (cleaned once already) plus the words
  after the last live piece, all written again by Gemma at 48–68 tokens/s. 14–73 words were
  left at the stop: live pieces need sentences two previews agree on, so a dictation's last
  one or two sentences always wait for the stop.

## Results (stop → cleaned text, ms; median of 10)

| Variant | Median | Range |
|---|---|---|
| Before (live pieces of 30 words, open paragraph written again) | 2,000 | 1,010–3,393 |
| Live pieces of 12 words | 1,590 | 705–3,391 |
| **Going on after the open paragraph** (shipped in this branch) | **1,230** | 905–2,796 |
| Going on + 12-word pieces | 1,300 | 600–3,363 (one hit the 3 s cap) |

- Going on: the open paragraph goes after the applied chat template as the start of the
  model's answer (`/apply-template`, then `/completion`), so Gemma writes only the new
  words. Probe on a made-up text: 25–27 tokens in 0.50 s instead of 45–47 in 0.78 s, same
  cleanup.
- The chat endpoint's own assistant prefill does not do this for Gemma 4 (llama.cpp
  b12572): it wrote the start again and then the piece **uncleaned**, 79–82 tokens. Not used.
- Text against before: 86–100 % of words the same, the same paragraphs and lists in 8 of 10
  (one more and one fewer paragraph in the other two). Not judged blind yet.
- 12-word live pieces brought nothing on top of going on, so they were not taken.
- The first dictation after the model stopped waits for it to load (4–8 s): 3.2 s with the
  rest uncleaned (cap). Keeping the model loaded 15 min instead of 2 on computers with 24 GB or
  more (`dictation_cleanup::IDLE_ROOMY`) is built but off (`STAY_LONGER`, second review
  31.12.2026): not measured next to `sokki ask`/`sokki cleanup`'s own server, not OK'd by Robin.

## Night bench 29./30.12.2026: end cleaned ahead, and GPU load

**Task** (Robin, 29.12.: "probiers bitte aus!"; release manager, 29.12.): clean the
unsettled end ahead; measure the GPU load of the shipped cleanup while dictating (Robin's
Mac lagged at 87–93 % GPU with 0.2.177), split into live text and Gemma, and keep the load
from rising.

Same 10 dictations and setup as above, one warm app per variant, 23:37–01:10. GPU = IOKit
`IOAccelerator` "Device Utilization %" sampled every second (idle: 2 %). "Speaking" = from
1 s after the start to the stop. The stop came 1 s after the last word (`ahead-stop2`: 2 s).

| Variant | Stop → text, median (range), ms | 3 s cap hit | GPU speaking, mean / share ≥ 90 % | GPU stop → text |
|---|---|---|---|---|
| Shipped, cleanup off (live text only) | 312 (171–733) | – | 84 % / 64 % | 90 % |
| Shipped (meetings HEAD) | 1,648 (805–4,217) | 1 | 85 % / 68 % | 96 % |
| Going on (`1f92136eb`) | 1,160 (736–1,676) | 0 | 85 % / 64 % | 35 % |
| **+ end cleaned ahead in pauses** (`700fb1b86`, default) | **1,006** (929–3,083) | 0 | 88 % / 69 % | 35 % |
| same, stop 2 s after the last word | **768** (216–1,802) | 0 | 90 % / 73 % | 29 % |
| + live pieces only in pauses too | 981 (557–3,655) | 1 | 89 % / 72 % | 37 % |

- **The live text makes the load, not Gemma:** without any cleanup the GPU is already at 84 %
  while speaking (one 25-chunk dictation of 663 words: 88 %, 87 % of seconds ≥ 90 %). The
  live text decodes the growing chunk again every 0.5 s: 332 previews of a median 10.5 s
  (up to 24.9 s) of audio, 0.21 s each (p90 0.39 s), 75 s of decoding in 243 s of speech
  (`managers/transcription/chunked.rs`, `PREVIEW_EVERY`). The shipped cleanup adds about
  1 point while speaking; at the stop its rewrite of the open paragraph keeps the GPU at 96 %
  for ~1.7 s, going on cuts that to 35 %.
- **The end cleaned ahead:** taken in 2 of 10 dictations with the stop 1 s after the last word,
  in 9 of 10 with 2 s (one cleaning ahead per pause, 46–73 per run). It adds ~3 points
  (85 → 88 %) while speaking, within the spread between runs; at the stop it lowers the load.
  Its first version cleaned ahead on every preview: 99–100 % GPU, Gemma at 2–6 tokens/s, the
  Mac lagged (29.12. afternoon); in this bench only after 0.7 s without new text.
- Live pieces only in pauses brought no lower load and one 3 s cap: not taken, switch removed.

**Changed after the second review (30.12.2026), not measured yet** (model runs only at night):
- Pause = two previews in a row with the same text (one preview, ~0.5–0.9 s), not a fixed
  0.7 s: on a busy GPU previews come ~0.9 s apart, so 0.7 s let cleaning ahead run mid-speech.
- The end cleaned ahead is taken only when the final transcript has the very same words
  (before: one word different allowed, which kept the live word over the final one).
- Cleaning ahead is streamed and stops at once (connection closed) when its result is not
  wanted: the final transcript ends otherwise, the speaker went on (a newer preview with other
  words), skip or the deadline. One the final transcript ends with runs on to the deadline
  (fifth review: a 1.5 s cut-off after the stop threw away work the stop's own step then did
  again, later). After the stop no new one starts; a failed one is not tried again for the same
  words; a stop is checked before each request too.
- Whole cleanings stay on `/chat/completions` (streamed when they must be stoppable), so they
  work where `/apply-template` + `/completion` don't. Going on is off for the rest of the
  dictation only when the server lacks the endpoint (404/501); after any other failure only
  that step is cleaned whole (fourth review).
- `holds`: an empty continuation, or one under 40 % of the piece's words (pieces of 4 words
  or more), is cleaned whole; that guard against lost words is not measured. The upper bound
  (≤ 2× + 10) is switched off (`UPPER_BOUND`): no recording needed it.
- A repeated open paragraph is taken off by words before `holds`; a streamed reply that ends
  without its last part is an error, not a shorter piece.
- Fourth review (30.12.2026): a copy of the open paragraph is taken off only when the reply is
  then closer in length to open paragraph + piece than to the piece (a piece that begins with
  the open paragraph's words keeps them), and also with a few words changed (at most a quarter).
  A reply that hit the token limit is an error. A stopped guess may run again for the same
  words; one no longer wanted sends no request, and a guess never waits for the model to load.
  Going on and cleaning ahead are for dictations only (`Live::going_on`); `sokki cleanup`
  cleans whole as before, since going on is not measured on whole transcripts.
- Fifth review (30.12.2026): the 120-word limit on the end cleaned ahead is on again (above every
  end left at the stop, 14–73 words): without it a dictation that never settles into pieces would
  clean its whole text in every pause. The token-limit check is only on the streamed dictation
  steps, not on the plain chat request writing mode uses. A guess taken at the stop keeps
  what was learnt since (going on off, a failed end).
- Sixth review (30.12.2026): a guess is taken only when its last words end a sentence in the
  final transcript too ("morgen." does not fit "morgen um zehn Uhr."). A continuation that begins
  with a copy of the open paragraph must also hold for what follows the copy (a model that wrote
  only the start again is cleaned whole). Previews are compared by words, so a changed comma is
  still a pause. A stop past its deadline before the stop's own steps began pastes the
  paragraphs cleaned live with the rest raw, not the raw transcript.
- Seventh review (30.12.2026): a copy of the open paragraph may have a quarter of its words
  changed at any length (before: at most max(3, 3 %)); a mark standing alone after the guess's
  last word counts as its sentence end.
- Eighth review (30.12.2026): a copy of the open paragraph is cut off only where it ends as the
  paragraph does ("passt so." is no copy of "passt."), else the step is cleaned whole; with no
  copy found, a reply closer in length to open paragraph + piece than to the piece is cleaned
  whole too (the start reworded). A dot after a digit ("am 3.") ends no guess. Without going on
  (`sokki cleanup`) whole steps use the plain chat request, as before.
- Ninth review (30.12.2026): a guess ends only where `sentences` ends one ('.', '!', '?', no digit
  or dot before; '…' ends none, so the seventh review's "gut …" is no longer cleaned ahead).
  Once stopped, only the final transcript decides whether a guess runs on (a last preview
  after it began no longer stops it). A guess that finds the server can't go on still stops.
- Open, to measure at night: a guess can't be stopped while the server reads its prompt (no
  part arrives before the first token); how much that adds to the stop is not measured.
- Checked: no "2 BOS tokens" warning from llama-server in the 30 going-on steps of the night
  bench, so `/apply-template` + `/completion` does not double Gemma's BOS.
- The device-utilization figure counts time with any GPU work, so it saturates early; 75 s of
  decoding in 243 s reads as 84 %. It ranks variants, it is not a share of GPU power.
- Missing: the long dictation with cleanup (shipped, ahead, pauses): the Mac slept from 01:17
  to 09:00 during it, and the run was stopped at 09:00.
- In the shipped version on the long take, live steps rewrote the open paragraph back to back
  (100–127 tokens each, at times 20 tokens/s next to the live text).

**Night bench 2 (30./31.12.2026, branch after ten review rounds, b07535d7f; same 10 dictations,
Sokki Test socket app, M1 Pro; task: does the reworked pause and cancel logic keep the speed-up
without losing or doubling words?)**

| Variant | Stop → text median (range), ms | Deadline hit | Guesses cleaned / taken | GPU while speaking |
|---|---|---|---|---|
| ship (no going on, no guess) | 1,678 (780–3,342) | 1 | – | 85 % |
| ahead (stop 1 s after speech) | 1,530 (1,033–3,342) | 1 | 15 / 2 | 85 % |
| ahead-stop2 (stop 2 s after speech) | 1,158 (279–3,075) | 0 | 19 / 5 | 85 % |
| night 1, going on alone (stop 1 s) | 1,160 | 0 | – | 85 % |
| night 1, first guess version (stop 2 s) | 768 | 0 | many / 9 | 90 % |

- Lost or doubled words (against an uncleaned run on the same audio slice): ahead-stop2 and
  ship both 0 dictations with over 25 % of long words missing, 0 with a repeated 6-word run
  that the transcript lacks. A continuation was cleaned whole again 0 times.
- The guess now waits for two previews with the same words, but the live text still catches up
  with the speech after it ends: 5 of the last 6 previews of a dictation add or change words
  (the live text lags the audio by 1–2 s). So guesses start late, are cut off by the next
  preview, and the stop often finds words after the guess (2–29) and cleans them in one more step.
- The stop waits behind a guess still running: a guess can't be stopped while the server reads
  its prompt, and one the final transcript fits runs on. At 1 s after speech this made the stop
  slower than going on alone (1,530 vs 1,160 ms on night 1).
- GPU while speaking is the shipped level again (85 %; the first guess version had 90 %).
- Follow-up the same night (same build, stop 1 s after speech): going on alone 1,247 ms
  (953–2,699), with the guess again 1,281 ms (934–2,210; guesses 18 cleaned, 2 taken). The two
  runs with the guess differ by 250 ms in the median, so the guess adds nothing measurable at
  1 s; going on is the gain (−25 % against ship, GPU after the stop 38 % against 94 %). The
  going-on run with a 2 s stop broke after one dictation (bench, not app).
- Decision (Robin, 31.12.2026): ship going on alone; cleaning ahead stays in the code, switched
  off (`dictation_cleanup::CLEAN_AHEAD`, `SOKKI_TEST_GUESS=1` turns it on in test mode). A reworked
  guess would have to start before the live text settles, or the live text would have to catch up
  sooner (C20); measure it at night before switching it on.

**Next for the load:** the live text. Ideas to measure at night: rest between previews in
proportion to the last preview's time (now a fixed 0.5 s), a shorter growing chunk, or
decoding only its last seconds.

## Not reached yet

0.5–0.8 s needs at most ~10 words left at the stop (0.25 s transcript + ~0.45 s for
~25 tokens). The words left are the last sentence(s), which the live cleanup never sees
settled. Cleaning the end ahead in pauses (above) reaches 0.77 s when the stop comes 2 s after the
last word, ~1.0 s when it comes after 1 s.

## Sources

- `crates/sokki-engine/src/cleanup.rs` (`Live::go_on`, `Chat::ask`), llama.cpp b12572
  `tools/server/README.md` (`/apply-template`, `/completion`, `--prefill-assistant`),
  `tools/server/server-common.cpp` (prefill handling).
