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

export const CLAIM_PATH = "/api/supporter/claim";
export const PERKS_PATH = "/api/supporter/perks";
export const SLACK_PATH = "/api/supporter/slack";
const TXN = /^txn_[a-z0-9]{26}$/;
const PAID = new Set(["paid", "completed"]);
// Tiers from lowest to highest: a transaction with several items gets the highest.
const TIERS = ["supporter", "community", "patron"];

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

  const api = env.PADDLE_ENV === "live" ? "https://api.paddle.com" : "https://sandbox-api.paddle.com";
  const res = await fetch(`${api}/transactions/${txn}`, {
    headers: { authorization: `Bearer ${env.PADDLE_API_KEY}`, "paddle-version": "1" },
  });
  if (res.status === 404) return { error: json({ error: "unknown" }, 404) };
  if (!res.ok) {
    console.log("paddle", res.status, await res.text().catch(() => ""));
    return { error: json({ error: "paddle" }, 502) };
  }
  const data = (await res.json()).data;
  const tier = tierOf(data, JSON.parse(env.PADDLE_PRICES));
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
  if (t.tier !== "supporter" && ctx) ctx.waitUntil(tellSlack(env, t).catch((e) => console.log("slack", String(e))));
  const at = String(t.data.billed_at || t.data.created_at || new Date().toISOString()).slice(0, 10);
  const code = await sign(JSON.parse(env.SUPPORTER_SIGNING_JWK), { v: 1, via: "paddle", at, tier: t.tier });
  return json({ code, tier: t.tier });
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

/** What a supporter code says, if Sokki's key signed it (as the app checks it). */
export async function readCode(jwk, code) {
  const m = /^sokki-([\w-]+)\.([\w-]+)$/.exec(String(code || "").replace(/\s+/g, ""));
  if (!m) return null;
  try {
    const key = await crypto.subtle.importKey("jwk", { kty: "OKP", crv: "Ed25519", x: jwk.x }, { name: "Ed25519" }, false, ["verify"]);
    const ok = await crypto.subtle.verify({ name: "Ed25519" }, key, fromB64url(m[2]), new TextEncoder().encode(m[1]));
    if (!ok) return null;
    const p = JSON.parse(new TextDecoder().decode(fromB64url(m[1])));
    return p.v === 1 ? p : null;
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
