# Live meetings felt slow: the note waited, names came late (Dec 2026)

Numbers only; the meetings are the user's own and stay out of the repo.

## Task (31 Dec 2026)

Robin: live transcription in meetings felt slow and poor lately (speaker names, wrong words,
a long wait for the note). Another session had read the logs of his last 5 meetings and
named three causes. Asked: confirm each from the real logs, fix the wait for the note first,
then the flood at the start and the late names; a test that fails before each fix; this note.
Branch `claude-r/meeting-live-slow`, installed app 0.2.178.

## What the logs show (28.–30.12.2026, `~/Library/Logs/org.sokki.app/`)

All five meetings with speech were **in-person** (started by Auto-Start, no call app, one
microphone, several people). The system track is recorded anyway.

| Meeting (30.12. unless noted) | Length | System track | Tap rebuilds | Live mic used | Note after the stop |
|---|---|---|---|---|---|
| A, 20:46 | 297 s | starts 39 s late, −inf dB throughout | 4 | no | 27.8 s (short) |
| B, 21:02 | 5050 s | starts 80 s late, −inf dB throughout | 39 | no | **181.1 s** |
| C, 22:34 | 7213 s | starts 63 s late, zeros | 12 | no | **267.2 s** |
| 30.12. 09:18 | 1424 s | none written | 0 | yes | 21.8 s |
| 29.12. 21:59 | 1055 s | none | 0 | yes | 22.5 s |

(The table's −inf dB was read with `ffmpeg astats` on the system files; nothing else was
read from them.)

### (a) The note waited 3–4.5 minutes: confirmed

`Live microphone transcript not used: lined up 0 / 0, echo from Some(x) / None` in A, B, C.
The tap delivered its first callback 39–80 s after the start, but only exact zeros
(`rebuilding the tap … only exact zeros while com.apple.WebKit.GPU plays`). During the call
the live worker saw a system track start and filtered the mic against it (AEC3 plus a
high-pass, against silence). At the end `aec::echo_applies` found the system track silent
(RMS < 1e-4) and skipped the filter, so the live mic no longer matched the run's mic and the
whole mic was transcribed and diarized again (B: speakers 71 s, transcription 84 s; C: 101 s
and 122 s). Same as the open part of KNOWN_ISSUES L5.

**Fix:** when the only difference is a silent system track, the run takes the call's filtered
mic (`process.rs`; filtering against silence keeps the speech,
`keeps_near_speech_when_the_far_end_is_silent`). If the call's mic can't be taken (length
mismatch), the old path stays. Test `live::tests::a_silent_late_system_track_keeps_the_live_mic`
(a 120 s mic, system zeros from 40 s): before, 6 mic turns transcribed again after the stop;
after, at most 2 (the last piece).

### (c) The start of an auto meeting floods the queue: confirmed, small

An auto meeting starts with what was heard before it (listening-in plus 35 s pre-roll: 96 s
and 190 s here), handed to the live worker in one block. The queue held at most 20 pieces:
`falling behind, a piece is left for the end` in meeting A (1 piece), and once on 27.12.;
twice in all logs. **Fix:** the limit is 600 s of audio (about 38 MB), more than the longest
start (300 s listening-in + 35 s). Test `a_long_start_arriving_at_once_loses_no_piece`
(335 s in one block): before, 200 s of 335 s in pieces; after, all.

### (b) Names come late: partly confirmed, one cause fixed

At the stop (`Live speakers at the stop`):

| Meeting | Lines | Named | By the stream | Kept after the last windows |
|---|---|---|---|---|
| 28.12. 21:22 | 159 | 97 (61 %) | 4 | 97 |
| 29.12. 21:59 | 252 | 177 (70 %) | 48 | 137 (77 %) |
| 29.12. 21:18 | 73 | 58 (79 %) | 5 | 56 |
| 30.12. 09:18 | 289 | 246 (85 %) | 19 | 242 |
| A | 95 | 63 (66 %) | 29 | 59 |
| B | 621 | 533 (86 %) | 18 | 532 |
| C | 829 | 702 (85 %) | 23 | 680 |

- "Only 3–19 % named by the stream" is by design: the stream names only lines after the last
  window (the last 2–5 minutes); everything before is the windows'. Not a fault on its own.
