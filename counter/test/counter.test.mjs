// Unit tests for the counter: node --test counter/test/counter.test.mjs
// A stand-in D1 answers the few queries these paths make.
import { test } from "node:test";
import assert from "node:assert/strict";
import worker, { shouldRelay, posthogEvents, storedBytes } from "../src/index.js";

function fakeDB(answers = {}) {
  const calls = [];
  const stmt = (sql) => {
    const s = {
      sql,
      args: [],
      bind: (...a) => ((s.args = a), s),
      first: async () => {
        calls.push(sql);
        for (const [k, v] of Object.entries(answers)) if (sql.includes(k)) return v;
        return null;
      },
      run: async () => (calls.push(sql), {}),
      all: async () => (calls.push(sql), { results: [] }),
    };
    return s;
  };
  return { calls, prepare: stmt, batch: async (list) => list.forEach((s) => calls.push(s.sql)) };
}

const ID = "0123456789abcdef0123456789abcdef";
const oldReport = {
  id: ID,
  app: { version: "0.2.12", model: "parakeet" },
  activity: { dictations: 3, meetings: [] },
  problems: ["[sokki][WARN] something"],
};
const newReport = { ...oldReport, usage: { events: [], counts: { dictation_typed: 3 } } };

async function postUsage(report) {
  // knownId: an id from before the proof of work, so no pow is needed here.
  const env = {
    DB: fakeDB({ "FROM installs WHERE id": { 1: 1 } }),
    POSTHOG_KEY: "phc_test",
    POSTHOG_HOST: "https://posthog.invalid",
  };
  const sent = [];
  const realFetch = globalThis.fetch;
  globalThis.fetch = async (url, init) => (sent.push({ url, body: JSON.parse(init.body) }), new Response("{}"));
  const waits = [];
  try {
    const res = await worker.fetch(
      new Request("https://counter/usage", { method: "POST", body: JSON.stringify(report) }),
      env,
      { waitUntil: (p) => waits.push(p) },
    );
    await Promise.all(waits);
    return { status: res.status, sent, calls: env.DB.calls };
  } finally {
    globalThis.fetch = realFetch;
  }
}

test("an old app's report stays in D1 and never reaches PostHog", async () => {
  const r = await postUsage(oldReport);
  assert.equal(r.status, 200);
  assert.ok(r.calls.some((s) => s.includes("INSERT INTO usage")), "stored in D1");
  assert.equal(r.sent.length, 0);
});

test("a report with the usage part goes to PostHog, without anything unknown", async () => {
  const r = await postUsage({
    ...newReport,
    usage: { ...newReport.usage, events: [{ event: "evil", at: 1795000000, props: { text: "secret" } }] },
  });
  assert.equal(r.status, 200);
  assert.equal(r.sent.length, 1);
  const names = r.sent[0].body.batch.map((e) => e.event);
  assert.deepEqual(names, ["app_daily", "app_problem"]);
  assert.equal(r.sent[0].body.batch[0].properties.$lib, "sokki-app");
  assert.ok(!JSON.stringify(r.sent[0].body).includes("secret"));
});

test("shouldRelay wants an object under usage", () => {
  assert.equal(shouldRelay(oldReport), false);
  assert.equal(shouldRelay({ usage: [] }), false);
  assert.equal(shouldRelay({ usage: null }), false);
  assert.equal(shouldRelay(newReport), true);
});

test("posthogEvents drops events outside the list", () => {
  const out = posthogEvents(ID, { ...newReport, usage: { events: [{ event: "crash", at: 1795000000, props: { place: "src/x.rs:1" } }, { event: "nope", at: 1795000000 }] } }, 1795000100);
  assert.deepEqual(out.map((e) => e.event), ["app_daily", "crash", "app_problem"]);
});

