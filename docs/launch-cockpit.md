# Launch-Cockpit

Set up 2026-12-03 for the launch (plan of 3.12., deadline 5.12.).

**Page:** https://claude.ai/artifact/8J3bTUG5LpPZuAAFCwDosp (Claude artifact,
type "Data"). Launch numbers since 2026-11-24, when sokki.org's counter went
live.

## How the numbers get there

PostHog is no claude.ai connector, and its key must not go into a page. So
the page reads nothing live. Instead:

1. The T3 task "Launch-Cockpit" runs every hour and calls
   `python3 counter/launch-metrics.py --out ~/.cache/sokki-launch-cockpit`.
   The script asks PostHog EU (project 367071, key in
   `~/.config/posthog/personal.key`, never printed) with HogQL, and GitHub
   with `gh api`. It writes one JSON file per document, totals only.
2. The task writes those files into the artifact's database with
   `ArtifactData` (`list` for the versions, then one `batch` of `set` with
   `if_version`).
3. The page draws from that database.

## Data format (collection `data/launch/docs`)

Read with `ArtifactData get`, url above, collection `data/launch/docs`.

| Doc | Fields |
|---|---|
| `daily` | `updated_at` (UTC), `rows`: one per day (Europe/Berlin) since 2026-11-24: `day`, `pageviews`, `rendered_views`, `views_hn`, `views_ph`, `views_linkedin`, `views_direct`, `views_other`, `download_clicks`, `github_clicks`, `zip_downloads`, `update_checks`, `apps_estimate`, `app_pings`, `first_starts`, `active_installs`, `new_stars` |
| `retention` | `updated_at`, `rows`: one per start week (Monday): `cohort`, `installs`, `week2_active`, `week2_rate` (0–1), `complete` (false while installs of that week can still reach day 14) |
| `github` | `updated_at`, `stars`, `forks`, `watchers`, `zip_downloads` (all releases), `update_downloads` (.tar.gz the updater fetches), `releases`, `latest_release` |
| `models` | `updated_at`, `rows`: one per model file: `file`, `repo`, `downloads` (requests since 24.11.), `last_7_days` |
| `pages` | `updated_at`, `rows` (last 30 days, per page): `page`, `views`, `rendered` |
| `transitions` | `updated_at`, `rows` (last 30 days): `from`, `to`, `count` (clicks between sokki.org pages) |
| `sales` | `updated_at`, `live` (false until Paddle is live), `status`, `purchases`, `revenue_eur` |

## Definitions

- **Page views by source:** every page view (plain count, no visitor number
  since 3.12.2026), by the link tag `?s=` / `utm_source` / `ref` first, then
  the referring domain. `hn`: news.ycombinator.com or tag hn; `ph`:
  producthunt.com or tag ph; `linkedin`: linkedin.com, lnkd.in or a tag with
  linkedin; `direct`: no referrer or sokki.org itself (moving between pages),
  no tag; `other`: the rest (search engines, referrer spam). A link tag only
  sits on the first page, so later pages of the same visit count as direct.
- **Rendered views:** the counting pixel at the end of each page (`/px`,
  event `web_render`) loaded: browsers that show the page, mostly not bots.
  Compare with `pageviews` to see how much is bots.
- **Transitions:** `$pageview` with `from_path` (the sokki.org page the
  click came from; plain count, no consent needed).
- **Download clicks:** `download_click` (sokki.org/download).
- **Zip downloads per day:** the counter's hourly `zip_downloads` (new
  downloads from GitHub's release counts).
- **Update checks, app pings:** plain counts per day of the app's update
  checks through sokki.org/update/latest.json (a minute after start, then
  every 4 hours) and of its reads of the counter's `/total` (every 6 hours,
  also with updates off). Nothing per Mac is kept (legal reason:
  `docs/research/update-count-legal-2026-12.md`), so these are requests, not
  Macs; they show the trend and roughly the scale.
- **Apps per day (estimate):** `update_checks` divided by the average
  `count_update_check` of the installs that send "Help improve" reports
  (last 14 days; from the version after 0.2.113). Exact daily users would
  need a per-Mac number, which needs consent (§ 25 TDDDG), so this is the
  closest without it. `None` until a reporting install has counted checks.
  It's only as good as the reporting Macs are typical: few of them, or ones
  that run Sokki all day, skew it.
- **Model downloads:** requests per file to sokki.org/dl (language models,
  URL/mirror speech models; not hf-hub catalog downloads). A resumed download
  asks again, so it's an upper bound.
- **First starts, active installs:** `first_start` and distinct ids of
  `app_daily`, only from installs with "Help improve Sokki" on; the self-test
  install (`0.0.0-selftest`) is left out.
- **Week-2 retention:** installs with an `app_daily` 7–13 days after their
  first `first_start`, per start week.

Known gaps: scanners that pose as a browser still count as visitors (see
`website-counter/README.md`). Many apps (Slack, mail, X) send no referrer, so
their visitors show as direct unless the link carries `?s=`.
