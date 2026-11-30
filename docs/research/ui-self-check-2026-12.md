# UI self-check: screenshot diff and design-norm lint (30 Nov 2026)

**Task** (Robin, 30.11.2026, an idea from a video: "the interface tests
itself: screenshot, compare to the spec, fix, loop until the completion check
passes"; "the design reviews itself against the system: token drift"): a
check every UI agent runs before handover that catches drift by itself. The
case behind it: on 30.11. every full-app board on the design canvas still
showed the sidebar from before 0.2.60.

**Built**

- `scripts/ui-check.sh`: runs the headless fake-app tests (made-up data,
  `PW_PORT` default 1439, refuses 1420), builds the board pictures with
  `scripts/canvas_boards.py` and compares every board in
  `docs/canvas-boards.json` with the picture the canvas shows
  (`scripts/ui-diff.ts`; pixels compared in headless Chromium, no new
  dependency). Per board: unchanged, CHANGED (share of pixels whose channels
  move by more than 24/255, plus a diff PNG: the new picture in grey, what
  changed in red), MISSING (no screenshot) or NEW (not on the canvas).
  A board counts as changed above 0.05 % of its pixels. Reports, never
  blocks. Output goes to `$SOKKI_EVALS/runs/ui-check/<time>/`.
- Baseline: `~/.cache/sokki/canvas-baseline/project/shots/` (or
  `$SOKKI_CANVAS_BASELINE`), the canvas's own pictures. Filled on 30.11.
  from canvas version 1796077659-5540 (93 pictures, Artifact tool `read`
  with the paths `scripts/ui-check.sh --paths` prints). After a publish,
  `scripts/ui-check.sh --accept <canvas-shots out-dir>`.
- Boards that change on every run carry `"volatile"` in
  `docs/canvas-boards.json` and count only above 5 %. Seven, found by
  comparing two runs on the same commit: the made-up meetings and the
  reminder take their times from the real clock ("Erinnerung vor dem
  Meeting", "Notizen-Aufnahme", "Wort-korrigieren", "S-Sprecher-merken"), the
  level bars move ("Live-Panel-Aufraeumen"), a highlight is still fading
  ("Kalender-A-Eigene-Gruppe"), the drawn demo animates ("Setup-AllSet").
  **Gap:** a small real change on these seven (like the sidebar's new entry,
  ~0.2 %) is not flagged. Freezing the clock in their specs
  (`page.clock.setFixedTime`) and waiting out the highlight would make them
  exact; not done here.
- Two specs took their picture mid-transition and now pass
  `animations: "disabled"` (`pill-open-meeting.spec.ts` pill hover,
  `abbreviations.spec.ts` edit word): 3 of 3 runs byte-identical after.
- `bun run check:design` (`scripts/check-design.ts`, also run by
  `bun run lint`): the rules of `docs/design/` that code can check, warnings
  only. `design-ok: <reason>` on a line or the line above allows a hit.

**Self-test.** The diff against its own output: 63 of 63 unchanged. Two
full runs on the same commit, compared with each other: 63 of 63 unchanged
(before the volatile marks and the two spec fixes: 59 of 63).

## Results on meetings 523cfa8a (30.11.2026)

Playwright: 229 passed, 21 skipped, 1.6–2.3 min (2 workers); the whole
check about 2 min. Diff and lint without the tests: 14 s.

| Screenshot diff | Boards                                       |
| --------------- | -------------------------------------------- |
| unchanged       | 26 (7 of them volatile, 0.10 %–0.43 % moved) |
| CHANGED         | 37 (0.08 %–2.65 % of pixels, median 0.21 %)  |
| MISSING         | 0                                            |
| NEW             | 0                                            |

The 37 changed boards are real drift, not noise: every full-app board lacks
the sidebar's "Coach" entry (shipped after the last canvas publish);
"Pille-oeffnet-Meeting" (2.65 %) was photographed mid-fade for the canvas.
Same kind of drift as on 30.11.; the canvas needs a republish (release
manager, `scripts/canvas-shots.sh`).

| Lint rule                                                            | Source                                      | Hits                                                                                                                                                                                         |
| -------------------------------------------------------------------- | ------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `kbd-by-hand`: a `<kbd>` other than `Kbd`                            | `shortcuts.md` rule 3                       | 2 (`meeting-prompt/main.tsx`: no Tailwind there, the copy is allowed by `shortcuts.md`; the word pill's `wkb`, named in `shortcuts.md`)                                                      |
| `shortcut-glyphs-typed`: ⌘⌥⌃⇧ typed into code with no Linux spelling | `shortcuts.md` rule 4                       | 3 (`Sidebar.tsx` shows "Ctrl K" on Linux, rule 4 says "Ctrl+K"; the word pill's "⌃⌥W"/"⌃⌥E", macOS-only today)                                                                               |
| `color-literal`: hex or `rgb()` in a component                       | `theme.css`                                 | 18 (onboarding demo drawings 6, `MilestoneCard` canvas 5, others 7, among them `FixWord.tsx`'s fallback to a `--color-success` token that doesn't exist and `Sidebar.tsx`'s `#db61a2` hover) |
| `tailwind-palette`: `text-red-500`, `bg-amber-400` …                 | `theme.css` (moss / warning / error tokens) | 25 (error and status text in settings: red 16, amber 6, emerald 3)                                                                                                                           |
| `hide-timer-by-hand`: a `setTimeout` that hides a surface            | `disappearing.md`                           | 1 (`UpdateChecker.tsx`: "Up to date" goes after 3 s, the pointer doesn't hold it)                                                                                                            |
| **Total**                                                            |                                             | **49**                                                                                                                                                                                       |

Rules not made: the meeting-events wording ("Beenden", not "Stoppen")
can't be told apart from media "Stopp" in the strings without a person;
row sizes and positions live in Rust and the prompt page and are covered by
the screenshots.

Sources: `docs/design/shortcuts.md`, `docs/design/disappearing.md`,
`docs/design/meeting-events.md`, `src/styles/theme.css`,
`docs/design-canvas.md`.
