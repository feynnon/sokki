# Speakers in the live text, within seconds (Dec 2026)

Numbers only; the recordings are the user's own calls and stay out of the repo.

## Task (17 Dec 2026)

Robin, during a Meet call, saw the live text without speakers. Speakers are found during
the call (5-min windows, a provisional window every 2 min), but the live text didn't show
them. Asked: show speakers in the live text, make them come faster ("more real-time"), and
measure how well that works. Branch `claude-r/live-speakers`.

## How it was measured

`crates/meeting-e2e/examples/live_speakers_eval.rs` on six recent calls on the user's Mac
(13-41 min; 4 online calls with mic + system track, 2 in-person meetings on one mic).
Reference: the finished note's speakers (`segments.jsonl`), one line = one note segment.
A line "shows" when the piece holding its end is cut, plus 0.5 s transcription. Compute is
measured (Apple M1 Pro, Sortformer on Metal, sherpa embeddings on CPU) and played back on
an audio clock. "First right": the first speaker the line got is the note's speaker (live
labels mapped one-to-one to the note's speakers by shared time). "Changed": the label
changed at least once before the stop. Runs: `$SOKKI_EVALS/runs/live-speakers/<meeting>/`.

Strategies:
- **windows**: today (5-min windows + provisional window every 120 s, stitched).
- **quick-x**: windows, plus every 2 s of speech embedded (sherpa ERes2Net) and matched to
  the window speakers' mean embedding (cosine >= x), else a new speaker
  (`quick_speakers::QuickLabeler`).
- **stream-high / stream-low**: Sortformer's own streaming (`DiarizeStream`, transcribe-cpp
  0.6), presets HighLatency (~10 s lookahead) and LowLatency (~1 s), fed 1 s at a time.
- **hybrid-high**: windows where they reach; after that stream-high's speakers, each named
  after the window speaker it shares most speech with (several stream speakers may map to
  one window speaker; `quick_speakers::StreamLabeler`). `hybrid1`: one-to-one.

## Results (5 calls scored; the 41-min call was still running)

| Track (lines) | windows: wait p50 / first right | quick-0.4 first right / changed | stream-high wait p90 / right | hybrid-high wait p90 / first right / changed |
|---|---|---|---|---|
| call A mic (44) | 67 s / 1.00 | 0.41 / 0.61 | 2.5 s / 1.00 | 2.5 s / 1.00 / 0.00 |
| call B mic (31) | 53 s / 1.00 | 0.87 / 0.13 | 4.0 s / 1.00 | 0.0 s / 1.00 / 0.00 |
| call B system (32) | 52 s / 0.97 | 0.47 / 0.56 | 0.5 s / 1.00 | 0.0 s / 1.00 / 0.03 |
| call C mic (39) | 56 s / 0.82 | 0.41 / 0.62 | 3.2 s / 0.62 | 1.7 s / 0.74 / 0.15 |
| call C system (40) | 45 s / 1.00 | 0.50 / 0.53 | 0.0 s / 1.00 | 0.0 s / 1.00 / 0.00 |
| in-person 1, one mic (24) | 12 s / 1.00 | 0.46 / 0.63 | 0.0 s / 0.96 | 0.0 s / 0.96 / 0.04 |
| in-person 2, one mic (77) | 68 s / 0.90 | 0.46 / 0.49 | 1.0 s / 0.74 | 0.9 s / 0.38 / 0.62 |

"wait" = seconds from the line showing to its first speaker. Windows: only 1-16 % of lines
have a speaker when they show. stream-high's "right" uses a mapping chosen after the call,
so it is an upper bound; hybrid is what a live UI can show.

