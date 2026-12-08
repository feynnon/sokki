#!/usr/bin/env python3
"""Pulls the launch numbers for the Launch-Cockpit and prints them as JSON.

Since 2026-12-04 the counter Worker computes the same numbers itself every
hour (counter/src/launch.js, served at /launch-metrics and drawn at /cockpit);
this script stays for checks from the Mac. Keep both in step.

Sources: PostHog EU project 367071 (sokki.org's counter and the app's
"Help improve Sokki" reports, see website-counter/README.md and
counter/README.md) and `gh api` for feynnon/sokki. Only totals per day or
week leave this script: no visitor ids, install ids, IP addresses or
countries.

The personal API key is read from ~/.config/posthog/personal.key and never
printed.

Output: {"daily": {...}, "retention": {...}, "github": {...}, ...}, the
same shape as the Worker's /launch-metrics. Run: python3 counter/launch-metrics.py
"""
import datetime as dt
import json
import pathlib
import subprocess
import sys
import urllib.error
import urllib.request

API = "https://eu.posthog.com/api/projects/367071/query/"
KEY = (pathlib.Path.home() / ".config/posthog/personal.key").read_text().strip()
START = "2026-11-24"  # the counter went live
TZ = "Europe/Berlin"
REPO = "feynnon/sokki"
APP = "properties.$lib = 'sokki-app' AND properties.app_version != '0.0.0-selftest'"


