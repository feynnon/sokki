# Product Hunt badge: placement and live upvotes (2026-12-09)

**Task:** Robin asked for a "Find us on Product Hunt" badge with live upvotes
on sokki.org for the launch on 10.12.2026, with no request from visitors'
browsers to Product Hunt. Then: "wo platzieren andere denn normal den
Product hunt tag? Nicht eher oben rechts?"

## Live upvotes without a third-party request

- Product Hunt's badge image works for a scheduled post:
  `api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1342424&theme=dark`
  (post id from producthunt.com/posts/sokki/embed). No API token needed.
- Product Hunt's CDN serves one URL for 4 hours (`cache-control: max-age=14400`,
  `cf-cache-status: HIT`). A changing query parameter gets a fresh copy
  (`MISS`), so the Worker adds the current minute.
- The Worker reads only the number and draws the badge itself, inside the
  home page's HTML: no extra request, no extra Worker run
  (`website-counter/src/ph-badge.js`).

## Where other sites put the badge

Measured on 62 landing pages that show a badge: sites whose HTML on GitHub
contains the official badge (`gh search code "embed-image/v1"`, their repo
homepage), plus screen.studio, shipfa.st, cal.com, dub.co. Each one loaded
in headless Chromium at 1440×900, and the badge's position measured.

| Where | Sites |
|---|---|
| Hero, below headline/buttons (above the fold) | 36 |
| Footer / bottom | 10 |
| Fixed to the screen edge (2 of them top right) | 5 |
| Further down in the content | 5 |
| Top bar, left or centre | 3 |
| Above the headline (screen.studio, shipfa.st) | 2 |
| Top right in the nav bar | 1 |

Top right overall: 3 of 62. Sample bias: mostly small and open-source
projects. Guides agree, but none has tested data: Product Hunt's embed
page says "homepage or footer"; launch playbooks say hero, not footer.

Sources: https://www.producthunt.com/posts/deks/embed ·
https://dev.to/iris1031/product-hunt-launch-playbook-the-definitive-guide-30x-1-winner-48g5 ·
https://launchwall.online/blog/how-to-use-product-hunt-launch-as-social-proof ·
https://www.producthunt.com/launch/two-weeks-post-launch

Four versions shown to Robin (below buttons, above headline, top right, floating).

**Decision (9.12.):** Robin dropped the Product Hunt badge ("fids doof") and
asked for "Star us on GitHub" instead. The Worker code for the live count is
in the reverted commit on branch t3/product-hunt-live-badge if ever needed.

## GitHub star buttons on open-source sites (2026-12-09)

80 open-source project sites (Supabase, n8n, Ollama, OpenWhispr, Cap,
shadcn, Immich, Trigger.dev, Dokploy …), loaded at 1440×900; 75 loaded, 63
link GitHub.

| What, where | Sites |
|---|---|
| Star button with count, top right in the nav | 19 |
| Star with count in the hero | 5 |
| Plain "GitHub" link top right | 8 |
| Plain link in the hero | 6 |
| Plain link in the footer or further down | 16 |
| No GitHub link | 12 |

Every star count shown was 12,000 to 213,000. sokki had 4 stars that day,
so the recommendation is the button without a count.

**Decision (9.12.):** Robin picked A, "Star on GitHub" top right without a
count, in the site's own button style (`.btn`, radius 10 px, small), not a
pill ("die anderen buttons sehen ja ganz anders aus"). It replaces the nav
link "GitHub" on every page with that nav. Dropped: B (live count; 4 stars
would read as anti-social-proof), C (star in the hero button next to
Download), D (text line under the buttons).
