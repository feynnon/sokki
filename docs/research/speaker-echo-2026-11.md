# A call's echo as an extra speaker, and two speakers with one name (Nov 2026)

Numbers only; the recording, names and words are private and stay out of the repo.

## 1. The real case (30 Nov 2026)

**Task given:** in the meeting of 30 Nov 2026, 09:00 (Google Meet in Chrome, 112 min, 5 named people), Robin saw two extra speakers. He gave one of them ("Speaker 2") the name of someone already in the meeting, and the person then showed up twice in the chips. The other ("Speaker 3") had only junk in it. Find out why both exist, whether Sokki can filter such speakers by itself, and what a manual "kein Sprecher" needs.

**Data:** the meeting's `mic.flac`, `system.flac`, `segments.jsonl`, `speakers.json`, `timing.json`, the note, the app log, and the 7 other meetings with `segments.jsonl` on both tracks (since 26 Nov). Scripts in `~/sokki-debug/speaker-merge-junk/` (delete after 2026-12-14): `overlap.py`, `xcorr.py`, `lagtime.py`, `text.py`, and `aecprobe` (AEC3 from `meeting_core::aec` on the real tracks).

### "Speaker 2" was the call, played by the Mac's speakers and picked up by the mic

| Mic speaker | Pieces | Speech | Median piece | Time during call speech | Mic vs. call level | Correlation with the call (median) | Delay to the call     |
| ----------- | ------ | ------ | ------------ | ----------------------- | ------------------ | ---------------------------------- | --------------------- |
| "Speaker 2" | 270    | 839 s  | 1.7 s        | **87 %**                | −19.5 dB           | 0.54 (99 % of pieces > 0.3)        | constant, IQR 9 ms    |
| the user    | 33     | 571 s  | 7.8 s        | 3 %                     | +13.3 dB           | 0.07 (12 % > 0.3)                  | scattered, IQR 217 ms |

- Its voice is close to all three call voices alike (cosine 0.48, 0.55, 0.55); the call voices are 0.42-0.45 to each other. A mix of everyone, not one person.
- In the 7 other meetings, every mic speaker spends 0-12 % of its time while the call speaks (8 speakers). The echo: 87 %.
- Its text: 1,823 words, median 5 words a line, 93 of 270 lines ≤ 3 words. 40 % of its words are also in the call's lines nearby (the user's: 17 %): a garbled copy, so the text check (`dedup`) didn't match it.

### Why Sokki's echo canceller left it in

- All 270 pieces are after minute 26. At 26:40 the app was suspended for 24.8 s ("system sleep?" in the log), the microphone stalled and was opened again.
- Both tracks lost the suspended time (each file is ~26 s shorter than the call). The mic lost ~120 ms more: the restart. The mic file has no silence for that gap; the call track fills its own gaps (`system_tap`), the mic doesn't.
- In the raw files the echo sits 10-45 ms behind its source before minute 26 and 122-146 ms after. Lined up as processing does (mic started 107 ms later), the echo then comes ~40 ms **before** its source. WebRTC AEC3 only removes an echo that comes after its reference.

AEC3 on the real tracks, mic energy while the call speaks (`aecprobe`; the far end fed `lead` ahead):

| Lead             | Before the restart (0-26 min) | After the restart (27-112 min) | The user's speech, after |
| ---------------- | ----------------------------- | ------------------------------ | ------------------------ |
| raw mic          | −37.8 dB                      | −38.7 dB                       | −35.8 dB                 |
| 0 ms (until now) | −54.8 dB (17 dB removed)      | −44.9 dB (**6 dB**)            | −36.2 dB                 |
| 50 ms            | −55.6                         | −55.3                          | −36.2                    |
| 100 ms           | −55.5                         | −56.3                          | −36.3                    |
| 200 ms           | −55.3                         | −55.6                          | −36.3                    |
| 300 ms           | −55.4                         | −55.9                          | −36.3                    |
| 500 ms           | −42.3 (too far)               | –                              | –                        |

On the echo's own pieces after the restart: −39.2 dB raw, −45.0 dB at lead 0, −61.5 to −61.8 dB at 50-300 ms.

**Built:** `aec::LEAD` = 150 ms, in the processing (`cancel_echo`) and during the call (`live.rs`). It removes an echo up to 150 ms ahead of its source and still one up to ~300 ms behind it.

### "Speaker 3"

On the call track: 6 lines, 26 words, 16.4 s, 0.4 % of the call track's speech, all within 3 minutes (45:26-48:20). Cosine 0.41 to the closest call voice. Its lines are short real phrases, not garble, and only 0.0 % of their words are in the mic's lines nearby, so it isn't echo. It is just over the ghost limits (`GHOST_MAX_WORDS` 20, `ghost_max_s` 8 s). This recording doesn't show that raising those limits would be right (it may be a real sixth voice), so no new rule: it is a case for the manual "kein Sprecher".

### The naming

