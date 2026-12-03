# Crash at quit (X25), December 2026

**Date:** 2026-12-04. **Task:** Sokki crashes natively when it quits (Quit,
update restart), so macOS shows "Sokki quit unexpectedly". Find the cause,
fix it without losing data, prove it with a test.

## Cause

Report of 3 Dec 2026, 16:14 (0.2.111, update restart): main thread in
`-[NSApplication terminate:]` → `exit()` → `__cxa_finalize_ranges` →
`std::mutex::~mutex`; thread `auto-meeting` in `std::terminate` → `abort`
(SIGABRT). `exit()` runs the C++ static destructors (sherpa-onnx/onnxruntime,
ggml) while other threads still run that C++ code.

Every quit path ends in `RunEvent::Exit`: AppKit calls it from
`applicationWillTerminate:` and then `exit()`; Tauri's `app.exit` through tao,
then `exit()`. The store plugin saves all stores in its own `Exit` handler,
which runs before the app's.

## Reproduction outside the app

`crates/diarize/examples/exit_race.rs`, run by `scripts/test-exit-race.sh`:
threads compute speaker embeddings (ERes2Net, the auto-meeting model) in a
loop; after 400 ms the process leaves.

| Leaving with | Threads | Runs | SIGABRT | SIGSEGV |
|---|---|---|---|---|
| `exit()` | 1 | 50 | 5 | 0 |
| `_exit()` | 1 | 50 | 0 | 0 |
| `exit()` | 4 | 50 | 3 | 24 |
| `_exit()` | 4 | 50 | 0 | 0 |

## In the test app

`scripts/test-quit.sh` (test app, made-up voices from `say`, the
listener's speaker check running, the Quit AppleEvent 12–16 s after the
listener opened, so it lands in or near the first check):

| Leaving with | Runs | Crash reports |
|---|---|---|
| `exit()` (`SOKKI_TEST_PLAIN_EXIT`) | 80 | 0 |
| `_exit()` | 30 | 0 (30 of 30 through the new path) |

In the app the race is rare (one check of 0.7 s every 15 s, and only while
there is speech), so the app loop alone can't tell the two apart; the
reproduction above can. A recording running at quit is kept in both:
finalized, status "processing at the next launch", mic and system tracks.

## Fix

`src-tauri/src/quit.rs`: at the end of the `Exit` handler (after the
meeting is finalized, the local API stopped, hooks flushed), the app calls
`cleanup_before_exit` (drops the stores, which writes any pending
auto-save), flushes the log, and leaves with `_exit(code)`. Rust runs no
destructors at `exit()` either, so nothing Rust-side is skipped.
`app.restart()` (exit code `RESTART_EXIT_CODE`) is left to Tauri.

Rejected: stopping and joining every thread with C++ state (auto-meeting,
meeting-detect, transcription, diarization, word judge, autocorrect…)
before exiting. There are many, some block in C++ calls for seconds, and
one missed thread brings the crash back; `_exit` covers all of them.

## Sources

- `exit(3)` vs `_exit(2)`: `man 3 exit` (runs `atexit` handlers and C++
  static destructors), `man 2 _exit` (ends the process at once).
- Tauri 2.11 `App::run`: `RunEvent::Exit` → callback → `cleanup_before_exit`
  (`tauri/src/app.rs`); tauri-plugin-store 2.4 saves on `RunEvent::Exit`
  (`src/lib.rs`).
- tao 0.37 macOS `applicationWillTerminate:` → `LoopDestroyed`
  (`platform_impl/macos/app_delegate.rs`).
