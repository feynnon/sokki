// Unit tests for POST /feedback: node --test counter/test/feedback.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import worker, { cleanFeedback, newRef, expireFeedback, feedbackMail } from "../src/index.js";

const FEEDBACK_DAYS = 90;

function fakeDB() {
  const runs = [];
  const stmt = (sql) => {
    const s = {
      sql,
      args: [],
      bind: (...a) => ((s.args = a), s),
      first: async () => null,
      run: async () => (runs.push({ sql, args: s.args }), {}),
      all: async () => ({ results: [] }),
    };
    return s;
  };
  return { runs, prepare: stmt, batch: async () => {} };
}

const ID = "fedcba9876543210fedcba9876543210";
// A proof of work for ID (24 zero bits), found once.
function pow(id) {
  for (let n = 0; ; n++) {
    const p = n.toString(16);
    const h = createHash("sha256").update(`sokki:${id}:${p}`).digest();
    if (h[0] === 0 && h[1] === 0 && h[2] === 0) return p;
  }
}
const POW = pow(ID);

const made = {
  kind: "bug",
  text: "Diktate kommen in Slack seit heute früh nicht an",
  report: { title: "Slack posts fail", summary: "Since this morning.", steps: ["Dictate"] },
  parts: { log: ["[sokki::slack][WARN] post failed: 401"], device: ["Sokki 0.2.156"] },
  supporter: { tier: "community", since: "2026-11" },
  version: "0.2.156",
  ui_language: "de",
  written_by: "gemma-4-e4b",
};

const post = (body, env, waits = []) =>
  worker.fetch(
    new Request("https://counter.test/feedback", {
      method: "POST",
      headers: { "Content-Type": "application/json", "CF-Connecting-IP": "203.0.113.9" },
      body: JSON.stringify(body),
    }),
    env,
    { waitUntil: (p) => waits.push(p) },
  );

test("a feedback is stored and answered with its ref", async () => {
  const env = { DB: fakeDB() };
  const res = await post({ id: ID, pow: POW, ...made }, env);
  assert.equal(res.status, 200);
  const { ok, ref } = await res.json();
  assert.equal(ok, true);
  assert.match(ref, /^F-[2-9A-HJ-NP-Z]{5}$/);
  const insert = env.DB.runs.find((r) => r.sql.includes("INSERT INTO feedback"));
  assert.equal(insert.args[0], ref);
  assert.equal(insert.args[1], "bug");
  const stored = JSON.parse(insert.args[2]);
  assert.equal(stored.supporter.tier, "community");
  assert.deepEqual(stored.parts.log, made.parts.log);
  // No id, no proof of work, nothing about the sender.
  assert.equal(stored.id, undefined);
  assert.equal(stored.pow, undefined);
});

test("without a proof of work nothing is stored", async () => {
  const env = { DB: fakeDB() };
  const res = await post({ id: ID, ...made }, env);
  assert.equal(res.status, 403);
  assert.equal(env.DB.runs.length, 0);
});

test("the feedback limit answers slow down", async () => {
  const env = { DB: fakeDB(), FEEDBACK_LIMIT: { limit: async () => ({ success: false }) } };
  const res = await post({ id: ID, pow: POW, ...made }, env);
  assert.equal(res.status, 429);
});

test("only a problem or a wish with text, known tiers and short lines", () => {
  assert.equal(cleanFeedback({ ...made, kind: "spam" }), null);
  assert.equal(cleanFeedback({ ...made, text: "  " }), null);
  assert.equal(cleanFeedback({ ...made, supporter: { tier: "gold", since: "2026-11" } }), null);
  assert.equal(cleanFeedback({ ...made, parts: { "Bad Key": ["x"] } }), null);
  const c = cleanFeedback({
    ...made,
    kind: "wish",
    report: null,
    parts: { usage: ["x".repeat(500)], extra: Array(100).fill("y") },
    version: "<script>",
  });
  assert.equal(c.parts.usage[0].length, 300);
  assert.equal(c.parts.extra.length, 60);
  assert.equal(c.version, "");
  assert.equal(c.report, null);
});

test("refs are short and unambiguous", () => {
  for (let i = 0; i < 200; i++) assert.match(newRef(), /^F-[23456789ABCDEFGHJKLMNPQRSTUVWXYZ]{5}$/);
});

test("feedback older than its days is deleted", async () => {
  const env = { DB: fakeDB() };
  await expireFeedback(env, 1_000_000_000);
  assert.equal(env.DB.runs[0].args[0], 1_000_000_000 - FEEDBACK_DAYS * 86400);
});

test("each stored ticket sends one notice mail to hello@sokki.org, without its content", async () => {
  const mails = [];
  const env = { DB: fakeDB(), MAIL: { send: async (m) => void mails.push(m) } };
  const waits = [];
  const res = await post({ id: ID, pow: POW, ...made }, env, waits);
  assert.equal(res.status, 200);
  await Promise.all(waits);
  const { ref } = await res.json();
  assert.equal(mails.length, 1);
  const m = mails[0];
  assert.equal(m.to, "hello@sokki.org");
  assert.equal(m.from.email, "feedback@sokki.org");
  assert.equal(m.subject, `Sokki problem ${ref} · community`);
  // The app promises EU storage and deletion after 90 days: nothing the
  // person wrote or Sokki gathered goes into the mailbox.
  const all = JSON.stringify(m);
  for (const secret of [made.text, made.report.title, made.report.summary, made.parts.log[0], "Slack"]) {
    assert.ok(!all.includes(secret), secret);
  }
});

test("a failing mail never fails the ticket", async () => {
  const env = { DB: fakeDB(), MAIL: { send: async () => { throw new Error("E_RECIPIENT_NOT_ALLOWED"); } } };
  const waits = [];
  const res = await post({ id: ID, pow: POW, ...made }, env, waits);
  assert.equal(res.status, 200);
  await Promise.all(waits);
});

test("a wish without supporter reads plainly", () => {
  const m = feedbackMail("F-ABCDE", { kind: "wish", supporter: null, version: "0.2.170", ui_language: "en", written_by: "" });
  assert.equal(m.subject, "Sokki wish F-ABCDE");
  assert.match(m.text, /New ticket F-ABCDE: Wish\./);
});
