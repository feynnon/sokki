// The app's read of /total adds one to a plain count ("app_ping"):
// node --test counter/test/ping.test.mjs
import { test, afterEach } from "node:test";
import assert from "node:assert/strict";
import worker, { ping } from "../src/index.js";

const realFetch = globalThis.fetch;
afterEach(() => (globalThis.fetch = realFetch));

/** A stand-in D1 holding the `cache` table only. */
function cacheDB(rows = new Map()) {
  const stmt = (sql) => {
    const s = {
      args: [],
      bind: (...a) => ((s.args = a), s),
      first: async () => {
        if (sql.includes("key = ?1")) return rows.has(s.args[0]) ? { value: rows.get(s.args[0]) } : null;
        const m = sql.match(/key = '(\w+)'/);
        return m && rows.has(m[1]) ? { value: rows.get(m[1]), updated: 9e9 } : null;
      },
      run: async () => {
        if (sql.startsWith("INSERT") && sql.includes("DO NOTHING") && !rows.has(s.args[0])) rows.set(s.args[0], s.args[1]);
        return {};
      },
      all: async () => ({ results: [] }),
    };
    return s;
  };
  return { rows, prepare: stmt };
}

function posthog() {
  const sent = [];
  globalThis.fetch = async (_u, init) => {
    sent.push(...JSON.parse(init.body).batch);
    return new Response("{}");
  };
  return sent;
}

const env = (db = cacheDB()) => ({ DB: db, POSTHOG_KEY: "phc_test", POSTHOG_HOST: "https://posthog.test" });
const totalReq = (ua, ip = "198.51.100.7") =>
  new Request("https://counter.test/total", { headers: { "user-agent": ua, "CF-Connecting-IP": ip } });
const ctx = () => {
  const waits = [];
  return { waits, waitUntil: (p) => waits.push(p) };
};

test("the app's /total read sends one app_ping without the IP address", async () => {
  const sent = posthog();
  const db = cacheDB(new Map([["total", JSON.stringify({ installs: 0 })]]));
  const c = ctx();
  const res = await worker.fetch(totalReq("ureq/3.0.12"), env(db), c);
  assert.equal(res.status, 200);
  await Promise.all(c.waits);
  assert.equal(sent.length, 1);
  assert.equal(sent[0].event, "app_ping");
  assert.equal(sent[0].distinct_id, "sokki-app", "no number made from the IP");
  assert.ok(!JSON.stringify(sent).includes("198.51.100.7"));
});

test("a browser reading /total is not counted", async () => {
  const sent = posthog();
  const db = cacheDB(new Map([["total", JSON.stringify({ installs: 0 })]]));
  const c = ctx();
  await worker.fetch(totalReq("Mozilla/5.0 Safari"), env(db), c);
  await Promise.all(c.waits);
  assert.equal(sent.length, 0);
});

test("a ping keeps nothing from the request", async () => {
  const sent = posthog();
  await ping(env(), new Date("2026-12-04T08:00:00Z"));
  assert.equal(sent.length, 1);
  assert.equal(sent[0].distinct_id, "sokki-app");
  assert.deepEqual(Object.keys(sent[0].properties).sort(), ["$geoip_disable", "$lib", "$process_person_profile"]);
});
