// "Share my typos": node --test counter/test/typos.test.mjs. Made-up words only.
import { test } from "node:test";
import assert from "node:assert/strict";
import worker, { cleanTypos } from "../src/index.js";

const ID = "0123456789abcdef0123456789abcdef";
const pair = { typed: "nciht", meant: "nicht", kind: "swap", source: "judge", lang: "de", layout: "qwertz", before: "das", after: "so" };

function fakeDB() {
  const calls = [];
  const stmt = (sql) => {
    const s = { sql, args: [], bind: (...a) => ((s.args = a), s),
      first: async () => (calls.push({ sql }), sql.includes("FROM installs WHERE id") ? { 1: 1 } : null),
      run: async () => (calls.push({ sql, args: s.args }), {}) };
    return s;
  };
  return { calls, prepare: stmt, batch: async (list) => list.forEach((s) => calls.push({ sql: s.sql, args: s.args })) };
}

async function post(body, DB = fakeDB()) {
  const res = await worker.fetch(
    new Request("https://counter/typos", { method: "POST", body: JSON.stringify(body) }),
    { DB },
    { waitUntil() {} },
  );
  return { status: res.status, body: await res.json(), calls: DB.calls };
}

test("pairs are stored, one row each, with the words around them", async () => {
  const r = await post({ id: ID, pairs: [pair, { ...pair, typed: "teh", meant: "the", lang: "en", before: "", after: "plan" }] });
  assert.equal(r.status, 200);
  assert.equal(r.body.stored, 2);
  const inserts = r.calls.filter((c) => c.sql.includes("INSERT INTO typos"));
  assert.equal(inserts.length, 2);
  assert.equal(inserts[0].args[2], "nciht");
  assert.equal(inserts[0].args[8], "das");
});

test("anything but word pairs is refused", () => {
  assert.equal(cleanTypos([{ ...pair, before: "Hallo, wie geht es dir heute?" }]), null, "a sentence");
  assert.equal(cleanTypos([{ ...pair, meant: "lea@example.com" }]), null, "an address");
  assert.equal(cleanTypos([{ ...pair, typed: "1234" }]), null, "a number");
  assert.equal(cleanTypos([{ ...pair, kind: "anything" }]), null, "an unknown kind");
  assert.equal(cleanTypos([{ ...pair, meant: "the plan works now" }]), null, "a phrase");
  assert.notEqual(cleanTypos([{ ...pair, typed: "wi rhaben", meant: "wir haben", kind: "space" }]), null, "two words");
  assert.equal(cleanTypos(Array(201).fill(pair)), null, "too many");
  assert.equal(cleanTypos([]), null, "none");
  assert.deepEqual(cleanTypos([{ ...pair, before: undefined, after: undefined }])[0].before, "");
});

test("a bad call stores nothing", async () => {
  const r = await post({ id: ID, pairs: [{ ...pair, after: "two words" }] });
  assert.equal(r.status, 400);
  assert.ok(!r.calls.some((c) => c.sql.includes("INSERT INTO typos")));
});

test("Delete what was shared takes the typos too", async () => {
  const src = await import("node:fs").then((fs) => fs.readFileSync(new URL("../src/index.js", import.meta.url), "utf8"));
  assert.match(src, /"tasks", "typos"\]\.map/);
});
