# Meeting with screen: why it didn't record (7 Dec 2026)

Task (Robin, 7.12.2026): "Screenrecording läuft nicht", a tester couldn't
start it at all, and a failure should reach the shared reports.

## Findings

- **No grant for the app's bundle id.** The Mac's system TCC database
  (read only) lists Screen Recording for `dev.handymeetings.app` (allowed,
  24.11.) but no row at all for `org.sokki.app`. Since the rename every
  "Meeting with screen" recorded without the screen. Since 3.12. nothing asks
  for the grant during a meeting (allowing it makes macOS quit and reopen
  Sokki), and the only sign was the idle bar's "Allow now" after the meeting,
  held in memory only.
- **No log line.** That path logged "Meeting with screen: screen_not_allowed"
  under other prefixes; nothing said "Screen video", and the user saw nothing
  during the meeting.
- **The screen started before the meeting.** `video::start` set up
  ScreenCaptureKit (`SCShareableContent`, `startCapture`) and only then
  started the meeting, through a blocking call with no timeout. While macOS
  shows one of its own screen prompts, ScreenCaptureKit waits, so the meeting
  itself never started. That fits "konnte es gar nicht starten"; not
  confirmed from the tester's data yet (their report arrives with the next
  daily report).
- **Tests never took the failing path.** Every screen test set
  `SOKKI_TEST_SCREEN`, which counts as allowed.
- **Logs reached back 8 hours.** 5 files of 2 MB; per-turn debug lines of
  the meeting pipeline were 55 % of a file, the transcription worker's GGML
  lines 13 %.
- **The daily report missed most problems.** `problems()` read only the
  current `sokki.log`, so problems from rotated files never went out, and
  one repeated warning filled all 30 slots (a tester's report on 6.12.: 30
  copies of one microphone warning).

## Changes

- The meeting starts first and at once; the screen joins on a background
  thread (`video::add_to_meeting`) with 15 s to start. A late capture is
  stopped. The video lines up by clock time; the render cuts sound from
  before the screen's first frame.
