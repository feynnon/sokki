# Text contrast (decided 1 Dec 2026)

**Text has at least 4.5:1 contrast to its background, checked
automatically.**

Robin, 1 Dec 2026, about the word pill's light-blue button with white text:
"unreadable very often, too little contrast". He asked for two things: fix
it, and make sure it never happens again.

## The rule

1. Normal text: at least **4.5:1** against what is drawn behind it (WCAG
   2.2 AA, 1.4.3). Large text (24 px, or 18.66 px bold) at least 3:1. In
   dark and in light, at rest and on hover.
2. **Fix the token, not the component.** Text colors and fills come from
   `src/styles/theme.css`; each text token holds 4.5:1 on every surface it
   sits on. A component that needs a one-off color is a sign a token is
   missing.
3. **White text goes on `background-ui`** (SokkiMark blue `#3567cc`, 5.3:1),
   never on `logo-primary`: dark mode's `#8ab4ff` gives 2.1:1, the word
   pill's bug. A filled button's hover is `background-ui-hover` (`#2f5bb8`,
   6.4:1): darker, never lighter.
4. **Blue text is `accent-ink`** (`text-accent-ink`). `logo-primary` stays
   the logo's and the wordmark's color; as text in light mode it fell to
   3.8:1 on hover fills.
5. The `Kbd` chip in a filled button is black at 20 % (7:1), not white at
   20 % (3.6:1). See `shortcuts.md`.
6. Only disabled controls are exempt (WCAG). Anything else that is fine on
   purpose (a drawn illustration) says why, with `contrast-ok: <reason>`
   in code or `data-contrast-ok="<reason>"` on the element.

## The tokens (1 Dec 2026)

| Token                                   | Light        | Dark         | Was                                                         |
| --------------------------------------- | ------------ | ------------ | ----------------------------------------------------------- |
| `background-ui` (fill under white text) | `#3567cc`    | `#3567cc`    | same                                                        |
| `background-ui-hover`                   | `#2f5bb8`    | `#2f5bb8`    | `background-ui` at 80–90 % or brighter (3.7–4.4:1 in light) |
| `accent-ink` (blue text)                | `#2b58b5`    | `#8ab4ff`    | `logo-primary`                                              |
| `ink-2`                                 | text at 72 % | text at 72 % | 60 % (4.3:1 on light hover fills)                           |
| `ink-3`                                 | `#5c5d61`    | `#9c9da2`    | `#808080` both (3.0–4.5:1)                                  |
| `error`                                 | `#b91c1c`    | `#f87171`    | light `#dc2626` (3.8:1 on its wash)                         |
| `warning`                               | `#924505`    | `#fbbf24`    | light `#d97706` (2.6–3.2:1)                                 |
| `moss`                                  | `#22634a`    | `#86c9a4`    | light `#2f7d5b` (3.6–4.2:1)                                 |
| `--vb-rec` (record red as text)         | `#a8120a`    | `#ff857e`    | `#c4140b` / `#ff6961` (4.1–4.5:1 on hover)                  |

Tailwind's own palette as text (`text-red-500`, `text-amber-600`,
`text-emerald-600`) went to `error`, `warning`, `moss`: 3.2–4.2:1 before.

## The two checks

- **`bun run check:design`** (in `bun run lint`), rule `text-contrast`,
  `scripts/design-contrast.ts`. An **error**: it exits 1. It checks every
  text token on every surface (page, card, sidebar, list, each with the
  hover and selected fills) in both themes; every class string that sets a
  text color and a fill, also on hover; and every CSS rule with a `color`
  and an opaque `background`. On `meetings` before this change it found
  106 pairs, the word pill's `.wbtn.go` among them.
- **`tests/contrast.spec.ts`** (headless Playwright, made-up data). Measures
  what the browser actually draws (`tests/contrast.ts`: text color against
  the stack of fills behind it, opacity included) on the main window's
  pages, the word pill in each state, the dictation pill and the meeting
  rows top right, in dark and light, with the pointer on each button.
  `lowContrast(page)` can be called from any other spec.

Not measured: text over an image or gradient, and the floating meeting pill
(`meeting-indicator`), whose background is macOS's frosted glass behind a
dark veil. Both are checked by eye.

Sources: WCAG 2.2, 1.4.3 Contrast (Minimum),
https://www.w3.org/TR/WCAG22/#contrast-minimum; the measurements above are
from `scripts/design-contrast.ts` and `tests/contrast.spec.ts` on 1 Dec 2026.
