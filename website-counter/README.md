# sokki.org page count

A Cloudflare Worker in front of sokki.org (GitHub Pages). It counts each page
as it is delivered and sends the count to PostHog EU (project 367071, org
"sokki"). Visitors run no tracking script and get no cookie, so the site needs
no consent banner.

- **Page views** (`$pageview`): HTML pages with status 200, from browsers only
  (bots, link previews, curl and prefetches are skipped).
- **`download_click`, `github_click`**: `sokki.org/download` and
  `sokki.org/github` count a click, then redirect to the latest release or the
  repository. The website links there.
- **`app_check`**: the app's update feed is `sokki.org/update/latest.json`
  (first endpoint in `src-tauri/tauri.conf.json`, GitHub second; no query
  parameters). The Worker passes GitHub's `latest.json` on and, for the user
  agent `tauri-plugin-updater/…`, sends one event under the fixed id
  `sokki-app` with nothing from the request: a plain count of checks per day
  (DSK OH Digitale Dienste Rz. 88; `docs/research/update-count-legal-2026-12.md`).
  Apps check a minute after start and every hour (every 4 hours before 0.2.135). When GitHub fails, the
  feed answers 502 and the app asks GitHub itself.
- **`model_download`**: `sokki.org/dl?u=<url>` counts the file name (and the
  Hugging Face repo) under the fixed id `sokki-app`, nothing about who asked,
  and redirects to the file on huggingface.co or
  blob.handy.computer; any other host gets a 403, so it is no open redirect.
  The app (`sokki_engine::download_link`) sends language models and URL/mirror
  speech models this way and downloads directly when it fails. Speech models
  fetched with hf-hub (most catalog models) are counted with one request to
  the same link that isn't followed (`count_download` in
  `src-tauri/src/managers/model.rs`, since 10.12.2026); the file itself
  comes from Hugging Face.
- **`web_render`**: `sokki.org/px`, an `<img>` at the end of every page.
  Browsers that show the page load it, most bots don't: a plain count of the
  page (from the Referer, path only) and its link tag, fixed id. Compare with
  `$pageview` to see how much traffic is bots.
- **`web_section`**: switched off: no page carries the pixel (Robin 9.12.,
  "trichter nicht"). `sokki.org/px?sec=<name>` would be a lazy `<img>` at
  the end of a section. The browser loads it as the section
  nears the screen (Safari about one screen ahead, Chrome 1.5 to 4 screens),
  so it shows how far pages are read, not exact reach. Same plain count as
  `web_render` plus the section name (`^[a-z0-9-]{1,40}$`). Legal standing is
  weaker than the page pixel (DSK Rz. 88 lists behaviour on the page);
  `docs/research/website-section-reach-2026-12.md`. Each one is a Worker run.
- **`from_path`** on `$pageview`: the sokki.org page a click came from (path
  only), for page-to-page counts.
- **`zip_downloads`**: every hour, new zip downloads from GitHub's release
  numbers. The Terminal install (`install.sh`) downloads the zip too.

Since 3.12.2026 every event is a plain count under a fixed id (`sokki-website`
for pages and links, `sokki-app` for the app's requests). Page views and clicks
carry the page, the referring site's domain and the link's tag (`?s=`,
`utm_*`, `ref`); nothing about the visitor (no IP address, no number made from
it or from the browser, no country or device). Why: § 25 TDDDG, see
`docs/research/update-count-legal-2026-12.md`. Before that, events had a daily
visitor number from IP and user agent; charts over "unique visitors" stop
there. The `SALTS` KV namespace now only holds the zip download total and supporter perks.

Known: scanners that pretend to be a browser still count. When Cloudflare
issued sokki.org's certificate (24.11.2026, 21:07 UTC), certificate-log
scanners loaded the home page 28 times in one minute, mostly as "Chrome" and
"Edge" from the US. No filter for them yet (few rules: add one when they
distort real numbers).

The wording on sokki.org/privacy ("This website") must match what this Worker
records.

- **`slack_invite`**: when the app's "Join us on Slack" gets the join link
  for a valid Community or Patron code (`/api/supporter/slack`, 200), a plain
  count under the fixed id `sokki-app`; nothing from the request, not the
  code. Without such a code the app opens `sokki.org/sponsor/?s=slack`,
  which counts as a page view with the tag `slack`.

## Purchases

Once an hour (cron `7 * * * *`) the Worker asks Paddle for transactions
completed since the last run (`src/sales.js`, secret `PADDLE_API_KEY`, cursor
`sales-cursor` in KV `SALTS`) and sends one PostHog event `purchase` each:
tier, total paid, earnings after VAT and Paddle's fee, currencies. No buyer
data (no customer id, mail, country or transaction id). The number of
purchases is never on a public page (Robin, 2026-12-08). Tests:
`node --test website-counter/test/sales.test.mjs`.

## Deploy

```bash
website-counter/scripts/deploy.sh
```

It runs the tests, `wrangler deploy`, then `scripts/routes.sh` (asset files
bypass the Worker; fail open on every route). Never run `wrangler deploy` on
its own: it turns fail open off on the `sokki.org/*` route.

The Worker never answers with a server error of its own: a failed or 5xx
fetch from GitHub Pages is tried once more, counting runs after the answer and
can't break it, and `passThroughOnException` sends the request on to GitHub
Pages if the code throws anyway. Tests: `node --test website-counter/test/*.test.mjs`.

Past the free plan's 100,000 Worker runs a day, the site keeps working and
only counting pauses until midnight UTC.

## Try it locally

```bash
(cd website && python3 -m http.server 8090) &
npx wrangler dev --local --port 8788 --var ORIGIN:http://127.0.0.1:8090 \
  --var POSTHOG_HOST:http://127.0.0.1:8799 --var POSTHOG_KEY:phc_test
```

Point `POSTHOG_HOST` at any server that logs POST bodies to see the events.
