// Supporter licences (Robin, 2026-12-02): €15 / €29 / €59 once, sold by
// Paddle (merchant of record) on sokki.org/sponsor/. After the checkout the
// page sends the Paddle transaction id here; the Worker asks Paddle whether
// that transaction is paid and for one of our prices, then signs a supporter
// code that the app checks offline (crates/sokki-engine/src/supporter.rs).
//
//   POST /api/supporter/claim   {"txn":"txn_…"} -> {"code":"sokki-…","tier":"community"}
//   POST /api/supporter/perks   {"txn","github"?,"credit"?} -> {"invited":bool}
//       Community and Patron: a GitHub name for the supporters' repo (invited
//       at once when GITHUB_INVITE_TOKEN is set); Patron: a name for the
//       credits. Kept in KV (SALTS) under "perk:<txn>", read by
//       scripts/perks.sh.
//
// Codes aren't stored: the same transaction id always gives a valid code, so a
// lost code comes back by entering the id from Paddle's receipt mail.
// No name, mail address or amount goes into the code.
//
// Settings (wrangler.toml [vars] and secrets):
//   PADDLE_ENV           "sandbox" or "live"
//   PADDLE_PRICES        JSON {"pri_…":"supporter","pri_…":"community","pri_…":"patron"}
//   PADDLE_API_KEY       secret, needs transaction.read
//   SUPPORTER_SIGNING_JWK secret, the Ed25519 private key as JWK
//                        (~/.config/sokki/supporter-signing-key.jwk)
//   SUPPORTERS_REPO      "owner/repo" of the private supporters' repo
//   GITHUB_INVITE_TOKEN  secret, optional: fine-grained token with
//                        Administration write on that repo only (unused
//                        since the space moved to Slack, 3 Dec 2026)
//   SLACK_INVITE_URL     secret: Sokki Slack's join link, handed only to a
//                        valid Community/Patron code (POST /api/supporter/slack
//                        {"code"} -> {"url"}); never in the repo or the app
//   SLACK_WEBHOOK_URL    secret: incoming webhook of the private channel
//                        where new Community/Patron buyers show up
//   PADDLE_API_KEY needs customer.read too (the buyer's mail for Slack)
//
// Bounties (Kopfgeld, Robin 2026-12-16): after sending a bug or wish from
// Sokki, someone who gave nothing yet may put 2, 5 or 10 € on it. It counts
// toward the tiers: the code it gives is a credit, which this page takes off
// a tier's price.
//   PADDLE_BOUNTY        JSON {"pri_…":200,"pri_…":500,"pri_…":1000} (cents)
//   POST /api/supporter/claim   a bounty transaction gives a credit code
//       {"v":2,"via":"paddle","at","paid":<cents>} (the app refuses v 2 as a
//       supporter code, so it never switches the Sokki line off), and keeps
//       it 1 day in KV under "bounty:<t>", t being the app's random token
//       from the checkout's custom data
//   POST /api/supporter/bounty  {"t"} -> {"code"}: the app picks its code up
//       (409 "pending" until the page claimed the order)
//   POST /api/supporter/merge   {"code"?: v1, "credits": [v2…]} -> {"code"?,
//       "credit"?, "total"}: bounties add up (Robin 2026-12-16: "zählt zu
//       den Supporter tiers"). total = the code's tier value + every credit;
//       the code back is the highest tier whose value fits in total
//       ({"v":1,"via":"bounty","at","tier"} when it rose), the credit what
//       is left over. Every credit merged is marked in KV ("merged:<sha256>")
//       and refused afterwards (409 "merged").
//   POST /api/supporter/credit  {"credit"?: v2, "code"?: v1} ->
//       {"given","paid","tier","discount"}: a one-use Paddle discount of
//       what was given (the code's tier value + the credit), on the prices
//       of the tiers above the code's only, so an upgrade pays the
//       difference. Made once per (code, credit) pair, kept in KV under
//       "credit:<sha256>"; "discount:<id>" remembers the credit, so a tier
//       bought with it marks the credit merged. PADDLE_API_KEY needs
//       discount.write for this.
//   POST /api/paddle/webhook     Paddle's notification (transaction.completed),
//       signed with PADDLE_WEBHOOK_SECRET: a bounty is stored for the app even
//       if the page never claims it (tab closed right after paying).

