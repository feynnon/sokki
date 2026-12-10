# Dictation on a busy Mac: the old clipboard got pasted (2026-12-10)

**Task.** A user reported (to Robin, 10 Dec 2026): when his MacBook is under
heavy load, dictation "stops working" and Sokki pastes his *last clipboard*
into the window instead, most annoyingly after long dictations. Find the
path, reproduce it under CPU load, fix it so a dictation is never lost and
never replaced by old clipboard content, and send machine data with failures
to whoever opted in.

## Cause

Sokki pastes through the clipboard (`clipboard::paste_via_clipboard`): save
the clipboard, put the text on it, press ⌘V, wait `paste_delay_after_ms`
(60 ms), put the old clipboard back. ⌘V only *queues* a key event; the app in
front reads the clipboard when its event loop gets to it. On a busy Mac that
is later than 60 ms, so the app reads the restored, old clipboard. Long
dictations make it likelier: transcription and the cleanup model keep the
CPU and GPU busy right up to the paste. Same bug upstream: Handy #502.

Transcription itself never gave up: it has no timeout (it waits, the pill
shows "transcribing"), and a failed transcription already raised
`TranscriptionFailed` and kept the recording in History for a retry. The
cleanup model has a 20 s limit and then pastes the plain transcript. So "the
transcription stopped working" was the paste, not the transcription.

Upstream already had the fix as a debug switch, `reliable_paste` (Handy
#1812, `paste_tx`): put the text on the clipboard as a *promise*; macOS calls
Sokki back when an app actually reads it (`pasteboard:provideDataForType:`),
and only then is the old clipboard put back. It was off by default.

## Fix (branch `claude-r/dictation-under-load`)

- macOS always uses `paste_tx` (the switch now only matters on Windows).
- The paste thread waits for the first read (up to 12 s), holding the paste
  lock, so the pill stays on "processing" until the text is in, and the next
  paste can't swap the clipboard under a late reader.
- No read within 8 s (`RESTORE_TIMEOUT`), or the ⌘V couldn't be sent: the old
  clipboard is **not** put back. The text stays on the clipboard as plain
  text, a "Text Is on the Clipboard" notice says ⌘V, and the dictation is in
  History. Before, the timeout restored anyway, which would again hand a late
  reader the old clipboard. Pure rule with a unit test:
  `paste_tx::settle_action` (`never_restores_before_a_read`).
- Instant paste (cleanup on): an unread draft is not pasted a second time
  (a busy app may still take the first) and gives the same notice.
- `usage::dictation_problem`: with **Send error reports** on, a failed or
  unread dictation adds a `dictation_problem` event: kind, audio length,
  wait since the stop, 1-minute load average, cores, free memory % (macOS
  `kern.memorystatus_level`), thermal state 0–3. Numbers only.
- Counter (`counter/src/index.js`): relays `dictation_problem`, and adds the
  Mac model id (`Mac14,2`), cores and free disk to every report; chips with
  brackets (Intel) were dropped before. Needs `wrangler deploy` of the counter.

## Measurements

`scripts/test-paste-under-load.sh` (10 Dec 2026, MacBook Pro M1 Pro, 10
cores, 32 GB): the test app (test mode) dictates a made-up German sentence
spoken by `say` and pastes it through the real clipboard. Instead of ⌘V, a
separate process (`pbpaste`) reads the clipboard *n* ms later, as a busy app
handles ⌘V late. All 10 cores busy with `yes` (load average 47 at the start).
The clipboard held a marker before each run.

| Read after ⌘V | Before (fixed 60 ms restore) | After (waits for the read) |
|---|---|---|
| 0 ms | dictation | dictation (read 39 ms after ⌘V) |
| 300 ms | **old clipboard** | dictation (read 343 ms after) |
| 2 s | **old clipboard** | dictation (read 2,054 ms after) |
| 15 s | **old clipboard** | dictation; after 8 s "not read": text left on the clipboard, notice `PasteUnconfirmed`, `dictation_problem` recorded |

The recorded event: `{"kind":"paste_not_read","audio_s":5.2,"wait_ms":8185,"load1":199.31,"cores":10,"mem_free_pct":50,"thermal":0}`.
Normal case without load: unchanged, the app reads within tens of ms and
the old clipboard comes back ~200 ms later (quiet period).

A real ⌘V into a real app (TextEdit) under load needs the front window:
`scripts/night/test-paste-under-load.sh`, run at night on the installed Sokki
(before the fix that night, after it once released). Windows: unchanged,
still the debug switch.

Machine data (Robin, 10 Dec: "nicht nur bei Mac! Auch bei Windows und
Linux"): `machine.rs` reads model, chip, cores, memory, disk and OS version
on macOS, Windows (registry, `GlobalMemoryStatusEx`, `GetDiskFreeSpaceExW`)
and Linux (DMI product name, `/proc/cpuinfo`, `/proc/meminfo`,
`/etc/os-release`); never the computer's name or a serial. Load: load
average (macOS, Linux; Windows has none), free memory % on all three,
thermal state on macOS. Windows and Linux were type-checked by cross
compiling `machine.rs` alone, not run. The Linux host (`crates/sokki`,
Omarchy) sends no reports at all yet.

## What we get about the user today

PostHog (project 367071, HogQL, 10 Dec 2026): in 30 days only two installs
sent daily reports. Neither has a paste problem in its log lines, and none
could: the old path never knew the app read the wrong clipboard, so it
logged nothing. Install IDs are random and not shown in the app, so a user
can't be matched without sending us his ID. From the release with this fix
on, the case shows up as `dictation_problem` (kind `paste_not_read`) with the
Mac's load, for installs with Send error reports on.

## Sources

- Handy #502, "pastes the clipboard instead of the spoken text":
  https://github.com/cjpais/Handy/issues/502
- Handy #1812, receipt-sequenced paste: https://github.com/cjpais/Handy/pull/1812
- Apple, `NSPasteboard.declareTypes(_:owner:)` and lazy data
  (`pasteboard(_:provideDataForType:)`):
  https://developer.apple.com/documentation/appkit/nspasteboard/declaretypes(_:owner:)

## Decisions (10.12.2026)

- Texts OK'd by Robin: the notice "Text in der Zwischenablage" (pill, toast,
  menu bar line, list), "Dein Computer" in the share sheet, "Computer" instead
  of "Mac" in it, and the privacy page line (Website-OK).
- Machine data on macOS, Windows and Linux, not only Mac (Robin's comment).
- "Diagnose kopieren" button: not built. Failed dictations now arrive in the
  error reports with load figures, so no user has to copy anything.
- The menu bar's notice line opened an empty window since the footer went
  (23.11.); it now opens the list of notices.
