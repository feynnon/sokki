# "Join" must leave the call in front, not Sokki (2026-12-10)

**Task** (Robin, 2026-12-10): "wenn ich den klicke auf 'join google meets'
und meeting aufnahme startet: Dann komme ich auf sokki, statt auf den neuen
Google meets tab in chrome. Letzteres wäre offensichtlich geiler – gleiches
für alle OSs und alle Meeting platformen."

## What happened (installed 0.2.143, macOS 26)

Sokki's log: reminder shown 12:57:04 UTC, "Meeting reminder: join (Meet) →
recording … in 197 ms" at 12:58:16. It was the first recording since the
update restart at 12:33, which had put the main window back (behind other
apps), so the recording pill's window was built fresh.

The system log (`log show`, local time 13:58:16–13:58:19) gives the order of
front apps (`launchservicesd … SETFRONT`):

| Time        | Front app      | Cause in the log                                                           |
| ----------- | -------------- | -------------------------------------------------------------------------- |
| before      | Chrome         | Robin was in Chrome when he clicked                                        |
| 16.881      | **Sokki**      | `SetFrontProcessWithInfo`, as a newly built Sokki window becomes visible   |
| 16.938–.984 | –              | `/usr/bin/open` (child of Sokki) asks LaunchServices to open the link      |
| 17.006      | Chrome         | the link opened                                                            |
| 17.331      | **Sokki**      | `SetManagedDisplayCurrentSpace`: macOS finished switching to the desktop with Sokki's main window |

So Sokki became active during the recording's start, macOS began switching
to the desktop that holds Sokki's main window, Chrome came forward for a
moment, and the finished desktop switch put Sokki in front again. That's
where Robin landed.

Which Sokki window made Sokki active at 16.881 is not certain from outside:
the reminder row's window went at the same moment as the pill's window
appeared. The background test (`scripts/test-popup-focus.sh`, 05.12.) found
neither activating in test mode, and the X on a row has kept the front app
since 0.2.121 (Robin confirmed 05.12.). The fix below therefore doesn't
depend on the cause, and the new log lines name it the next time.

## Background (Apple)

- Since macOS 14 activation is cooperative: "Only the active app can
  influence the activation context. It does so by yielding to an explicit
  target app before the target app activates", and "NSWorkspace
  automatically handles this for you when opening URLs or applications".
  <https://developer.apple.com/documentation/appkit/passing-control-from-one-app-to-another-with-cooperative-activation>
- `/usr/bin/open` is a separate process; Apple DTS on `open` from Terminal:
  "Terminal is the frontmost app, and it should be the _responsible code_
  for any command-line tools that you run" (macOS 26 activation failures).
  <https://developer.apple.com/forums/thread/807805>. A child of a
  background app has no such standing.

## Fix

`src-tauri/src/meeting/join_front.rs`, called from `reminder.rs`
`open_link`:

1. The link opens from inside Sokki with `NSWorkspace openURL:configuration:`
   (`activates = YES`), no longer through `tauri-plugin-opener`, which runs
   `/usr/bin/open`. If Sokki is the active app, it first yields to the app
   that handles the link (`yieldActivationToApplicationWithBundleIdentifier:`).
2. For 4 s it looks at the front app every 150 ms. Whenever Sokki is in
   front, it yields to the link's app and activates it (Sokki is the active
   app then, so macOS allows it), at most three times. Any other app in
   front counts as done, so a browser that passes the front on to Zoom or
   Teams is left alone. Platform-independent: Meet, Zoom, Teams, Webex and
   any other link.
3. Exception: "Join with screen" without Screen Recording allowed. Sokki's
   window then comes forward on purpose with the dialog (Robin's pick B,
   08.12.); the watcher stops (`video::asking_now`).
4. Log lines: the front app before the click, whether Sokki was active when
   the link opened, every hand-over with its time, and the front app after
   4 s.

Not changed: the recording still starts first (31–35 ms target, "Recording
outranks everything"); the link opens right after.

Other hosts: only macOS has the calendar reminder with "Join" (`reminder`
is `cfg(target_os = "macos")`; the Linux host `crates/sokki` has none).
`docs/design/meeting-events.md` states the rule for any host that adds one.

## Tests

- Unit tests (`join_front::tests`): Sokki in front hands over, another app
  or none is left alone, the Screen Recording dialog keeps Sokki.
- Stage test, by day: `scripts/stage/test-join-focus.sh` (2026-12-11). Runs
  on backstage's hidden display while the person works. The link opens in a
  stand-in app on the stage (`SOKKI_TEST_OPEN_WITH`, test mode only), never
  the person's browser. No focus guard: it waits for 20 s without input,
  logs every app activation, and passes when the stand-in got the link and
  was activated and Sokki wasn't activated after it. The earlier night
  version (case 4 of `scripts/night/test-popup-focus.sh`) never showed a
  reminder (a `file://` link with nobody invited is no meeting) and is gone.

  Result 2026-12-11 (Sokki Test Focus from this branch, main window open,
  Preview in front): PASS. Recording started 145 ms after the Join click;
  "Join: call opened (meet.google.com) in org.sokki.test.call in 1 ms;
  Sokki active: false"; the only activation was the stand-in's; "Join: in
  front 4006 ms after the click: org.sokki.test.call". In this run Sokki
  never became active, so the hand-over path (Sokki in front, then handing
  over) wasn't needed; the unit tests cover that step.