- 14–39 % of lines had no name at the stop. The logs can't tell whether those lie inside the
  windows' reach (the window heard nobody there) or after it. The stop now logs both
  (`… lines without a name inside the windows' reach, … after it`).
- **Found:** both tracks' windows run on one thread, one after the other, each in a child
  process that loads the model. The silent system track got as many windows as the mic: C
  spent 2463 s on speaker detection during a 7213 s meeting on 2 tracks, about half of it
  (same windows, same work per window) on silence, and every mic window waited behind a
  system one. **Fix:** a silent window gets no speakers without running the diarizer. Test
  `a_silent_system_track_costs_no_speaker_windows`: before, the diarizer ran on silent
  windows; after, never.
- 23 % changed after the stop only on 29.12. 21:59, while a phone meeting was recorded at
  the same time (its windows share the GPU). Fewer windows help there too; not measured yet.

### Wrong words

No live correction pass runs in 0.2.178 (the live LLM pass is another branch,
`autocorrect-live-llm`). Not touched here.

## How others do live diarization (web, 31 Dec 2026)

The full survey of 17.12. is in `live-speakers-2026-12.md`. New since then, or relevant to
in-person meetings:

- NVIDIA Nemotron 3 Diarization (released 23 Sep 2026): streaming and offline, up to
  **8 speakers**; Streaming Sortformer (Sokki's) is built for 4 and degrades beyond
  ([NVIDIA FAQ](https://perspectives.nvidia.com/nemotron-speech/task/faq/how-many-simultaneous-speakers-can-modern-open-source-diarization-models-reliabl/),
  [DeepInfra model page](https://deepinfra.com/nvidia/Nemotron-3-Diarization)). NVIDIA's docs
  warn the model isn't robust to noise in a room
  ([NeMo voice agent docs](https://docs.nvidia.com/nemo/labs-voice-agent/about/core-concepts/speech-pipeline/speaker-diarization)).
- The common pattern for labels: emit early, allow revision for a short time, then freeze.
  eDIAR freezes a label at 10 s old ([arXiv 2611.18529](https://arxiv.org/pdf/2611.18529));
  BEARING never rewrites a committed label and finds revision gains saturate within seconds
  ([arXiv 2611.31735](https://arxiv.org/pdf/2611.31735)); Surprise-Gated Memory finds longer
  consolidation renumbers speakers less but defers labels longer and suggests Hungarian
  matching between consolidations for live captions
  ([arXiv 2611.20819](https://arxiv.org/pdf/2611.20819)); label matching across steps goes back
  to Zhang et al. ([arXiv 2111.13803](https://arxiv.org/pdf/2111.13803.pdf)).

Sokki today: stream labels emitted at once, revised by every window (2/5 min), never frozen.
Next options, in order: measure where unnamed lines are (new log line); try Nemotron 3 for
in-person rooms; a freeze rule only if a real recording shows names flipping back and forth.

## End to end in the test app (1 Jan 2027, 04:20)

Task: the branch's own test app (fastrelease, built 31.12.), a made-up in-person meeting:
7 min of mic from macOS `say` (three German voices taking turns), system track 420 s of
zeros starting 40 s late (`SYSTEM_DELAY=40 scripts/test-meeting.sh mic.wav system.wav`).

- `Live microphone taken although the system audio stayed silent`; no `Live microphone
  transcript not used`, no `falling behind`.
- After the stop: processing 0.3 s (speakers 0.0 s, transcription 0.2 s); the note was ready
  32.7 s after the stop, most of it the live worker finishing its last 35 s of audio (summary
  off in test mode). Before the fix, the real meetings of 30.12. took 181 s and 267 s.
- Names at the stop: 107 of 107 lines named, all by the stream; 93 (87 %) kept their speaker
  after the last windows. No line without a name.
- Not representative for the windows: 330.7 s of speaker detection during the 421 s call, and
  the mic's windows had not finished by the stop (reach 0 s, system 90 s). The first start of
  a new build compiles the GPU shaders for minutes (17.12.: first window 246 s), so this run
  says nothing about window speed; the real meetings after the release will (new stop line).
