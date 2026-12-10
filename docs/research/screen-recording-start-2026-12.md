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

## Reports since the fix (PostHog, checked 8.12.2026 10:30)

Task (step 4 of the brief): look for screen problems in the shared error
reports since 7.12.2026, and for new installs. Numbers only.

- 41 `app_problem` lines from 2 installs since 7.12.; no `app_error_report`.
- Screen: 2 lines, both `Screen video: not recorded … (not_allowed)`, one
  on 0.2.127 (7.12. evening) and one on 0.2.132 (8.12. morning), from 2
  installs. No `start`, `timeout`, `no_frames` or `render` failures, and
  no meeting that failed to start.
- The rest are microphone problems (the built-in microphone stopped or
  never delivered audio, recordings ended early as NoAudio or Stalled, a
  system audio track without frames); not screen-related, listed for the
  microphone work.
- `app_daily`: 3 reports from 2 installs (0.2.124, 0.2.127, 0.2.132); no
  install first seen since 7.12. The tester's install from 7.12. hasn't
  reported (reports off, or not updated), so their failed start stays
  unexplained by data; the fix covers the likely cause (the screen
  blocking the meeting's start).

## Sokki asks by itself (8.12.2026)

Task (Robin, 8.12.2026): "Das mit den Screen recording permissions ist
immer noch off. Wollte grade screen recorden. Kam wieder nur ne komische
Meldung. Ich will, dass Sokki beim Start von Sokki, oder wenn es an ist
erkennt, dass ihm noch permissions fehlen für Screen recordings, und er
sich das einholt."

Cause, from the installed 0.2.132 (log of 8.12., read-only TCC database):

- 08:50 the pill's screen button, pressed twice in a running meeting:
  `Recording pill: screen button -> Err("screen_not_allowed")`; the pill
  said "Bildschirm erst nach dem Meeting" and nothing was asked (by
  design since 7.12., Part 3 above).
- `kTCCServiceScreenCapture` has rows for `dev.handymeetings.app` and the
  test app `org.sokki.test.screen`, none for `org.sokki.app`; no
  `~/Movies/Sokki` folder, so no `.screen_asked` marker. Sokki had never
  asked macOS on this Mac. The idle bar's "Allow now" after a meeting
  (7.12.) was never clicked; it lives in memory only.
- Not signing: `/Applications/Sokki.app` is Developer ID signed,
  identifier `org.sokki.app`, team unchanged. Forum reports of stale
  `CGPreflightScreenCaptureAccess` results after a grant are about ad-hoc
  signed builds (Apple forums 819406, 818415).

First build (same day): a Sokki row top right (like the call row), 8 s
after every launch and whenever a meeting wanted its screen. Four
versions on the canvas page "Offen"; Robin picked **B** instead
(8.12.2026): "Ich glaube B wäre der way to go. Das ist ne andere Meldung
als die Meldungen bezüglich anstehenden Meetings und ähnlichen Sachen. So
Setup-Geschichten finde ich besser, wenn Sokki in den Vordergrund kommt mit
der Meldung. Im Idealfall holen wir uns natürlich das Go dafür beim
Onboarding. Und falls der User die Erlaubnis nicht gibt, dann müssen wir
auch Ruhe geben und nicht den User harassen!"

- **B, picked: Sokki's window comes forward with a dialog**
  (`ScreenPermissionDialog.tsx`, `video::ask_for_permission`):
  "Bildschirmaufnahme erlauben", why, three steps (click "Erlauben", turn
  on Sokki's switch, then macOS's "Beenden & erneut öffnen"; during a
  meeting "Später" so it goes on), "Später" and "Erlauben". After
  "Erlauben" it says "Warte auf macOS …" and closes itself once allowed.
- Dropped **A**, the row top right: that place is for meeting events;
  setup belongs in Sokki's window (Robin).
- Dropped **C**, a card bottom right in the window: only seen with the
  window open.
- Dropped **D**, a notice in the notice system: the kind of message that
  was missed.

When it asks, and when it stays quiet ("Ruhe geben"):

- **Setup**, with Meetings on a Mac: an optional row "Bildschirmaufnahme"
  after System sound; Continue doesn't wait for it. Allowing makes macOS
  quit and reopen Sokki; setup comes back on Permissions (the saved step).
  Showing the row counts as offered (`screen_permission_offered`).
- **Launch**: once, 8 s after it, only if Screen Recording was never
  offered (`~/Movies/Sokki/.screen_offered`, written by the launch dialog
  and setup's row). Robin's installed Sokki gets it once after the update.
- **A meeting that wants its screen** (the pill's button, a call or
  calendar row with the screen): once per meeting, since it is the
  person's own click. After "Erlauben" Sokki checks every 250 ms for 5 min
  and adds the screen to that meeting by itself once it may.
- **"Später" or Esc**: nothing more is asked. The after-meeting "Allow
  now" bar (3.12.) is gone, so no meeting ends with a second ask.

Tests (test mode, Sokki Test, made-up audio and screen):
`SCREEN_ASK=allow SCREEN_FAIL=denied SCREEN_GRANT_AT=2 SCREEN_TOGGLE=4`
(pill press → dialog → "allow" → grant 2 s later → the screen joins the
running meeting, video ready); the same with `SCREEN_CHECK_AFTER=1` (the
dialog at launch); `SCREEN_ASK=later SCREEN_OFFERED=1 SCREEN_CHECK_AFTER=1
SCREEN_TOGGLE=4,9` (launch stays quiet, the meeting asks once although the
button is pressed twice). Earlier paths: `SCREEN_FAIL=denied`,
`SCREEN_GRANT_AT=3`, `SCREEN_TOGGLE=4,9,13`. Results (8.12., Sokki
Test, made-up audio and slides): all six PASS. The screen joins the
running meeting 2.0 s after "allow"; the launch asks once; after
"later" the second press asks nothing; denied records 53.6 ms after the
click; a grant during the wait starts 3.1 s after the click. Dialog and setup row: `tests/screen-permission.spec.ts`,
`tests/main-window.spec.ts` (setup), `tests/meeting-setup.spec.ts` (five
rows fit). Not tested: macOS's own prompt and System Settings on a real
Mac (no session may grant Screen Recording).

## Sokki missing from the list (8.12.2026, 0.2.134)

Task (Robin, 8.12.2026 11:20, via the release manager): "jetzt kam der
Trigger, kam auf ne Page wo ich keine permission setzen konnte. Bitte lass
das den Agent end to end testen." System Settings › Screen & System Audio
Recording had no Sokki; the dialog stayed on "Warte auf macOS …".

Found (`log show --info`, `tccd`, and the system TCC database read-only):

- Sokki asked: 10:20:23 UTC `TCCAccessRequest kTCCServiceScreenCapture`
  from `org.sokki.app` (Developer ID, the installed app, responsible for
  itself). `tccd`: "Auth Right: Unknown, promptType 1, DB Action: None",
  notifies `universalAccessAuthWarn` and answers denied. That is macOS 26's
  normal path: `tccd` writes nothing; the alert helper writes the row
  ("Denied (System Set)") that makes the app appear in the list.
- The helper resolved `file:///Applications/Sokki.app/` to
  `dev.handymeetings.app` ("failed to find an Application URL for bundle
  ID: dev.handymeetings.app") and updated that row. The helper had run
  since 22.11., when that path still held a build with the old bundle id;
  it kept that bundle cached. System Settings can't resolve the row, so
  Sokki had no switch.
- Not the cause: the signature (Developer ID, `org.sokki.app`), the
  responsible process (Sokki itself), LaunchServices (`/Applications/
  Sokki.app` registered as `org.sokki.app` 0.2.134).

Fix: on Robin's Mac, the helper ended (by its PID; launchd starts it again
when needed). In Sokki: 4 s after "Erlauben" the dialog shows "Sokki fehlt
in der Liste?" with the "+" steps and "Sokki im Finder zeigen", which opens
System Settings › Screen Recording and shows Sokki.app in the Finder to
drag in (`video::reveal_for_settings`). Sokki can't read the system
database itself (Full Disk Access), so the hint shows while it waits.

Tests: `tests/screen-permission.spec.ts` (the hint after 4 s, the button
calls `screen_permission_reveal`). Night: `scripts/night/test-screen-register.sh`
copies Sokki Test to a fresh bundle id, answers the launch dialog "allow"
with a real request (`SCREEN_REAL_ASK=1`) and reads the database; macOS's
alert shows on screen. Run 8.12.2026 16:11 on Robin's Mac (he asked for it
by day): PASS in 18 s. tccd logged the request from
`org.sokki.test.scrreg202612081611` and "Update Access Record:
kTCCServiceScreenCapture … to Denied (System Set)", so the row the list
shows exists under the right id (auth 0, reason 4). The installed
`org.sokki.app` has no row yet: it gets one at Robin's next "Erlauben".

## Sources

- Apple, `SCContentSharingPicker` (macOS 14, the system's own picker for
  a display, window or app): https://developer.apple.com/documentation/screencapturekit/sccontentsharingpicker
- Sequoia's recurring screen recording confirmations (monthly since 15.1):
  https://www.macrumors.com/2024/08/15/macos-sequoia-screen-recording-app-permissions/
- Apple Developer Forums: https://developer.apple.com/forums/thread/818415,
  https://developer.apple.com/forums/thread/819406 (stale screen capture
  permission results).
- Apple, `CGRequestScreenCaptureAccess`: prompts only if the app has no
  decision yet (https://developer.apple.com/documentation/coregraphics/cgrequestscreencaptureaccess()).
- Sokki logs of 7.12.2026 (no "Screen video" line), PostHog project
  367071 (events of 3–7.12., counts only).
