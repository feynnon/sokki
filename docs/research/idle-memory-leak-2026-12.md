# Idle memory leak: the app quit right after a meeting stopped (18 Dec 2026)

**Task.** Robin, 18 Dec 2026: Sokki "always seems to crash right after the
recording ended". Find the real cause from the logs and fix it, without
raising memguard's 6 GB limit; measure peak memory before and after.

**What happened.** A 27-minute Teams meeting stopped at 09:54:25 UTC; three
seconds later memguard logged "the app grew to 6.6 GB of memory while this
meeting was being processed (stage: waiting)" and quit the app (KNOWN_ISSUES
R13 is why the guard exists). At 09:10 it had already logged 6.0 GB "with no
meeting processing". Processing itself adds well under 1 GB (two decoded
tracks of 27 min are ~200 MB; models run in worker processes). The base was
the problem.

## Finding the leak

| Step | Tool | Result |
|---|---|---|
| Footprint of the freshly restarted app, every minute | `footprint <pid>` | +8.2–8.5 MB a minute, steady, idle, all in MALLOC_SMALL (109 → 269 MB in 19 min) |
| What the small allocations are | `heap <pid>` after 9 min | 77 145 × `Swift._ContiguousArrayStorage<String>` (640 B) + as many `SwiftDeferredNSArray` and `BridgingBufferStorage`: arrays of ~36 strings, ~76 MB. The Mac has 35 preferred languages |
| Who makes them | `sample <pid> 5` | thread `auto-meeting` → `CFLocaleCopyPreferredLanguages` → `NSLocale._preferredLanguagesForCurrentUser` |
| Why | code | `auto.rs` read the settings for every audio chunk (`enabled()`, `Timing::from_settings`), ~140 times a second. `get_settings` builds the defaults each time; `default_app_language` calls `tauri_plugin_os::locale()` (sys-locale → CFLocale). Foundation hands back an autoreleased Swift array; a Rust thread's pool never drains, so each read left ~1 KB for good |

140 reads/s × ~1 KB ≈ 8.4 MB a minute ≈ 0.5 GB an hour: 6 GB after ~12 h of
uptime. Any meeting that stops after that is killed by memguard, which is
why it looked like "always".

Ruled out on the way: the speaker embedder auto-meeting runs every ~16 s
(sherpa-onnx, 600 pieces of 1–15 s: 307 → 338 MB, then flat); the full
decode of both tracks at the stop (~100 MB a track).

## Fix

- `settings::default_app_language` reads the locale once (`OnceLock`, inside
  an autorelease pool; a failed read is tried again, not kept).
- The auto-meeting listener reads the settings 4 times a second, not per chunk,
  and reads the switch once more right before a start.
- The journal's `bundle_id` and autocorrect's `front_app`/`front_app_name`
  (NSWorkspace / NSRunningApplication, polled on long-lived threads), the
  NSSpellChecker calls (word judge, dictionary) and meeting-chat's `app_pid`
  run in an autorelease pool. `heap` also showed ~4 000
  `NSRunningApplication` objects after 9 min; the pool frees those too.
- Regression test `settings::tests::building_the_defaults_leaks_no_memory`:
  20 000 builds on a pool-less thread, measured in a process of its own (the
  test binary starts itself with only the probe, so parallel tests can't move
  the footprint). Old code: +19 MB, fails; new: +0.16 MB, passes (3 of 3
  runs of the whole suite).

## Measurements (made-up audio, test app, Apple M1 Pro)

| Scenario | Before (`meetings` e5ce54e6d) | After |
|---|---|---|
| Installed 0.2.169, idle, 19 min | +8.2 MB/min | – |
| Auto meeting listening 12 min to a voice it doesn't know (44 speaker checks, no start in both) | 335 → 386 MB, +4 MB every 30 s between drops | 277 → 282 MB, flat |
| 10-min meeting (`scripts/test-meeting.sh`, freshly started app), peak / note ready after the stop | 1076 MB / 12.7 s | 1051 MB / 12.9 s |
| Robin's 27-min meeting, app up ~12 h | 6.6 GB at the stop, memguard quit | base stays ~0.1–0.3 GB, so ~1 GB peak (as above) |

A freshly started app peaks the same before and after: the leak needs hours
to matter. What changes is that the base no longer grows, so a meeting
stopped after a day peaks where one stopped after a minute does.

Headless log filter, end to end (`scripts/sokki transcribe` of a made-up
20 s WAV against each test app): before 58 lines in the log per run, after
0; the same 55 words transcribed.

## Logs rotating every 7 minutes

Not the app: `sokki transcribe` runs the app binary headless, and a batch
script transcribing 2-minute pieces three at a time wrote ~70 startup lines
per piece into the app's `sokki.log`. Several processes rotating one file
also left 1–8 KB files and `.bak` copies. Headless runs now write only
warnings and errors to the log file (all lines with `--debug`).

Sources: `~/Library/Logs/org.sokki.app/` (18 Dec), `heap(1)`, `footprint(1)`,
`sample(1)`; objc2 `autoreleasepool`
(https://docs.rs/objc2/latest/objc2/rc/fn.autoreleasepool.html); Apple,
"Using Autorelease Pool Blocks": threads not created by Cocoa must create
their own pool
(https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/MemoryMgmt/Articles/mmAutoreleasePools.html).
