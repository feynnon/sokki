# Pointing hand over the pills (2026-11-30)

**Task** (Robin, 2026-11-30): the meeting pill can be clicked now (it opens
the meeting); the cursor should show that with a pointing hand, over the
pill body and the stop button. Same for every clickable part of the
dictation pill and the dictionary pill, and nothing else.

## What was wrong

The pills had CSS `cursor: pointer`, and the meeting pill already called
`NSCursor::pointingHandCursor().set()` natively. Neither showed while
another app was in front, which is always the case for these pills.

Measured with a small probe app (`.accessory`, never active, Chrome in
front), a 40 × 40 pt panel under the mouse, then reading
`NSCursor.currentSystem`:

| Setup | Cursor after `NSCursor.pointingHand.set()` |
| --- | --- |
| plain background app (3 runs) | arrow |
| with `CGSSetConnectionProperty(cid, cid, "SetsCursorInBackground", true)` (3 runs) | pointing hand |

So macOS ignores cursor changes from a background app unless that
connection property is on. WKWebView additionally tracks the mouse only in
the key window (WebKit's `WebViewImpl` uses `NSTrackingActiveInKeyWindow`
with overlay scrollbars), and the pills never become key, so the page gets
no mouse moves: no CSS cursor, no `:hover`, no `onMouseEnter`. The meeting
pill's comment already noted the missing hover (2026-11-27).

## What Sokki does now

- `src-tauri/src/pointer.rs`: at start, Sokki turns on
  `SetsCursorInBackground` (logs `Pointer: Sokki may set the cursor while in
  the background`).
- Meeting pill: its ticker (30 Hz while recording) checks the mouse against
  the pill (the window's top 40 px) and the stop button, as before, now
  through the shared `pointer::Tracker`.
- Dictation and dictionary pill: the page sends the rects of its enabled
  buttons and of a notice it can dismiss (`data-pointer`) to the app every
  100 ms while it shows, only when they change; a 30 Hz main-thread check
  shows the hand over them. The same check tells the app when the mouse is on
  the dictionary pill's card, so the pill now holds on hover also while
  another app is in front (the page's `onMouseEnter` didn't fire then).
- About 130 ms after the mouse comes over a pill's clickable part, the log
  says which cursor macOS shows: `Pointer: over the meeting pill, macOS shows
  the pointing hand` (or `dictation`).

Private API: `CGSSetConnectionProperty` is SkyLight's; Sokki isn't in the
Mac App Store, so that's fine. If a macOS update drops it, the log line
says "SetsCursorInBackground failed" and the pills just show the arrow.

## 2026-12-01: the meeting reminder and the call question

Task (Robin, 2026-12-01): "The X does not appear on hover, because it's not
selected. I have to click on the notification first, and then the x
appears on hover." Same cause as above: the reminder window (and the call
question's) is never key, so CSS `:hover` and `cursor` don't fire while
another app is in front. The call question already got its X from the app
(`meeting-prompt-hover`); the reminder rows had nothing.

- Both pages send their buttons and rows (`pointer::pointer_areas`, one
  command for any floating window, keyed by its label) when they change
  (a `MutationObserver`, not a timer).
- Reminder: a 30 Hz main-thread check while rows show tells the page the
  row under the mouse (`meeting-reminder-hover`, its X shows) and shows the
  pointing hand over a button. The call question's check went from 10 to
  30 Hz and shows the hand too.
- The reminder window wasn't in `capabilities/default.json`, so its page
  could call app commands but `listen` was refused: no event from the app
  ever reached it. Added; the hover test failed before (no rows sent) and
  passes after (`meeting_reminder sent 8 button(s), 2 row(s)`, `mouse on
  row Some(1), hand: true`).
- Test without a person: `SOKKI_TEST_POINTER="x,y"` puts a made-up mouse in
  the hidden reminder window (`scripts/test-meeting-reminder.sh hover`);
  `tests/meeting-reminder.spec.ts` checks the page side. A real mouse over
  the real window is left for the night run (`scripts/night/test-hover-freezes.sh`
  covers the same mechanism for the pills).

## Sources

- Probe: Swift, `NSPanel` `.nonactivatingPanel` at `.statusBar` level,
  alpha 0.03, under the current mouse; not kept in the repo.
- WebKit `WebViewImpl.mm`, `trackingAreaOptions()`.
