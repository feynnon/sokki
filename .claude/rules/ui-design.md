---
paths:
  - "src/**"
  - "website/**"
  - "docs/design/**"
  - "docs/design-canvas.md"
  - "docs/canvas-boards.json"
  - "tests/**/*.spec.ts"
---

# UI design: norms and the design canvas

## Design norms

UI work follows `docs/design/` (index: `docs/design/README.md`): how shortcuts show (`shortcuts.md`), how meeting events show (`meeting-events.md`), one logo (`logo.md`), fixes in place (`fix-in-place.md`). That is Sokki's design (Robin, 2026-11-30: "sicherstellen, dass das alle zukünftigen agents wissen, dass das unser design ist"). Read the file before designing or changing a surface it covers. To depart from it, show Robin four versions; once he picks, update the file in the same commit, with the decision and its date.

Every new screen design comes as four versions side by side; name your pick and why in one line and mark it "Empfehlung". Each version shows the whole Sokki window as it looks today (windows outside the app on a full Mac screen), with the real SokkiMark (`src/components/icons/SokkiLogo.tsx`), never `src-tauri/icons`.

**Every version starts from the real app** (Robin, 2026-12-16: "IMMER die richtige App hernehmen als Ausgang, und darauf basierend aufbauen / feature zeigen. Nicht solche komischen Zwischendinger, das macht es super schwer einzuschätzen was davon jetzt wirklich das Design sein soll!"). Take the screen as the app draws it today (the fake app in Playwright, `tests/fake-app.ts`: its DOM with the app's CSS captured into the board, or the real components behind a test-only flag) and change only what the version is about. Never redraw the window by hand: on 15.12. a hand-drawn board B had a framed notes field, speaker names in the live column, a toolbar and a send switch the app doesn't have, and Robin couldn't tell the design from the drift. Each board's note says what differs from today's app. Each board is complete: the whole screen as it will ship and every state the feature touches, never a partial mock (Robin, 2026-12-17: "vollständig, was das ganze Design berücksichtigt und so baut wie's aussehen soll, nicht nur so mocks!"). Each canvas page starts top-left with a note giving its status (offen/gebaut/released) and the one question for Robin; `scripts/canvas-lint.py` checks it.

## Design canvas: only what is current

The canvas "Sokki app" (https://claude.ai/artifact/CgS3dPVoeBLAUoJ2Lt1FFF) shows Sokki as it is, so every session can see what is current. Robin (2026-11-29): "alte Ideen raus, nur was gerade noch implementiert ist bleibt drin … immer aufräumen am Ende."

- Page "Sokki heute" shows what ships, one board per screen or state. A built design replaces the board it changes; it doesn't sit next to it.
- Pages "Offen · <Thema>" hold only questions Robin still has to decide, one page per question: a title on top with its state (open since, what's built) and a sticky saying what Robin decides; delete the page once he decides (`docs/design-canvas.md`). Robin, 11.12.2026: "Hard to read, I don't know what I should look at, at what state is the thing in."
- Never put boards on a spot another session uses; link boards directly (`#artboard-<name>`).
- When a decision is made, delete the versions that weren't picked and their notes at once. Move the picked one to "Sokki heute" once it is built. Record what was dropped and why in the feature's `docs/research/` note, not on the canvas.
- A session isn't done until its canvas boards are cleaned up this way. Run `scripts/canvas-lint.py <canvas.json>` before every publish.

"Sokki heute" is photographed, not drawn, so it can't drift from the app. Robin (2026-11-30): "Ich will den nicht prüfen müssen … Das wichtigste ist auch, dass jeder Agent die entsprechenden Anpassungen macht." On 30.11. every full-app board still showed the sidebar from before 0.2.60. How: `docs/design-canvas.md`.

- Every session that changes something visible keeps its Playwright screenshot current (`tests/*.spec.ts`, made-up data) and its line in `docs/canvas-boards.json`, then runs `scripts/canvas-shots.sh` and publishes the boards it changed. Same session, before the handover. Before a UI handover: `scripts/ui-check.sh`.
- A new screen gets a screenshot and a board. A screen that's gone loses its board.
- At every release, the release manager runs `scripts/canvas-shots.sh` on the release commit, publishes all boards and updates the "Stand" note. Boards the script lists as "BY HAND, CHECK" get checked by eye.
