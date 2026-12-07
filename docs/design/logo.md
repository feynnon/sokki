# The Sokki logo

Decided 7 Dec 2026. Robin, on the meeting banner's recoloured logo: "the logo
is wrong here - the main logo has darker background and the middle bar is
blue … Please make sure we have the main logo everywhere, no other version of
the logo. Make sure this also never happens again." After seeing the fix:
"looks much better - use our logo always, please."

## The one logo

- **The mark:** seven bars stepping down into a V, the middle one longer.
  On dark: bars `#ecedef`, middle bar `#8ab4ff`. In the app's light theme the
  same mark draws dark bars and the theme's blue (`theme.css`,
  `--light-color-logo-primary`).
- **The app icon:** the mark on the dark tile of `website/favicon.svg`
  (gradient `#2a2c32` → `#141518`). Its colours never follow the theme.

## Where which

| Surface | Use |
|---|---|
| Anything that looks like a notification (meeting banners top right, the onboarding's banner preview) | `SokkiAppIcon` |
| The app window, the floating pill, cards, overlays | `SokkiMark`, no tile |
| Website, docs, design canvas | the same two, as SVG in the two colours above |

Both components live in `src/components/icons/SokkiLogo.tsx`. Nothing else
draws the bars, and nothing sets `--color-logo-primary` outside `theme.css`.
No tinted tiles, no swapped colours, no invented icons.

## Checks

- `scripts/check-logo.sh` (in `scripts/merge-gate.sh`): fails when a file
  sets the logo colour outside `theme.css`, draws the bars itself, or colours
  a website or docs logo bar with another colour.
- `tests/logo.spec.ts`: renders the banners and the pill and measures the
  drawn colours (middle bar `#8ab4ff`, the others light).

## History

- 26 Nov 2026 (0.2.35–0.2.124): the meeting banners and the pill's note drew
  blue bars with a white middle bar on a navy tile. Nobody had asked for
  it; fixed in 0.2.125.
