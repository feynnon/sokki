# Buttons light up in the rows top right (2026-12-08)

**Task** (Robin, 8 Dec 2026, on the meeting reminder): "when I hover over
the settings button there, I see no button highlighting. Neither for
settings, nor for the main buttons - that makes the banner seem broken to
me … should apply to all such notifications." Find the cause, design four
hover/pressed versions, build the recommended one.

## Cause

The CSS had `:hover` rules (gear: 10 % white; primary: `#3567CC` →
`#2F5BB8`), but they never fired. Every row top right (calendar reminder,
"Call in Zoom", "Call beendet", "Du nimmst auf", Auto-Start) is a
non-activating panel that never becomes key, and WKWebView tracks the mouse
only in the key window (`NSTrackingActiveInKeyWindow` in WebKit's
`WebViewImpl::trackingAreaOptions`; measured 2026-11-30,
`pill-pointer-2026-11.md`). So the page gets no mouse moves while another
app is in front, which is always. The app already polled the mouse 30×/s
for the pointing hand and the row's X, but only told the page the row, not
the button. Even with `:hover` working, the primary's hover was 7 % darker,
hard to see on the blue.

Not chosen: an extra `NSTrackingArea` with `.activeAlways` on the
WKWebView. It would route `mouseMoved:` into WebKit's private event path,
which checks the key window itself in places, and it can't be tested
without a real mouse; the polling path already exists, is tested in the
background (`SOKKI_TEST_POINTER`) and covers every row.

## Fix

- `pointer::Areas::hit` returns the button's index, not just "on a
  button". `reminder.rs` `track_pointer` and `prompt.rs` `track_hover`
  send `pointer-button` (index or null) to the page when it changes.
- The page (`src/meeting-prompt/main.tsx` `useButtonHover`, once for every
  row kind) marks that button `data-hover`; `prompt.css` draws
  `[data-hover]` like `:hover`.
- Look, version A "Aufhellen" (recommended): lighter under the mouse,
  darker pressed, 0.12 s. Primary `#3D70D6` plus a 1 px 28 % white inner edge (the canvas's `#4B80E6` gave white text only 3.8:1, `tests/contrast.spec.ts`), pressed `#2B55AD`; gear,
  switch and "Beenden" a 12 % white fill; X `#5D5E65`.

## The four versions (canvas page "Offen", 8 Dec)

| | Version | Why (not) |
|---|---|---|
| A | Aufhellen: lighter, pressed darker | Like macOS buttons in dark mode; visible, calm, no new colour, nothing moves. **Empfehlung** |
| B | Ring: a light ring, fill unchanged | Very clear, but reads like keyboard focus |
| C | Leuchten: lighter plus a blue glow | Most visible; the glow spills over the row edge, playful for macOS |
| D | Zeile und Knopf: the row lightens too | Shows "time stands still", but two hover levels weaken the button's |

Robin's pick, 8 Dec 2026: "yep, A." B, C and D left the canvas; A is
photographed on "Sokki heute" (board "Knöpfe unter der Maus").

## Tests

- `tests/banner-hover.spec.ts`: for all five row kinds, each button the
  app names changes look and no other does; `null` clears it.
- `scripts/test-meeting-reminder.sh hover`: in Sokki Test, window
  off-screen and never key, a made-up mouse on the second row's screen
  half: `reminder mouse on button Some(7)` (the app found the button and
  told the page).
- A real mouse over the real window: night run
  (`scripts/night/test-hover-freezes.sh` covers the same mechanism).

## Sources

- WebKit `Source/WebKit/UIProcess/mac/WebViewImpl.mm`,
  `trackingAreaOptions()`:
  https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/mac/WebViewImpl.mm
- Apple HIG, Buttons ("a button … needs to look interactive"; hover and
  pressed states): https://developer.apple.com/design/human-interface-guidelines/buttons