Compute per minute of audio, per track: windows 1.9-7.5 s (GPU, incl. loading the model
per window as the app's worker does), quick 0.02-1.1 s (CPU, 4 threads), stream-high
1.2 s (GPU), stream-low 14-15 s (GPU). Peak memory of a run (incl. decoded audio):
stream-high 216-610 MB, windows 600-950 MB.

## Decision

- **Voice match per 2 s (quick) rejected:** at any threshold the first guess was right for
  only 10-87 % of lines, and 13-97 % changed later. Short embeddings are too noisy. It stays
  in the code, switched off (`meeting/live.rs`), for re-measuring.
- **stream-low rejected:** 12x the compute of stream-high for no better speakers.
- **Chosen: hybrid-high.** On online calls (the case Robin asked about) every line had its
  speaker within 0-4 s of showing; the first name was the note's for 100 % of lines on 4 of
  the 5 online tracks and changed for at most 3 %. The exception: call C's mic (one voice,
  the user's) 74 % right at first, 15 % changed: the stream heard that voice as two.
  On one mic with several people in the room the stream mixes voices (it split one person in
  two and merged two others); the first guess is right for 38-96 % there, and the windows
  correct it, so guesses must look like guesses (dotted names).
- Built 17.12.2026: one long-lived worker process per meeting (`meeting/stream_worker.rs`,
  GPU, both tracks as two streams on one model, fed over stdin a second at a time), feeding
  `StreamLabeler` (many-to-one). Robin picked design A for how the names show
  (`docs/design/live-speakers.md`); B (a name row per change), C (coloured bar) and D (A plus
  "3 von 5 Zeilen sicher") were dropped.

## Cost against transcription (17 Dec 2026, same Mac)

- Model files: Sortformer v2.1 Q8_0 139 MB; Parakeet Ultra Q8_0 (the transcription model)
  740 MB.
- Compute per minute of audio: transcription ~0.9 s (Parakeet Ultra, RTFx 68,
  `transcription-quality-2026-12.md`); the stream 1.2 s per track; the speaker windows today
  1.9-7.5 s per track (most of it loading the model for each window).
- Memory of an eval run with the stream (model plus the whole decoded call): 216-610 MB peak
  resident for 13-41 min calls; the windows' runs 600-950 MB.

## How others do it (web research, 17 Dec 2026)


Task: how live "who spoke when" is done today, as background for live speaker labels in Sokki. Every point below comes from a page read on that date [n].

**1. NVIDIA Streaming Sortformer (diar_streaming_sortformer_4spk-v2 / v2.1)**
- **Model:** end-to-end. A 17-layer NEST/Fast-Conformer encoder feeds an 18-layer Transformer that gives sigmoid outputs for 4 speakers per 80 ms frame. Output slots follow **arrival order**: slot 0 is the first speaker heard [1][2].
- **AOSC (arrival-order speaker cache):** 188 frames of pre-encoder embeddings, kept in speaker order. Frames are scored per speaker, log P_i + Σ_{j≠i} log(1−P_j), with −∞ when P_i < 0.5. New frames get a small recency bonus (0.05) and each speaker's top 33/66 frames get a bonus; 3 silence slots per speaker. A FIFO queue holds the most recent chunks; frames leaving it are merged into the cache periodically. Since outputs and cache share the arrival order, chunk-to-chunk permutations resolve "automatically", with no separate matching step [2].
- **Latency** is (chunk + right context) × 80 ms. Operating points: 10 s (124/1 frames, RTF 0.005), 1.04 s (6/7, RTF 0.093), 0.32 s (3/1, RTF 0.180) [2]; the model card adds 30.4 s (340/40, RTF 0.002) [1].
- **Paper DER** (without / with post-processing) [2]: DIHARD III full is 19.88/19.02 at 10 s, 19.89/18.97 at 1.04 s and 20.25/19.32 at 0.32 s. CALLHOME part 2 is 11.10/10.09, 12.00/10.79 and 13.66/11.50. Accuracy barely drops from 10 s to 0.32 s.
- **v2.1 model card DER** at 30.4 s / 1.04 s [1]: DIHARD3 full 19.49/20.21, CALLHOME full 10.10/11.19, AMI IHM 15.90/16.67, AMI SDM 17.80/20.57, NOTSOFAR1 with 5+ speakers 34.81/36.76. Versus v2, meeting data improved a lot (AMI SDM at 1.04 s: 31.34 → 20.57).
- **Speaker limit:** 4, with accuracy degrading at 5 or more. The successor, Nemotron-3-Diarization, supports 8 [1][3].

**2. diart (Coria, Bredin, Ghannay, Rosset 2021)**
- **Local step:** every 500 ms, pyannote/segmentation runs on a rolling **5 s buffer** (max 4 local speakers). A speaker is active above τ_active and gets one overlap-aware embedding [4].
- **Incremental clustering:** local speakers are matched to global centroids with the **Hungarian algorithm**, so two local speakers never share a centroid (cannot-link) [4].
  - A distance above δ_new creates a new centroid; otherwise the embedding is added to its centroid, but only if the speaker's active duration exceeds ρ_update.
- **Tuned τ / ρ / δ:** DIHARD III 0.555/0.422/1.517, AMI 0.507/0.006/1.057, VoxConverse 0.576/0.915/0.648 [5].
- **Latency:** adjustable from 500 ms to 5 s; longer latency aggregates more buffer positions. Without zero-padding, the first output only comes after 5 s [4].
- **DER** (no collar, overlap included) [4]:
  - At 5 s: DIHARD III 25.0, AMI 27.5, VoxConverse 16.8 (1 s: 27.6 / 30.4 / 20.1). Offline VBx with overlap-aware resegmentation gets 19.3 / 19.9 / 11.1.
  - The gap is mostly speaker confusion (+100–160 % relative), and confusion grows as latency shrinks. Online DER improves over a meeting and nearly reaches offline after about 5 minutes.

**3. pyannote**
- **Open source:** pyannote.audio's pipeline is offline; diart is the community route to streaming with its models [4][5].
- **pyannoteAI Live-1** (generally available July 2026): a cloud WebSocket. You `POST /v1/live`, then send 100 ms PCM frames (16 kHz, float32) [6][7].
  - It claims under 300 ms latency and up to 8 speakers; extra speakers are merged into existing labels.
  - Events are `diarization_speaker_start` / `_end`; a heartbeat's `last_predicted_timestamp` promises no older events will follow. Labels are stable within a stream; no revision mechanism and no DER are published.

**4. Other systems**
- **FluidAudio (Swift, CoreML):** the API returns `finalizedSegments` plus tentative segments, an explicit provisional/final split [9]. Three streaming options [8][9][10]:
  - **LS-EEND** (default): up to 10 speakers. Updates every 100 ms with about 900 ms of tentative output. AMI SDM DER 20.7.
  - **Sortformer v2.1 port:** 4 speakers, "stable identities". Updates every 480 ms with about 560 ms tentative. AMI SDM DER 26.4 (high-context config).
  - **pyannote community-1 + WeSpeaker:** needs chunks of 5 s or more. AMI SDM DER 38.2 at 10 s, 39.0 at 5 s, 53.3 at 3 s with 1 s overlap. Supports speaker enrollment.
- **sherpa-onnx:** streaming is claimed only for ASR. Diarization uses the `OfflineSpeakerDiarization` API; no online diarizer was found [11].
- **Picovoice Falcon:** the API is `process(pcm)` / `process_file()` on whole audio, with no documented streaming state [12][13].
- **Deepgram live:** each word gets an integer `speaker`. Only diarizer v1 works for streaming (v2 is batch only). Nothing is documented on labels changing between interim and final results [14].
- **AssemblyAI streaming** [15]:
  - Labels: one `speaker_label` per turn, and per word on final words only. Turns under about 1 s are `PENDING`.
  - Accuracy improves during the session; the first 1–2 turns may be wrong; overlap goes to one speaker; `max_speakers` (at most 10) merges extra speakers into the nearest label.
  - Its slow-correction pass, "SpeakerRevision" (Oct 2026), sent only the changed turns, at session end or every 2 min or more. It cut DER to 17.67 (−24 % relative) for about 400 ms of extra latency. **AssemblyAI removed it on 17 Nov 2026** [16].
- **Speechmatics RT:** labels S1, S2… in order of appearance, `UU` when unknown. `speaker_sensitivity` defaults to 0.5. `prefer_current_speaker` avoids false switches between similar voices. No speaker limit by default [17].
- **Google Pixel Recorder (Turn-to-Diarize)** [18][19]:
  - Pipeline: a Transformer-Transducer emits a speaker-turn token, then one d-vector per turn, then multi-stage clustering (AHC, spectral, AHC pre-clustering).
  - Each new turn triggers re-clustering (long histories compressed into cached centroids). Its labels are explicitly provisional: Google says it "may occasionally make corrections to previously predicted low-confidence speaker labels" and "automatically updates the speaker labels on the screen during recording" [18].
- **Notetaker and conferencing UIs:**
  - Wispr Flow Notetaker shows "You" (mic) and "Them" (system audio) live, with the note "We'll add speaker names after the meeting"; "Live text and speaker labels can change after the meeting" [20].
  - Granola shows Me/Them and, on Google Meet, takes names from Meet's participant names and active-speaker signal (or the highlighted tile) [21][22].
  - Webex labels people sharing a room device "Speaker 1/2"; hosts can rename the labels live [23].
  - Zoom and Otter: no first-party documentation found.

**5. Fast provisional label, slower correction**
- **Shipped examples:** Google Recorder [18][19] and AssemblyAI SpeakerRevision [16] (now removed).
- **eDIAR** (arXiv 2611.18529) [24]:
  - Adds e-means clustering on top of Sortformer/Nemotron slots (no speaker limit) and re-clusters the last 90 s after every chunk; a label can change **until it is 10 s old, then is frozen**.
  - A causal embedding is used at once, replaced by a centred one 0.72 s later; mean label delay 0.70 s. DER against Sortformer at 1.04 s, on eDIAR's own scoring: VoxConverse 5.8 vs 14.1, AMI 9.1 vs 8.3.
- **diart** is the plain nearest-centroid baseline: emitted labels never change, only the centroids get better [4].
- **Common recipe:** assign a new segment to the nearest centroid right away and mark short or low-confidence turns as pending. Then re-cluster a recent window (or the whole history), re-label only what changed, and freeze labels after N seconds or at session end.

**Sources**
- [1] https://huggingface.co/nvidia/diar_streaming_sortformer_4spk-v2.1 · [2] https://arxiv.org/html/2507.18446v1 · [3] https://developer.nvidia.com/blog/identify-speakers-in-meetings-calls-and-voice-apps-in-real-time-with-nvidia-streaming-sortformer
- [4] https://arxiv.org/pdf/2109.06483 · [5] https://github.com/juanmc2005/diart · [6] https://docs.pyannote.ai/tutorials/streaming-real-time.md
- [7] https://www.pyannote.ai/blog/introducing-live-1-streaming-diarization · [8] https://github.com/FluidInference/FluidAudio · [9] https://github.com/FluidInference/FluidAudio/blob/main/Documentation/Diarization/GettingStarted.md
- [10] https://github.com/FluidInference/FluidAudio/blob/main/Documentation/Benchmarks.md · [11] https://github.com/k2-fsa/sherpa-onnx · [12] https://picovoice.ai/docs/falcon/
- [13] https://picovoice.ai/docs/api/falcon-python/ · [14] https://developers.deepgram.com/docs/diarization · [15] https://www.assemblyai.com/docs/streaming/speaker-diarization
- [16] https://www.assemblyai.com/blog/introducing-speakerrevision · [17] https://docs.speechmatics.com/speech-to-text/realtime/realtime-diarization · [18] https://research.google/blog/who-said-what-recorders-on-device-solution-for-labeling-speakers/
- [19] https://arxiv.org/html/2210.13690v4 · [20] https://docs.wisprflow.ai/articles/4091106439-the-live-transcript-in-notetaker-beta · [21] https://docs.granola.ai/help-center/taking-notes/speaker-attribution
- [22] https://docs.granola.ai/help-center/taking-notes/speaker-attribution-google-meet · [23] https://help.webex.com/en-us/article/nrkc03l · [24] https://arxiv.org/html/2611.18529v1

## In the test app (17 Dec 2026)

`scripts/test-meeting.sh` with a made-up 6-minute call (macOS `say`: one voice on the mic,
two alternating on the system track), the built branch:
- Warm start: 68 of 68 lines named during the call, 68 kept their speaker after the last
  windows; note 8.0 s after the stop; stream worker at most 128 MB resident, 4.3 s CPU over
  6 min (the work is on the GPU). App CPU during the call 45 % mean (windows included).
- First start of a new build: macOS compiled the GPU shaders for ~4 min (the first window
  took 246 s); 55 of 65 lines named at the stop, 54 kept; note 35.5 s after the stop.

### What the stream costs, stream on vs. off (17 Dec 2026)

Task (release manager): same made-up 6-min call, warm start, two runs each, stream on vs.
off (`NO_STREAM=1 scripts/test-meeting.sh …`, which sets `SOKKI_TEST_NO_STREAM`); note
seconds after the stop, app CPU during the call, peak memory. Build bc76d61f4 (the stop
kills the worker at once). One warm-up run first (shaders), then on, off, on, off. App
numbers are all of the app's processes summed, sampled every 5 s.

| Run | Note after the stop | App CPU during the call (mean / max) | App memory max | Worker peak | Lines named at the stop |
| --- | --- | --- | --- | --- | --- |
| on 1 | 12.1 s | 38 % / 121 % | 750 MB | 89 MB | 66 of 78 (26 by the stream) |
| on 2 | 10.8 s | 42 % / 123 % | 1059 MB | 92 MB | 66 of 79 (26 by the stream) |
| off 1 | 10.6 s | 41 % / 130 % | 813 MB | – | 41 of 72 |
| off 2 | 10.8 s | 43 % / 151 % | 961 MB | – | 41 of 71 |

- Note after the stop: 11.5 s with the stream, 10.7 s without (+0.75 s mean, one run
  equal); under the 2 s the release manager set as the limit.
- CPU during the call: no difference within the noise (40 % vs. 42 % mean); the stream works
  on the GPU.
- Memory: the app's maximum moves by ±150 MB between runs of the same kind, more than the
  worker adds; the worker itself peaks at 89-94 MB resident.
- At the stop the worker is killed at once ("stream worker killed at the stop" in every run);
  before bc76d61f4 it could keep the GPU busy up to 30 s next to the last speaker windows.
- With the stream, 66 of ~79 lines carried a name at the stop; without it, 41 of ~72 (the
  windows alone, which lag behind).
- Both kinds of run logged 22 "rebuilding the tap" warnings: the test player's system track,
  not the stream.
