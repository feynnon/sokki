# A click on a popup must leave the app in front alone (2026-12-05)

**Task** (Robin, 2026-12-05): "wenn ein Meeting aufpoppt, ich das x klicke,
also weg damit (weil nichts zum aufnehmen), dann ist sokki danach offen. Das
sollte nicht passieren, ich will dann einfach weitermachen."

## Cause

The meeting rows were plain windows (`focused(false)`,
`accept_first_mouse(true)`). Neither keeps a click from activating the app.
Sokki became the active app; when the row's window went, macOS made Sokki's
next window key, the main window, and brought it forward. With the main
window closed Sokki was still the active app, so the keyboard had left the
person's app.

Log, 0.2.120: reminder shown 09:12:52 right after the install's restart
(which had put the main window up), pointer on the row 09:13:16, "Meeting
reminder closed" 09:13:17. A first close the same morning at 08:57:06 left no
trace of focus either way: the log doesn't record the front app.

## Measured: which windows keep the front app in front

The window server's tag `kCGSPreventsActivationTagBit` (1 << 16), read with
`CGSGetWindowTags`; macOS 26.7.3, probe app with fully transparent windows,
and `scripts/window-tags.swift` on running apps.

| Window                                                                           | Tag set |
| -------------------------------------------------------------------------------- | ------- |
| plain `NSWindow`                                                                 | no      |
| `NSPanel` created with `.nonactivatingPanel`                                     | yes     |
| `NSWindow` turned into a panel, style set afterwards (what `tauri-nspanel` does) | no      |
| the same, plus `_setPreventsActivation:YES`                                      | yes     |

Before the fix, read from the running apps: reminder row (488 × 108) no, call
question (488 × 108) no, dictation pill (`tauri-nspanel`) no, in a test app
built 2026-12-01 and in the installed 0.2.120.

That AppKit sets the tag only at a panel's creation, not in `setStyleMask:`,
is also reported by P. Zakharchenko,
<https://philz.blog/nspanel-nonactivating-style-mask-flag/> (30 Mar 2025,
FB16484811), with the same remedy.

## Fix

`src-tauri/src/floating.rs` `keep_focus`: every floating window (reminder,
call question, call ended, Auto-Start card, recording pill, dictation pill)
becomes a non-activating panel that can't become key, and the tag is set and
read back (a warning in the log if a macOS update drops the private call).
The gear and a click on the recording pill's body still open Sokki: they ask
for the main window themselves. Since macOS 14 activation is a request that
the system grants more readily after a person's click, so those two need the
real click of the night run.

Not tried: hiding Sokki or handing focus back after the close. The main
window would already have come forward.

## Two things the first version got wrong (same day, test app)

- **Abort on closing a row.** Taking down a window whose class had been
  swapped ended the app ("Rust cannot catch foreign exceptions", two crash
  reports). Inferred: WebKit's key-value observing lives in the window's
  class. `floating::destroy` puts the old class back first; no crash report
  in any run since. The first test script said "ok" for those runs, so it
  now checks that each case ran to its end and that no crash report appeared.
- **The dictation pill's tag didn't always arrive** when set once at launch,
  while the pill is hidden: a warning after 1 s in most starts, and still
  after 30 s (set again every 2 s) in 2 starts. Now it is set at every show,
  and the tag arrives with the main thread's next turn of the run loop, which
  is why the read-back waits up to 30 s. All these misses were seen while the
  screen was locked or the display asleep; with it unlocked, 4 of 4 runs of
  the dictation case passed. One locked-screen start with the pill set at
  show also missed (1 of 5 locked starts of that case); nothing can click it
  then, and the next show sets it again.

## The restart after an update

Same complaint, second path: every update or release install ended with the
main window on screen.

- Without the menu bar icon (`show_tray_icon: false`) Sokki shows the window
  at every start, and ignored the daily update's `--start-hidden`.
- The daily update restarted with `open -a` (brings the app to the front);
  `scripts/install-release.sh` too.
- `open -g` alone doesn't help: the window was still shown (log of the
  0.2.120 install, 09:12:52).

Fix: Sokki notes at quit whether the window was open and in front
(`window-at-quit.json`). A **different version starting within 120 s** of
that is an update: closed stays closed, open comes back behind
(`orderBack`), in front comes back in front. Anything else is a normal start.
Both restarts nobody asked for now use `open -g`. The first update to a
version with this still opens the window once, because the old version writes
no note.

## Tests

- `scripts/test-popup-focus.sh` (background): tags of every floating window
  in a test app (the dictation pill shown off-screen with
  `SOKKI_TEST_PILL=1`), the front app, a quit with a row or pill up, and the
  four restart cases. All passed 2026-12-05 11:10 (screen unlocked), as did
  `test-meeting-reminder.sh` and `test-meeting-prompt.sh`.
- With the display asleep the window server reports sizes about a tenth
  smaller (488 × 108 read as 440 × 99), so the script matches ranges.
- `scripts/night/test-popup-focus.sh` (night run): real clicks on the X of
  both rows and on the pill's stop, TextEdit must stay in front.
- 2026-12-05 evening: Robin confirmed that it works (released in 0.2.121).
  The scripted real-click night run was cancelled and has not run; the script
  stays for later checks.
