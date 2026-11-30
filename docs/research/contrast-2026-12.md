# Text contrast audit (1 Dec 2026)

**Task** (Robin, 1.12.2026, about the word pill's light-blue button with
white text: "unreadable very often, too little contrast"): find every
low-contrast text pair in the app, fix it to WCAG AA (4.5:1, large text
3:1), and make sure it can't come back. The norm: `docs/design/contrast.md`.

**Cause.** The word pill's primary button (`.wbtn.go`) was filled with
`--s-accent` = `logo-primary`, which dark mode sets to `#8ab4ff`. White on
it: **2.09:1**. The main window's buttons use `background-ui` (`#3567cc`,
5.3:1) and were fine at rest.

**Measured on `meetings` 7aec69ac** (headless, made-up data):

- `bun run check:design`, new `text-contrast` rule: **106** pairs below
  4.5:1 (tokens × surfaces, class strings, CSS rules).
- `tests/contrast.spec.ts` (48 screens: 8 main-window pages, recording, 7
  word-pill states, 3 dictation-pill states, each dark and light; 5 meeting
  rows top right in DE and EN; pointer on each button): **27 of 48 failed**.
  Worst: word pill 2.09:1; the `Kbd` chip in every filled button and the
  meeting rows' `⌥M` 3.61:1 (3.1–3.9:1 on hover); `ink-3` text 3.5–4.5:1
  everywhere (dates, meta lines, hints); filled buttons on hover in light
  4.4:1; red "Meine Aufnahmen löschen" on hover 3.76:1.
- The same measurement added to all 302 other Playwright tests found two
  more: "Start recording" (record red on its hover wash, 4.47:1) and a
  `text-red-500` error line (4.23:1).

**After the fix:** `text-contrast` 0, `tests/contrast.spec.ts` 48/48, all
other Playwright tests still pass (281 passed, 21 skipped). Token changes
are listed in `docs/design/contrast.md`.

**Not changed:** the logo and wordmark keep `logo-primary`; layout; the
floating meeting pill (frosted glass, not measurable headless).

Sources: WCAG 2.2 1.4.3, https://www.w3.org/TR/WCAG22/#contrast-minimum.
