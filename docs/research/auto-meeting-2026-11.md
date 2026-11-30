# Meetings that start by themselves when people talk (Nov 2026)

**Date:** 2026-11-26. **Task:** build "start a meeting by itself when speaking is detected" on the Mac, off by default and on only on Robin's Mac, without being annoying like Wispr Flow (the reason Robin uninstalled it). Research first: how other apps start and stop by themselves and what users complain about. Board card `auto-meeting`. Code: `src-tauri/src/meeting/auto.rs`.

## How others do it

No desktop app we found starts recording because people talk. They start on the calendar, or when another app opens the microphone, and most show a prompt first. Only wearables listen for speech itself, and those collect the complaints about TV and songs.

| Product | Trigger | How it shows | Stop | Undo a false start |
|---|---|---|---|---|
| Wispr Flow dictation | shortcut only (hands-free mode) | pill | shortcut | press again within 0.5 s cancels |
| Wispr Flow Notetaker (beta 2026) | a call in a supported app (mic use alone isn't enough) | "Meeting detected" card; auto-start (off by default) records after ~10 s unless closed | call ends, silence, max length (2 h) | close the card |
| Granola | calendar (1 min before, 2+ attendees) or another app on the mic | its own pop-up, never records without a click | call app lets go of the mic, 15 min without audio, Mac sleeps | — |
| Otter desktop (Aug 2026) | mic becomes active | per app: off / remind (default) / record automatically | unverified | unverified |
| Circleback | any app opens the mic | countdown panel | unverified | stop in the countdown |
| MacWhisper | list of watched apps | notification, gone after 10 s | by hand | — |
| Notion AI notes | joining a call | reminder | meeting app gone and audio inactive | — |
| Plaud desktop | prompt by default | prompt | — | a stopped meeting doesn't restart |
| Krisp | its virtual mic used in a call app | — | call ends | exclude apps |
| Limitless, Bee (wearables) | always listening, speech | none | — | delete afterwards |
| Jamie, Bluedot, tl;dv, Fireflies, Superwhisper | call detection, details not documented (unverified) | | | |

## What users complain about (most often first)

1. Recording without the others knowing: Otter's bot joining every call led to a class action (Brewer v. Otter.ai, Aug 2025); press calls the wearables creepy.
2. False starts: "Meeting detected" for a quick video recording or a voice chat (Granola, Notion); Bee takes TV dialogue and songs for conversations.
3. Never stops, or two calls merged into one note (Granola when Zoom keeps the mic open).
4. Too many pop-ups.
5. Background music in the transcript.
6. CPU and memory (Wispr Flow).
7. AirPods sound muffled whenever an app opens their mic (Bluetooth call profile).

## What this means for Sokki (the design built)

- **On for everyone, but only with the user's own voice known** (since 2026-11-26 evening; first off for everyone and on only on Robin's Mac). Until a voice profile named like the user (`meetings.user_name`) has a voice, the microphone stays closed and nothing starts.
- **Start only when the user is in it:** at least 12 s of speech in the last 30 s, and at least 2 of its 3 s speech pieces match the user's own voice (cosine ≥ 0.5 to an embedding of that profile). Other people's voices, even known ones, don't count (Robin, 2026-11-26: "Only activate it if the owner is present"). The user alone is enough ("when only I am speaking"). First built as "two different voices", then "any known voice"; both changed the same day.
- **Listen in first, show later** (Robin, 2026-11-26 evening: "we don't bother showing a meeting recording unless we think: Yes, this is a meeting"): once a candidate passes, Sokki records the conversation into memory only, with nothing on screen and nothing on disk. After `meetings.auto_start_show_after_s` (60 s; Robin: "Show at 60 s"), if there are still 12 s of speech in the last 30 s and the user's voice is in it again, it becomes a meeting with everything so far as its first minutes. No speech for 30 s before that: dropped, nothing kept. A shown meeting whose conversation lasted less than `meetings.auto_start_min_talk_s` (2 min, from the listening-in) is deleted when it stops. Both durations can be set (`sokki config`).
- **Not on media:** no start while any app plays sound (Core Audio `kAudioProcessPropertyIsRunningOutput`, per app, Sokki left out). Sound plus speech on the mic is most likely a video, music or podcast. With headphones nothing reaches the mic, and the check doesn't matter.
- **Not on calls:** a call app on the microphone keeps the existing click-to-start prompt; the listener stays out.
- **Not during a dictation.**
- **Nothing lost at the start:** the last 35 s are kept in memory only and become the meeting's first seconds.
- **Stop by itself** after 2 minutes without speech on either track (Granola: 15 min; ours is shorter because there's no call to end it).
- **The card (since 2026-11-26 evening, canvas M2.2):** one line like a macOS notification, shown for 20 s: Sokki's mark, "Von selbst aufgenommen", an Auto-Start switch (switches the setting off; the recording goes on) and a round X over the top left corner that shows with the mouse and only closes the card. Buttons show the hand cursor. The pill shows that it records. First built with three buttons (Discard, Keep, "Turn off auto start"); after the first real start Robin found that too much and the text button didn't look like one, and picked M2.2 from 17 drafts.
- **False start cheap:** stopping an auto-started meeting in the pill means it wasn't wanted: no auto start for 15 minutes, so the same conversation doesn't start it again.
- **No Bluetooth mic:** the listener uses the built-in microphone, so AirPods keep their sound quality.
- **Logged for measuring:** every start, stop, discard and rejected candidate in `sokki.log` with reason and timing ("Auto meeting: …"), never what was said. Counts `auto_meeting_started` / `auto_meeting_stopped_by_user` / `auto_meeting_turned_off` in the daily usage report.
- Known cost: while on and idle, the microphone is open (macOS shows the orange dot all the time).

Not built (ideas for later, unverified): comparing system output with the mic (echo correlation) to tell a TV in the room from people; Now Playing (closed to third-party apps since macOS 15.4).

## Why these numbers (2026-11-26)

| What | Value | Change it | Why |
|---|---|---|---|
| Speech to begin listening in | 12 s in the last 30 s | code (`MIN_SPEECH_S`, `WINDOW_S`) | A conversation, not a remark. Since listening in, it only starts the silent recording, so it may stay low. Robin's first real start had 13.4 s. |
| The user's voice | 2 of the 3 s speech pieces, similarity ≥ 0.5 | code (`MIN_KNOWN_PIECES`, `KNOWN_VOICE`) | One matching piece could be chance. Robin's real voice scores 0.64–0.70 against one sample, other speech at most 0.47. |
| Show as a meeting after | 60 s | `meetings.auto_start_show_after_s` | Robin: "30s in or so is when I'd know earliest", then "Show at 60 s". |
| Drop while listening in | 30 s without speech | code (`TRIAL_QUIET_S`) | Within the first minute, a 30 s pause means it was no conversation. |
| Keep only conversations of | 2 min | `meetings.auto_start_min_talk_s` | Robin: "Conversation keeps going for more than 2 mins (else drop)". Kept at 2 min on 2026-11-26, knowing a 1–2 min chat shows the pill and is then deleted. |
| Stop after | 2 min without speech | code (`QUIET_STOP_S`) | Real conversations pause; Granola waits 15 min, but here no call ends the meeting. |
| Kept from before | 35 s | code (`PREROLL_S`) | Covers the 30 s window, so the note starts where the talk did. |
| Card on screen | 20 s | code (`CARD_S`) | Long enough to notice, gone without a click. |
| No auto start after the user stops one | 15 min | code (`COOLDOWN_S`) | The same conversation must not start it again. |

The two settings can be changed with `sokki config` (CLI.md) or in the settings file; there's no field for them in the window yet.

## Headless test (2026-11-26, Sokki Test, `scripts/test-auto-meeting.sh`)

Made-up audio only (macOS voices and synthesised music), played into the test microphone, never through the speakers. Known voice: one 8 s sample of the voice "Anna" (a sentence not in any test clip), the test's stand-in for the user's own voice. Build d53aca7e plus the test fixes.

| Case | Expected | Result | Detail |
|---|---|---|---|
| 1 Two people talk (Anna + Eddy), until it stops | start, stop | started, stopped | start after 16 s of listening, 2 of 3 pieces known, best similarity 0.92, check 896 ms, recording 76 ms later, 14.8 s from before kept; stopped after 120 s without speech (181 s recorded) |
| 2 One known person thinking aloud (Anna), then Discard | start, discard | started, discarded | 3 of 3 pieces known, 0.91; discarded 3 s after the start; the next 5 candidates refused ("discarded … ago") |
| 3 Video with two strangers (Daniel + Flo) | no start | no start | 0 known pieces in 5 checks, best similarity 0.16–0.29 |
| 4 Same video, an app plays sound | no start | no start | refused as "sound plays" 6× |
| 5 Known talk, an app plays sound | no start | no start | refused as "sound plays" 6× |
| 6 Music, no voice | no start | no start | the voice detector took 28–30 s of 30 as speech; best similarity −0.04–0.00 |
| 7 Song (sung voice over music) | no start | no start | best similarity 0.02–0.08 |
| 8 Noise only | no start | no start | never reached 12 s of speech |
| 9 Known talk, but no known voices stored | no start | no start | "0 known voice samples" |
| 10 Known talk, then "Turn off auto start" | start, off | started, turned off | setting off 3 s after the start, recording went on |

**False starts: 0 of 7 no-start cases. Missed starts: 0 of 3 start cases.** A check (speaker embeddings of 3–9 pieces) takes 0.5–2.4 s on a background thread, every 15 s at most while there is speech.

Findings:
- Earshot (the voice detector) calls synthesised music speech almost all the time, so speech length alone would have started on music. The known-voice check is what holds.
- Known vs. strange voices are far apart on these voices (0.91–0.92 vs. at most 0.29), so the 0.5 bar has room both ways. Not yet measured: the user's real voice on the built-in mic against a profile enrolled from a meeting. Robin's Mac has one stored sample of his voice; the log line "best similarity" on his Mac answers this.
- Not covered by the test: a real Bluetooth headset, a real app playing sound (the test pretends with `PLAYING`), a TV in the room with a known voice in it.

## Headless test of the one-line card (2026-11-26 evening, Sokki Test Auto)

Same made-up audio as above. The card itself was checked in headless Chromium (`tests/main-window.spec.ts`, "started by itself"): fits its 380 × 92 window in German and English, X hidden until the mouse is on the card, hand cursor on switch and X, the switch goes off at once and answers 0.7 s later.

| Case | Expected | Result |
|---|---|---|
| Known talk, then the Auto-Start switch | start, off | started (2 of 3 pieces known, 0.92, check 914 ms, recording 88 ms later); off 3 s later, recording went on |
| Known talk, then the X | start, card closed | started (0.92); card closed 3 s later, recording went on |
| Video with two strangers | no start | no start, best similarity 0.16–0.30 |

Not tested headless: stopping an auto-started meeting in the pill (then 15 minutes without auto start), and how the card looks in the real window over the desktop.

## Headless test: only the user's own voice, on by default (2026-11-26, 20:38)

| Case | Expected | Result |
|---|---|---|
| The user talks (the test's own voice) | start | started, 2 of 3 pieces the user's, 0.92 |
| No own voice known | no microphone | "waiting for the user's own voice; not listening" |
| Video with two strangers | no start | no start, best similarity 0.16–0.30 |

On Robin's Mac the voice profile named like `meetings.user_name` exists with one sample, so it keeps working there.

## Headless test: listening in, shown at 60 s (2026-11-26, 21:22)

| Case (made-up voices, the test's "own" voice) | Expected | Result |
|---|---|---|
| 40 s chat | dropped, nothing kept | listening in after 15 s of listening; dropped 54 s later (no speech for 30 s) |
| 78 s chat | nothing kept | shown 61 s into listening in (76 s kept from before); deleted at the stop: 62 s of conversation, under 120 s. The pill showed for about 2 min and went away |
| 4 min conversation | shown at 60 s, kept | shown 61 s in (76 s kept); stopped 120 s after the last speech; note done, 351 s of audio |
| Video with two strangers | never listens in | similarity 0.16–0.29, no listening in |

Seen: a conversation between about 60 s and 2 min shows the pill and then deletes the meeting. That is the trade-off of showing at 60 s while keeping only 2 min and longer. Robin decided (2026-11-26) to keep both values: shown at 60 s, kept from 2 min.

## First real use (2026-11-26, Robin's Mac, 0.2.17)

Auto start on from 11:50 UTC, built-in mic, 2 stored voice samples (the user's and one person who agreed), no app playing sound.

- 11:54–12:01: 21 checks with 12–21 s of speech each, all refused. Best similarity 0.23–0.47 in 19 of them; twice 0.67–0.70, but only 1 piece of 3–5 matched (2 needed).
- 12:01:56: started on 13.4 s of speech, 2 of 4 pieces known, best similarity 0.64, check 579 ms, pill 220 ms later, 35 s from before kept (listening for 663 s).
- The meeting's speakers: the user 14.8 s, one unknown person 5.1 s, both on the mic (a conversation in the room).
- 11.8 s after the start the user pressed "Turn off auto start", then stopped the recording at 15 s. The 49 s note (35 s pre-roll + 14 s) was kept, not discarded. The user's reason isn't known yet.

Findings:
- The trigger did what it was built for (a known voice in a conversation in the room), and the user still didn't want the recording. The rule is: a known voice talking is not the same as a conversation worth recording.
- The user's real voice on the built-in mic scores 0.64–0.70 against one stored sample, against 0.91–0.92 for the synthesised test voices. Unknown speech scored at most 0.47. The 0.5 bar sits close to both.
- The user turned auto start off. It stays off on that Mac until the user decides otherwise.

## The listener stalled and checked one window all night (30 Nov 2026)

- **Task:** the log showed "Auto meeting: not started … (speech 14.1 s in 30 s, 0 of 4 pieces the user's, best similarity 0.13 …)" with the same numbers for hours. Find the cause, whether it causes false or missed starts, and what it costs.
- **Source:** `sokki.log` on Robin's Mac, 29–30 Nov 2026, installed 0.2.60. Numbers only.
- **What happened:** at 21:32:19 the listener's microphone stopped (CoreAudio: "no audio callback for 5.1 s", 30,231 s into the stream). The recorder reported it to the failure handler, which only logged it. The recorder keeps its sink after a failure, so the listener's channel never disconnected; the listener only saw timeouts and kept going with the last 30 s it had. Every 15 s (`RECHECK_S`) plus the check itself it ran the speaker model on that frozen window again. It ended at 08:00:26, when a call meeting started and closed the listener ("recording ended early after 33550.8 s (Stalled)" is that close; the recorder clock doesn't count sleep).
- **Checks of the frozen window:** 149 speaker checks plus 24 "sound plays" checks between 21:32 and 08:00. Speaker checks took 0.6–80 s, 4.6 s on average, 688 s in all. The Mac slept most of the night and woke about every 15 min, doing 2–3 checks per wake. Awake (07:34–07:50) it was one check every ~19 s at ~3.6 s each.
- **Cost:** the check runs one thread (`num_threads = 1`), so awake that is about 19 % of one core, without a break. Not measured on the battery (`powermetrics` needs sudo); estimate: one busy performance core draws a few watts on Apple silicon, so 19 % of one is roughly 0.5–1 W, about 1 % of a MacBook Pro battery every 1–2 hours.
- **False starts:** none. The frozen window held 14.1 s of speech that wasn't the user's (best 0.13). Had it held the user's voice, every check would have begun listening in, but no new speech arrives, so it is dropped after 30 s (`TRIAL_QUIET_S`) before it can show (60 s). No empty meeting either way.
- **Missed starts:** yes. From 21:32 to 08:00 the listener was deaf; a conversation in the room in that time could not start a meeting.
- **Fix (branch `claude-r/auto-start-stuck-buffer`):** the failure handler now flags the listener, and the listener counts the microphone as dead on that flag or after 10 s without audio (`LISTEN_STALL_S`). It logs "Auto meeting: the microphone stalled after … s of listening (…); reopening in 5 s", drops a conversation it was listening in on, and reopens. A speaker check also needs audio that came in since the last check (`check_due`, `Window::frames_seen`), so a window that stops changing is never checked twice. Tests: `a_window_without_new_audio_is_not_checked_again` (fails without the fix), `new_audio_makes_the_window_due_again`, `a_failed_or_silent_microphone_counts_as_dead`.
- **Headless test (Sokki Test, 30 Nov 2026):** `KNOWN=known.wav STALL_AT=40 STALL_S=15 scripts/test-auto-meeting.sh talk.wav 110`, made-up audio (72 s of two macOS voices, the known voice a third). The test microphone stopped at 40 s. One more check ran on the audio that had come in since the last one, then none on the frozen window; after 10 s without audio the listener logged "the microphone stalled after 50 s of listening (no audio for 10 s); reopening in 5 s", reopened 5 s later and went on checking new audio (3 more checks, best similarity 0.29–0.34, no start). The fake microphone's own stall detection is off, so this run tested the 10 s watchdog, not the failure-handler path.

## Designs not picked (removed from the canvas, 29 Nov 2026)

Built: the one-line card M2.2 (glass like macOS, X on hover, Auto-Start switch). Not picked, with Robin's reasons (26 Nov 2026):

- 1 pill and card (built first), 2 only the pill, 3 macOS notification, 4 quiet: after the first real start "Auto-Start aus" did not look like a button and the card was too much at once.
- Cards 1–5 (three buttons, switch, two buttons, list, at the pill): Robin found the switch (2) clearest ("man checkt direkt, dass man ein Setting ausschaltet"), but it did not look good yet.
- 2A–2D (switch in a group, in the header, in a footer, plain): still too much text; Robin: "Von selbst aufgenommen" says it all.
- M1, M3, M4 (notification-like, two lines, with Stop): smaller is better, no Stop in the card. M2.1 capsule, M2.3 next to the pill, M2.4 one chip: not picked for M2.2.
- Settings A–D for Auto-Start: built as the group "Aufnahme starten" (C) with the last starts (D) in Settings › Meetings (ab147942); A one row and B with status were not picked.

## Sources

- Wispr Flow: https://docs.wisprflow.ai/articles/6391241694-use-flow-hands-free ; https://docs.wisprflow.ai/articles/9319084321-notetaker-settings-explained-beta ; https://docs.wisprflow.ai/articles/8533503284-knwon-audio-playback-airpod-issues-ios-macos ; https://www.producthunt.com/posts/wispr-flow/reviews
- Granola: https://docs.granola.ai/help-center/taking-notes/notifications.md ; https://docs.granola.ai/help-center/taking-notes/transcription.md ; https://www.producthunt.com/p/shadow-4/still-getting-meeting-detected-when-you-re-not-in-a-meeting
- Otter: https://otter.ai/blog/never-miss-the-conversation-introducing-automatic-recording-in-otter-desktop ; https://www.npr.org/2025/08/15/g-s1-83087/otter-ai-transcription-class-action-lawsuit
- Krisp: https://krisp.ai/speech-to-text-meeting-note-taker/
- Circleback: https://circleback.ai/releases/automatically-start-recordings-on-microphone-use
- MacWhisper: https://docs.macwhisper.com/article/30-record-meetings
- Superwhisper: https://superwhisper.com/meeting-transcription
- Notion: https://notion.com/help/ai-meeting-notes
- Plaud: https://support.plaud.ai/hc/en-us/articles/53793036250521-Automatic-Recording
- Limitless: https://feedback.limitless.ai/board/disregaurd-background-talking-from-tv-radio-crowds
- Bee: https://techcrunch.com/2026/05/24/i-tried-amazons-bee-wearable-and-am-both-intrigued-and-slightly-creeped-out/
- Core Audio: https://developer.apple.com/documentation/coreaudio/kaudioprocesspropertyisrunninginput
- Now Playing closed in 15.4: https://github.com/ungive/mediaremote-adapter
- Bluetooth call profile: https://forums.macrumors.com/threads/airpods-3-sound-muffled-when-mic-is-being-used.2332154
