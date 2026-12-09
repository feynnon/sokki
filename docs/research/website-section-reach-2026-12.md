# sokki.org: section reach without consent, time on page, mobile check

Date: 2026-12-09 (before Show HN). Task (CEO thread, from Robin's question
"welche Sektionen sie skippen und wo sie Zeit verbringen? ist die Website
mobile optimised?"): count how many page views reach each section of the home
page, /workflows/ and /about/ without cookie, script or consent; check whether
that has the same legal standing as the existing per-page pixel
(`update-count-legal-2026-12.md`); say what time on page would need; render
every page of sokki.org at 375 and 390 px and fix what is broken. Not legal
advice; a reading of the sources below.

## Result

1. **Decision (Robin, 9.12.): "trichter nicht".** No section pixels on the
   site; the Worker part stays in, switched off (it only counts when a page
   carries the pixel), so it can be turned on by adding the `<img>` lines
   below and a privacy sentence. Reasons given to Robin: points 2, 6, 8.
   What was built: the Worker counts
   `sokki.org/px?sec=<name>` as `web_section` (page, section, link tag, fixed
   id `sokki-website`; section names must match `^[a-z0-9-]{1,40}$`). The
   pages carry a lazy `<img loading="lazy" src="/px?sec=…" class="px">` at the
   end of each section: home `meetings, workflows, autocorrect, cli,
   privacy, download`; /workflows/ `examples, setup, build`; /about/ `story`.
   The existing `/px` at the end of the page stays `web_render`. Tests:
   `website-counter/test/page.test.mjs` (event fields, crafted names, other
   sites, bots, entry pixel untouched).
2. **Not the same legal standing as the page pixel.** DSK OH Digitale Dienste
   Rz. 88 accepts as plain counting only "bei jedem Abruf einer Seite den
   Zähler für diese Seite um Eins zu erhöhen" or "ein einfaches Zählpixel …,
   durch das keine weiteren Nutzerdaten erfasst werden", and lists
   "Informationen über das Verhalten der Nutzenden auf der Webseite" and the
   "durchschnittliche Aufenthaltsdauer" as the further analysis beyond it.
   Which sections a view reached is behaviour on the page. Rz. 89: a verdict
   holds only for one configuration and "wäre nicht mehr gültig, wenn … ein
   weiteres Auswertungsergebnis hinzukommt". Rz. 78/90: "unbedingt
   erforderlich" is read strictly, even a plain visitor count is "nicht per
   se" part of the service. EDPB 2/2023 para. 48, 52–53: data points about
   the user's activity on the site, created locally (here from the scroll
   position) and sent back, are the typical case of Art. 5(3). A lazy or
   CSS-triggered load is still the operator instructing the browser (para.
   36, 51); unlike the end-of-page image it reveals scrolling. So it is
   arguable without consent (no identifier, sums only, own purpose) but
   clearly riskier than the page pixel; no German authority or court has
   ruled on per-section pixels.
3. **CNIL is more permissive:** its self-assessment tool for consent-exempt
   audience measurement (July 2025, p. 3) allows "statistiques de temps de
   chargement, de défilement ou de temps passé sur une page". French law;
   the DSK rejects such a general exemption (Rz. 87). The same tool (p. 2)
   counts "mesure des canaux d'acquisition" as marketing that must be off.
4. **Also found (existing setup, not changed here):** DSK Rz. 88 also lists
   entry/exit pages and "auf welchem Weg die Nutzenden die Webseite
   aufgerufen haben" as further analysis. The Worker already records the
   entry pixel (`entry: true`), the referring domain, the link tag (`?s=`)
   and `from_path`. Robin chose these on 3.12.; this note only flags that
   the DSK text names them.
5. **Time on page:** no legally equivalent way. Without an identifier the
   server can't link two requests of one visit; the only script-free variant
   is a delayed CSS image (an animation that loads `/px?t=30` after 30 s),
   which counts "views of at least 30 s" and is the same behaviour data as
   point 2 (DSK Rz. 88 names Aufenthaltsdauer explicitly). Real time on page
   needs a script plus a consent banner; we don't do it because sokki.org
   promises no banner and no script, and the banner itself costs visitors.