export const CLAIM_PATH = "/api/supporter/claim";
export const PERKS_PATH = "/api/supporter/perks";
export const SLACK_PATH = "/api/supporter/slack";
export const BOUNTY_PATH = "/api/supporter/bounty";
export const CREDIT_PATH = "/api/supporter/credit";
export const MERGE_PATH = "/api/supporter/merge";
export const WEBHOOK_PATH = "/api/paddle/webhook";
const TOKEN = /^[A-Za-z0-9_-]{20,64}$/;
const TICKET = /^F-[A-Z0-9]{4,8}$/;
const TXN = /^txn_[a-z0-9]{26}$/;
const PAID = new Set(["paid", "completed"]);
// Tiers from lowest to highest: a transaction with several items gets the highest.
const TIERS = ["supporter", "community", "patron"];
// What each tier is worth in euro cents, the sum bounties count toward.
export const TIER_CENTS = { supporter: 1500, community: 2900, patron: 5900 };
/** A v1 code's tier ("" from codes made by hand counts as supporter). */
const tierOfCode = (p) => (p ? (TIERS.includes(p.tier) ? p.tier : "supporter") : "");
const valueOf = (tier) => TIER_CENTS[tier] || 0;

const json = (body, status = 200) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", "cache-control": "no-store" },
  });

const b64url = (bytes) => {
  let s = "";
  for (const b of new Uint8Array(bytes)) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
};

/** The code the app accepts: "sokki-" + payload + "." + Ed25519 signature over the payload text. */
export async function sign(jwk, payload) {
  const key = await crypto.subtle.importKey("jwk", jwk, { name: "Ed25519" }, false, ["sign"]);
  const p = b64url(new TextEncoder().encode(JSON.stringify(payload)));
  const sig = await crypto.subtle.sign({ name: "Ed25519" }, key, new TextEncoder().encode(p));
  return `sokki-${p}.${b64url(sig)}`;
}

/** The tier a transaction bought, or null when it isn't a paid supporter purchase. */
export function tierOf(txn, prices) {
  if (!txn || !PAID.has(txn.status)) return null;
  let best = -1;
  for (const item of txn.items || []) {
    const t = TIERS.indexOf(prices[item?.price?.id]);
    if (t > best) best = t;
  }
  return best < 0 ? null : TIERS[best];
}

/** Euro cents a transaction paid as bounty, or 0 when it isn't a paid bounty. */
export function bountyOf(txn, bounty) {
  if (!txn || !PAID.has(txn.status)) return 0;
  let cents = 0;
  for (const item of txn.items || []) {
    const c = Number(bounty[item?.price?.id]) || 0;
    cents += c * (Number(item?.quantity) || 1);
  }
  return cents;
}

const paddleApi = (env) => (env.PADDLE_ENV === "live" ? "https://api.paddle.com" : "https://sandbox-api.paddle.com");

/** The request's transaction, looked up at Paddle: {txn, data, tier} or {error: Response}. */
async function paidTransaction(req, env) {
  if (req.method !== "POST") return { error: json({ error: "method" }, 405) };
  if (!env.PADDLE_API_KEY || !env.SUPPORTER_SIGNING_JWK || !env.PADDLE_PRICES) {
    return { error: json({ error: "not_live" }, 503) };
  }
  let body;
  try {
    body = await req.json();
  } catch {
    return { error: json({ error: "bad_request" }, 400) };
  }
  const txn = String(body?.txn || "").trim();
  if (!TXN.test(txn)) return { error: json({ error: "bad_id" }, 400) };

  const res = await fetch(`${paddleApi(env)}/transactions/${txn}`, {
    headers: { authorization: `Bearer ${env.PADDLE_API_KEY}`, "paddle-version": "1" },
  });
  if (res.status === 404) return { error: json({ error: "unknown" }, 404) };
  if (!res.ok) {
    console.log("paddle", res.status, await res.text().catch(() => ""));
    return { error: json({ error: "paddle" }, 502) };
  }
  const data = (await res.json()).data;
  const tier = tierOf(data, JSON.parse(env.PADDLE_PRICES));
  const bounty = tier ? 0 : bountyOf(data, JSON.parse(env.PADDLE_BOUNTY || "{}"));
  if (bounty) return { txn, data, tier: null, bounty, body };
  if (!tier) {
    // Paid a moment ago but not processed yet: the page tries again.
    const pending = data && ["ready", "billed", "draft"].includes(data.status);
    return { error: json({ error: pending ? "pending" : "not_paid" }, pending ? 409 : 402) };
  }
  return { txn, data, tier, body };
}

