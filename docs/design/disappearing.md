# Things that go away by themselves (norm, decided 30 Nov 2026)

**Everything that disappears by itself pauses while the pointer is on it.**

Robin, 30 Nov 2026: "Hovering on disappearing boxes should always freeze
the timer." (The word pill had still gone away under his mouse.) This
widens D3 in `meeting-events.md` from the meeting rows to every surface
that goes away on a timer. Same reason: WCAG 2.2.1 "Timing Adjustable"
(users can extend a time limit), and someone reading or about to click
should never lose the box under their pointer.

## The rule

- **On the surface, the time stands still.** A bar that shows the time
  stands still where it was (and turns grey on the dictionary pill).
- **When the pointer leaves, the time goes on from where it stood**, never
  from the start, and never with less than **1 s** (the grace), so the box
  doesn't vanish the moment the pointer leaves it.
- **One clock for all**: `src-tauri/src/hover_timer.rs` (surfaces Rust
  times) and `src/lib/hoverTimer.ts` (surfaces the page times). A new
  surface that goes away by itself uses one of them; don't write another
  `setTimeout` that hides something.
- **Floating windows see the mouse natively.** Sokki's pills and rows never
  become key, so their pages get no mouse moves while another app is in
  front (`docs/research/pill-pointer-2026-11.md`). The app checks the mouse
  itself: the dictation overlay through `overlay.rs`
  `start_pointer_tracking` (the page marks the card that holds with
  `data-hold`), the meeting rows through `prompt.rs` `track_hover`, the
  meeting pill and the reminder by asking `pointer::mouse_in_page`.

## Where it applies (30 Nov 2026)

| Surface | Time | Who times it |
|---|---|---|
| Dictionary pill ("… ins Wörterbuch?", typo, English, abbreviation; "kept"/"saved" with Undo) | 5 s, bar | `overlay.rs` `hold_then_hide` |
| A notice on the dictation pill | 4 s | `overlay.rs` `hold_then_hide` |
| Meeting rows top right: "Call in Zoom", "Call ended", Auto-Start | 45 s / 4 s / 20 s, bar | `meeting/prompt.rs` |
| Calendar reminder rows | until the meeting ends; a row that is no longer due stays while the pointer is on the rows | `meeting/reminder.rs` `tick` |
| Meeting pill: "No speech, nothing saved" | 4 s | `meeting/indicator.rs` `flash_no_speech` |
| Toasts in the main window (`NoticePanel`) | 8 s | `useHoverTimer` |
| The footer's "No speech, nothing saved" | 20 s | `useHoverTimer` in `RecordBar.tsx` |
| "Fixed to …" with Undo after a word fix in a meeting | 8 s | `useHoverTimer` in `FixWord.tsx` |
| "Gespeichert ✓" at a field in "Sprecher bearbeiten" (a failed save stays) | 2 s, fades | `useHoverTimer` in `SpeakerCard.tsx` |

Not covered, on purpose: a button's own label changing for a moment
("Copied", "Saved"): nothing goes away there, the button stays. The reminder
row is timed by the calendar, not by a countdown.

Tests: `tests/hover-freezes.spec.ts` (every surface, headless),
`src-tauri/src/hover_timer.rs` and `src/lib/hoverTimer.test.ts` (the clock),
`scripts/night/test-hover-freezes.sh` (the real mouse on the call row and on
a notice on the dictation pill, against the test app "Sokki Test Hover").
