# sokki.org: 404, noindex and redirect in Google Search Console (3 Dec 2026)

**Task (Robin, 3 Dec 2026):** Search Console mailed three new reasons why
sokki.org pages are not indexed: "Nicht gefunden (404)", "Durch noindex-Tag
ausgeschlossen", "Seite mit Weiterleitung". Find the URLs and why, fix what is
unintended.

**Source:** the report itself, this time readable: Chrome's second Google
account (Robin's private one) owns the URL-prefix property `https://sokki.org/`
(`search.google.com/u/1/search-console/index?resource_id=https://sokki.org/`).
Last update 30 Nov 2026: 10 pages indexed, 5 not. Plus `curl -I` on every
sitemap URL, every internal link and the redirect variants.

## Affected URLs

| Reason | URL | Crawled | Why |
| --- | --- | --- | --- |
| 404 | `/cdn-cgi/l/email-protection` | 30.11. | Cloudflare's email obfuscation rewrites every `mailto:hello@sokki.org` into this link; Googlebot follows it and gets 404. |
| 404 | `/kofi?s=sponsor-page` | 30.11. | The sponsor page of 29 Nov (b448a95ba) linked `/kofi`, hidden until Ko-fi went live; the Worker never got that redirect, and Paddle replaced Ko-fi on 2 Dec (4ee75d3fa). No longer linked. |
| noindex | `/download` | 30.11. | Click counter (website-counter/): 302 to `github.com/feynnon/sokki/releases/latest`, then to the release tag. Google reports the noindex of where it landed, not a sokki.org page. |
| redirect | `/sponsor/github?s=sponsor-page` | 30.11. | Click counter: 302 to GitHub Sponsors. Linked from the same 29 Nov sponsor page. |
| 5xx (older, 28.11.) | `/github` | 28.11. | Click counter: 302 to the repo. Now answers 302; the 5xx was the redirect or its target, not a page (see `website-5xx-2026-11.md`). |

All sitemap URLs answer 200, have a canonical to themselves and no noindex or
`X-Robots-Tag`. http→https, www→apex, sokki.uk→sokki.org and `/x`→`/x/`
answer 301, as they should.

## Changed

- `robots.txt`: `Disallow` for the click-counter links (`/download`,
  `/github`, `/sponsor/github`, `/kofi`) and `/cdn-cgi/`. They are links, not
  pages; Google stops crawling them, so they leave the 404, noindex and
  redirect reports. The counter skips bots anyway, so no counts are lost. The
  AI-assistant group blocks the same paths: they are links, not content, and
  llms.txt names the release page directly.
- `sitemap.xml`: `/changelog/` was missing (200, canonical, linked from every
  footer).
- Internal links to the final URL: the pairing page linked `/get?s=pair…`
  (301 to `/get/?s=…`), the get page's copy/share/mail link was
  `https://sokki.org/get` (301). Both now `/get/`.

## Left alone on purpose

- `noindex` on `/impressum/` (legal notice, nothing to find) and `/p/` (phone
  pairing page, also disallowed).
- Cloudflare's email obfuscation stays on (spam protection); `/cdn-cgi/` is
  disallowed instead.
- The 301s above, and the Worker redirects themselves.
- `/index.html` and `/facts/index.html` answer 200 (GitHub Pages); the
  canonical points to the slash URL and nothing links them.
