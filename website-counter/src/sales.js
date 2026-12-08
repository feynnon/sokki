// Purchases for Robin's charts: once an hour the Worker asks Paddle for the
// transactions completed since the last run and sends one "purchase" event
// each to PostHog (tier, amounts, currency). No buyer data: no customer id,
// mail, country or transaction id. Never shown on a public page (Robin,
// 2026-12-08: "zahl der käufe nicht öffentlich machen").
// Tests: node --test website-counter/test/sales.test.mjs

import { tierOf } from "./supporter.js";

/** Paddle's checkout went live on 7 Dec 2026; nothing before counts. */
export const SALES_START = "2026-12-07T00:00:00Z";
const CURSOR = "sales-cursor";

/** One PostHog event for a completed Paddle transaction, or null if it isn't a supporter purchase. */
export function purchaseEvent(txn, prices) {
  const tier = tierOf(txn, prices);
  if (!tier) return null;
  const totals = txn.details?.totals || {};
  const payout = txn.details?.payout_totals || {};
  const major = (v) => (v == null || v === "" ? null : Number(v) / 100);
  return {
    event: "purchase",
    distinct_id: "paddle-sales",
    timestamp: txn.billed_at || txn.updated_at || txn.created_at,
    properties: {
      tier,
      currency: txn.currency_code,
      // What the buyer paid, with VAT, in their currency.
      total: major(totals.grand_total),
      // What Paddle pays out after VAT and its fee, in the payout currency.
      earnings: major(payout.earnings ?? totals.earnings),
      payout_currency: payout.currency_code || txn.currency_code,
      $process_person_profile: false,
      $geoip_disable: true,
      $lib: "sokki-website-counter",
    },
  };
}

/**
 * Sends the purchases completed since the last run. The cursor (the last
 * billed_at sent) moves on only after PostHog took the batch, so a failed
 * hour is sent the next hour instead of lost.
 */
export async function countSales(env, send) {
  if (!env.PADDLE_API_KEY || !env.PADDLE_PRICES || !env.SALTS) return 0;
  const prices = JSON.parse(env.PADDLE_PRICES);
  const api = env.PADDLE_ENV === "live" ? "https://api.paddle.com" : "https://sandbox-api.paddle.com";
  const since = (await env.SALTS.get(CURSOR)) || SALES_START;
  let next = `${api}/transactions?status=completed&billed_at[GT]=${encodeURIComponent(since)}&order_by=billed_at[ASC]&per_page=50`;
  const txns = [];
  for (let page = 0; next && page < 10; page++) {
    const res = await fetch(next, { headers: { authorization: `Bearer ${env.PADDLE_API_KEY}`, "paddle-version": "1" } });
    if (!res.ok) {
      console.log("paddle sales", res.status, await res.text().catch(() => ""));
      return 0;
    }
    const body = await res.json();
    txns.push(...(body.data || []));
    next = body.meta?.pagination?.has_more ? body.meta.pagination.next : null;
  }
  if (!txns.length) return 0;
  const batch = txns.map((t) => purchaseEvent(t, prices)).filter(Boolean);
  if (batch.length && !(await send(env, batch))) return 0;
  const last = txns.map((t) => t.billed_at).filter(Boolean).sort().pop();
  if (last) await env.SALTS.put(CURSOR, last);
  return batch.length;
}