export async function claim(req, env, ctx) {
  const t = await paidTransaction(req, env);
  if (t.error) return t.error;
  if (t.bounty) return claimBounty(t, env, ctx);
  await spendDiscount(env, t.data);
  if (t.tier !== "supporter" && ctx) ctx.waitUntil(tellSlack(env, t).catch((e) => console.log("slack", String(e))));
  const at = String(t.data.billed_at || t.data.created_at || new Date().toISOString()).slice(0, 10);
  const code = await sign(JSON.parse(env.SUPPORTER_SIGNING_JWK), { v: 1, via: "paddle", at, tier: t.tier });
  return json({ code, tier: t.tier });
}

/** A bounty's credit code, from the page's claim or Paddle's webhook. */
async function claimBounty(t, env, ctx) {
  const code = await storeBounty(t, env, ctx);
  return json({ code, paid: t.bounty });
}

/**
 * Signs a paid bounty's credit code and hands it to the app through KV under
 * its token; Robin hears of it once in Slack. Both the claim and the webhook
 * come here, so either one is enough.
 */
async function storeBounty(t, env, ctx) {
  const at = String(t.data.billed_at || t.data.created_at || new Date().toISOString()).slice(0, 10);
  const code = await sign(JSON.parse(env.SUPPORTER_SIGNING_JWK), { v: 2, via: "paddle", at, paid: t.bounty });
  const custom = t.data.custom_data || {};
  const token = String(custom.t || "");
  if (TOKEN.test(token) && env.SALTS) {
    await env.SALTS.put(`bounty:${token}`, code, { expirationTtl: 60 * 60 * 24 });
  }
  const told = Promise.all([
    tellBounty(env, t, String(custom.ticket || "")).catch((e) => console.log("slack", String(e))),
    mailBounty(env, t, String(custom.ticket || "")).catch((e) => console.log("bounty mail", String(e))),
  ]);
  if (ctx) ctx.waitUntil(told);
  else await told;
  return code;
}

/** A tier bought with a bounty's discount used the credit up. */
async function spendDiscount(env, data) {
  const id = String(data?.discount_id || "");
  if (!id || !env.SALTS) return;
  const sha = await env.SALTS.get(`discount:${id}`);
  if (sha) await env.SALTS.put(`merged:${sha}`, "1");
}

/** Robin sees each bounty once, with its ticket, in the private Slack channel. */
async function tellBounty(env, t, ticket) {
  if (!env.SLACK_WEBHOOK_URL || !env.SALTS) return;
  const key = `slack:${t.txn}`;
  if (await env.SALTS.get(key)) return;
  const sandbox = env.PADDLE_ENV === "live" ? "" : " (sandbox)";
  const on = TICKET.test(ticket) ? ` on ticket ${ticket}` : "";
  const euros = (t.bounty / 100).toFixed(2).replace(/\.00$/, "");
  const post = await fetch(env.SLACK_WEBHOOK_URL, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ text: `Bounty${sandbox}: €${euros}${on} (order ${t.txn})` }),
  });
  if (post.ok) await env.SALTS.put(key, "1", { expirationTtl: 60 * 60 * 24 * 400 });
}

/**
 * And by mail to hello@sokki.org (Robin 2026-12-17), once per order. Binding
 * MAIL: Cloudflare Email Service, hello@sokki.org a verified destination.
 */
export function bountyMail(t, ticket, live) {
  const on = TICKET.test(ticket) ? ` on ${ticket}` : "";
  const euros = (t.bounty / 100).toFixed(2).replace(/\.00$/, "");
  const sandbox = live ? "" : " (sandbox)";
  return {
    from: { email: "feedback@sokki.org", name: "Sokki Feedback" },
    to: "hello@sokki.org",
    subject: `Sokki bounty €${euros}${on}${sandbox}`,
    text: `Someone paid a bounty of €${euros}${on}${sandbox} (Paddle order ${t.txn}).\n` +
      (on ? `Read the ticket with: scripts/feedback-inbox.sh 90 | grep -A20 "${ticket}"\n` : ""),
  };
}

async function mailBounty(env, t, ticket) {
  if (!env.MAIL || !env.SALTS) return;
  const key = `mail:${t.txn}`;
  if (await env.SALTS.get(key)) return;
  await env.MAIL.send(bountyMail(t, ticket, env.PADDLE_ENV === "live"));
  await env.SALTS.put(key, "1", { expirationTtl: 60 * 60 * 24 * 400 });
}

