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

## Sources

- Apple, `CGRequestScreenCaptureAccess`: prompts only if the app has no
  decision yet (https://developer.apple.com/documentation/coregraphics/cgrequestscreencaptureaccess()).
- Sokki logs of 7.12.2026 (no "Screen video" line), PostHog project
  367071 (events of 3–7.12., counts only).
