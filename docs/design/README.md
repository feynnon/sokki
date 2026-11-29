# Design norms

How Sokki's interface behaves, written down once a design has converged.
UI work follows these files; a change that breaks one updates the file in
the same commit, with its source (Robin's decision and date, a shipped
version, or research in `docs/research/`).

| File | Covers | State |
|---|---|---|
| `shortcuts.md` | Showing keyboard shortcuts: the `Kbd` chip, where it goes, Mac and Linux spelling, the floating-pill exception, and where the shipped UI stands | Decided 29.11.2026 (Robin: version A) |
| `meeting-events.md` | How Sokki announces meeting events: which event gets which surface, position, window type, anatomy, timing, wording | Partly decided; D1–D5 open on the canvas page "Normen" |

Related rules elsewhere:

- `AGENTS.md`, "Error notices": the one way to report a failure (`notices::raise`).
- `CLAUDE.md`: "Every action feels instant", "Sokki does the step itself",
  four versions for every screen design, full-app designs with the real
  `SokkiMark`.
- The Sokki app design canvas (every screen; the open norms on its page
  "Normen"). Its link is on the Sokki Board.