const readBody = async (req) => {
  if (req.method !== "POST") return { error: json({ error: "method" }, 405) };
  try {
    return { body: await req.json() };
  } catch {
    return { error: json({ error: "bad_request" }, 400) };
  }
};

/** The app asks for its bounty's code with the token it put into the checkout. */
export async function bountyCode(req, env) {
  const r = await readBody(req);
  if (r.error) return r.error;
  const token = String(r.body?.t || "");
  if (!TOKEN.test(token)) return json({ error: "bad_token" }, 400);
  const code = env.SALTS ? await env.SALTS.get(`bounty:${token}`) : null;
  return code ? json({ code }) : json({ error: "pending" }, 409);
}

const sha256 = async (text) => b64url(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text)));

const today = () => new Date().toISOString().slice(0, 10);
const jwkOf = (env) => JSON.parse(env.SUPPORTER_SIGNING_JWK);
const strip = (c) => String(c || "").replace(/\s+/g, "");

/** A v1 code's tier, "" for none, or null when the code is given but not valid. */
async function codeTier(env, code) {
  if (!code) return "";
  const p = await readCode(jwkOf(env), code, 1);
  return p ? tierOfCode(p) : null;
}

/** A v2 credit's cents and KV id, null when not valid. */
async function readCredit(env, code) {
  const p = await readCode(jwkOf(env), code, 2);
  const paid = Number(p?.paid) || 0;
  return p && paid > 0 ? { paid, sha: await sha256(code) } : null;
}

/**
 * Bounties add up: a supporter code and credits become the highest tier
 * they pay for, plus a credit for what is left. Each credit counts once.
 */
export async function merge(req, env) {
  const r = await readBody(req);
  if (r.error) return r.error;
  if (!env.SUPPORTER_SIGNING_JWK || !env.SALTS) return json({ error: "not_live" }, 503);
  const code = strip(r.body?.code);
  const credits = [...new Set((Array.isArray(r.body?.credits) ? r.body.credits : []).map(strip).filter(Boolean))];
  if (credits.length === 0 || credits.length > 10) return json({ error: "bad_request" }, 400);
  const tier = await codeTier(env, code);
  if (tier === null) return json({ error: "bad_code" }, 403);
  let total = valueOf(tier);
  const read = [];
  const merged = [];
  for (const c of credits) {
    const cr = await readCredit(env, c);
    if (!cr) return json({ error: "bad_code" }, 403);
    if (await env.SALTS.get(`merged:${cr.sha}`)) merged.push(c);
    read.push(cr);
    total += cr.paid;
  }
  if (merged.length) return json({ error: "merged", merged }, 409);
  let out = tier;
  for (const t of TIERS) if (valueOf(t) <= total && TIERS.indexOf(t) > TIERS.indexOf(out)) out = t;
  for (const cr of read) await env.SALTS.put(`merged:${cr.sha}`, "1");
  const answer = { total };
  if (out && out !== tier) answer.code = await sign(jwkOf(env), { v: 1, via: "bounty", at: today(), tier: out });
  else if (code) answer.code = code;
  const left = total - valueOf(out);
  if (left > 0) answer.credit = await sign(jwkOf(env), { v: 2, via: "bounty", at: today(), paid: left });
  return json(answer);
}

/**
 * What someone gave comes off the tiers above theirs: a one-use discount of
 * the code's tier value plus the credit, on those tiers' prices only. Made
 * once per (code, credit); a merged credit counts as none.
 */