test("dictation problems and the Mac's model, cores and free disk reach PostHog", () => {
  const r = {
    ...newReport,
    device: { os: "macos", os_version: "15.1", model: "Mac14,2", chip: "Apple M2", cores: 8, ram_gb: 8, disk_gb: { size: 245, free: 12 } },
    usage: { events: [{ event: "dictation_problem", at: 1795000000, props: { kind: "paste_not_read", audio_s: 94.5, wait_ms: 21000, load1: 14.2, mem_free_pct: 9, thermal: 2 } }] },
  };
  const out = posthogEvents(ID, r, 1795000100);
  const daily = out.find((e) => e.event === "app_daily").properties;
  assert.equal(daily.device_model, "Mac14,2");
  assert.equal(daily.cores, 8);
  assert.equal(daily.disk_free_gb, 12);
  const intel = posthogEvents(ID, { ...r, device: { chip: "Intel(R) Core(TM) i7-8850H CPU @ 2.60GHz" } }, 1795000100);
  assert.equal(intel[0].properties.chip, "Intel(R) Core(TM) i7-8850H CPU @ 2.60GHz");
  const p = out.find((e) => e.event === "dictation_problem").properties;
  assert.equal(p.kind, "paste_not_read");
  assert.equal(p.load1, 14.2);
  assert.equal(p.mem_free_pct, 9);
  // Anything that isn't a plain model name is dropped, not passed on.
  const pc = posthogEvents(ID, { ...r, device: { os: "windows", model: "LENOVO 20XW00A1GE" } }, 1795000100);
  assert.equal(pc[0].properties.device_model, "LENOVO 20XW00A1GE");
  const odd = posthogEvents(ID, { ...r, device: { model: "<script>" } }, 1795000100);
  assert.equal(odd[0].properties.device_model, undefined);
});

test("storedBytes sums once, then reads the running total", async () => {
  const empty = fakeDB({ "SUM(bytes)": { b: 1234 } });
  assert.equal(await storedBytes({ DB: empty }), 1234);
  assert.ok(empty.calls.some((s) => s.includes("SUM(bytes)")));
  const cached = fakeDB({ "key = 'audio_bytes'": { value: "5678" } });
  assert.equal(await storedBytes({ DB: cached }), 5678);
  assert.ok(!cached.calls.some((s) => s.includes("SUM(bytes)")));
});

test("one error the user sent: relayed as app_error_report, no daily figures", () => {
  const r = {
    kind: "error_report",
    app: { version: "0.2.114" },
    device: { os_version: "15.1" },
    error: { code: "TranscriptionFailed", detail: "model returned no text" },
    problems: ["[ERROR] transcription: empty"],
  };
  assert.equal(shouldRelay(r), true);
  const out = posthogEvents(ID, r, 1795000100);
  assert.deepEqual(out.map((e) => e.event), ["app_error_report", "app_problem"]);
  assert.equal(out[0].properties.code, "TranscriptionFailed");
  assert.equal(out.some((e) => e.event === "app_daily"), false);
});

// "Share my texts" (4 Dec 2026): text only, never audio.
async function postDonate(body, donate) {
  const db = fakeDB({
    "SELECT donate FROM installs": { donate },
    "FROM installs WHERE id": { 1: 1 },
  });
  const res = await worker.fetch(
    new Request("https://counter/donate", {
      method: "POST",
      body: JSON.stringify(body),
    }),
    { DB: db, DONATE_LIMIT: { limit: async () => ({ success: true }) } },
    { waitUntil: () => {} },
  );
  return { status: res.status, calls: db.calls, body: await res.json() };
}
const clip = {
  id: ID,
  clip: "dictation-20261204-101010123-ab12",
  language: "de",
  source: "dictation",
  seconds: 4,
  text: "Ein erfundener Satz.",
};

test("an install sharing texts stores the text without audio", async () => {
  const r = await postDonate(clip, 2);
  assert.equal(r.status, 200);
  assert.ok(
    r.calls.some(
      (s) => s.includes("INSERT INTO donations") && s.includes("0, ?6"),
    ),
  );
});

test("an install sharing texts can't send audio", async () => {
  const r = await postDonate({ ...clip, audio: "ZkxhQw==" }, 2);
  assert.equal(r.status, 400);
  assert.ok(!r.calls.some((s) => s.includes("INSERT INTO donations")));
});

test("an install sharing all recordings still needs audio", async () => {
  const r = await postDonate(clip, 1);
  assert.equal(r.status, 400);
  assert.equal(r.body.error, "bad audio");
});

test("an install that shares nothing is refused", async () => {
  const r = await postDonate(clip, 0);
  assert.equal(r.status, 403);
});