- Robin named the echo after one of the call's people through the chip card. `learn_voice_sample` passed all its checks (consent, 594 s ≥ 5 s, no other speaker ≥ 0.6 to the sample: the echo is at most 0.55 to anyone) and added the echo as that person's second voice sample (log 14:23 UTC). That sample was removed by hand on 30 Nov, 15:38, after a backup (`backups/speaker-echo-sample-20261130/`). It had matched the echo at cosine 1.0 and two other people at 0.55.
- `rename` only changed names: `speakers.json` kept two entries with the same name, and the meeting's speaker list held the name twice, so there were two chips.

## 2. What was built (30 Nov)

- **Echo canceller lead** (above).
- **Same name, one speaker:** naming a speaker after someone who already spoke in the meeting joins them (`speakers::join_same_names`): the speaker with more speech keeps its voice and track, the speech time adds up, the meeting's speaker list holds the name once. The chips also show a name only once, for meetings named before this.
- **"Kein Sprecher" (backend, `not_a_speaker`):** the speaker's lines leave the note's transcript and `segments.jsonl`, the speaker leaves `speakers.json` and the meeting, and a voice sample learned from them leaves the profile it went into (`VoiceProfiles::remove_sample`, cosine ≥ 0.999). "Rückgängig" (`undo_naming`) puts it all back; `keep_for_undo` now also keeps `segments.jsonl`, which a naming's undo didn't restore before. The summary stays as written: rewriting it would post the notes again (Slack, hooks).
- **Merge line:** "Speaker 2 mit Lea Brandt zusammengeführt." (Robin's wording) instead of "gehört jetzt zu".

## "Kein Sprecher": the four designs (30 Nov)

Robin picked 1 on 30 Nov: a row "Kein Sprecher ⌫" at the bottom of the speaker card, ⌫ in the empty name field does the same, and afterwards one line under the chips with the number of lines taken out and "Rückgängig". Built; not shown for the user's own chip or a meeting's only speaker.

17 Dec 2026: on a named speaker's card (design B) "Kein Sprecher" moved from the foot into "Das war jemand anderes", as its last answer; the card's ⌫ went with it (Robin: "Das war kein Sprecher should move into Das war jemand anderes"). The card of an unnamed "Speaker 2" keeps the row and ⌫ in the empty name field.

Dropped:

- 2, Sokki proposes it (chip "Echo?", first row in the card): needs an automatic echo signal, which section 3 doesn't build yet.
- 3, × on the chip: removes a speaker with one stray click, and it doesn't fit a named speaker (Robin's echo had a name by then).
- 4, a switch "Ist eine Person" that hides the lines instead of removing them: a second state to keep everywhere (search, mail, index), while "Rückgängig" already covers a mistake.

At the same time the card's footer went from "Enter, Esc oder Klick daneben sichert." to "… speichert." (Robin: "speichert" is what people say).

## 3. Not built, and why

- **No automatic "echo speaker" filter.** A mic speaker with ≥ 50 % of its time during call speech would catch this case (87 % against at most 12 % for real mic speakers in 7 meetings). But the lead fixes this recording at the source, so by the project's rule ("as few rules as possible") it isn't built until an echo speaker shows up again with the lead in place.
- **No silence fill for the mic's restart gap.** The gap could be measured with the monotonic clock (which stops in system sleep), but whether the call track lost the same span depends on why the app was suspended. Filled wrongly, the mic would be off by the whole suspension. Kept as a known issue; the lead covers up to 150 ms.
- **No new ghost limits** for "Speaker 3" (above).

## Synthetic check (made up, no real audio)

`testdata/generate.py call_echo_ahead`: 84 s, a German call with two invented call voices and one on the mic; the mic holds the call's echo at −16 dB, 60 ms **ahead** of the call track, no room reflections. Run through the test app (`scripts/test-meeting.sh`, live transcript on):

| Build                               | Fixture                                                       | Speakers found                                            | Turns |
| ----------------------------------- | ------------------------------------------------------------- | --------------------------------------------------------- | ----- |
| test app of 30 Nov, 11:30 (no lead) | `call_echo_ahead` (truth: 3 speakers, 14 turns)               | 5: two extra mic speakers with garbled copies of the call | 26    |
| this branch (lead 150 ms)           | `call_echo_ahead`                                             | 3                                                         | 14    |
| this branch                         | `call_tracks` (echo 40 ms behind, truth: 3 speakers, 6 turns) | 3                                                         | 6     |

A first version of `call_echo_ahead` (echo 40 ms ahead at −20 dB, with 20 ms room reflections) gave 3 speakers on the old build too: the reflections put part of the echo behind its source, where AEC3 removes it.

## Sources

- Meeting `meeting-20261130-090025-846` (local), app log `sokki_2026-11-30_08-42-26.log`.
- `crates/meeting-core/src/aec.rs`, `echo.rs`, `dedup.rs`, `pipeline.rs` (`absorb_ghost_speakers`); `crates/sokki-engine/src/live.rs`, `speakers.rs`; `src-tauri/src/meeting/mic.rs`, `voices.rs`.
- `docs/research/speaker-merge-profile-2026-11.md` (the sample check), `speaker-count-2026-11.md`.