export async function credit(req, env) {
  const r = await readBody(req);
  if (r.error) return r.error;
  if (!env.PADDLE_API_KEY || !env.SUPPORTER_SIGNING_JWK || !env.PADDLE_PRICES || !env.SALTS) {
    return json({ error: "not_live" }, 503);
  }
  const code = strip(r.body?.code);
  const creditCode = strip(r.body?.credit);
  const tier = await codeTier(env, code);
  if (tier === null) return json({ error: "bad_code" }, 403);
  let cr = creditCode ? await readCredit(env, creditCode) : null;
  if (creditCode && !cr) return json({ error: "bad_code" }, 403);
  if (cr && (await env.SALTS.get(`merged:${cr.sha}`))) cr = null;
  const paid = cr ? cr.paid : 0;
  const given = valueOf(tier) + paid;
  if (given <= 0) return json({ error: "bad_code" }, 403);
  const prices = JSON.parse(env.PADDLE_PRICES);
  const above = Object.keys(prices).filter((id) => valueOf(prices[id]) > valueOf(tier));
  if (above.length === 0) return json({ given, paid, tier, discount: null });
  const key = `credit:${await sha256(`${code}|${cr ? creditCode : ""}`)}`;
  const known = await env.SALTS.get(key);
  if (known) return json({ given, paid, tier, discount: known });
  const res = await fetch(`${paddleApi(env)}/discounts`, {
    method: "POST",
    headers: { authorization: `Bearer ${env.PADDLE_API_KEY}`, "paddle-version": "1", "content-type": "application/json" },
    body: JSON.stringify({
      description: tier ? `Sokki upgrade from ${tier}${paid ? " + bounty" : ""}` : "Sokki bounty credit",
      type: "flat",
      amount: String(given),
      currency_code: "EUR",
      enabled_for_checkout: true,
      recur: false,
      usage_limit: 1,
      restrict_to: above,
    }),
  });
  if (!res.ok) {
    console.log("paddle discount", res.status, await res.text().catch(() => ""));
    return json({ error: "paddle" }, 502);
  }
  const id = (await res.json()).data?.id;
  if (!id) return json({ error: "paddle" }, 502);
  await env.SALTS.put(key, id);
  if (cr) await env.SALTS.put(`discount:${id}`, cr.sha);
  return json({ given, paid, tier, discount: id });
}

// ----- Paddle's webhook -----

const hex = (bytes) => [...new Uint8Array(bytes)].map((b) => b.toString(16).padStart(2, "0")).join("");

/**
 * Whether `header` (Paddle-Signature, "ts=…;h1=…") signs `raw` with `secret`:
 * h1 is the hex HMAC-SHA256 of "<ts>:<raw body>", more than one h1 while a
 * secret is rotated. Older than `maxAge` seconds is refused (replays).
 * https://developer.paddle.com/webhooks/signature-verification
 */
export async function paddleSigned(header, raw, secret, now = Date.now() / 1000, maxAge = 300) {
  if (!header || !secret) return false;
  let ts = "";
  const h1 = [];
  for (const part of String(header).split(";")) {
    const [k, v] = part.split("=");
    if (k === "ts") ts = v;
    if (k === "h1" && v) h1.push(v.toLowerCase());
  }
  if (!/^\d+$/.test(ts) || h1.length === 0 || Math.abs(now - Number(ts)) > maxAge) return false;
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const want = hex(await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(`${ts}:${raw}`)));
  // Same length always (64 hex), compared without an early exit.
  return h1.some((h) => {
    if (h.length !== want.length) return false;
    let d = 0;
    for (let i = 0; i < h.length; i++) d |= h.charCodeAt(i) ^ want.charCodeAt(i);
    return d === 0;
  });
}

/**
 * transaction.completed from Paddle: a bounty is stored for the app as the
 * page's claim would, so nobody needs to mail anyone when the tab closed
 * before claiming. A tier bought with a bounty's discount spends the credit.
 */
export async function webhook(req, env, ctx) {
  if (req.method !== "POST") return json({ error: "method" }, 405);
  if (!env.PADDLE_WEBHOOK_SECRET || !env.SUPPORTER_SIGNING_JWK) return json({ error: "not_live" }, 503);
  const raw = await req.text();
  if (!(await paddleSigned(req.headers.get("paddle-signature"), raw, env.PADDLE_WEBHOOK_SECRET))) {
    return json({ error: "signature" }, 401);
  }
  let event;
  try {
    event = JSON.parse(raw);
  } catch {
    return json({ error: "bad_request" }, 400);
  }
  if (event?.event_type !== "transaction.completed") return json({ ok: true });
  const data = event.data || {};
  const bounty = bountyOf(data, JSON.parse(env.PADDLE_BOUNTY || "{}"));
  if (bounty) await storeBounty({ txn: String(data.id || ""), data, bounty }, env, ctx);
  else await spendDiscount(env, data);
  return json({ ok: true });
}

/**
 * Community and Patron get into Sokki's Slack: Robin invites them by mail;
 * a Patron's bugs and wishes get answered within 2 business days.
 * The Worker posts the buyer's mail address (from Paddle) once per order to
 * a private channel via an incoming webhook (secret SLACK_WEBHOOK_URL).
 */