6. **Lazy loading starts early, measured** (Playwright, 390×800, a 1×1 lazy
   image 6000 px down, scrolled in 50 px steps): Chromium loads it **1200 px
   below the screen** with a known connection (4G or Wi-Fi emulated) and
   **about 2950 px below** when the connection type is unknown (headless
   default; Chrome uses its larger margin for slow or unknown networks).
   WebKit (Safari, every iPhone browser) loads it **about one screen height
   below** (800 px at 800 px, 636 px at 664 px). On the 6300 px phone home
   page, Safari counts a section about a screen before the reader gets
   there; Chrome 1.5 to 4 screens before. End to end through `wrangler dev`:
   WebKit counted nothing on load and all sections up to `privacy` when
   stopped with `cli` on screen; headless Chromium counted `meetings` and
   `workflows` on load and everything up to `download` at the same stop.
   So the funnel shows relative drop-off (more reliable on iPhones), not
   exact reach.
7. **Tried and dropped:** a CSS scroll-driven animation
   (`animation-timeline: view()`) that sets `background-image` fires exactly
   on entry in Chromium, but Playwright's WebKit loaded it on page load; a
   `content-visibility: auto` wrapper loaded 1150 px ahead in Chromium and
   on load in WebKit. Neither is better than `loading="lazy"`.
8. **Cost:** each section pixel is a Worker run. The free plan has 100,000
   a day; today a home view costs 2 (page + `/px`), with sections 8. Past the
   limit the site keeps working (fail open) but all counting, page views
   included, pauses until midnight UTC: at 8 runs per view that is after
   about 12,000 home views a day instead of about 50,000. Workers Paid
   ($5 a month, 10 million requests) removes the limit.

## Mobile check (live sokki.org, 9.12. ~11:20)

Playwright WebKit and Chromium, iPhone 12 profile, 375 and 390 px wide,
pages: /, /facts/, /get/, /privacy/, /about/, /why-free/, /workflows/,
/sponsor/, /changelog/, /terms/, /impressum/, /p/, /copy/, 404.

- No horizontal scroll on any page, no text below 12 px, video and images
  fit, header navigation inside the screen. The /facts/ comparison table
  (596 px) and code blocks scroll inside their own box, by design.
- **Fixed:** header and footer links were 20–21 px high (WCAG 2.5.8 asks
  24 px, Apple 44 pt). Below 700 px they now have padding with a matching
  negative margin: tap area 44 px (header) and 40 px (footer), layout pixel
  identical (screenshot diff before/after: only the hero video frame
  differs). Remaining small targets are links inside running text, which
  WCAG 2.5.8 exempts, and standalone links with enough space around them.

## Sources

- DSK, Orientierungshilfe für Anbieter:innen von Digitalen Diensten,
  Rz. 78, 87–90: https://datenschutzkonferenz-online.de/media/oh/OH_Digitale_Dienste.pdf
  (Rz. 88/89 quoted from the PDF, checked 9.12.)
- EDPB Guidelines 2/2023 on the Technical Scope of Art. 5(3) ePrivacy
  Directive, para. 36, 48, 50–53, 55–56:
  https://www.edpb.europa.eu/our-work-tools/our-documents/guidelines/guidelines-22023-technical-scope-art-53-eprivacy-directive_en
- § 25 TDDDG: https://www.gesetze-im-internet.de/ttdsg/__25.html
- CNIL self-assessment tool, audience measurement (July 2025):
  https://cnil.fr/sites/default/files/2025-07/outil_d_auto-evaluation_mesure_d_audience.pdf
- CNIL, cookies and audience measurement:
  https://www.cnil.fr/fr/cookies-et-autres-traceurs/regles/cookies-solutions-pour-les-outils-de-mesure-daudience
- WCAG 2.2, 2.5.8 Target Size (Minimum): https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html
