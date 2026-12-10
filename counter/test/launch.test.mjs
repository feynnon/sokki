// The cockpit's numbers, worked out in the Worker (made-up rows):
// node --test counter/test/launch.test.mjs
import { test, afterEach } from "node:test";
import assert from "node:assert/strict";
import worker from "../src/index.js";
import {
  build,
  source,
  berlinDay,
  refreshLaunchMetrics,
} from "../src/launch.js";

const realFetch = globalThis.fetch;
afterEach(() => (globalThis.fetch = realFetch));

const empty = {
  sources: [],
  counts: [],
  rendered: [],
  pings: [],
  installs: [],
  rate: [[null, 0]],
  retention: [],
  models: [],
  models_in_use: [],
  pages: [],
  transitions: [],
};

test("sources: link tag first, then the referrer", () => {
  assert.equal(source("news.ycombinator.com", ""), "hn");
  assert.equal(source("", "ph"), "ph");
  assert.equal(source("lnkd.in", ""), "linkedin");
  assert.equal(source("$direct", ""), "direct");
  assert.equal(source("sokki.org", ""), "direct");
  assert.equal(source("", "newsletter"), "other");
  assert.equal(source("google.com", ""), "other");
});

test("berlinDay: late UTC evening is the next day in Berlin", () => {
  assert.equal(berlinDay(new Date("2026-12-03T23:30:00Z")), "2026-12-04");
});

test("build: days without gaps, sources, estimate, retention, GitHub", () => {
  const q = {
    ...empty,
    sources: [
      ["2026-11-25", "news.ycombinator.com", "", 5],
      ["2026-11-25", "$direct", "", 3],
    ],
    counts: [["2026-11-25", 8, 2, 1, "4", 12]],
    rendered: [["2026-11-25", 6]],
    rate: [[4, 3]],
    retention: [
      ["2026-11-23 00:00:00", 4, 1],
      ["2026-11-30 00:00:00", 2, 0],
    ],
    models: [["m.gguf", null, 7, 2]],
    models_in_use: [
      ["handy-computer/x-gguf/x-Q8_0.gguf", 3, 40, 2],
      [null, 1, null, 0],
    ],
  };
  const gh = {
    repo: { stargazers_count: 5, forks_count: 1, subscribers_count: 0 },
    releases: [
      { tag_name: "v2", prerelease: true, assets: [] },
      {
        tag_name: "v1",
        assets: [
          { name: "a.zip", download_count: 3 },
          { name: "a.tar.gz", download_count: 9 },
        ],
      },
    ],
  };
  const prev = {
    github: { stars: 3 },
    daily: { rows: [{ day: "2026-11-24", new_stars: 1 }] },
  };
  const d = build(q, gh, prev, new Date("2026-11-27T10:00:00Z"));
  assert.deepEqual(
    d.daily.rows.map((r) => r.day),
    ["2026-11-24", "2026-11-25", "2026-11-26", "2026-11-27"],
  );
  const r = d.daily.rows[1];
  assert.equal(r.views_hn, 5);
  assert.equal(r.views_direct, 3);
  assert.equal(r.zip_downloads, 4);
  assert.equal(r.update_checks, 12);
  assert.equal(r.apps_estimate, 3);
  assert.equal(r.rendered_views, 6);
  assert.equal(d.daily.rows[0].new_stars, 1, "earlier days keep their stars");
  assert.equal(
    d.daily.rows[3].new_stars,
    2,
    "growth since the last run goes to today",
  );
  assert.deepEqual(d.retention.rows[0], {
    cohort: "2026-11-23",
    installs: 4,
    week2_active: 1,
    week2_rate: 0.25,
    complete: false,
  });
  assert.equal(d.github.zip_downloads, 3);
  assert.equal(d.github.update_downloads, 9);
  assert.equal(d.github.latest_release, "v1");
  assert.deepEqual(d.models.rows, [
    { file: "m.gguf", repo: "", downloads: 7, last_7_days: 2 },
  ]);
  assert.deepEqual(d.models_in_use.rows, [
    { model: "x-Q8_0.gguf", macs: 3, dictations: 40, meetings: 2 },
    { model: "—", macs: 1, dictations: 0, meetings: 0 },
  ]);
  assert.equal(d.daily.updated_at, "2026-11-27T10:00:00Z");
});

