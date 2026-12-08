# Launch-Cockpit

Set up 2026-12-03 for the launch (plan of 3.12., deadline 5.12.).

**Page:** https://verbatim-counter.feynnon.workers.dev/cockpit (unlisted:
`noindex`, the Worker's robots.txt disallows everything). The old Claude
artifact https://claude.ai/artifact/8J3bTUG5LpPZuAAFCwDosp now only links
there: a dashboard artifact can't fetch other hosts, and PostHog is no
claude.ai connector. Launch numbers since 2026-11-24, when sokki.org's
counter went live.

## How the numbers get there (since 2026-12-04, no agent)

Robin (2026-12-04): "Wenn du ein dashboard willst, dann Bau ein dashboard,
lass nicht ein LLM immer wieder die datenabrufen." Until then an hourly T3
task ran `launch-metrics.py` and wrote the artifact's store; that task is
deleted.

1. The counter Worker's hourly cron (`23 * * * *`, `counter/src/launch.js`)
   asks PostHog EU (project 367071) with HogQL and GitHub's public API. Key:
   Worker secret `POSTHOG_QUERY_KEY` (`wrangler secret put POSTHOG_QUERY_KEY`,
   same personal key as `~/.config/posthog/personal.key`). It stores the
   documents below in D1 (`cache`, key `launch_metrics`). If a copy is older
   than 2 hours (missed cron, fresh deploy), the next request refreshes it.
2. `GET https://verbatim-counter.feynnon.workers.dev/launch-metrics` serves
   them as one public JSON object (CORS `*`, 5 min browser cache): totals
   only, no ids, no IP addresses, no countries.
3. `/cockpit` draws that JSON in the browser and reloads it every 10 minutes.

Agents and scripts read the numbers with
`curl -s https://verbatim-counter.feynnon.workers.dev/launch-metrics`.
`python3 counter/launch-metrics.py` still prints the same documents from
your Mac (for checks: it uses `gh` with a login and its own key).

New stars per day: GitHub's stargazer list needs a login, so the Worker adds
the growth of the star count between two runs to that day; days before
2026-12-04 come from the script's last run.

## Data format (`/launch-metrics`)

One object with these keys:

| Key | Fields |
|---|---|
| `daily` | `updated_at` (UTC), `rows`: one per day (Europe/Berlin) since 2026-11-24: `day`, `pageviews`, `rendered_views`, `real_visits`, `macs_low`, `macs_high`, `views_hn`, `views_ph`, `views_linkedin`, `views_direct`, `views_other`, `download_clicks`, `github_clicks`, `zip_downloads`, `update_checks`, `apps_estimate`, `app_pings`, `first_starts`, `active_installs`, `new_stars` |
| `retention` | `updated_at`, `rows`: one per start week (Monday): `cohort`, `installs`, `week2_active`, `week2_rate` (0–1), `complete` (false while installs of that week can still reach day 14) |
| `github` | `updated_at`, `stars`, `forks`, `watchers`, `zip_downloads` (all releases), `update_downloads` (.tar.gz the updater fetches), `releases`, `latest_release` |
| `models` | `updated_at`, `rows`: one per model file: `file`, `repo`, `downloads` (requests since 24.11.), `last_7_days` |
| `pages` | `updated_at`, `rows` (last 30 days, per page): `page`, `views`, `rendered` |
| `transitions` | `updated_at`, `rows` (last 30 days): `from`, `to`, `count` (clicks between sokki.org pages) |
| `sharing` | from the counter's own D1 tables, counts only: `errors_7d` and `usage_7d` (installs whose daily report in the last 7 days had "Send error reports" or "Share usage" on, from its `consent`; reports from before 0.2.116 count for both), `recordings_on` (installs with "Share all my recordings" on; the row goes when it's turned off), `recordings_7d` (installs that sent recordings in the last 7 days) |
| `sales` | `updated_at`, `live` (true since Paddle went live on 7 Dec 2026), `status`; `purchases` and `revenue_eur` stay null: the number of purchases isn't public (Robin, 2026-12-08). Purchases are PostHog events `purchase` (tier, total, earnings, no buyer data), sent hourly by `website-counter/src/sales.js` |

## Definitions

The two numbers at the top (Robin, 2026-12-04: "Wieviele echte Menschen
haben sokki.org gesehen? Wieviele Menschen nutzen die sokki app täglich? Und
woher wissen wir beides?"):

- **Real visits (`real_visits`, since 2026-12-04 09:30):** the website
  Worker serves a page whose request didn't come from another sokki.org page
  with the pixel as `/px?e=1` (`markEntry` in `website-counter/src/index.js`);
  that pixel's `web_render` carries `entry: true`. So: visits that started
  from outside and that a real browser showed. Still a plain count (no
  cookie, no id; the referrer is only compared with sokki.org, as for
  `$referring_domain`), so a person who comes twice counts twice, and one
  whose browser blocks the image not at all. HTML pages are served with
  `no-cache` and without validators so a cached entry version can't count a
  later in-site click.
- **Macs per day (`macs_low`–`macs_high`):** from the counter reads
  (`app_ping`). A running app reads a minute after start and then every 6
  hours of awake time (`NOTICE_EVERY_S`, a sleeping thread doesn't tick), so
  one Mac sends 1 to 5 reads a day without a restart. High = reads, low =
  reads / 5 (at least the installs reporting with "Help improve"). Apps
  before 0.2.113 don't read; our own Macs count too. `apps_estimate`
  (update checks ÷ average checks per reporting Mac) replaces the range once
  reports carry `count_update_check`.


- **Macs sharing data (`sharing`):** both switches are off until the user
  turns them on in "Your data". On 2026-12-04 each count was 1, and that
  one was our own Mac.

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

## Check after 0.2.116 (done 2026-12-04)

0.2.116 (3.12., 22:51 UTC) brought the counting pixel and the app's update
checks through sokki.org. On 4.12. both count: 3 rendered views, 4 update
checks and 2 app pings by 09:30 Berlin (3.12.: 7 checks, 6 pings). No
follow-up needed.
