// A paid Paddle checkout gives a supporter code the app accepts; anything
// else gives none: node --test website-counter/test/supporter.test.mjs
import { test, afterEach } from "node:test";
import assert from "node:assert/strict";
import worker from "../src/index.js";
import { tierOf } from "../src/supporter.js";

const realFetch = globalThis.fetch;
afterEach(() => (globalThis.fetch = realFetch));

const TXN = "txn_01k9ppwf885xk7azx0xgnp6kp1";
const PRICES = { pri_a: "supporter", pri_b: "community", pri_c: "patron" };

async function keys() {
  const pair = await crypto.subtle.generateKey({ name: "Ed25519" }, true, ["sign", "verify"]);
  return { jwk: await crypto.subtle.exportKey("jwk", pair.privateKey), pub: pair.publicKey };
}

/** Paddle answers every transaction lookup with `txn` (or `status` alone). */
function paddle(txn, status = 200) {
  const calls = [];
  globalThis.fetch = async (url, init) => {
    calls.push({ url: String(url), auth: init?.headers?.authorization });
    return new Response(JSON.stringify({ data: txn }), { status });
  };
  return calls;
}

const env = (jwk, extra = {}) => ({
  PADDLE_ENV: "sandbox",
  PADDLE_PRICES: JSON.stringify(PRICES),
  PADDLE_API_KEY: "pdl_sdbx_apikey_test",
  SUPPORTER_SIGNING_JWK: JSON.stringify(jwk),
  ...extra,
});
const ctx = { passThroughOnException() {}, waitUntil() {} };
const post = (body) =>
  new Request("https://sokki.org/api/supporter/claim", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });

/** Checks the code like the app does (supporter.rs): signature over the payload text. */
async function verify(code, pub) {
  const [p, sig] = code.replace(/^sokki-/, "").split(".");
  const ok = await crypto.subtle.verify(
    { name: "Ed25519" },
    pub,
    Buffer.from(sig, "base64url"),
    new TextEncoder().encode(p),
  );
  return ok ? JSON.parse(Buffer.from(p, "base64url").toString()) : null;
}

test("a paid checkout gives a valid code with its tier", async () => {
  const { jwk, pub } = await keys();
  const calls = paddle({
    id: TXN,
    status: "completed",
    billed_at: "2026-12-02T10:00:00Z",
    items: [{ price: { id: "pri_b" } }],
  });
  const res = await worker.fetch(post({ txn: TXN }), env(jwk), ctx);
  assert.equal(res.status, 200);
  const { code, tier } = await res.json();
  assert.equal(tier, "community");
  assert.match(code, /^sokki-[\w-]+\.[\w-]+$/);
  assert.deepEqual(await verify(code, pub), { v: 1, via: "paddle", at: "2026-12-02", tier: "community" });
  assert.equal(calls[0].url, `https://sandbox-api.paddle.com/transactions/${TXN}`);
  assert.equal(calls[0].auth, "Bearer pdl_sdbx_apikey_test");
});

test("live mode asks the live API", async () => {
  const { jwk } = await keys();
  const calls = paddle({ status: "paid", items: [{ price: { id: "pri_a" } }] });
  const res = await worker.fetch(post({ txn: TXN }), env(jwk, { PADDLE_ENV: "live" }), ctx);
  assert.equal(res.status, 200);
  assert.ok(calls[0].url.startsWith("https://api.paddle.com/"));
});

test("unpaid, foreign or unknown transactions give no code", async () => {
  const { jwk } = await keys();
  paddle({ status: "ready", items: [{ price: { id: "pri_a" } }] });
  assert.equal((await worker.fetch(post({ txn: TXN }), env(jwk), ctx)).status, 409);
  paddle({ status: "canceled", items: [{ price: { id: "pri_a" } }] });
  assert.equal((await worker.fetch(post({ txn: TXN }), env(jwk), ctx)).status, 402);
  paddle({ status: "completed", items: [{ price: { id: "pri_someone_else" } }] });
  assert.equal((await worker.fetch(post({ txn: TXN }), env(jwk), ctx)).status, 402);
  paddle(null, 404);
  assert.equal((await worker.fetch(post({ txn: TXN }), env(jwk), ctx)).status, 404);
});

test("bad input never reaches Paddle", async () => {
  const { jwk } = await keys();
  const calls = paddle({});
  for (const txn of ["", "txn_short", "../transactions", 'txn_01k9ppwf885xk7azx0xgnp6kp1"']) {
    assert.equal((await worker.fetch(post({ txn }), env(jwk), ctx)).status, 400, txn);
  }
  const get = new Request("https://sokki.org/api/supporter/claim");
  assert.equal((await worker.fetch(get, env(jwk), ctx)).status, 405);
  assert.equal(calls.length, 0);
});