test("build: GitHub down keeps the last numbers", () => {
  const prev = { github: { stars: 9, zip_downloads: 40 } };
  assert.deepEqual(
    build(empty, null, prev, new Date("2026-11-24T10:00:00Z")).github,
    prev.github,
  );
});

/** A stand-in D1 holding the `cache` table only. */
function cacheDB() {
  const rows = new Map();
  return {
    rows,
    prepare: (sql) => {
      const s = {
        a: [],
        bind: (...a) => ((s.a = a), s),
        first: async () =>
          sql.includes("errors_7d")
            ? { errors_7d: 3, usage_7d: 2, recordings_on: 1, recordings_7d: 1 }
            : rows.has(s.a[0])
              ? rows.get(s.a[0])
              : null,
        run: async () => {
          if (sql.startsWith("INSERT"))
            rows.set(s.a[0], { value: s.a[1], updated: s.a[2] });
          else if (sql.startsWith("UPDATE") && rows.has(s.a[0]))
            rows.get(s.a[0]).updated = s.a[1];
          return {};
        },
      };
      return s;
    },
  };
}

test("cron stores the numbers; GET /launch-metrics serves them with CORS; no key, no request", async () => {
  const DB = cacheDB();
  const asked = [];
  globalThis.fetch = async (url, init) => {
    asked.push(String(url));
    if (String(url).includes("posthog")) {
      assert.equal(init.headers.Authorization, "Bearer test-key");
      return Response.json({ results: [] });
    }
    if (String(url).endsWith("repos/feynnon/sokki"))
      return Response.json({
        stargazers_count: 2,
        forks_count: 0,
        subscribers_count: 0,
      });
    return Response.json([]);
  };
  const env = {
    DB,
    POSTHOG_API: "https://eu.posthog.com",
    POSTHOG_PROJECT: "1",
    POSTHOG_QUERY_KEY: "test-key",
  };
  await refreshLaunchMetrics(env);
  assert.ok(
    asked.some((u) => u.includes("eu.posthog.com/api/projects/1/query/")),
  );
  const waits = [];
  const res = await worker.fetch(
    new Request("https://c.example/launch-metrics"),
    env,
    { waitUntil: (p) => waits.push(p) },
  );
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("Access-Control-Allow-Origin"), "*");
  const body = await res.json();
  assert.equal(body.github.stars, 2);
  assert.deepEqual(body.sharing, {
    errors_7d: 3,
    usage_7d: 2,
    recordings_on: 1,
    recordings_7d: 1,
  });
  assert.ok(body.daily.rows.length > 0);
  assert.equal(body._updated, undefined);
  assert.equal(waits.length, 0, "fresh copy: no recompute");

  asked.length = 0;
  await refreshLaunchMetrics({ ...env, POSTHOG_QUERY_KEY: undefined });
  assert.equal(asked.length, 0);
});

test("GET /cockpit is an unlisted page; robots.txt disallows all", async () => {
  const page = await worker.fetch(
    new Request("https://c.example/cockpit"),
    {},
    {},
  );
  assert.match(page.headers.get("X-Robots-Tag"), /noindex/);
  assert.match(await page.text(), /fetch\("\/launch-metrics"/);
  const robots = await worker.fetch(
    new Request("https://c.example/robots.txt"),
    {},
    {},
  );
  assert.match(await robots.text(), /Disallow: \//);
});

test("build: real visits from entry renders; Macs per day as a range from counter reads", () => {
  const q = {
    ...empty,
    rendered: [["2026-11-24", 9, 4]],
    pings: [
      ["2026-11-24", 12],
      ["2026-11-25", 3],
    ],
    installs: [["2026-11-25", 0, 2]],
  };
  const [a, b] = build(q, null, null, new Date("2026-11-25T10:00:00Z")).daily
    .rows;
  assert.equal(a.rendered_views, 9);
  assert.equal(a.real_visits, 4);
  assert.deepEqual(
    [a.macs_low, a.macs_high],
    [3, 12],
    "at most 5 reads a Mac and day, at least 1",
  );
  assert.deepEqual(
    [b.macs_low, b.macs_high],
    [2, 3],
    "reporting installs are a floor",
  );
});