- Every failure: `Screen video: not recorded for meeting … (<kind>): …`
  (kinds `not_allowed`, `start`, `timeout`, `no_frames`, `render`), the
  notice `ScreenNotRecorded` (own source `screen`, so the meeting's stop
  doesn't clear it; in "Send this error" too), and with error reports on the
  report goes at once (at most hourly) instead of with the daily one.
- "Allow now" a second time opens System Settings › Screen Recording.
- Logs: 20 files of 2 MB, per-turn lines at trace, `transcribe_worker` at
  info. The report reads the rotated files and sends a repeated line once
  with "(×N)".

## Tests

- `scripts/test-meeting.sh` with `SCREEN_FAIL=denied|error|hang`
  (`SOKKI_TEST_SCREEN_FAIL`): the meeting must record within 1 s of the
  click, and the log must show the line, the notice and the report.
- `voice_data::tests::repeated_problems_go_once_with_their_count`.

## Part 3: the screen into a running meeting (7.12.2026)

Task (brief of 7.12.): Robin, "wenn man im Meeting in der Aufnahme schon
ist, dann kann man das auch nicht mehr hinzufügen – wäre aber nice". Four
versions on the canvas page "Offen"; Robin picked **A** ("passt, gerne
so", 7.12.2026).

- **A, picked: a screen button in the recording pill**, left of stop. The
  pill is the one part of Sokki surely visible during a call, and the
  hand is already at stop. Grey when out; blue with a red dot while the
  screen records; a second press takes it out. Without Screen Recording
  allowed: "Bildschirm erst nach dem Meeting" under the pill for 4 s (held
  while the mouse is on the pill), plus the existing notice; nothing is
  asked, since allowing restarts Sokki and would end the meeting.
- Dropped **B**, "Bildschirm dazu" in the window's recording bar: easy to
  find, but in a call the window is usually hidden.
- Dropped **C**, a button on the running meeting's page: ties the video
  visibly to the meeting, but only on that one page.
- Dropped **D**, an entry in the start button's menu: hidden one level
  deep, and that menu is for starting, not for a meeting that runs.

How it works: `video::toggle` (command `toggle_meeting_screen`) adds the
screen through the same `add_to_meeting` as a "Meeting with screen", or
takes it out (`remove_from_meeting`): the capture stops, and that stretch
waits in `VideoManager::removed` until the meeting stops, when its sound
is complete and every stretch is rendered as its own `.mp4`. A press
taken back while the capture still starts cancels it. The pill hears
`meeting-screen` (in, out, failed) and asks `meeting_screen_on` when it
shows. The app tells the pill when the mouse is on the button
(`meeting-indicator-hover-screen`), as for stop.

Tests: `tests/pill-screen.spec.ts` (button left of stop, 28 px, 12 px
gap; on/off; the note without permission wraps to the pill's width),
`indicator::tests` (hit areas of stop, screen and the rest), and
`SCREEN_TOGGLE=4,9,13 scripts/test-meeting.sh` (in, out, in: two videos,
every press answered within 50 ms, the meeting goes on and is processed).

Found on the way (7.12.2026): a screen added 13 s into a meeting gave a
video without sound. AVFoundation can't start reading the meeting's FLAC
tracks part way in: rendering the same 20 s test meeting with the video
starting 4 s in kept the sound (16.1 s), 8, 10 and 13 s in lost it; the
same tracks as WAV kept it at every point. The render now copies a track
that starts before the video into a temporary 16-bit .caf, read from the
top and cut there (`trim` in `video_capture.swift`). After the fix: sound
at 0, 4, 8, 13 and 19 s in (20.0, 16.1, 12.1, 7.1, 1.1 s); the 4 s
render's sound matches the source at 4.00 s (envelope correlation 0.97).

Real capture check (7.12.2026): the Swift capture and render, compiled
with a 30-line `main.swift` and run from a shell that may record the
screen: start 239 ms, 12 frames in 6 s at 2 fps, 1670×1080 HEVC, average
brightness 49–51 of 255 (a dark-mode screen, not black). The recording
was deleted unseen.

Size, real screen, 7.12.2026 (same harness, 60 s while the Mac was in
use, deleted unseen): 1670×1080 HEVC, 114 frames in 60.1 s (the screen
changed in almost every half second), 459 KB = 0.46 MB per minute of
video. With the meeting's sound (AAC 32 kbit/s mono, 0.24 MB/min) about
0.7 MB per minute, 42 MB per hour. The bench's 0.27 MB/min
(`screen-recording-size-2026-11.md`) was for calmer screens. The render
copies the encoded video unchanged; today's changes touch only the sound.

Several screens: Sokki records the main display (`CGMainDisplayID`, the
one with the menu bar); `screen_config` sends `display: null`. A picker
like Chrome's would use macOS 14's `SCContentSharingPicker`; not built.

## Ask first, then record by itself (7.12.2026)

Task: Robin, after 0.2.127 recorded his meeting without the screen ("not
allowed"): the click on "Meeting mit Bildschirm" should "Permission geben &
restart sokki (2s max), und dann direkt mit Recording starten".

- The window's button without Screen Recording (`video::start_or_ask`):
  nothing records; Sokki asks macOS (its prompt the first time, System
  Settings › Screen Recording after that) and writes
  `~/Movies/Sokki/.start_with_screen.json`. As soon as the screen may be
  recorded, the meeting with screen starts by itself: in the same run if
  macOS tells the running Sokki (checked every 250 ms), or at the launch
  after macOS's "Quit & Reopen" (`video::resume_pending`). A wait older than
  5 min is dropped; nothing starts by surprise later.
- What no app can do: flip the Screen Recording switch (macOS allows only
  the person, in System Settings), and macOS then asks "Quit & Reopen"
  itself. So "2 s" holds for Sokki's part, not the person's two clicks.
- Whether `CGPreflightScreenCaptureAccess` turns true in the running
  process after the grant is not documented; developers report stale
  results (Apple forums threads 818415, 819406). Untested here: no session
  may grant it.
- The call row and the calendar reminder still record at once without the
  screen (the call already runs; waiting would lose its sound), as does the
  pill's button mid-meeting.

Tests: `SCREEN_GRANT_AT=3 SCREEN_FAIL=denied WITH_SCREEN=… scripts/test-meeting.sh`
(asks, records nothing, starts 3.1 s after the click, 0.1 s after the
simulated grant, video ready: PASS); `SCREEN_REOPEN=1 WITH_SCREEN=…` (a
start that waited 61 s is picked up at launch, video ready, the file gone:
PASS); `video::tests::a_waiting_start_counts_for_five_minutes`.

## Sources

- Apple, `SCContentSharingPicker` (macOS 14, the system's own picker for
  a display, window or app): https://developer.apple.com/documentation/screencapturekit/sccontentsharingpicker
- Apple Developer Forums: https://developer.apple.com/forums/thread/818415,
  https://developer.apple.com/forums/thread/819406 (stale screen capture
  permission results).
- Apple, `CGRequestScreenCaptureAccess`: prompts only if the app has no
  decision yet (https://developer.apple.com/documentation/coregraphics/cgrequestscreencaptureaccess()).
- Sokki logs of 7.12.2026 (no "Screen video" line), PostHog project
  367071 (events of 3–7.12., counts only).
