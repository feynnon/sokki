# Sokki on Omarchy like Superwhisper: building "Proven" (Dec 2026)

Task (Robin, 16 Dec 2026), approving the plan in
`omarchy-ready-2026-12.md` ("Superwhisper photographed: Proven, Better,
New"): "Ok, mach das alles bitte!" That covers the plan, the videos on
sokki.org/omarchy, and submitting Sokki to Omarchy.

## How Superwhisper does it on Omarchy (sources 1–3)

- Package `superwhisper-bin` (Omarchy's own repo) needs `gtk4-layer-shell`,
  `python-gobject`, `foot` and `wl-clipboard`; `fcitx5` is optional, to
  "insert dictation directly through the input method" (an addon it ships).
  So: the edge glow and pill are GTK4 layer-shell windows, the settings
  window is a TUI in foot (its own font `SuperwhisperTUI.ttf`), and text goes
  in through fcitx5 where it runs, else the clipboard.
- Its first profile sets `toggleRecordingShortcut: Alt+Space`, no push to
  talk of its own (Omarchy's Right Alt calls `superwhisper start/stop`), and
  `cancelRecordingShortcut: Escape`.
- Its bar panel is an Omarchy shell plugin placed in the bar's `tray`
  section (`omarchy-shell shell putBarWidget superwhisper.panel
  '{"section":"tray"}'`); that is why it sits behind the tray's "‹".
- It links an agent skill into `~/.agents/skills`, `~/.claude/skills`,
  `~/.codex/skills`, `~/.pi/agent/skills`.

## What Sokki does (built 16–17 Dec)

| Proven | Sokki | Why this way |
|---|---|---|
| Paste instead of typing | `dictation.output = "paste"` (new default; files from before the `indicator` setting switch from "type"): `omarchy-clipboard-paste-text --universal TEXT`, i.e. Omarchy's own Super + V (Ctrl+V, Ctrl+Shift+V in terminals, sent by Hyprland, reaches panels too); elsewhere wl-copy (clipboard and primary) + Shift+Insert | Omarchy's paste is what its users know; its clipboard history keeps the dictation as with any paste (source 4). fcitx5 commit like Superwhisper needs an fcitx5 addon (C++): later, after measuring |
| Escape cancels | daemon binds Escape in Hyprland only while a dictation runs: `hyprctl eval 'SOKKI_DICTATION_ESCAPE = hl.bind("Escape", hl.dsp.exec_cmd("sokki dictation cancel"), { non_consuming = true, … })'`, removed by its handle after; skipped if a bare Escape is bound | non-consuming: the key still reaches the window, so a bind left by a crash breaks nothing (the daemon also removes it at start). Hyprland 0.57 Lua binds (source 5). Syntax not yet checked in the VM |
| Edge glow / pill | `Glow.qml` in Sokki's shell plugin: Omarchy's `OverlayWindow` (as its OSD: no keyboard, empty input region), accent colour; `dictation.indicator = "glow" \| "pill" \| "off"`, sent in the daemon state | inside the shell Omarchy already runs; no GTK in Sokki |
| History, usage | `~/.local/share/sokki/history.db` (mode 600), the Mac app's `transcription_history` table, so `sokki search`, `sokki get d:<id>` and MCP find Linux dictations; `sokki history [-n N] [--json]`, `history delete ID`, `history clear`, `sokki usage [--json]`; `dictation.history = false` keeps none | time saved = words at 52 words a minute (source 6) minus the speaking |
| Timing | log line per dictation: audio length, ms from stop to text, speech model ms, paste ms | measure before tuning (OM26) |
| Tray icon, panel (17 Dec) | the bar's microphone is always there (dimmed while the service is down); its panel lists the last three dictations (Enter or a click copies one, Super + V pastes it), recent notes and "Settings" | Superwhisper's tray icon and panel; the meeting prompt and recording dot stay where they were, next to the clock |

## VM test, 18 Dec 2026 (Omarchy 4.6.1, Hyprland 0.57.2, 4 GB, software rendering)

Task: run the branch in the test VM; measure Sokki against Superwhisper on
the same recording (OM26). Made-up TTS recordings only.

- Esc: the Lua bind works as written (`hyprctl eval` answers `ok`, rc 0;
  `error: …`, rc 7, on a bad script). A real Esc cancelled both a CLI and an
  Omarchy-dispatched dictation; nothing was pasted; the bind was gone after.
- Paste: lands at a foot prompt as a bracketed paste and in a Chromium
  textarea.
- Timing, `sw-dictation.wav` (7.7 s), stop → clipboard, 3 runs each:

  | | run 1 | run 2 | run 3 |
  |---|---|---|---|
  | Sokki (local Parakeet, CPU) | 0.57 s | 0.55 s | 0.48 s |
  | Superwhisper 1.4.1 (cloud, free tier, `sv-1` + cleanup `sl-1`) | 0.80 s | 0.49 s | 0.45 s |

  Sokki's log: text out 616–714 ms after the stop, speech model 437–534 ms,
  paste ~180 ms. Superwhisper's own figures: 430–767 ms release to text.
  Superwhisper offline was not possible (it needs 12 GB for local models).
  So on this machine local Sokki is as fast as Superwhisper's cloud; the
  10.6 s of 14 Dec was typing letter by letter (OM26).
- Superwhisper binds Esc once, permanently while it is the engine, from
  `~/.config/superwhisper/shortcuts.lua`: `hl.bind("Escape", <lua fn>,
  {non_consuming=true, ignore_mods=true})`, which writes to a pipe of its
  running `shortcut-bridge` (no process per key). fcitx5 runs, with its
  addon; these runs still delivered by paste.
- Its glow is about 200 px tall and rises up the side edges; Sokki's first
  glow (9 % of the height) was barely visible over a dark window, so it is
  now 18 % with side edges. Seen in the VM (second run, 18 Dec): clearly
  visible over a dark window, a blue tint over a bright wallpaper, still
  dimmer than Superwhisper's; the side glows fade only upwards, so they
  have a hard inner edge (next: a radial glow from each bottom corner).
- Found: Vocabulary reaches summaries only (OM27); dictations in a row run
  together, the clipboard is not restored (OM28); fixed on the branch:
  "time saved" rounded differently in CLI and window, cut history rows had
  no ellipsis, three date formats, no log line on cancel.

## Second review, 18 Dec 2026 (VM rerun of the fixes)

Task: fix the second review's findings on this branch and check each in
the VM (same setup as above, `vm-share/review-check.sh`).

| Check | Result |
| --- | --- |
| Escape bind after 5 back-to-back start + cancel | 0 binds left (the hyprctl calls now run in order on one thread) |
| Escape bind while listening, then `systemctl --user stop sokki` | 1 while listening, 0 right after the stop (the stop waits for the unbind) |
| A dictation after the changes | pasted, 0.52 s from stop to clipboard; no bind left |
| Language changed in the file + `sokki reload` | log "Dictation language: de", then "automatic"; no restart |
| A pre-`indicator` `sokki.toml` with comments, `output = "type"` | one line changed to `"paste"`, `indicator = "glow"` added, comments and order kept |
| `sokki doctor` wtype line | none inside Hyprland on 4.6.1; shown without Hyprland (Shift+Insert needs it) |
| Shell log | one binding-loop warning on `scaleReady` inside Omarchy's own `OverlayWindow.qml` (its bar logs the same kind); nothing from Sokki's files |

Also fixed without a VM check: `--no-settings` reaching
`sokki-omarchy-setup` (which rejects unknown flags), the panel's keyboard
cursor reaching hidden dictation rows, a paste repeated with Shift+Insert
after the Omarchy helper failed late, a missing model leaving Escape bound,
and paste without wtype now copying with a notification as "type" does.
Saving from `sokki settings` writes only changed values into the existing
file (comments, order and deleted lines kept; unit test).

Second round (same day, review of the fixes): paste and the history write
moved off the service's loop (a meeting's start or stop never waits for
them; the state turns idle once both are done, so the bar's list already
holds the dictation); the settings window writes only what it changed
since it read the file (an edit made meanwhile stays), in one step (new
file renamed over the old, a symlink stays one); an Escape bound only in a
submap no longer stops Escape from cancelling; the installer's settings
step tests that the terminal opens (`-r /dev/tty` said yes over `ssh`
without `-t`); Setup > Config > Sokki falls back to the editor without
`omarchy-launch-tui`. VM rerun: all checks above again green; three
dictations of the same recording in a row reached the clipboard 0.33,
0.35 and 0.33 s after the stop (speech model 286–311 ms, paste 177–183 ms
on its own thread); the first one after a service restart took 0.75 s
(speech model 690 ms, the model loading while it listened).

Third round: the one-time upgrade is keyed on a `config_version = 1`
line it adds (and new files carry), no longer on a missing `indicator`,
which a file this version writes could also lack; Escape while the text is
being pasted no longer counts as a cancel; the history stores the time up
to the pasted text; history.db is created mode 600 and deletes overwrite
the text (`secure_delete`); durations round before picking the unit; the
bar refreshes its list once more when a dictation ends during a refresh.
VM rerun: every check above green again; clipboard 0.56 s after the stop
(first after the restart), then 0.33 and 0.36 s.

Fourth round: the paste waits at most 20 s (a hung paste tool no longer
leaves dictation stuck in "transcribing"); the service's stop waits up to
3 s for a paste under way, so its history row and hook event aren't lost;
turning "Esc cancels" off mid-dictation unbinds at once; a dictation
starting with "-" skips Omarchy's helper. VM rerun: all checks green;
0.31 and 0.31 s in steady state. The first dictation after a service start
is slower every time (0.75, 0.56, 1.05 s across the four reruns; the
speech model's first run took 506–990 ms against ~300 ms later), as the
model warms up on its first use.

Fifth and sixth rounds: the Mac app's local API built the shared `State`
without the new `indicator` field (it didn't compile; `cargo check
src-tauri` green since); a sokki.toml broken by hand is never replaced on
save; the one-time upgrade runs only when the service starts, so reading
the settings never writes them; a panic in the paste thread still frees
dictation (a drop guard reports it); the daemon's tests never reach a live
Hyprland. VM rerun: all checks green, the upgrade happens on the service's
restart; 0.90 s for the first dictation, then 0.44 and 0.43 s.

## Next (in this order)

1. Container build + tests (`crates/sokki`: history, config upgrade, output
   escape/paste tests), then the VM: Escape bind syntax, glow and pill
   look, paste into Alacritty and Chromium, the timing log against
   Superwhisper on the same recording (OM26).
2. Bar icon always visible (`Widget.qml` hides it while idle) and the
   panel: last dictation, history, language, microphone, settings.
3. `sokki settings`: a TUI in a floating terminal (tabs Settings,
   Vocabulary, History, Usage), opened after setup and by Setup › Config ›
   Sokki instead of the TOML; `sokki config get|set` behind it. "?" keys:
   report issue, docs, changelog, update, version.
4. Re-film the videos with the new look; the sokki.org/omarchy page; the
   Omarchy submission (omarchy-pkgs `sokki-bin`, basecamp/omarchy dictation
   backend) once released.

## Sources

1. `superwhisper-bin` PKGBUILD and `setup-user`: https://github.com/omacom/omarchy-pkgs/tree/HEAD/pkgbuilds/superwhisper-bin
2. `bin/omarchy-dictation-superwhisper`, `bin/omarchy-dictation`, `bin/omarchy-dictation-use`, `default/hypr/bindings/dictation.lua`, v4.6.1: https://github.com/basecamp/omarchy/tree/v4.6.1
3. Omarchy shell plugins (kinds, `OverlayWindow`, the OSD plugin): https://github.com/basecamp/omarchy/blob/v4.6.1/docs/omarchy-shell.md, `shell/Ui/OverlayWindow.qml`, `shell/plugins/osd/Osd.qml`
4. `default/hypr/bindings/clipboard.lua` (`o.universal_paste`), `bin/omarchy-clipboard-paste-text`, manual "Unified Clipboard & History", v4.6.1
5. Hyprland 0.57 binds (Lua `hl.bind`, `hl.unbind`, flags): https://wiki.hypr.land/0.57.0/configuring/core/binds/
6. Dhakal et al., CHI 2018, 168,000 typists, 52 words a minute on average: https://aalto.fi/en/news/the-traits-of-fast-typists-discovered-by-analysing-136-million-keystrokes