test("without keys the endpoint says it isn't live yet", async () => {
  paddle({});
  const res = await worker.fetch(post({ txn: TXN }), {}, ctx);
  assert.equal(res.status, 503);
});

test("several items: the highest tier counts", () => {
  const t = { status: "completed", items: [{ price: { id: "pri_a" } }, { price: { id: "pri_c" } }] };
  assert.equal(tierOf(t, PRICES), "patron");
});

function kv() {
  const m = new Map();
  return { m, get: async (k) => m.get(k) ?? null, put: async (k, v) => void m.set(k, v) };
}
const postPerks = (body) =>
  new Request("https://sokki.org/api/supporter/perks", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });

test("perks: Community gets a GitHub invite, Patron also a credits name", async () => {
  const { jwk } = await keys();
  const store = kv();
  const github = [];
  globalThis.fetch = async (url, init) => {
    if (String(url).includes("api.github.com")) {
      github.push({ url: String(url), auth: init.headers.authorization });
      return new Response("", { status: 201 });
    }
    return new Response(JSON.stringify({ data: { status: "completed", items: [{ price: { id: "pri_c" } }] } }));
  };
  const e = env(jwk, { SALTS: store, GITHUB_INVITE_TOKEN: "ghtok", SUPPORTERS_REPO: "o/r" });
  const res = await worker.fetch(postPerks({ txn: TXN, github: "@octo-cat", credit: "Ada L." }), e, ctx);
  assert.equal(res.status, 200);
  assert.equal((await res.json()).invited, true);
  assert.deepEqual(github, [{ url: "https://api.github.com/repos/o/r/collaborators/octo-cat", auth: "Bearer ghtok" }]);
  const saved = JSON.parse(store.m.get(`perk:${TXN}`));
  assert.equal(saved.github, "octo-cat");
  assert.equal(saved.credit, "Ada L.");
  assert.equal(saved.tier, "patron");
});

test("perks: without a token the name is kept for later; tiers are checked", async () => {
  const { jwk } = await keys();
  const store = kv();
  paddle({ status: "completed", items: [{ price: { id: "pri_b" } }] });
  const e = env(jwk, { SALTS: store });
  const ok = await worker.fetch(postPerks({ txn: TXN, github: "octocat" }), e, ctx);
  assert.equal(ok.status, 200);
  assert.equal((await ok.json()).invited, false);
  assert.equal(JSON.parse(store.m.get(`perk:${TXN}`)).github, "octocat");
  // Community can't put a name in the credits; nobody can send a bad GitHub name.
  assert.equal((await worker.fetch(postPerks({ txn: TXN, credit: "X" }), e, ctx)).status, 400);
  assert.equal((await worker.fetch(postPerks({ txn: TXN, github: "../x" }), e, ctx)).status, 400);
  // Supporter tier has no repo access.
  paddle({ status: "completed", items: [{ price: { id: "pri_a" } }] });
  assert.equal((await worker.fetch(postPerks({ txn: TXN, github: "octocat" }), e, ctx)).status, 400);
});

test("Community buyers show up once in Slack with their Paddle mail", async () => {
  const { jwk } = await keys();
  const store = kv();
  const posts = [];
  globalThis.fetch = async (url, init) => {
    const u = String(url);
    if (u.startsWith("https://hooks.slack.test")) {
      posts.push(JSON.parse(init.body).text);
      return new Response("ok");
    }
    if (u.includes("/customers/")) return new Response(JSON.stringify({ data: { email: "ada@example.com" } }));
    return new Response(JSON.stringify({ data: { status: "completed", customer_id: "ctm_1", items: [{ price: { id: "pri_b" } }] } }));
  };
  const e = env(jwk, { SALTS: store, SLACK_WEBHOOK_URL: "https://hooks.slack.test/x" });
  for (let i = 0; i < 2; i++) {
    const waits = [];
    const c = { passThroughOnException() {}, waitUntil: (p) => waits.push(p) };
    assert.equal((await worker.fetch(post({ txn: TXN }), e, c)).status, 200);
    await Promise.all(waits);
  }
  assert.deepEqual(posts, [`New community supporter (sandbox): ada@example.com → invite to Slack (order ${TXN})`]);
});