async function tellSlack(env, t) {
  if (!env.SLACK_WEBHOOK_URL || !env.SALTS || !t.data.customer_id) return;
  const key = `slack:${t.txn}`;
  if (await env.SALTS.get(key)) return;
  const api = env.PADDLE_ENV === "live" ? "https://api.paddle.com" : "https://sandbox-api.paddle.com";
  const res = await fetch(`${api}/customers/${t.data.customer_id}`, {
    headers: { authorization: `Bearer ${env.PADDLE_API_KEY}`, "paddle-version": "1" },
  });
  const email = res.ok ? (await res.json()).data?.email : "";
  if (!email) return;
  const sandbox = env.PADDLE_ENV === "live" ? "" : " (sandbox)";
  // Patron: Robin answers their bugs and wishes within 2 business days
  // (sokki.org/terms/), so he marks them when he invites them.
  const what = t.tier === "patron" ? "invite to Slack + mark as Patron (answers within 2 business days)" : "invite to Slack";
  const post = await fetch(env.SLACK_WEBHOOK_URL, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ text: `New ${t.tier} supporter${sandbox}: ${email} → ${what} (order ${t.txn})` }),
  });
  if (post.ok) await env.SALTS.put(key, "1", { expirationTtl: 60 * 60 * 24 * 400 });
}

const GITHUB_NAME = /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?$/;

export async function perks(req, env) {
  const t = await paidTransaction(req, env);
  if (t.error) return t.error;
  const github = String(t.body.github || "").trim().replace(/^@/, "");
  const credit = String(t.body.credit || "").trim().slice(0, 60);
  if (github && (t.tier === "supporter" || !GITHUB_NAME.test(github))) {
    return json({ error: "bad_github" }, 400);
  }
  if (credit && t.tier !== "patron") return json({ error: "bad_credit" }, 400);
  if (!github && !credit) return json({ error: "empty" }, 400);

  const key = `perk:${t.txn}`;
  const old = JSON.parse((await env.SALTS.get(key)) || "{}");
  const perk = { ...old, tier: t.tier, at: new Date().toISOString().slice(0, 10) };
  if (github) perk.github = github;
  if (credit) perk.credit = credit;

  let invited = false;
  if (github && env.GITHUB_INVITE_TOKEN && env.SUPPORTERS_REPO) {
    const r = await fetch(`https://api.github.com/repos/${env.SUPPORTERS_REPO}/collaborators/${github}`, {
      method: "PUT",
      headers: {
        authorization: `Bearer ${env.GITHUB_INVITE_TOKEN}`,
        accept: "application/vnd.github+json",
        "user-agent": "sokki-website",
        "content-type": "application/json",
      },
      body: JSON.stringify({ permission: "triage" }),
    });
    invited = r.status === 201 || r.status === 204;
    if (r.status === 404) return json({ error: "no_such_github" }, 400);
    if (!invited) console.log("github invite", r.status, await r.text().catch(() => ""));
  }
  perk.invited = invited || !!old.invited;
  await env.SALTS.put(key, JSON.stringify(perk));
  return json({ invited: perk.invited, tier: t.tier });
}

const fromB64url = (s) => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));

/** What a code says, if Sokki's key signed it (as the app checks it); v 1 supporter, v 2 bounty. */
export async function readCode(jwk, code, v = 1) {
  const m = /^sokki-([\w-]+)\.([\w-]+)$/.exec(String(code || "").replace(/\s+/g, ""));
  if (!m) return null;
  try {
    const key = await crypto.subtle.importKey("jwk", { kty: "OKP", crv: "Ed25519", x: jwk.x }, { name: "Ed25519" }, false, ["verify"]);
    const ok = await crypto.subtle.verify({ name: "Ed25519" }, key, fromB64url(m[2]), new TextEncoder().encode(m[1]));
    if (!ok) return null;
    const p = JSON.parse(new TextDecoder().decode(fromB64url(m[1])));
    return p.v === v ? p : null;
  } catch {
    return null;
  }
}

/** Sokki's Slack for Community and Patron codes; the link stays a Worker secret. */
export async function slack(req, env) {
  if (req.method !== "POST") return json({ error: "method" }, 405);
  if (!env.SLACK_INVITE_URL || !env.SUPPORTER_SIGNING_JWK) return json({ error: "not_live" }, 503);
  let code = "";
  try {
    code = String((await req.json()).code || "");
  } catch {
    return json({ error: "bad_request" }, 400);
  }
  const p = await readCode(JSON.parse(env.SUPPORTER_SIGNING_JWK), code);
  if (!p) return json({ error: "bad_code" }, 403);
  if (p.tier !== "community" && p.tier !== "patron") return json({ error: "not_community" }, 403);
  return json({ url: env.SLACK_INVITE_URL });
}
