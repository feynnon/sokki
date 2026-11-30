# Call prompt and call end (2026-11-27)

**Task** (Robin, 2026-11-27): in a Slack huddle Sokki did not offer to
record; and after leaving a Google Meet the recording kept running. Find
why from the logs, fix both, test without a person.

## Prompt missing

- Source: `~/Library/Logs/org.sokki.app/` from 2026-11-24 to 2026-11-27 (0.2.30).
- After every launch only the first detected call got the prompt (24.11.
  Slack, 25.11. Zoom, 27.11. Chrome 09:37); every later one logged
  `Meeting prompt could not be shown: a webview with label meeting_prompt
  already exists`: 12 calls missed (1 on 24.11., 3 on 25.11., 1 on 26.11.,
  7 on 27.11.).
- Cause: the app-wide close handler (`lib.rs`) turns a close into a hide;
  the prompt's hidden window kept its label. Fix: destroy it (`meeting/prompt.rs`).
- Test: `scripts/test-meeting-prompt.sh` (4 prompts in a row, hidden
  window, test app): 1/4 shown before, 4/4 after.

## Recording runs on after the call

- The call-end stop existed only for recordings started from the prompt.
  Because of the missing prompt, both of today's calls were started by hand
  in Sokki and ran on:

  | Call (2026-11-27, local time) | Watcher "Ended" | Stopped by hand | Late by |
  |---|---|---|---|
  | Slack huddle, 10:08–10:25 | 10:24:59 | 10:25:48 | 49 s |
  | Google Meet in Chrome, 11:00–11:39 | 11:38:32 | 11:39:55 | 83 s |

- "Ended" comes 20 s after the app lets go of the mic (`end_after`,
  `crates/meeting-detect/src/watcher.rs`), so a reconnect or a Meet tab
  switch doesn't end the call. Then the "call ended" window (Keep recording /
  Stop) waits 20 s and stops without an answer: about 40 s from leaving to
  stopped, one click keeps it. Not tuned on real reconnects yet: today's
  logs hold no reconnect within a call (gaps between Chrome calls were 32 s
  and more, and each was a separate call).
- Fix: any recording that starts while a call is detected belongs to that
  call (`meeting/detect.rs`, `recording_started`). One started before the
  call keeps running (it may be an in-person meeting).
- Test: `scripts/test-call-end.sh` (simulated Zoom call, test app). Before:
  started by hand, still recording 30 s after the end. After: hand and
  prompt stop 20.2 s after "Ended"; "Keep recording" keeps it.

## Designs not picked (removed from the canvas, 29 Nov 2026)

Robin (27 Nov 2026): "Da muss unbedingt unser Icon rein, und sokki mit Namen, sonst checkt man das nicht!" Built 1 (sender line with Sokki's mark and name, like a macOS notification; 0.2.35). Not picked: 2 (large app icon), 3 (header line with the name), 4 ("Sokki fragt …" as the title). A smaller call window (Popup-Klein, Popup-Familie) is still open on the canvas.

## Recording still stops too late (2026-11-30)

**Task** (Robin, 2026-11-30, 0.2.60): two calls that Sokki was meant to
stop with the call were stopped by hand. Find out how long they ran on,
whether Sokki keeps the call app's mic busy, and make the stop come within a
few seconds.

Sources: `~/Library/Logs/org.sokki.app/sokki.log` (UTC), the meetings'
`system.flac` and `mic.flac` (RMS per second over the last 40 s, ffmpeg
`astats`; numbers only).

| Call | Call audio ended | App let go of the mic | Stopped by hand | Watcher `Ended` | Stop as designed |
|---|---|---|---|---|---|
| Google Meet in Chrome | 09:52:42 (exact zeros) | ≈09:52:43 | 09:52:57 (+14 s) | 09:53:04 | ≈09:53:24 (+41 s) |
| Slack huddle | 09:58:38 (exact zeros) | ≈09:58:39 | 09:58:42 (+4 s) | 09:58:59 | ≈09:59:19 (+41 s) |

- "Let go of the mic" = first sighting + `after` from the `Ended` line
  (Chrome 6746.5 s, Slack 334.9 s), within one 2 s poll.
- Audio: Meet's system track had speech until 14 s before the hand stop,
  then 7 s of exact zeros, then only a low tail (−78 to −110 dB, one second
  at −30 dB while the Slack huddle came in); the mic was quiet (−55 to
  −65 dB) for those 14 s. Slack: speech until 3–4 s before the hand stop,
  then exact zeros.
- Sokki doesn't keep the call app's mic busy: detection is per process
  (Sokki's own pid excluded), and both apps let go of the mic while Sokki
  still recorded. The always-on auto-meeting mic is Sokki's process too.
- Meet in Chrome lets go of the mic within about a second of leaving, with
  the tab still open (its title changed at 09:52:44). Slack lets go when
  the huddle is left.
- So detection worked; the design was too slow. Nothing showed for the
  first 20 s (`end_after`), then the "call ended" window waited 20 s more.
  Robin stopped by hand long before.

**Fix:** the watcher reports `Released` on the first poll without the mic
and `Resumed` if the app takes it back within `end_after`
(`crates/meeting-detect/src/watcher.rs`). During a call it polls every
0.5 s (`active_poll_interval`; only the mic clients, no window titles), so
the end shows within 0.5 s. On `Released` the "call ended" window comes at
once: "Sokki stops in 4 s", counting down with a draining bar, and Sokki
stops after 4 s (`END_ASK`, `meeting/detect.rs`); "Keep recording" keeps
it, `Resumed` withdraws the window. Leaving to stopped: ≤ 4.5 s. A call
that takes the mic back after Sokki stopped is asked about again ("record
this call?"). Every end that doesn't stop says why in the log
(`no stop: nothing records`, `… belongs to no call …`, `… belongs to the …
call`).

Design: Robin (2026-11-30) asked for exactly this ("Direkt nach Stopp des
calls (gerne Max 1s Latenz) … Sokki stoppt in 4s ... zählt runter und
timer läuft runter"). A first version (2 s poll, 8 s without a countdown)
was dropped for it. 0.2.66 shipped the countdown in the old large window.

The card's look, four versions on the canvas in the style of the reminder
row (30.11.): Robin picked 1, the reminder's row with "Call beendet ·
Sokki stoppt in 4 s", a draining bar, "Beenden" and "Weiter aufnehmen";
after "Weiter aufnehmen" the row says "Aufnahme läuft weiter" for 1.5 s.
Not picked: 2 (a number in a ring where Sokki's mark sits, one button:
loses the sender), 3 (the button drains as the timer: can look disabled),
4 (the recording pill grows instead of a card: easy to miss at the bottom).

Not tuned on real reconnects yet: the logs still hold none within a call.
Tests: `scripts/test-call-end.sh` (hand, prompt, keep, resume), `tests/call-ended.spec.ts` (countdown, bar, keep).
