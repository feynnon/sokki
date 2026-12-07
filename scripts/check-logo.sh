#!/usr/bin/env bash
# One Sokki logo, everywhere (Robin 2026-12-07: "Please make sure we have the
# main logo everywhere, no other version of the logo. Make sure this also
# never happens again."). The main logo: light bars (#ecedef), the middle bar
# blue (#8ab4ff), on dark; the app icon puts it on the dark tile of
# website/favicon.svg. In light mode the app's SokkiMark draws the same mark
# with dark bars and the theme's blue (theme.css). Norm: docs/design/logo.md.
#
# Fails when
#  1. a stylesheet or component sets --color-logo-primary outside theme.css
#     (the meeting banner and note pill did, and drew blue bars with a white
#     middle bar on a navy tile until 0.2.124);
#  2. a component draws the mark's bars itself instead of SokkiMark or
#     SokkiAppIcon (src/components/icons/SokkiLogo.tsx);
#  3. a website or docs SVG colours the mark's bars with anything but the
#     logo's two colours.
set -u
cd "$(git rev-parse --show-toplevel)"
fail=0
say() { echo "check-logo: $*" >&2; fail=1; }

# 1. Only theme.css (and App.css's alias line) may set the logo colour.
while IFS= read -r hit; do
  say "$hit sets the logo colour; only src/styles/theme.css may (docs/design/logo.md)"
done < <(git grep -n -E -- '--color-logo-primary[[:space:]]*:' -- 'src/**' 'website/**' \
  ':!src/styles/theme.css' | grep -v -E '^src/App.css:[0-9]+:[[:space:]]*--color-logo-primary: var\(--color-logo-primary\);')

# 2. The mark's geometry lives only in SokkiLogo.tsx. Its bars: x=5..54 at
#    width 5 (SokkiMark) or width 12, rx 6 (app icon).
while IFS= read -r f; do
  say "$f draws the logo's bars itself; use SokkiMark or SokkiAppIcon"
done < <(git grep -l -E '\[29\.5, 28, 26\]|x="103\.8"|x=\{103\.8\}' -- 'src/**' \
  ':!src/components/icons/SokkiLogo.tsx')

# 3. Website and docs SVGs: the mark's bars (width 12, rx 6) use the logo colours.
while IFS= read -r hit; do
  say "$hit colours a logo bar with another colour than #ecedef / #8ab4ff"
done < <(git grep -n -o -E '<rect [^>]*width="12"[^>]*rx="6"[^>]*fill="#[0-9a-fA-F]{6}"' -- 'website/**' 'docs/**' \
  | grep -v -i -E 'fill="#(ecedef|8ab4ff)"')

exit $fail
