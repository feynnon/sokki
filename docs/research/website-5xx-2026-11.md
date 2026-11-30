# sokki.org: "Server error (5xx)" in Google Search Console (30 Nov 2026)

**Task (Robin, 30 Nov 2026):** Search Console lists a new reason why sokki.org
pages are not indexed, "Serverfehler (5xx)". Find the cause and fix it. The
report itself was not readable: the domain property `sc-domain:sokki.org`
belongs to Robin's private Google account, and the agent's browser is signed
in to the work account only.

## What the data shows

Sources: Cloudflare GraphQL Analytics (`httpRequestsAdaptiveGroups` for the
zone, `workersInvocationsAdaptive` for the account), read with wrangler's
OAuth token; GitHub status API; `curl` against the live site.

- **Cloudflare era (since 24 Nov 2026, 21:05 UTC, when the zone went
  active):** 240 requests with "Google" in the user agent, all answered 200,
  204, 301, 302, 304 or 404. **Not one 5xx to Google.** The zone's analytics
  cover the whole time from activation on.
- **The Worker `sokki-website-counter` never threw** between 18 and 30 Nov:
  4,415 runs "success", 72 "clientDisconnected", 0 errors. So no error 1101
  ever happened.
- All 5xx the zone answered in that time (11 requests) came from scanners:
  `sokki.org:2083/login/` and `:2053/` (522, ports with no origin) and
  `/sender/.env` (one 503). None from Google, none on a real page.
- Hammering every sitemap URL, with and without a trailing slash, GET and
  HEAD, Googlebot's user agent, three rounds, plus `/p/`, `/get/`,
  `/sponsor/`, `/llms-full.txt`, `/.well-known/`, `/download`, `/github`: 200,
  301 (to the slash form), 302 (link redirects) and 404 (paths that don't
  exist), no 5xx. Same before and after the fix.
- GitHub had a critical incident including Pages on 25 Nov 2026,
  15:55–16:52 UTC (githubstatus.com). Google got no 5xx on 25 Nov through
  Cloudflare either.

**Conclusion:** the 5xx Google recorded did not come through Cloudflare. They
are from before 24 Nov 2026, 21:05 UTC, when sokki.org pointed straight at
GitHub Pages (Porkbun DNS, site live since 18 Nov), or from a fetch that never
reached a server (the name-server switch on 24 Nov). Search Console shows
older crawl results until a page is crawled again. The exact URLs and dates
are only in the report ("Last crawled" per URL).

The Worker could still have caused 5xx, so it is fixed anyway (below).

## Risks found and fixed

1. **The Worker answered with error 1101 if anything threw.** `fetch()` to
   GitHub Pages had no try/catch and no `ctx.passThroughOnException()`.
   Now: a failed fetch or a 5xx from GitHub Pages is tried once more (GET and
   HEAD); counting runs after the answer and its errors are swallowed;
   `passThroughOnException` sends the request on to GitHub Pages if the code
   throws anyway. Test: `website-counter/test/page.test.mjs` (3 of 6 tests
   fail on the old code, all pass now). End to end: `wrangler dev` against a
   local origin that answers every other request with 503 served 200 on every
   page.
2. **"Fail open" was off on the Worker route.** `scripts/routes.sh` looked
   for existing routes with a grep for compact JSON, but the API answers with
   spaced JSON, so it tried to add routes that existed, got 409, and `set -e`
   stopped it before it turned on fail open. Also, every `wrangler deploy`
   sets fail open back to off on `sokki.org/*` (checked: deploy, then the
   route read `request_limit_fail_open: false`). Past 100,000 Worker runs a
   day the whole site would have gone down. Fixed the script, and
   `website-counter/scripts/deploy.sh` now runs tests, deploy, routes in one
   go. After the deploy on 30 Nov: every route `fail_open`.

## sokki.uk

sokki.uk (bought with sokki.org on 18 Nov) had no DNS records at all, so it
did not resolve. It isn't part of `sc-domain:sokki.org`, so it can't be in this
report, and Google can't know pages on it. Now Porkbun URL forwarding sends
`sokki.uk` and `www.sokki.uk` with a 301 to `https://sokki.org`, path kept.
Nominet's whois says "Registrant contact details waiting to be checked".

## For Robin (private Google account)

Search Console → Pages → "Server error (5xx)" → "Validate fix":
https://search.google.com/search-console/index?resource_id=sc-domain%3Asokki.org
