// sokki.org/sponsor/: buy a supporter licence through Paddle's overlay
// checkout, then fetch the supporter code from the Worker
// (website-counter/src/supporter.js). Config lives in <body data-…>.
// Paddle's script loads only when someone clicks a tier: loaded with the
// page, it set a paddle.com cookie (__cf_bm) before anyone chose to buy
// (checked 3.12.2026), and sokki.org stores nothing without a reason.
//
// Bounties (Kopfgeld, Robin 16.12.2026): Sokki's "Feedback" opens this page
// as /sponsor/#bounty=5&ticket=F-…&t=<token> after a ticket is sent. The
// page sells the bounty with the token in the checkout's custom data; the
// Worker keeps the bounty's code under that token, and the app picks it up
// by itself; if this page never claims it, Paddle's webhook stores it all
// the same. /sponsor/#credit=<v2>&code=<v1> shows what someone gave so far
// on the way to Patron and takes it off the tiers above theirs.
// Everything rides in the fragment, which never reaches a server log or
// analytics, and the page clears it from the address bar at once.
(() => {
  const body = document.body;
  const token = body.dataset.paddleToken || "";
  const json = (s) => {
    try {
      return JSON.parse(s || "{}");
    } catch {
      return {};
    }
  };
  const euro = (n) => `€${Number.isInteger(n) ? n : n.toFixed(2)}`;

  const hash = new URLSearchParams(location.hash.slice(1));
  if (hash.has("bounty") || hash.has("credit") || hash.has("code")) {
    history.replaceState(null, "", location.pathname + location.search);
  }
  const bountyPrices = json(body.dataset.paddleBounty);
  const bounty = (() => {
    const euros = hash.get("bounty") || "";
    const t = hash.get("t") || "";
    if (!Object.hasOwn(bountyPrices, euros) || !/^[A-Za-z0-9_-]{20,64}$/.test(t)) return null;
    const ticket = hash.get("ticket") || "";
    return {
      euros: Number(euros),
      priceId: bountyPrices[euros],
      t,
      ticket: /^F-[A-Z0-9]{4,8}$/.test(ticket) ? ticket : "",
    };
  })();
  const creditCode = (hash.get("credit") || "").replace(/\s+/g, "");
  const supporterCode = (hash.get("code") || "").replace(/\s+/g, "");

  const panel = document.querySelector(".bounty");
  const pay = panel.querySelector(".bounty-pay");
  const bountyMsg = panel.querySelector(".bounty-msg");
  if (bounty) {
    panel.hidden = false;
    panel.querySelector(".bounty-title").textContent = bounty.ticket
      ? `Bounty on ticket ${bounty.ticket}: ${euro(bounty.euros)}`
      : `Bounty: ${euro(bounty.euros)}`;
    pay.textContent = `Pay ${euro(bounty.euros)}`;
  }

  if (!token) {
    // Not live yet: prices show, buttons say honestly when buying opens.
    const opens = (body.dataset.opens || "").trim();
    document.querySelectorAll(".opens").forEach((s) => (s.textContent = opens || "soon"));
    document.querySelectorAll("[data-tier], .bounty-pay").forEach((b) => {
      b.disabled = true;
      b.textContent = opens ? `Opens ${opens}` : "Opens soon";
    });
    return;
  }
  const prices = json(body.dataset.paddlePrices);

  const done = document.querySelector(".done");
  const msg = done.querySelector(".msg");
  const code = done.querySelector(".code");
  const row = done.querySelector(".act");
  const where = done.querySelector(".where");
  const perks = done.querySelector(".perks");
  let lastTxn = "";
  // What the open checkout sells: "tier" or "bounty".
  let buying = "tier";
  // What someone gave, as a one-use Paddle discount on the tiers above (#credit=…&code=…).
  let discountId = "";

  const say = (text) => {
    msg.hidden = false;
    msg.textContent = text;
  };

  // The transaction may still be processing for a few seconds after paying.
  async function fetchCode(txn) {
    done.hidden = false;
    code.hidden = row.hidden = where.hidden = perks.hidden = true;
    say("Getting your supporter code…");
    done.scrollIntoView({ behavior: "smooth", block: "center" });
    for (let i = 0; i < 10; i++) {
      let r;
      try {
        r = await fetch("/api/supporter/claim", {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ txn }),
        });
      } catch {
        r = null;
      }
      if (r && r.ok) {
        const d = await r.json();
        code.textContent = d.code;
        code.hidden = row.hidden = where.hidden = false;
        lastTxn = txn;
        perks.hidden = d.tier === "supporter";
        perks.querySelector(".credit-row").hidden = d.tier !== "patron";
        say("Here is your supporter code:");
        return;
      }
      const err = r ? (await r.json().catch(() => ({}))).error : "network";
      if (err !== "pending" && err !== "network" && err !== "paddle") {
        say(
          err === "unknown" || err === "bad_id"
            ? "This order ID isn't known. Copy it from Paddle's receipt mail, starting with “txn_”."
            : "This order isn't paid (yet). If it is, write to hello@sokki.org with the order ID.",
        );
        return;
      }
      await new Promise((ok) => setTimeout(ok, 2000));
    }
    say(`Paddle is still processing the payment. Try again in a minute below, with this order ID: ${txn}`);
  }

  let paddle = null;
  function loadPaddle() {
    paddle ||= new Promise((ok, fail) => {
      const s = document.createElement("script");
      s.src = "https://cdn.paddle.com/paddle/v2/paddle.js";
      s.onload = () => {
        if (token.startsWith("test_")) Paddle.Environment.set("sandbox");
        Paddle.Initialize({
          token,
          eventCallback(e) {
            if (e.name === "checkout.completed" && e.data && e.data.transaction_id) {
              Paddle.Checkout.close();
              if (buying === "bounty") claimBounty(e.data.transaction_id);
              else fetchCode(e.data.transaction_id);
            }
          },
        });
        ok();
      };
      s.onerror = () => {
        paddle = null;
        fail(new Error("paddle.js didn't load"));
      };
      document.head.append(s);
    });
    return paddle;
  }

  document.querySelectorAll("[data-tier]").forEach((b) => {
    const priceId = prices[b.dataset.tier];
    if (!priceId) {
      b.disabled = true;
      return;
    }
    b.addEventListener("click", async () => {
      b.setAttribute("aria-busy", "true");
      try {
        await loadPaddle();
        buying = "tier";
        Paddle.Checkout.open({
          items: [{ priceId, quantity: 1 }],
          ...(discountId ? { discountId } : {}),
          settings: { displayMode: "overlay", theme: "dark", locale: navigator.language.slice(0, 2) },
        });
      } catch {
        done.hidden = false;
        say("Paddle's checkout didn't load. Check your connection and try again.");
      } finally {
        b.removeAttribute("aria-busy");
      }
    });
  });

  // A bounty: Paddle's checkout with Sokki's token, then the Worker keeps
  // the bounty's code for the app. The code never shows here.
  if (bounty) {
    if (!bounty.priceId) {
      pay.disabled = true;
      pay.textContent = "Opens soon";
    }
    const checkout = async () => {
      if (!bounty.priceId) return;
      pay.setAttribute("aria-busy", "true");
      try {
        await loadPaddle();
        buying = "bounty";
        Paddle.Checkout.open({
          items: [{ priceId: bounty.priceId, quantity: 1 }],
          customData: { t: bounty.t, ticket: bounty.ticket },
          settings: { displayMode: "overlay", theme: "dark", locale: navigator.language.slice(0, 2) },
        });
      } catch {
        bountyMsg.textContent = "Paddle's checkout didn't load. Check your connection and try again.";
      } finally {
        pay.removeAttribute("aria-busy");
      }
    };
    pay.addEventListener("click", checkout);
    // The person already chose to pay in Sokki: the checkout opens at once
    // (Robin 2026-12-17: "der user sollte das Kopfgeld sofort zahlen
    // müssen"). The button stays for someone who closed it.
    checkout();
  }

  // The claim is the fast path; Paddle's webhook stores the bounty for the
  // app too, so the thanks stand even if this call fails.
  async function claimBounty(txn) {
    pay.parentElement.hidden = true;
    panel.querySelector(".bounty-title").textContent = "Thank you!";
    bountyMsg.textContent = "Sokki picks it up by itself, you can close this tab.";
    for (let i = 0; i < 10; i++) {
      const r = await fetch("/api/supporter/claim", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ txn }),
      }).catch(() => null);
      if (r && r.ok) return;
      const err = r ? (await r.json().catch(() => ({}))).error : "network";
      if (err !== "pending" && err !== "network" && err !== "paddle") return;
      await new Promise((ok) => setTimeout(ok, 2000));
    }
  }

  const TIER_EUROS = { supporter: 15, community: 29, patron: 59 };

  /** The way to Patron: pink for what was given, a mark at each tier. */
  function givenBar(given) {
    const wrap = document.createElement("div");
    wrap.className = "bar";
    const fill = document.createElement("span");
    fill.className = "fill";
    fill.style.width = `${Math.min(100, (given / 59) * 100)}%`;
    const track = document.createElement("div");
    track.className = "track";
    track.setAttribute("role", "meter");
    track.setAttribute("aria-valuemin", "0");
    track.setAttribute("aria-valuemax", "59");
    track.setAttribute("aria-valuenow", String(given));
    track.setAttribute("aria-label", "Given so far, up to Patron");
    track.append(fill);
    const marks = document.createElement("div");
    marks.className = "marks";
    for (const [tier, euros] of Object.entries(TIER_EUROS)) {
      const pos = `${(euros / 59) * 100}%`;
      if (euros < 59) {
        const tick = document.createElement("i");
        tick.style.left = pos;
        track.append(tick);
      }
      const label = document.createElement("span");
      label.textContent = `${tier[0].toUpperCase()}${tier.slice(1)} ${euro(euros)}`;
      label.style.left = pos;
      if (given >= euros) label.className = "reached";
      marks.append(label);
    }
    wrap.append(track, marks);
    return wrap;
  }

  // What someone gave counts toward the tiers: it comes off each tier above
  // theirs, and the bar shows how far it is to Patron.
  async function applyCredit(credit, code) {
    const r = await fetch("/api/supporter/credit", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ ...(credit ? { credit } : {}), ...(code ? { code } : {}) }),
    }).catch(() => null);
    const d = r && r.ok ? await r.json().catch(() => ({})) : {};
    const given = Number(d.given) / 100;
    if (!(given > 0)) return;
    discountId = d.discount || "";
    const own = TIER_EUROS[d.tier] || 0;
    const box = document.querySelector(".given");
    box.hidden = false;
    const note = document.createElement("p");
    const next = Object.entries(TIER_EUROS).find(([, e]) => e > given);
    note.textContent = next
      ? `You've given ${euro(given)} so far. It comes off every tier above yours.`
      : `You've given ${euro(given)} so far. You're a Patron, thank you!`;
    box.replaceChildren(note, givenBar(given));
    document.querySelectorAll(".tier").forEach((tier) => {
      const price = tier.querySelector(".price");
      const button = tier.querySelector("[data-tier]");
      const value = TIER_EUROS[button.dataset.tier] || 0;
      if (value <= own) {
        button.disabled = true;
        button.textContent = value === own ? "Your tier" : "Included";
        return;
      }
      const now = Math.max(0, value - given);
      const s = document.createElement("s");
      s.textContent = euro(value);
      price.replaceChildren(s, euro(now));
      if (!button.disabled) button.textContent = `Choose ${euro(now)}`;
    });
  }
  if (creditCode || supporterCode) applyCredit(creditCode, supporterCode);

  row.querySelector(".copy").addEventListener("click", async (e) => {
    try {
      await navigator.clipboard.writeText(code.textContent);
      e.target.textContent = "Copied";
      setTimeout(() => (e.target.textContent = "Copy code"), 1600);
    } catch {}
  });

  perks.querySelector(".send-perks").addEventListener("click", async () => {
    const out = perks.querySelector(".perks-msg");
    const credit = perks.querySelector(".credit").value.trim();
    if (!credit) return;
    out.textContent = "Sending…";
    const r = await fetch("/api/supporter/perks", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ txn: lastTxn, credit }),
    }).catch(() => null);
    const d = r ? await r.json().catch(() => ({})) : {};
    out.textContent = r && r.ok
      ? "Got it, thank you!"
      : "That didn't work. Write to hello@sokki.org with your order ID.";
  });

  const restore = document.querySelector(".restore");
  document.querySelector(".open-restore").addEventListener("click", (e) => {
    e.preventDefault();
    restore.hidden = false;
    restore.querySelector(".txn").focus();
  });
  restore.querySelector(".get").addEventListener("click", () => {
    const txn = restore.querySelector(".txn").value.trim();
    if (txn) fetchCode(txn);
  });
})();
