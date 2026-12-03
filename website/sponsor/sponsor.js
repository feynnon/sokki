// sokki.org/sponsor/: buy a supporter licence through Paddle's overlay
// checkout, then fetch the supporter code from the Worker
// (website-counter/src/supporter.js). Config lives in <body data-…>.
// Paddle's script loads only when someone clicks a tier: loaded with the
// page, it set a paddle.com cookie (__cf_bm) before anyone chose to buy
// (checked 3.12.2026), and sokki.org stores nothing without a reason.
(() => {
  const body = document.body;
  const token = body.dataset.paddleToken || "";
  if (!token) {
    // Not live yet: prices show, buttons say honestly when buying opens.
    const opens = (body.dataset.opens || "").trim();
    document.querySelectorAll(".opens").forEach((s) => (s.textContent = opens || "soon"));
    document.querySelectorAll("[data-tier]").forEach((b) => {
      b.disabled = true;
      b.textContent = opens ? `Opens ${opens}` : "Opens soon";
    });
    return;
  }
  let prices = {};
  try {
    prices = JSON.parse(body.dataset.paddlePrices || "{}");
  } catch {}

  const done = document.querySelector(".done");
  const msg = done.querySelector(".msg");
  const code = done.querySelector(".code");
  const row = done.querySelector(".act");
  const where = done.querySelector(".where");
  const perks = done.querySelector(".perks");
  let lastTxn = "";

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
              fetchCode(e.data.transaction_id);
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
        Paddle.Checkout.open({
          items: [{ priceId, quantity: 1 }],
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
