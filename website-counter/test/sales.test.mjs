// Completed Paddle purchases reach PostHog once each, without buyer data:
// node --test website-counter/test/sales.test.mjs
import { test, afterEach } from "node:test";
import assert from "node:assert/strict";
import { countSales, purchaseEvent, SALES_START } from "../src/sales.js";

const realFetch = globalThis.fetch;
afterEach(() => (globalThis.fetch = realFetch));

const PRICES = { pri_a: "supporter", pri_b: "community", pri_c: "patron" };
const txn = (id, price, billed) => ({
  id,
  status: "completed",
  customer_id: "ctm_made_up",
  billed_at: billed,
  currency_code: "EUR",
  items: [{ price: { id: price } }],
  details: {
    totals: { grand_total: "2900", earnings: "2246", currency_code: "EUR" },
    payout_totals: { earnings: "2393", currency_code: "USD" },
  },
});

function kv() {
  const m = new Map();
  return { get: async (k) => m.get(k) ?? null, put: async (k, v) => void m.set(k, v), m };
}
const env = (extra = {}) => ({
  PADDLE_ENV: "live",
  PADDLE_API_KEY: "pdl_live_apikey_test",
  PADDLE_PRICES: JSON.stringify(PRICES),
  SALTS: kv(),
  ...extra,
});

function paddle(pages) {
  const urls = [];
  globalThis.fetch = async (url) => {
    urls.push(String(url));
    const data = pages.shift() || [];
    return new Response(JSON.stringify({ data, meta: { pagination: { has_more: false } } }));
  };
  return urls;
}

test("a purchase event has tier and amounts, never buyer data", () => {
  const e = purchaseEvent(txn("txn_1", "pri_b", "2026-12-09T10:00:00.123Z"), PRICES);
  assert.equal(e.event, "purchase");
  assert.deepEqual(
    [e.properties.tier, e.properties.total, e.properties.currency, e.properties.earnings, e.properties.payout_currency],
    ["community", 29, "EUR", 23.93, "USD"],
  );
  const text = JSON.stringify(e);
  assert.ok(!text.includes("ctm_made_up") && !text.includes("txn_1"));
  assert.equal(e.timestamp, "2026-12-09T10:00:00.123Z");
});

test("unknown prices aren't counted", () => {
  assert.equal(purchaseEvent(txn("txn_1", "pri_other", "2026-12-09T10:00:00Z"), PRICES), null);
});

test("each purchase is sent once; the cursor moves after PostHog took it", async () => {
  const e = env();
  const urls = paddle([[txn("txn_1", "pri_a", "2026-12-09T10:00:00Z"), txn("txn_2", "pri_c", "2026-12-09T11:00:00Z")]]);
  const sent = [];
  assert.equal(await countSales(e, async (_env, batch) => (sent.push(...batch), true)), 2);
  assert.ok(urls[0].startsWith("https://api.paddle.com/transactions?status=completed"));
  assert.ok(urls[0].includes(encodeURIComponent(SALES_START)));
  assert.deepEqual(sent.map((s) => s.properties.tier), ["supporter", "patron"]);
  assert.equal(e.SALTS.m.get("sales-cursor"), "2026-12-09T11:00:00Z");

  const urls2 = paddle([[]]);
  assert.equal(await countSales(e, async () => assert.fail("nothing new to send")), 0);
  assert.ok(urls2[0].includes(encodeURIComponent("2026-12-09T11:00:00Z")));
});

test("a failed PostHog send keeps the cursor, so the hour is sent again", async () => {
  const e = env();
  paddle([[txn("txn_1", "pri_a", "2026-12-09T10:00:00Z")]]);
  assert.equal(await countSales(e, async () => false), 0);
  assert.equal(e.SALTS.m.get("sales-cursor"), undefined);
});

test("a Paddle error sends nothing", async () => {
  globalThis.fetch = async () => new Response("no", { status: 500 });
  assert.equal(await countSales(env(), async () => assert.fail("must not send")), 0);
});

test("without a Paddle key it does nothing", async () => {
  globalThis.fetch = async () => assert.fail("no fetch");
  assert.equal(await countSales(env({ PADDLE_API_KEY: undefined }), async () => true), 0);
});