test("Supporter tier doesn't go to Slack", async () => {
  const { jwk } = await keys();
  const posts = [];
  globalThis.fetch = async (url) => {
    if (String(url).startsWith("https://hooks.slack.test")) posts.push(1);
    return new Response(JSON.stringify({ data: { status: "completed", customer_id: "ctm_1", items: [{ price: { id: "pri_a" } }] } }));
  };
  const waits = [];
  const c = { passThroughOnException() {}, waitUntil: (p) => waits.push(p) };
  await worker.fetch(post({ txn: TXN }), env(jwk, { SALTS: kv(), SLACK_WEBHOOK_URL: "https://hooks.slack.test/x" }), c);
  await Promise.all(waits);
  assert.equal(posts.length, 0);
});

const postSlack = (code) =>
  new Request("https://sokki.org/api/supporter/slack", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ code }),
  });

test("Slack link only for a valid Community or Patron code", async () => {
  const { jwk } = await keys();
  const e = env(jwk, { SLACK_INVITE_URL: "https://join.slack.test/abc" });
  const { sign } = await import("../src/supporter.js");
  for (const tier of ["community", "patron"]) {
    const code = await sign(jwk, { v: 1, via: "paddle", at: "2026-12-04", tier });
    const r = await worker.fetch(postSlack(code), e, ctx);
    assert.equal(r.status, 200, tier);
    assert.equal((await r.json()).url, "https://join.slack.test/abc");
  }
  const supporter = await sign(jwk, { v: 1, via: "paddle", at: "2026-12-04", tier: "supporter" });
  assert.equal((await worker.fetch(postSlack(supporter), e, ctx)).status, 403);
  const old = await sign(jwk, { v: 1, via: "manual", at: "2026-11-24" });
  assert.equal((await worker.fetch(postSlack(old), e, ctx)).status, 403);
  const other = await keys();
  const foreign = await sign(other.jwk, { v: 1, via: "paddle", at: "2026-12-04", tier: "patron" });
  assert.equal((await worker.fetch(postSlack(foreign), e, ctx)).status, 403);
  const tampered = foreign.replace("sokki-", "sokki-x");
  assert.equal((await worker.fetch(postSlack(tampered), e, ctx)).status, 403);
  assert.equal((await worker.fetch(postSlack("hello"), e, ctx)).status, 403);
  const body = await (await worker.fetch(postSlack(supporter), e, ctx)).text();
  assert.ok(!body.includes("join.slack.test"));
});

test("Patron buyers show up in Slack marked as Patron", async () => {
  const { jwk } = await keys();
  const posts = [];
  globalThis.fetch = async (url, init) => {
    const u = String(url);
    if (u.startsWith("https://hooks.slack.test")) {
      posts.push(JSON.parse(init.body).text);
      return new Response("ok");
    }
    if (u.includes("/customers/")) return new Response(JSON.stringify({ data: { email: "ada@example.com" } }));
    return new Response(JSON.stringify({ data: { status: "completed", customer_id: "ctm_1", items: [{ price: { id: "pri_c" } }] } }));
  };
  const waits = [];
  const c = { passThroughOnException() {}, waitUntil: (p) => waits.push(p) };
  await worker.fetch(post({ txn: TXN }), env(jwk, { SALTS: kv(), SLACK_WEBHOOK_URL: "https://hooks.slack.test/x" }), c);
  await Promise.all(waits);
  assert.deepEqual(posts, [
    `New patron supporter (sandbox): ada@example.com → invite to Slack + mark as Patron (answers within 2 business days) (order ${TXN})`,
  ]);
});

test("a handed-out Slack link counts one slack_invite, without who", async () => {
  const { jwk } = await keys();
  const sent = [];
  const waits = [];
  globalThis.fetch = async (url, init) => {
    sent.push(JSON.parse(init.body));
    return new Response("{}");
  };
  const e = env(jwk, { SLACK_INVITE_URL: "https://join.slack.test/abc", POSTHOG_KEY: "phc_test", POSTHOG_HOST: "https://ph.test" });
  const c = { passThroughOnException() {}, waitUntil: (p) => waits.push(p) };
  const { sign } = await import("../src/supporter.js");
  const code = await sign(jwk, { v: 1, via: "paddle", at: "2026-12-08", tier: "community" });
  assert.equal((await worker.fetch(postSlack(code), e, c)).status, 200);
  const supporter = await sign(jwk, { v: 1, via: "paddle", at: "2026-12-08", tier: "supporter" });
  assert.equal((await worker.fetch(postSlack(supporter), e, c)).status, 403);
  await Promise.all(waits);
  assert.equal(sent.length, 1);
  const [ev] = sent[0].batch;
  assert.equal(ev.event, "slack_invite");
  assert.equal(ev.distinct_id, "sokki-app");
  assert.ok(!JSON.stringify(sent).includes(code));
});
