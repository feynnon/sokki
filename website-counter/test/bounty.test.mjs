// Bounties (Kopfgeld, Robin 2026-12-16): a paid bounty gives a credit code
// (v 2), the app picks it up by its token, and the credit becomes a one-use
// Paddle discount on the tier prices: node --test website-counter/test/bounty.test.mjs
import { test, afterEach } from "node:test";
import assert from "node:assert/strict";
import worker from "../src/index.js";
import { bountyOf, readCode, sign } from "../src/supporter.js";

const realFetch = globalThis.fetch;
afterEach(() => (globalThis.fetch = realFetch));

const TXN = "txn_01k9ppwf885xk7azx0xgnp6kp1";
const TOKEN = "tok_abcdefghijklmnopqrstuv";
const PRICES = { pri_a: "supporter", pri_b: "community", pri_c: "patron" };
const BOUNTY = { pri_2: 200, pri_5: 500, pri_10: 1000 };

const kv = () => {
  const m = new Map();
  return { m, get: async (k) => m.get(k) ?? null, put: async (k, v) => void m.set(k, v) };
};
const env = async (extra = {}) => {
  const pair = await crypto.subtle.generateKey({ name: "Ed25519" }, true, ["sign", "verify"]);
  const jwk = await crypto.subtle.exportKey("jwk", pair.privateKey);
  return {
    jwk,
    PADDLE_ENV: "sandbox",
    PADDLE_PRICES: JSON.stringify(PRICES),
    PADDLE_BOUNTY: JSON.stringify(BOUNTY),
    PADDLE_API_KEY: "pdl_sdbx_apikey_test",
    SUPPORTER_SIGNING_JWK: JSON.stringify(jwk),
    SALTS: kv(),
    ...extra,
  };
};
const post = (path, body) =>
  new Request(`https://sokki.org${path}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
const ctx = (waits = []) => ({ passThroughOnException() {}, waitUntil: (p) => waits.push(p) });

test("bountyOf sums paid bounty items only", () => {
  assert.equal(bountyOf({ status: "completed", items: [{ price: { id: "pri_5" } }] }, BOUNTY), 500);
  assert.equal(bountyOf({ status: "completed", items: [{ price: { id: "pri_2" }, quantity: 2 }] }, BOUNTY), 400);
  assert.equal(bountyOf({ status: "ready", items: [{ price: { id: "pri_5" } }] }, BOUNTY), 0);
  assert.equal(bountyOf({ status: "completed", items: [{ price: { id: "pri_a" } }] }, BOUNTY), 0);
});

test("a paid bounty gives a v2 credit code, picked up by the app's token, and tells Slack and the mailbox once", async () => {
  const mails = [];
  const e = await env({ SLACK_WEBHOOK_URL: "https://hooks.slack.test/x", MAIL: { send: async (m) => void mails.push(m) } });
  const posts = [];
  globalThis.fetch = async (url, init) => {
    if (String(url).startsWith("https://hooks.slack.test")) {
      posts.push(JSON.parse(init.body).text);
      return new Response("ok");
    }
    return new Response(
      JSON.stringify({
        data: {
          status: "completed",
          billed_at: "2026-12-16T10:00:00Z",
          custom_data: { t: TOKEN, ticket: "F-7K2QX" },
          items: [{ price: { id: "pri_5" } }],
        },
      }),
    );
  };
  // Before the page claimed the order, the app hears "pending".
  let res = await worker.fetch(post("/api/supporter/bounty", { t: TOKEN }), e, ctx());
  assert.equal(res.status, 409);
  for (let i = 0; i < 2; i++) {
    const waits = [];
    res = await worker.fetch(post("/api/supporter/claim", { txn: TXN }), e, ctx(waits));
    assert.equal(res.status, 200);
    await Promise.all(waits);
  }
  const { code, paid } = await res.json();
  assert.equal(paid, 500);
  const p = await readCode(e.jwk, code, 2);
  assert.deepEqual(p, { v: 2, via: "paddle", at: "2026-12-16", paid: 500 });
  // Never a supporter code: the app and the Slack link refuse v 2.
  assert.equal(await readCode(e.jwk, code), null);
  res = await worker.fetch(post("/api/supporter/bounty", { t: TOKEN }), e, ctx());
  assert.equal(res.status, 200);
  assert.equal((await res.json()).code, code);
  assert.deepEqual(posts, [`Bounty (sandbox): €5 on ticket F-7K2QX (order ${TXN})`]);
  assert.equal(mails.length, 1);
  assert.equal(mails[0].to, "hello@sokki.org");
  assert.equal(mails[0].subject, "Sokki bounty €5 on F-7K2QX (sandbox)");
});

test("bad tokens never reach KV", async () => {
  const e = await env();
  for (const t of ["", "short", "x".repeat(65), "has space in it 12345678"]) {
    const res = await worker.fetch(post("/api/supporter/bounty", { t }), e, ctx());
    assert.equal(res.status, 400, t);
  }
});

const paddleDiscounts = (made, id = "dsc_01test") =>
  (globalThis.fetch = async (url, init) => {
    made.push({ url: String(url), body: JSON.parse(init.body) });
    return new Response(JSON.stringify({ data: { id } }), { status: 201 });
  });

test("a credit becomes one discount on the tier prices, made once", async () => {
  const e = await env();
  const credit = await sign(e.jwk, { v: 2, via: "paddle", at: "2026-12-16", paid: 500 });
  const made = [];
  paddleDiscounts(made);
  for (let i = 0; i < 2; i++) {
    const res = await worker.fetch(post("/api/supporter/credit", { credit }), e, ctx());
    assert.equal(res.status, 200);
    assert.deepEqual(await res.json(), { given: 500, paid: 500, tier: "", discount: "dsc_01test" });
  }
  assert.equal(made.length, 1);
  assert.equal(made[0].url, "https://sandbox-api.paddle.com/discounts");
  assert.equal(made[0].body.type, "flat");
  assert.equal(made[0].body.amount, "500");
  assert.equal(made[0].body.currency_code, "EUR");
  assert.equal(made[0].body.usage_limit, 1);
  assert.deepEqual(made[0].body.restrict_to, Object.keys(PRICES));
});

test("a supporter's upgrade pays the difference, on the tiers above only", async () => {
  const e = await env();
  const code = await sign(e.jwk, { v: 1, via: "paddle", at: "2026-12-02", tier: "supporter" });
  const credit = await sign(e.jwk, { v: 2, via: "paddle", at: "2026-12-16", paid: 500 });
  const made = [];
  paddleDiscounts(made);
  let res = await worker.fetch(post("/api/supporter/credit", { code, credit }), e, ctx());
  assert.deepEqual(await res.json(), { given: 2000, paid: 500, tier: "supporter", discount: "dsc_01test" });
  assert.equal(made[0].body.amount, "2000");
  assert.deepEqual(made[0].body.restrict_to, ["pri_b", "pri_c"]);
  // A Patron has nothing above: no discount, still what they gave.
  const patron = await sign(e.jwk, { v: 1, via: "paddle", at: "2026-12-02", tier: "patron" });
  res = await worker.fetch(post("/api/supporter/credit", { code: patron }), e, ctx());
  assert.deepEqual(await res.json(), { given: 5900, paid: 0, tier: "patron", discount: null });
  assert.equal(made.length, 1);
});

test("foreign or broken codes get no credit", async () => {
  const e = await env();
  globalThis.fetch = async () => assert.fail("must not reach Paddle");
  const other = await env();
  const foreign = await sign(other.jwk, { v: 2, via: "paddle", at: "2026-12-16", paid: 500 });
  const supporterAsCredit = await sign(e.jwk, { v: 1, via: "paddle", at: "2026-12-16", tier: "supporter" });
  for (const body of [{ credit: foreign }, { credit: "junk" }, { credit: supporterAsCredit }, { code: "junk" }, {}]) {
    const res = await worker.fetch(post("/api/supporter/credit", body), e, ctx());
    assert.equal(res.status, 403, JSON.stringify(body));
  }
});

const merge = (e, body) => worker.fetch(post("/api/supporter/merge", body), e, ctx());

test("bounties add up to a tier: 15 € in total is a Supporter, the rest stays a credit", async () => {
  const e = await env();
  const c10 = await sign(e.jwk, { v: 2, via: "paddle", at: "2026-12-10", paid: 1000 });
  const c5 = await sign(e.jwk, { v: 2, via: "paddle", at: "2026-12-16", paid: 500 });
  let res = await merge(e, { credits: [c10, c5] });
  assert.equal(res.status, 200);
  const a = await res.json();
  assert.equal(a.total, 1500);
  assert.equal((await readCode(e.jwk, a.code)).tier, "supporter");
  assert.equal((await readCode(e.jwk, a.code)).via, "bounty");
  assert.equal(a.credit, undefined);
  // Counted once: the same credit again is refused.
  res = await merge(e, { credits: [c5] });
  assert.equal(res.status, 409);
  assert.deepEqual((await res.json()).merged, [c5]);
  // And no discount from it any more: only the tier's own value counts.
  const made = [];
  paddleDiscounts(made);
  res = await worker.fetch(post("/api/supporter/credit", { code: a.code, credit: c5 }), e, ctx());
  assert.deepEqual(await res.json(), { given: 1500, paid: 0, tier: "supporter", discount: "dsc_01test" });
  assert.equal(made[0].body.amount, "1500");
});

test("a supporter's bounties climb to Community; below the next tier the code stays", async () => {
  const e = await env();
  const code = await sign(e.jwk, { v: 1, via: "paddle", at: "2026-12-02", tier: "supporter" });
  const c10 = await sign(e.jwk, { v: 2, via: "paddle", at: "2026-12-16", paid: 1000 });
  let a = await (await merge(e, { code, credits: [c10] })).json();
  assert.equal(a.total, 2500);
  assert.equal(a.code, code);
  const left = await readCode(e.jwk, a.credit, 2);
  assert.equal(left.via, "bounty");
  assert.equal(left.paid, 1000);
  const c5 = await sign(e.jwk, { v: 2, via: "paddle", at: "2026-12-17", paid: 500 });
  a = await (await merge(e, { code, credits: [a.credit, c5] })).json();
  assert.equal(a.total, 3000);
  assert.equal((await readCode(e.jwk, a.code)).tier, "community");
  assert.equal((await readCode(e.jwk, a.credit, 2)).paid, 100);
});

test("merge refuses foreign codes and empty requests", async () => {
  const e = await env();
  const other = await env();
  const foreign = await sign(other.jwk, { v: 2, via: "paddle", at: "2026-12-16", paid: 500 });
  const ok = await sign(e.jwk, { v: 2, via: "paddle", at: "2026-12-16", paid: 500 });
  assert.equal((await merge(e, { credits: [foreign] })).status, 403);
  assert.equal((await merge(e, { code: "junk", credits: [ok] })).status, 403);
  assert.equal((await merge(e, { credits: [] })).status, 400);
  // Nothing was marked by the refused requests.
  assert.equal((await merge(e, { credits: [ok] })).status, 200);
});

test("a tier bought with a bounty's discount spends the credit", async () => {
  const e = await env();
  const credit = await sign(e.jwk, { v: 2, via: "paddle", at: "2026-12-16", paid: 500 });
  paddleDiscounts([], "dsc_01spent");
  await worker.fetch(post("/api/supporter/credit", { credit }), e, ctx());
  globalThis.fetch = async () =>
    new Response(
      JSON.stringify({
        data: { status: "completed", discount_id: "dsc_01spent", items: [{ price: { id: "pri_a" } }] },
      }),
    );
  const res = await worker.fetch(post("/api/supporter/claim", { txn: TXN }), e, ctx());
  assert.equal(res.status, 200);
  assert.equal((await merge(e, { credits: [credit] })).status, 409);
});

// ----- Paddle's webhook -----

const SECRET = "pdl_ntfset_test_secret";
const hmac = async (secret, text) => {
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  return Buffer.from(await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(text))).toString("hex");
};
const hook = async (e, event, { ts = Math.floor(Date.now() / 1000), secret = SECRET, header } = {}) => {
  const raw = JSON.stringify(event);
  const sig = header ?? `ts=${ts};h1=${await hmac(secret, `${ts}:${raw}`)}`;
  return worker.fetch(
    new Request("https://sokki.org/api/paddle/webhook", {
      method: "POST",
      headers: { "content-type": "application/json", "paddle-signature": sig },
      body: raw,
    }),
    e,
    ctx(),
  );
};
const BOUNTY_EVENT = {
  event_id: "evt_01test",
  event_type: "transaction.completed",
  occurred_at: "2026-12-16T10:00:00Z",
  data: {
    id: TXN,
    status: "completed",
    billed_at: "2026-12-16T10:00:00Z",
    custom_data: { t: TOKEN, ticket: "F-7K2QX" },
    items: [{ price: { id: "pri_5" }, quantity: 1 }],
  },
};

test("the webhook stores a bounty for the app, without the page", async () => {
  const e = await env({ PADDLE_WEBHOOK_SECRET: SECRET });
  globalThis.fetch = async () => assert.fail("no Paddle API call needed");
  const res = await hook(e, BOUNTY_EVENT);
  assert.equal(res.status, 200);
  const got = await worker.fetch(post("/api/supporter/bounty", { t: TOKEN }), e, ctx());
  assert.equal(got.status, 200);
  const p = await readCode(e.jwk, (await got.json()).code, 2);
  assert.deepEqual(p, { v: 2, via: "paddle", at: "2026-12-16", paid: 500 });
});

test("the webhook refuses a wrong, missing or old signature", async () => {
  const e = await env({ PADDLE_WEBHOOK_SECRET: SECRET });
  const old = Math.floor(Date.now() / 1000) - 600;
  for (const opts of [{ secret: "wrong" }, { header: "" }, { header: "ts=1;h1=abc" }, { ts: old }]) {
    const res = await hook(e, BOUNTY_EVENT, opts);
    assert.equal(res.status, 401, JSON.stringify(opts));
  }
  assert.equal(e.SALTS.m.size, 0);
  // A body changed after signing.
  const ts = Math.floor(Date.now() / 1000);
  const sig = `ts=${ts};h1=${await hmac(SECRET, `${ts}:${JSON.stringify(BOUNTY_EVENT)}`)}`;
  const res = await hook(e, { ...BOUNTY_EVENT, data: { ...BOUNTY_EVENT.data, items: [{ price: { id: "pri_10" } }] } }, { header: sig });
  assert.equal(res.status, 401);
  // Without a secret set, the webhook is off.
  assert.equal((await hook(await env(), BOUNTY_EVENT)).status, 503);
});

test("during a secret rotation either h1 is accepted; other events are ignored", async () => {
  const e = await env({ PADDLE_WEBHOOK_SECRET: SECRET });
  const ts = Math.floor(Date.now() / 1000);
  const raw = JSON.stringify(BOUNTY_EVENT);
  const header = `ts=${ts};h1=${await hmac("old_secret", `${ts}:${raw}`)};h1=${await hmac(SECRET, `${ts}:${raw}`)}`;
  assert.equal((await hook(e, BOUNTY_EVENT, { header })).status, 200);
  const other = await env({ PADDLE_WEBHOOK_SECRET: SECRET });
  const res = await hook(other, { ...BOUNTY_EVENT, event_type: "transaction.created" });
  assert.equal(res.status, 200);
  assert.equal(other.SALTS.m.size, 0);
});