def hogql(sql):
    req = urllib.request.Request(
        API,
        method="POST",
        data=json.dumps({"query": {"kind": "HogQLQuery", "query": sql}}).encode(),
        headers={"Authorization": f"Bearer {KEY}", "Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(req, timeout=90) as r:
            return json.loads(r.read())["results"]
    except urllib.error.HTTPError as e:
        # The body names the query error; it never holds the key.
        sys.exit(f"PostHog {e.code}: {e.read()[:300].decode(errors='replace')}")


def source(ref, tag):
    """Where a visitor came from: link tag first, then the referring site."""
    t = (tag or "").lower()
    r = (ref or "").lower()
    if t in ("hn", "hackernews", "show-hn") or "ycombinator" in r or r.startswith("hn."):
        return "hn"
    if t in ("ph", "producthunt", "product-hunt") or "producthunt" in r:
        return "ph"
    if "linkedin" in t or "linkedin" in r or r == "lnkd.in":
        return "linkedin"
    if r in ("", "$direct") or r.endswith("sokki.org") or r.endswith("sokki.uk"):
        return "direct" if not t else "other"
    return "other"


def daily():
    days = {}

    def row(d):
        return days.setdefault(str(d), {
            "day": str(d), "pageviews": 0, "rendered_views": 0, "views_hn": 0, "views_ph": 0,
            "views_linkedin": 0, "views_direct": 0, "views_other": 0, "download_clicks": 0, "github_clicks": 0,
            "zip_downloads": 0, "update_checks": 0, "apps_estimate": None, "app_pings": 0, "macs_low": 0, "macs_high": 0, "real_visits": 0, "first_starts": 0, "active_installs": 0,
            "new_stars": 0,
        })

    # Page views by source. Since 3.12.2026 the website counter keeps no
    # visitor number (plain counts, § 25 TDDDG), so sources are per page view;
    # a view from sokki.org itself (moving between pages) counts as direct.
    for d, ref, tag, n in hogql(f"""
        SELECT toDate(toTimeZone(timestamp, '{TZ}')) AS d, properties.$referring_domain,
               coalesce(properties.link_tag, properties.utm_source, properties.ref, ''), count()
        FROM events WHERE event = '$pageview' AND timestamp >= '{START}'
        GROUP BY d, 2, 3 LIMIT 100000"""):
        row(d)["views_" + source(ref, tag)] += n

    # update_checks: plain count of the app's update checks through sokki.org
    # (app_check; nothing per Mac is kept, so this is checks, not Macs: a
    # running Mac checks a minute after start and every hour; every 4 hours
    # before 0.2.135).
    for d, pv, dl, gh, zips, apps in hogql(f"""
        SELECT toDate(toTimeZone(timestamp, '{TZ}')) AS d,
               countIf(event = '$pageview'), countIf(event = 'download_click'),
               countIf(event = 'github_click'),
               sumIf(toInt(properties.count), event = 'zip_downloads'),
               countIf(event = 'app_check')
        FROM events WHERE timestamp >= '{START}'
          AND event IN ('$pageview', 'download_click', 'github_click', 'zip_downloads', 'app_check')
        GROUP BY d"""):
        r = row(d)
        r.update(pageviews=pv, download_clicks=dl, github_clicks=gh, zip_downloads=int(zips or 0),
                 update_checks=apps)

    # rendered_views: page views whose counting pixel loaded (browsers that
    # show the page; most bots don't load images).
    for d, rendered, entries in hogql(f"""
        SELECT toDate(toTimeZone(timestamp, '{TZ}')) AS d, count(), countIf(properties.entry = true)
        FROM events WHERE timestamp >= '{START}' AND event = 'web_render'
          AND coalesce(properties.link_tag, '') != 'selftest'
        GROUP BY d"""):
        row(d).update(rendered_views=rendered, real_visits=entries or 0)

    # app_pings: plain count of the app's reads of the counter's /total (a
    # minute after start and every 6 hours, also with updates off).
    for d, pings in hogql(f"""
        SELECT toDate(toTimeZone(timestamp, '{TZ}')) AS d, count()
        FROM events WHERE event = 'app_ping' AND timestamp >= '{START}' GROUP BY d"""):
        row(d)["app_pings"] = pings

    for d, first, active in hogql(f"""
        SELECT toDate(toTimeZone(timestamp, '{TZ}')) AS d,
               uniqIf(distinct_id, event = 'first_start'), uniqIf(distinct_id, event = 'app_daily')
        FROM events WHERE timestamp >= '{START}' AND event IN ('first_start', 'app_daily') AND {APP}
        GROUP BY d"""):
        row(d).update(first_starts=first, active_installs=active)

    for starred in gh_stars():
        if starred >= START:
            row(starred).__setitem__("new_stars", row(starred)["new_stars"] + 1)

    # Apps per day, estimated: all update checks divided by the average checks
    # per Mac and day of the installs that report (with consent) how often they
    # checked (count_update_check, from 0.2.114). Rough while few report.
    # Macs per day as a range from the counter reads (at most 5 a day per Mac
    # without a restart, at least 1); "Help improve" reports are a floor.
    for r in days.values():
        r["macs_high"] = r["app_pings"]
        r["macs_low"] = min(r["app_pings"], max(r["active_installs"], -(-r["app_pings"] // 5)))

    rate = checks_per_app()
    for r in days.values():
        r["apps_estimate"] = round(r["update_checks"] / rate) if rate and r["update_checks"] else None

    # Every day since START, also the quiet ones, so charts have no gaps.
    today = dt.datetime.now(dt.timezone.utc).astimezone().date()
    d = dt.date.fromisoformat(START)
    while d <= today:
        row(d)
        d += dt.timedelta(days=1)
    return sorted(days.values(), key=lambda r: r["day"])


def checks_per_app():
    """Average update checks per reporting Mac and day, last 14 days, or None."""
    rows = hogql(f"""
        SELECT avg(toFloat(properties.count_update_check)), count()
        FROM events WHERE event = 'app_daily' AND {APP}
          AND timestamp >= now() - INTERVAL 14 DAY
          AND toFloat(properties.count_update_check) > 0""")
    avg, n = rows[0] if rows else (None, 0)
    return float(avg) if avg and n else None


def retention():
    """Week-2 retention: installs with a daily report 7–13 days after their first start."""
    rows = hogql(f"""
        SELECT toStartOfWeek(toTimeZone(f.t0, '{TZ}'), 1) AS cohort, count() AS installs,
               countIf(a.n > 0) AS week2
        FROM (SELECT distinct_id, min(timestamp) AS t0 FROM events
              WHERE event = 'first_start' AND {APP} GROUP BY distinct_id) AS f
        LEFT JOIN (SELECT e.distinct_id AS id, count() AS n FROM events AS e
                   INNER JOIN (SELECT distinct_id, min(timestamp) AS t0 FROM events
                               WHERE event = 'first_start' AND {APP} GROUP BY distinct_id) AS s
                   ON e.distinct_id = s.distinct_id
                   WHERE e.event = 'app_daily' AND e.timestamp >= s.t0 + INTERVAL 7 DAY
                     AND e.timestamp < s.t0 + INTERVAL 14 DAY
                   GROUP BY e.distinct_id) AS a ON a.id = f.distinct_id
        GROUP BY cohort ORDER BY cohort""")
    today = dt.date.today()
    out = []
    for cohort, installs, week2 in rows:
        start = dt.date.fromisoformat(str(cohort)[:10])
        done = start + dt.timedelta(days=7 + 14) <= today  # the cohort's last install is past day 14
        out.append({"cohort": str(start), "installs": installs, "week2_active": week2,
                    "week2_rate": round(week2 / installs, 3) if installs else None,
                    "complete": done})
    return out


def models():
    """Model downloads through sokki.org/dl: requests per file (a resumed
    download asks again, so this is an upper bound)."""
    out = []
    for file, repo, total, week in hogql(f"""
        SELECT properties.file AS f, any(properties.repo), count(),
               countIf(toDate(toTimeZone(timestamp, '{TZ}')) >= today() - 6)
        FROM events WHERE event = 'model_download' AND timestamp >= '{START}'
        GROUP BY f ORDER BY 3 DESC LIMIT 50"""):
        out.append({"file": file, "repo": repo or "", "downloads": total, "last_7_days": week})
    return out


def pages():
    """Per page, last 30 days: all views and rendered views (pixel loaded)."""
    return [{"page": p, "views": v, "rendered": r} for p, v, r in hogql(f"""
        SELECT properties.$pathname p, countIf(event = '$pageview'), countIf(event = 'web_render')
        FROM events WHERE event IN ('$pageview', 'web_render') AND timestamp >= now() - INTERVAL 30 DAY
        GROUP BY p ORDER BY 2 DESC LIMIT 40""")]


def transitions():
    """Clicks from one sokki.org page to another, last 30 days (plain counts)."""
    return [{"from": f, "to": t, "count": n} for f, t, n in hogql(f"""
        SELECT properties.from_path, properties.$pathname, count() FROM events
        WHERE event = '$pageview' AND properties.from_path IS NOT NULL
          AND properties.from_path != properties.$pathname
          AND timestamp >= now() - INTERVAL 30 DAY
        GROUP BY 1, 2 ORDER BY 3 DESC LIMIT 30""")]


def gh(path):
    return subprocess.run(["gh", "api", path], check=True, capture_output=True, text=True).stdout


def gh_stars():
    out = subprocess.run(
        ["gh", "api", "-H", "Accept: application/vnd.github.star+json",
         f"repos/{REPO}/stargazers?per_page=100", "--paginate", "--jq", ".[].starred_at"],
        check=True, capture_output=True, text=True).stdout
    days = []
    for s in out.split():
        t = dt.datetime.fromisoformat(s.replace("Z", "+00:00")).astimezone()
        days.append(str(t.date()))
    return days


def github():
    repo = json.loads(gh(f"repos/{REPO}"))
    zips = updates = 0
    latest = None
    releases = [json.loads(line) for line in subprocess.run(
        ["gh", "api", f"repos/{REPO}/releases?per_page=100", "--paginate", "--jq", ".[] | @json"],
        check=True, capture_output=True, text=True).stdout.splitlines() if line.strip()]
    for rel in releases:
        if latest is None and not rel.get("draft") and not rel.get("prerelease"):
            latest = rel["tag_name"]
        for a in rel.get("assets", []):
            if a["name"].endswith(".zip"):
                zips += a["download_count"]
            elif a["name"].endswith(".tar.gz"):
                updates += a["download_count"]
    return {"stars": repo["stargazers_count"], "forks": repo["forks_count"],
            "watchers": repo["subscribers_count"], "zip_downloads": zips,
            "update_downloads": updates, "releases": len(releases), "latest_release": latest}


def main():
    now = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    docs = {
        "daily": {"updated_at": now, "rows": daily()},
        "retention": {"updated_at": now, "rows": retention()},
        "github": {"updated_at": now, **github()},
        "models": {"updated_at": now, "rows": models()},
        "pages": {"updated_at": now, "rows": pages()},
        "transitions": {"updated_at": now, "rows": transitions()},
        "sales": {"updated_at": now, "live": False, "status": "ab Go-live",
                  "purchases": None, "revenue_eur": None},
    }
    if len(sys.argv) > 2 and sys.argv[1] == "--out":
        # One file per document, for ArtifactData's file_path.
        out = pathlib.Path(sys.argv[2])
        out.mkdir(parents=True, exist_ok=True)
        for name, doc in docs.items():
            (out / f"{name}.json").write_text(json.dumps(doc))
        print(json.dumps({n: str(out / f"{n}.json") for n in docs}))
    else:
        print(json.dumps(docs, indent=1))


if __name__ == "__main__":
    main()
