// Launch numbers for the cockpit (docs/launch-cockpit.md), worked out by the
// hourly cron from PostHog EU and GitHub and served as public JSON at
// GET /launch-metrics. Totals per day, week, page or file only: no visitor
// ids, install ids, IP addresses or countries leave this module.
//
// Replaces the hourly LLM task that ran counter/launch-metrics.py (Robin,
// 2026-12-04: no LLM fetching data). Same queries, same output shape.
//
// Needs the secret POSTHOG_QUERY_KEY (a personal API key with query read:
// `wrangler secret put POSTHOG_QUERY_KEY`). Tests:
// node --test counter/test/launch.test.mjs

export const START = "2026-11-24"; // the counter went live
const TZ = "Europe/Berlin";
const REPO = "feynnon/sokki";
const APP =
  "properties.$lib = 'sokki-app' AND properties.app_version != '0.0.0-selftest'";
const CACHE_KEY = "launch_metrics";
// A request recomputes only if the cron's copy is older than this (a missed
// cron, or right after a deploy), at most once per STALE_S.
const STALE_S = 2 * 3600;

async function hogql(env, sql) {
  const res = await fetch(
    `${env.POSTHOG_API}/api/projects/${env.POSTHOG_PROJECT}/query/`,
    {
      method: "POST",
      headers: {
        Authorization: `Bearer ${env.POSTHOG_QUERY_KEY}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ query: { kind: "HogQLQuery", query: sql } }),
    },
  );
  if (!res.ok)
    throw new Error(
      `posthog ${res.status}: ${(await res.text()).slice(0, 300)}`,
    );
  return (await res.json()).results;
}

/** Where a page view came from: link tag first, then the referring site. */
export function source(ref, tag) {
  const t = (tag || "").toLowerCase();
  const r = (ref || "").toLowerCase();
  if (
    ["hn", "hackernews", "show-hn"].includes(t) ||
    r.includes("ycombinator") ||
    r.startsWith("hn.")
  )
    return "hn";
  if (
    ["ph", "producthunt", "product-hunt"].includes(t) ||
    r.includes("producthunt")
  )
    return "ph";
  if (t.includes("linkedin") || r.includes("linkedin") || r === "lnkd.in")
    return "linkedin";
  if (
    r === "" ||
    r === "$direct" ||
    r.endsWith("sokki.org") ||
    r.endsWith("sokki.uk")
  )
    return t ? "other" : "direct";
  return "other";
}

/** The calendar day in Berlin of a Date, as YYYY-MM-DD. */
export function berlinDay(d) {
  return new Intl.DateTimeFormat("en-CA", { timeZone: TZ }).format(d);
}

const QUERIES = {
  sources: `
    SELECT toDate(toTimeZone(timestamp, '${TZ}')) AS d, properties.$referring_domain,
           coalesce(properties.link_tag, properties.utm_source, properties.ref, ''), count()
    FROM events WHERE event = '$pageview' AND timestamp >= '${START}'
    GROUP BY d, 2, 3 LIMIT 100000`,
  counts: `
    SELECT toDate(toTimeZone(timestamp, '${TZ}')) AS d,
           countIf(event = '$pageview'), countIf(event = 'download_click'),
           countIf(event = 'github_click'),
           sumIf(toInt(properties.count), event = 'zip_downloads'),
           countIf(event = 'app_check')
    FROM events WHERE timestamp >= '${START}'
      AND event IN ('$pageview', 'download_click', 'github_click', 'zip_downloads', 'app_check')
    GROUP BY d`,
  rendered: `
    SELECT toDate(toTimeZone(timestamp, '${TZ}')) AS d, count(), countIf(properties.entry = true)
    FROM events WHERE timestamp >= '${START}' AND event = 'web_render'
      AND coalesce(properties.link_tag, '') != 'selftest'
    GROUP BY d`,
  pings: `
    SELECT toDate(toTimeZone(timestamp, '${TZ}')) AS d, count()
    FROM events WHERE event = 'app_ping' AND timestamp >= '${START}' GROUP BY d`,
  installs: `
    SELECT toDate(toTimeZone(timestamp, '${TZ}')) AS d,
           uniqIf(distinct_id, event = 'first_start'), uniqIf(distinct_id, event = 'app_daily')
    FROM events WHERE timestamp >= '${START}' AND event IN ('first_start', 'app_daily') AND ${APP}
    GROUP BY d`,
  rate: `
    SELECT avg(toFloat(properties.count_update_check)), count()
    FROM events WHERE event = 'app_daily' AND ${APP}
      AND timestamp >= now() - INTERVAL 14 DAY
      AND toFloat(properties.count_update_check) > 0`,
  retention: `
    SELECT toStartOfWeek(toTimeZone(f.t0, '${TZ}'), 1) AS cohort, count() AS installs,
           countIf(a.n > 0) AS week2
    FROM (SELECT distinct_id, min(timestamp) AS t0 FROM events
          WHERE event = 'first_start' AND ${APP} GROUP BY distinct_id) AS f
    LEFT JOIN (SELECT e.distinct_id AS id, count() AS n FROM events AS e
               INNER JOIN (SELECT distinct_id, min(timestamp) AS t0 FROM events
                           WHERE event = 'first_start' AND ${APP} GROUP BY distinct_id) AS s
               ON e.distinct_id = s.distinct_id
               WHERE e.event = 'app_daily' AND e.timestamp >= s.t0 + INTERVAL 7 DAY
                 AND e.timestamp < s.t0 + INTERVAL 14 DAY
               GROUP BY e.distinct_id) AS a ON a.id = f.distinct_id
    GROUP BY cohort ORDER BY cohort`,
  models: `
    SELECT properties.file AS f, any(properties.repo), count(),
           countIf(toDate(toTimeZone(timestamp, '${TZ}')) >= today() - 6)
    FROM events WHERE event = 'model_download' AND timestamp >= '${START}'
    GROUP BY f ORDER BY 3 DESC LIMIT 50`,
  // The speech model each Mac with "Share usage" uses (its daily report's
  // `model`), last 7 days: Macs, and their dictations and meetings.
  models_in_use: `
    SELECT properties.model AS m, uniq(distinct_id), sum(toInt(properties.dictations)),
           sum(toInt(properties.meetings))
    FROM events WHERE event = 'app_daily' AND ${APP}
      AND timestamp >= now() - INTERVAL 7 DAY
    GROUP BY m ORDER BY 2 DESC LIMIT 30`,
  pages: `
    SELECT properties.$pathname p, countIf(event = '$pageview'), countIf(event = 'web_render')
    FROM events WHERE event IN ('$pageview', 'web_render') AND timestamp >= now() - INTERVAL 30 DAY
    GROUP BY p ORDER BY 2 DESC LIMIT 40`,
  transitions: `
    SELECT properties.from_path, properties.$pathname, count() FROM events
    WHERE event = '$pageview' AND properties.from_path IS NOT NULL
      AND properties.from_path != properties.$pathname
      AND timestamp >= now() - INTERVAL 30 DAY
    GROUP BY 1, 2 ORDER BY 3 DESC LIMIT 30`,
};

const day = (v) => String(v).slice(0, 10);

/**
 * The cockpit's documents from the raw query results (`q`, one array of rows
 * per QUERIES key), GitHub (`gh`: {repo, releases} or null) and the last
 * stored copy (`prev`, for the star history and GitHub when it fails).
 * Pure, so tests can feed it made-up rows.
 */
export function build(q, gh, prev = null, nowDate = new Date()) {
  const updated_at = nowDate.toISOString().replace(/\.\d+Z$/, "Z");
  const days = new Map();
  const row = (d) => {
    const k = day(d);
    if (!days.has(k))
      days.set(k, {
        day: k,
        pageviews: 0,
        rendered_views: 0,
        real_visits: 0,
        views_hn: 0,
        views_ph: 0,
        views_linkedin: 0,
        views_direct: 0,
        views_other: 0,
        download_clicks: 0,
        github_clicks: 0,
        zip_downloads: 0,
        update_checks: 0,
        apps_estimate: null,
        app_pings: 0,
        macs_low: 0,
        macs_high: 0,
        first_starts: 0,
        active_installs: 0,
        new_stars: 0,
      });
    return days.get(k);
  };

  for (const [d, ref, tag, n] of q.sources)
    row(d)["views_" + source(ref, tag)] += n;
  for (const [d, pv, dl, ghc, zips, checks] of q.counts)
    Object.assign(row(d), {
      pageviews: pv,
      download_clicks: dl,
      github_clicks: ghc,
      zip_downloads: Math.trunc(Number(zips) || 0),
      update_checks: checks,
    });
  // real_visits: entry pages (not a click inside sokki.org) whose counting
  // pixel loaded, so a browser showed them. Counted since 2026-12-04.
  for (const [d, n, entries] of q.rendered)
    Object.assign(row(d), { rendered_views: n, real_visits: entries || 0 });
  for (const [d, n] of q.pings) row(d).app_pings = n;
  for (const [d, first, active] of q.installs)
    Object.assign(row(d), { first_starts: first, active_installs: active });
  // New stars per day: GitHub's list of stargazers needs a login, so each run
  // adds the growth of the star count since the last run to today and keeps
  // the earlier days from the stored copy (`prev`).
  for (const r of prev?.daily?.rows || [])
    if (r.day >= START) row(r.day).new_stars = r.new_stars || 0;
  const before = prev?.github?.stars;
  if (gh?.repo && before != null && gh.repo.stargazers_count > before)
    row(berlinDay(nowDate)).new_stars += gh.repo.stargazers_count - before;

  // Apps per day, estimated: all update checks divided by the average checks
  // per Mac and day of the installs that report it (count_update_check).
  const [avg, n] = q.rate[0] || [null, 0];
  const rate = avg && n ? Number(avg) : null;
  for (const r of days.values())
    r.apps_estimate =
      rate && r.update_checks ? Math.round(r.update_checks / rate) : null;

  // Macs that ran Sokki that day, as a range from the counter reads
  // (app_ping): a running Mac reads a minute after start and then every 6
  // hours of awake time, so at most 5 times a day without a restart, and at
  // least once. Macs reporting with "Help improve" are a floor.
  for (const r of days.values()) {
    r.macs_high = r.app_pings;
    r.macs_low = Math.min(
      r.app_pings,
      Math.max(r.active_installs, Math.ceil(r.app_pings / 5)),
    );
  }

  // Every day since START, also the quiet ones, so charts have no gaps.
  const today = berlinDay(nowDate);
  for (let t = Date.parse(START + "T12:00:00Z"); ; t += 86400e3) {
    const d = new Date(t).toISOString().slice(0, 10);
    if (d > today) break;
    row(d);
  }

  const todayMs = Date.parse(today + "T00:00:00Z");
  const retention = q.retention.map(([cohort, installs, week2]) => {
    const start = day(cohort);
    return {
      cohort: start,
      installs,
      week2_active: week2,
      week2_rate: installs
        ? Math.round((week2 / installs) * 1000) / 1000
        : null,
      // the cohort's last install is past day 14
      complete: Date.parse(start + "T00:00:00Z") + 21 * 86400e3 <= todayMs,
    };
  });

  let github = prev?.github || null;
  if (gh?.repo) {
    let zips = 0;
    let updates = 0;
    let latest = null;
    for (const rel of gh.releases) {
      if (latest === null && !rel.draft && !rel.prerelease)
        latest = rel.tag_name;
      for (const a of rel.assets || []) {
        if (a.name.endsWith(".zip")) zips += a.download_count;
        else if (a.name.endsWith(".tar.gz")) updates += a.download_count;
      }
    }
    github = {
      updated_at,
      stars: gh.repo.stargazers_count,
      forks: gh.repo.forks_count,
      watchers: gh.repo.subscribers_count,
      zip_downloads: zips,
      update_downloads: updates,
      releases: gh.releases.length,
      latest_release: latest,
    };
  }

  return {
    daily: {
      updated_at,
      rows: [...days.values()].sort((a, b) => (a.day < b.day ? -1 : 1)),
    },
    retention: { updated_at, rows: retention },
    github,
    models: {
      updated_at,
      rows: q.models.map(([file, repo, downloads, last_7_days]) => ({
        file,
        repo: repo || "",
        downloads,
        last_7_days,
      })),
    },
    models_in_use: {
      updated_at,
      rows: (q.models_in_use || []).map(
        ([model, macs, dictations, meetings]) => ({
          // "handy-computer/parakeet-ultra-gguf/parakeet-ultra-Q8_0.gguf" → its file
          model: String(model || "—")
            .split("/")
            .pop(),
          macs,
          dictations: dictations || 0,
          meetings: meetings || 0,
        }),
      ),
    },
    pages: {
      updated_at,
      rows: q.pages.map(([page, views, rendered]) => ({
        page,
        views,
        rendered,
      })),
    },
    transitions: {
      updated_at,
      rows: q.transitions.map(([from, to, count]) => ({ from, to, count })),
    },
    sales: {
      updated_at,
      // Live since 7 Dec 2026. Counts stay off this public JSON (Robin,
      // 2026-12-08); purchases are PostHog events from website-counter/src/sales.js.
      live: true,
      status: "live · Zahlen in PostHog",
      purchases: null,
      revenue_eur: null,
    },
  };
}

async function ghJson(path) {
  const res = await fetch(`https://api.github.com/${path}`, {
    headers: {
      Accept: "application/vnd.github+json",
      "User-Agent": "sokki-counter",
    },
  });
  if (!res.ok) throw new Error(`github ${res.status} ${path}`);
  return res.json();
}

async function ghAll(path) {
  const out = [];
  for (let page = 1; page <= 10; page++) {
    const part = await ghJson(
      `${path}${path.includes("?") ? "&" : "?"}per_page=100&page=${page}`,
    );
    out.push(...part);
    if (part.length < 100) break;
  }
  return out;
}

async function github() {
  const [repo, releases] = await Promise.all([
    ghJson(`repos/${REPO}`),
    ghAll(`repos/${REPO}/releases`),
  ]);
  return { repo, releases };
}

/** Runs every query, builds the documents and stores them in D1's cache. */
export async function refreshLaunchMetrics(env, nowDate = new Date()) {
  if (!env.POSTHOG_QUERY_KEY) return null;
  const keys = Object.keys(QUERIES);
  const results = await Promise.all(keys.map((k) => hogql(env, QUERIES[k])));
  const q = Object.fromEntries(keys.map((k, i) => [k, results[i]]));
  let gh = null;
  try {
    gh = await github();
  } catch (e) {
    // GitHub's unauthenticated limit is per IP; keep the last numbers.
    console.log("launch github", String(e));
  }
  const docs = build(q, gh, await stored(env), nowDate);
  docs.sharing = await sharing(env);
  await env.DB.prepare(
    `INSERT INTO cache (key, value, updated) VALUES (?1, ?2, ?3)
     ON CONFLICT(key) DO UPDATE SET value = ?2, updated = ?3`,
  )
    .bind(CACHE_KEY, JSON.stringify(docs), Math.floor(nowDate.getTime() / 1000))
    .run();
  return docs;
}

/**
 * How many installs share data, from the counter's own tables (counts only).
 * "Send error reports" and "Share usage" both send one report a day
 * (`usage`), which says which of the two is on (`consent`; reports from
 * before the split in 0.2.116 had both). "Share all my recordings" sets
 * `donate` on the install's row, and the row goes when it is turned off.
 */
async function sharing(env) {
  const r = await env.DB.prepare(
    `WITH week AS (SELECT id,
         max(coalesce(json_extract(report, '$.consent.errors'), 1)) AS errors,
         max(coalesce(json_extract(report, '$.consent.usage'), 1)) AS usage
       FROM usage WHERE day >= date('now', '-7 day') GROUP BY id)
     SELECT
       (SELECT count(*) FROM week WHERE errors = 1) AS errors_7d,
       (SELECT count(*) FROM week WHERE usage = 1) AS usage_7d,
       (SELECT count(*) FROM installs WHERE donate = 1) AS recordings_on,
       (SELECT count(DISTINCT id) FROM donations
          WHERE received >= strftime('%s', 'now', '-7 day')) AS recordings_7d`,
  ).first();
  return r || null;
}

async function stored(env) {
  const row = await env.DB.prepare(
    "SELECT value, updated FROM cache WHERE key = ?1",
  )
    .bind(CACHE_KEY)
    .first();
  return row ? { ...JSON.parse(row.value), _updated: row.updated } : null;
}

const headers = {
  "Content-Type": "application/json; charset=utf-8",
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, OPTIONS",
  "Cache-Control": "public, max-age=300",
  "X-Robots-Tag": "noindex",
};

/** GET /launch-metrics: the stored documents; a stale copy is refreshed in the background. */
export async function launchMetrics(env, ctx) {
  const docs = await stored(env);
  const age = docs ? Date.now() / 1000 - docs._updated : Infinity;
  if (age > STALE_S && env.POSTHOG_QUERY_KEY) {
    // Mark it first so a burst of requests starts one refresh, not many.
    if (docs)
      await env.DB.prepare("UPDATE cache SET updated = ?2 WHERE key = ?1")
        .bind(CACHE_KEY, Math.floor(Date.now() / 1000) - STALE_S + 600)
        .run();
    ctx.waitUntil(
      refreshLaunchMetrics(env).catch((e) => console.log("launch", String(e))),
    );
  }
  if (!docs)
    return new Response(JSON.stringify({ error: "not ready" }), {
      status: 503,
      headers,
    });
  delete docs._updated;
  return new Response(JSON.stringify(docs), { headers });
}
