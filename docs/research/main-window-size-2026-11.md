# Main window: default size and remembered frame (2026-11-30)

**Task** (Robin, 2026-11-30): "Whenever sokki is reinstalled, the default
size is a bit too small for me. Meetings aren't large enough. can we
increase this default size?"

## What was wrong

- The main window was always created at its minimum size, 820 × 600 points
  plus the title bar (`utils::MAIN_WINDOW_SIZE` + 100 for the sidebar,
  `src-tauri/src/lib.rs`), centred.
- Nothing saved the size or position (no `tauri-plugin-window-state`, no own
  code). Every start, so every update (the updater restarts the app) and
  every reinstall, opened it at 820 × 628 again.

## What changed

- `src-tauri/src/window_frame.rs` saves the frame (position, size, in points)
  to `window-frame.json` in the app's data folder half a second after a move
  or resize. A maximized, full-screen or minimized window isn't saved.
  Updates and reinstalls keep the data folder, so the frame survives them.
- At start the saved frame is used only if it lies on a connected screen's
  visible area (2 points slack) and isn't below the minimum. Otherwise
  (external display unplugged, screen got smaller, no file yet) the window
  opens at the default, centred.
- Default: 80 % of the visible area of the screen it opens on, at most
  1600 × 1000, at least the old minimum (820 × 628). The minimum itself is
  unchanged.

| Screen (visible area, points) | Default |
| --- | --- |
| 13" MacBook Air (1470 × 919) | 1176 × 735 |
| 14" MacBook Pro (1512 × 945) | 1210 × 756 |
| 16" MacBook Pro (1728 × 1085) | 1382 × 868 |
| 27" display (2560 × 1415) | 1600 × 1000 |

**Why these numbers.** 80 % leaves the desktop and other windows visible
around Sokki, the way macOS apps like Mail and Notes open, while giving the
meeting reader about 50 % more width than before on a laptop. Above
1600 × 1000 a transcript line gets too long to read comfortably on a large
display; whoever wants more resizes once and keeps it. Fixed numbers were
rejected: a size that's right for a 27" display doesn't fit a 13" laptop.

## Tests

- Unit: `cargo test --lib window_frame` (saved frame on a screen, on an
  unplugged second screen, too big, below the minimum, default per screen).
- App, in the background: `scripts/night/test-window-frame.sh` in its own
  test app "Sokki Test Window": a saved frame comes back, a resize is saved
  and survives a restart, a frame off every screen falls back to the default.
