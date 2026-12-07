# Research: frictionless checkout, payment methods, Stripe vs MoR, and DIY

**Date:** 1 Dec 2026.

**Task:** Answer Robin's four questions (1 Dec 2026) with current, verified sources:
1. How do we make buying a Sokki supporter licence as frictionless as possible (1-click Apple Pay / Google Pay / PayPal, no account required)?
2. What do the previously chosen providers (Polar, Ko-fi, GitHub Sponsors) actually support — especially Google Pay, Apple Pay, and PayPal?
3. Why use GitHub Sponsors or Ko-fi at all instead of just Stripe (or Paddle)?
4. How hard would it be to build the checkout and licensing ourselves (code vs tax/legal/accounting)?

Builds on `supporter-licence-2026-11.md`, `supporter-tiers-2026-11.md`, `monetisation-2026-11.md`, and `donation-ask-2026-11.md`. Current price ladder: **€9.90 / €29 / €49** one-time.

---

## 1. Provider comparison (verified Nov/Dec 2026)

| Provider | Role (MoR?) | PayPal | Apple Pay | Google Pay | Stripe Link / Local EU | Guest checkout (no account) | Fees (EUR / DE buyer, one-time) | Built-in licence keys | Payouts |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Paddle** (Billing) [4][5][6][7] | **Yes** (MoR) | **Yes** (no extra fee, no own PayPal acct) | **Yes** (1-click Express) | **Yes** (1-click Express) | iDEAL/Wero, Bancontact, BLIK, MB WAY | **Yes** (overlay/inline, 1-page or Express) | **5% + $0.50** flat (no intl. or PayPal surcharge) | **No** (deprecated in Billing → webhook + Sokki's Ed25519 Worker) | Monthly (by 15th), min €100, free SEPA in EUR |
| **Polar.sh** (Starter) [1][2][3] | **Yes** (MoR) | **No** ("no timeline to share") | **Yes** | **Yes** | Link, iDEAL/Wero, Bancontact, EPS | **Yes** (hosted/embedded) | **5% + $0.50 + 1.5%** non-US card (= **6.5% + $0.50**) + Stripe Connect payout fees | **Yes** (+ auto GitHub repo & Discord invites) | Via Stripe Connect (7-day hold + payout fee) |
| **Dodo Payments** [16][17][18] | **Yes** (MoR) | **Yes** (+3% surcharge!) | **Yes** | **Yes** | SEPA Direct Debit (1.5%, cap €15) | **Yes** (hosted/embedded) | **4% + $0.40** US; **+1.5%** non-US (= **5.5% + $0.40**); **PayPal +3%** (= **7%–8.5% + $0.40**) | **Yes** (public API, key in `return_url`, GitHub/Discord entitlements) | 2×/month ($5 fee below $1,000) |
| **Creem.io** [19][20] | **Yes** (MoR) | **No** ("coming soon") | **Yes** | **Yes** | iDEAL, Alipay | **Yes** (custom domain) | **3.9% + $0.40** flat (no intl. surcharge) | Licence keys via API/webhooks | 1st & 15th, min €50 |
| **Stripe Managed Payments** [8][9][10] | **Yes*** (MoR via Link; not "seller of record") | **No** | **Yes** | **Yes** | Link, Bancontact | **Yes** (Checkout / Payment Links) | **+3.5%** (on tax-inclusive total) **on top of** DE Stripe fees (**~5.0% + €0.25** EEA card; **~6.65% + €0.25** intl.) | **No** (must build fulfillment) | Standard Stripe schedule |
| **Stripe Standard** (Checkout / Elements) [11][12][13] | **No** (Robin is seller) | **Yes** (in DE/EU!) | **Yes** (1-click Express) | **Yes** (1-click Express) | Link, Klarna, SEPA (€0.35), iDEAL, Bancontact | **Yes** (full-page, embedded, Express Checkout) | **1.5% + €0.25** EEA std. card/Apple/Google Pay; **~2.99% + €0.39** PayPal; **3.15% + €0.25** intl. card | **No** (webhook + Sokki's Ed25519 Worker) | Rolling 7 days, free SEPA |
| **Ko-fi** (Free mode) [21][22][23] | **No** (direct to Robin's PayPal/Stripe) | **Yes** (via own PayPal) | **Yes** (via own Stripe, Safari) | **Yes** (via own Stripe, Chrome) | Local methods via Stripe/PayPal | **Yes** (name + email only for tips) | **0%** Ko-fi fee on one-time tips (opt out of 5% Standard mode!) + Stripe/PayPal fee | **No** (for pure tips only) | Instant to own PayPal/Stripe |
| **GitHub Sponsors** [24][25] | **No** | **No** (removed Feb 2023) | **No** | **No** | Card, Patreon, corporate invoice | **No** (GitHub account required) | **0%** on personal sponsors; up to **6%** on orgs (3% by invoice) | **No** (private repo access on tiers) | Monthly via Stripe Connect (60-day initial hold) |
| **Lemon Squeezy** [26] | **Dead** | — | — | — | — | — | Closed to new sign-ups 16 Nov 2026; shuts down **31 Mar 2027**. | — | — |
| **FastSpring** [27] | **Yes** (MoR) | **Yes** | **Yes** | **Yes** | Local methods | **Yes** | Custom quote only (no public rate; sales-led, aimed at larger software companies) | Yes | 2×/month (14-day delay) |

### Worked fees on Sokki's price ladder (€9.90 / €29 / €49, German/EU buyer, approx. $0.50 ≈ €0.46)

| Provider | €9.90 (Supporter) | €29.00 (Community) | €49.00 (Patron) | Notes |
| --- | --- | --- | --- | --- |
| **Paddle** (Card / Apple Pay / Google Pay / **PayPal**) | **€0.96** (9.7%)* | **€1.91** (6.6%) | **€2.91** (5.9%) | *Paddle asks for custom pricing under $10 (€9.90 is > $10, or price at €10.00 to be unambiguous). Same rate for PayPal and international cards. |
| **Polar Starter** (DE/EU Card / Apple / Google Pay; **no PayPal**) | **€1.10** (11.1%) | **€2.35** (8.1%) | **€3.65** (7.4%) | 5% + $0.50 + 1.5% non-US card, **before** Stripe Connect payout fees (0.25% + $0.25 + 0.25% cross-border + $2 if inactive 30d). |
| **Dodo Payments** (DE/EU Card / Apple / Google Pay) | **€0.91** (9.2%) | **€1.96** (6.8%) | **€3.06** (6.2%) | 4% + 1.5% intl. + $0.40. **With PayPal (+3%):** €1.21 (12.2%) / €2.83 (9.8%) / €4.53 (9.2%). Plus $5 payout fee under $1,000. |
| **Stripe Standard** (EEA Card / Apple / Google Pay, **no MoR**) | **€0.40** (4.0%) | **€0.69** (2.4%) | **€0.99** (2.0%) | Cheapest per sale, **PayPal via Stripe** is ~€0.69 / €1.26 / €1.86. Excludes tax filing / accounting / Stripe Invoicing (0.4%) / Stripe Tax (0.5%). |
| **Stripe Managed Payments** (EEA Card, **no PayPal**) | **€0.75** (7.5%) | **€1.70** (5.9%) | **€2.70** (5.5%) | Plus 3.5% applies to VAT too (so +~0.67% on 19% DE VAT). Non-EEA card adds +1.65%. |

---

## 2. Direct answers to Robin's four questions

### Q1: How do we make buying maximally frictionless?

A frictionless checkout for a €10–€49 desktop-app supporter purchase has four ingredients:
1. **No account creation:** Guest checkout only. Buy Me a Coffee measured a 26% drop-off when forcing an account (`donation-ask-2026-11.md` [13]).
2. **1-click wallets at the top:** **Apple Pay** (Safari/Mac/iOS) and **Google Pay** (Chrome/Android) pull email and card straight from the wallet — 1 click + Touch ID / Face ID, zero typing.
3. **PayPal right next to them:** Especially critical in Germany and Europe (over 30M active PayPal accounts in Germany; UK Nielsen data cited up to +24% checkout conversion lift with PayPal [14][15]).
4. **Zero copy-paste back into Sokki:** After payment, redirect to a `sokki://activate?code=…` deep link (or clipboard auto-detect as fallback, see `supporter-licence-2026-11.md` B2). The buyer clicks "Buy" → Touch ID / PayPal → Sokki unlocks automatically.

**Which providers deliver all four?**
- **Paddle Billing** (MoR): Yes — Express Checkout / One-Page Overlay supports **Apple Pay, Google Pay, PayPal, and cards** with no account required, no PayPal surcharge, and no own PayPal business account needed [4][5][7].
- **Stripe Standard** (not MoR): Yes — Stripe Checkout / Express Checkout Element has the best UX of all (Apple Pay, Google Pay, Link, **PayPal in DE/EU**, Klarna, SEPA) [11][12][13].
- **Dodo Payments** (MoR): Yes, including PayPal, but PayPal costs +3% extra and payouts under $1,000 cost $5 [16].
- **Polar.sh** (MoR): **No PayPal** — only Apple Pay, Google Pay, Link, cards [1].

### Q2: What do the previously chosen providers (Polar, Ko-fi, GitHub Sponsors) support?

- **Polar.sh** (previously chosen for supporter licences):
  - **Apple Pay & Google Pay:** Yes, automatic on hosted checkout (and on embedded checkout after domain verification) [1][2].
  - **PayPal:** **No.** Polar's own docs state: *"PayPal is the most common request. There's no timeline to share."* [1]
  - **Hidden cost for German/EU buyers:** Polar charges 5% + $0.50 **plus 1.5% on non-US cards** (which includes German/EU cards!) plus Stripe Connect payout fees [3]. That makes Polar **more expensive than Paddle** for European buyers while offering **no PayPal**.
  - **Strength:** Zero backend code — built-in licence keys, plus automatic invites to a private GitHub repo or Discord server on purchase.
- **Ko-fi** (previously chosen for pure tips/donations):
  - **PayPal, Apple Pay, Google Pay, Cards:** **Yes, all of them** — by connecting your own PayPal and Stripe accounts [21].
  - **Guest checkout:** Yes, no Ko-fi account needed for one-time tips [23].
  - **Fees:** 0% Ko-fi platform fee on one-time tips (must opt out of the default 5% "Standard" mode in Settings), only standard Stripe/PayPal fees [22].
  - **Limit:** Not an MoR — only safe for voluntary tips without perks/consideration.
- **GitHub Sponsors:**
  - **PayPal:** **No** (removed 23 Feb 2023) [24].
  - **Apple Pay / Google Pay:** **No** [25].
  - **Account required:** Yes (GitHub account + stored credit/debit card, Patreon, or corporate invoice) [24].

### Q3: Why use GitHub Sponsors or Ko-fi at all instead of just Stripe (or Paddle)?

Because **one tool cannot legally or practically cover all three audiences** — though you can simplify from 3 tools down to **1 or 2**:

1. **Why NOT "just Stripe" for global supporter licences?**
   - Stripe Standard is a **payment processor, not a Merchant of Record (MoR)**. Robin is legally the seller to every buyer worldwide [11][28].
   - **Germany / EU (Kleinunternehmer § 19 UStG):** Up to **€25k/year** domestic (€100k current year) and up to **€10,000/year** in digital B2C sales to other EU countries (§ 3a Abs. 5 Satz 3 UStG), sales count as domestic and stay VAT-free under Kleinunternehmerregelung [28][29][30]. Above €10k EU-B2C, Kleinunternehmer no longer applies abroad → quarterly **EU-OSS** filings (or § 19a UStG EU-Kleinunternehmerregelung with BZSt EX-number and quarterly filings) [29][30].
   - **Outside the EU (the real trap):** Some countries have **no minimum threshold** for foreign digital sellers. Example: the **UK** requires any overseas business selling digital services to UK consumers to register for **20% UK VAT from the very first £1 sale** [31][32]. Similar rules exist in other non-EU jurisdictions. Stripe does not register or remit VAT for you; even Stripe Tax only *calculates* it.
   - **Admin overhead:** Issuing compliant invoices, handling EU 14-day digital withdrawal waivers (Widerrufsrecht), disputes (€20 fee on Stripe), and buyer billing emails all sit with Robin.
   - **Stripe Managed Payments** (Stripe's MoR) solves tax, but **does not support PayPal**, costs more than Paddle on most tiers, has no licence fulfillment, and carries an unclear German tax framing ("merchant of record, not seller of record") [8][9][10].

2. **Why keep GitHub Sponsors (optional, zero maintenance)?**
   - **0% fee** on personal sponsorships (100% goes to Robin) [24].
   - **1-click for developers** who already have a card on GitHub, plus the native **Sponsor button** on the GitHub repo.
   - **Companies:** Corporate sponsorships average ~15× individual ones (`monetisation-2026-11.md` [8]) and companies can pay GitHub Sponsors **by invoice** (3% fee instead of 6%) [24].
   - **Verdict:** Worth keeping passively on the GitHub repo as a "Donate / Sponsor" button (costs nothing to maintain), **not** as the main checkout in Sokki.

3. **Why Ko-fi?**
   - Only needed if Robin wants a **pure, voluntary tip jar** (no perks, no licence key) with PayPal + Apple/Google Pay and 0% platform fee.
   - If the supporter ladder (€9.90 / €29 / €49 via **Paddle**) already covers PayPal, Apple Pay, Google Pay, and cards in 1–2 clicks without an account, **Ko-fi is optional** — you can drop it to keep the UX radically simple (one checkout for everyone).

### Q4: How hard is it to build it ourselves?

It splits cleanly into two very different halves:

1. **The code (easy — ~1–2 days):**
   - Sokki **already has** offline Ed25519 supporter-code verification in `crates/sokki-engine/src/supporter.rs` (`sokki-<base64url JSON>.<sig>`) and `scripts/supporter-code.mjs`.
   - Building our own checkout page on `sokki.org` (using either **Paddle.js** overlay/inline checkout OR **Stripe Checkout / Express Checkout Element**) + a tiny **Cloudflare Worker** that receives the `transaction.completed` / `checkout.session.completed` webhook, signs a `sokki-...` Ed25519 key, emails it (e.g. Resend/Postmark), and redirects to `sokki://activate?code=...` takes **1–2 days** and costs **€0/month** on Cloudflare Workers free tier.
   - Even adding automatic GitHub private-repo invites (for the €29 Community tier) via GitHub's REST API in the same Worker is ~50 lines of code.

2. **The legal, tax & accounting part (the actual hard part — ongoing forever):**
   - If you "build it yourself" **on Stripe Standard**, you are not just writing 200 lines of code — you are taking on global indirect tax compliance (UK VAT from sale #1, EU OSS above €10k, non-EU digital VAT/GST), legally compliant invoicing, EU withdrawal waivers, chargeback defense, and monthly bookkeeping of hundreds of individual B2C receipts instead of **one monthly payout invoice from an MoR**.
   - If you "build it yourself" **on Paddle Billing**, you get the best of both worlds: Paddle acts as the Merchant of Record (one monthly payout, global VAT/sales tax, PayPal + Apple Pay + Google Pay + cards at 5% + $0.50 flat), and our tiny Cloudflare Worker handles the Ed25519 offline licence key + `sokki://` auto-activation in ~1–2 days of code.

---

## 3. Caveats to know about Paddle before deciding

1. **AUP (Acceptable Use Policy):** Like Polar, Paddle forbids *"donations, crowdfunding, community access, advertising, and sponsorship"* where *"there is no bona fide software or service sold"* [6]. Every tier must be clearly framed on `sokki.org` as a **Sokki Supporter Software Licence** (removing the Sokki attribution line, early-access builds, credits), never as a "donation" or "community membership".
2. **Products under $10:** Paddle's pricing page asks sellers with products under $10 to request custom pricing [5]. €9.90 is currently slightly above $10, or rounding the first tier to **€10** avoids any ambiguity during domain review.
3. **Domain & identity verification:** Paddle reviews `sokki.org` (needs product description, pricing, Terms, Refund Policy, Privacy Policy, and legal/sole-proprietor name) and verifies identity — typically a few days, up to 5–7 business days [7]. Individuals / sole traders in Germany are explicitly supported [7].
4. **Payout cadence:** Monthly (sent by the 15th of the next month, min €100, free SEPA in EUR) [5].

---

## 4. Recommendation & options for Robin

**Recommendation: Option A — Paddle Billing (MoR) + our own tiny Ed25519 Cloudflare Worker** (plus keeping GitHub Sponsors passively on the repo; Ko-fi optional/droppable).

Why:
- **Maximum frictionless checkout:** 1-click **Apple Pay** and **Google Pay** (Express Checkout) **plus PayPal** and cards, no account required, no PayPal surcharge, and `sokki://` auto-activation.
- **Cheaper than Polar for EU buyers:** 5% + $0.50 flat vs Polar's 6.5% + $0.50 (+ payout fees) — and Paddle actually has PayPal.
- **Zero global tax headache:** Paddle is MoR (handles EU VAT, UK VAT from sale #1, US sales tax, invoices, chargebacks). One monthly payout into Robin's bank account.
- **Offline forever:** Uses Sokki's existing `crates/sokki-engine/src/supporter.rs` Ed25519 verification — no licence server dependency for the app.

**Alternatives:**
- **Option B — Polar.sh (previous plan):** Zero backend code and built-in GitHub/Discord invites, **but no PayPal** and higher effective fees on EU cards (6.5% + $0.50 + payout fees).
- **Option C — Stripe Standard + own Worker (DIY without MoR):** Lowest fees (1.5% + €0.25 EEA cards, ~3% PayPal) and best UX, **but** Robin is legally the seller (invoicing, Widerrufsrecht, UK VAT from £1, EU OSS above €10k). Only sensible if Robin explicitly accepts restricting/managing non-EU tax risk with a Steuerberater.
- **Option D — Dodo Payments (MoR):** Has PayPal + built-in licence keys + GitHub/Discord invites, **but** PayPal costs +3% extra (7–8.5% + $0.40 total), $5 payout fee under $1,000, $30 dispute fee, and much younger platform than Paddle.

---

## 5. Addendum (1 Dec 2026): "Donations" / contributions on Stripe & German tax/legal status

**Question:** Can voluntary contributions ("Spenden") be taken via Stripe, and what are they legally/tax-wise in Germany? *(Not tax advice; confirm with a Steuerberater.)*

### Legal & tax status in Germany
- **Not a charitable donation, not tax-deductible:** Open source is a licence, not charity status (§ 52 AO). Tax-deductible donations (§ 10b EStG) only go to recognised charitable bodies (e.g. gemeinnütziger e.V. / gGmbH), never to an individual developer [35].
- **Income tax (for Robin): Taxable business income (Betriebseinnahme).** Regardless of button wording ("Donate", "Tip", "Support"), money received *because of* your software activity is taxable income (Finanzamt NRW; FG Berlin-Brandenburg 14 K 14067/24; BFH VIII R 18/25 pending) [36][37]. The tax-free tip rule (§ 3 Nr. 51 EStG) applies only to employees, never to self-employed/business owners [37][38].
- **VAT (Umsatzsteuer) depends on whether there is anything in return (Leistungsaustausch):**
  - **Pure voluntary tip with zero perks:** Generally not a taxable exchange of services (no VAT), though the BFH is currently reviewing voluntary online payments (Az. V R 10/25) [35][37].
  - **Any perk in return** (switching off the Sokki line, private repo/community, early builds, linked company logo): Counts as a taxable sale / advertising service [35]. Business buyers can deduct it as a **business expense (Betriebsausgabe, § 4 Abs. 4 EStG)** with an invoice, not as a donation [35].

### Accepting tips/contributions on Stripe
- **Allowed as a *tip* or *pay-what-you-want*, NOT as *charitable donations*:** Stripe draws a hard line [33][34]:
  - **Tip (allowed):** Given for a good or service already provided (e.g. free software/content). Works via **Stripe Payment Links** ("Customers choose what to pay" or fixed amounts) with Apple Pay, Google Pay, PayPal (in DE/EU), SEPA, and cards — no code required [33][39].
  - **Donation / charitable fundraising (prohibited in Germany):** Stripe's Restricted Businesses list restricts charitable fundraising to AU, CA, UK, and US — prohibited in Germany and the rest of Europe [34]. Describing a personal Stripe account as "donations / charity" risks rejection or account review.
- **MoR caveat still applies:** For pure tips without perks, Stripe Direct (or Ko-fi on top of Stripe/PayPal) is straightforward because there is no product sale. As soon as a tier unlocks a perk (even switching off the Sokki line), it is a software sale — where **Paddle (MoR)** avoids global VAT/invoicing obligations that Stripe Standard leaves on Robin.

---

## 6. Decision (2 Dec 2026): Paddle

Robin picked **Paddle** for the supporter licences ("ok, überzeugt, paddle it is").
Ko-fi is dropped (Robin, 2 Dec 2026: "ko fi streichen"): Paddle already offers
PayPal, so one checkout is enough. Prices are re-examined from scratch in
`supporter-pricing-2026-12.md`.

### Why Stripe itself doesn't cover tax and invoicing (task: answer Robin's "Stripe is huge, how can it not do this?")

- Stripe's default role is **payment processor / payment facilitator**: it moves
  money for the seller. The business stays the seller ("merchant of record"),
  so tax, invoices, consumer law and dispute losses stay with the business.
  Stripe: "By default, you remain the sole Merchant of Record on all your Stripe
  activities." That's a deliberate model: Stripe's large customers want to be
  the seller themselves (own customer relationship, own tax setup, lower fee).
- Being the merchant of record means legally reselling every sale: registering
  for VAT/sales tax in many countries, carrying fraud and chargeback losses, and
  answering to consumer-protection law. That's a different, riskier business with
  higher fees (Paddle/Polar charge ~5 % for it), which Stripe only entered recently.
- Stripe did enter it: it bought **Lemon Squeezy** (a merchant of record that ran
  on Stripe) in July 2024, and offers it as **Stripe Managed Payments** (merchant of
  record = Stripe; customers see "sold through Link"). Lemon Squeezy is being
  wound down and its users moved there.
- Managed Payments payment methods (docs read 2 Dec 2026): cards, Apple Pay,
  Google Pay, Link, plus country-limited ones (Klarna, Bancontact, …). **No PayPal.**
  Germany is an eligible seller location; access goes through Stripe's
  qualification review; digital products only.
- So for Sokki: Stripe's merchant-of-record product exists but lacks PayPal,
  Robin's own default way to pay. Paddle has it. That, plus Paddle's 14 years as
  a merchant of record, decided it.

Sources (2 Dec 2026):
- https://docs.stripe.com/managed-payments
- https://docs.stripe.com/payments/managed-payments/how-it-works
- https://docs.stripe.com/payments/managed-payments/eligibility
- https://stripe.com/resources/more/merchant-of-record-vs-payment-facilitator
- https://techcrunch.com/2024/07/26/stripe-acquires-payment-processing-startup-lemon-squeezy/
- https://www.lemonsqueezy.com/blog/2026-update

## 7. Setup and sandbox test (7 Dec 2026)

Task: set up Paddle (live and sandbox) for the three supporter licences and
test the whole purchase end to end before go-live.

- **Live catalog:** three products (tax category "Standard digital goods",
  `custom_data.tier`), one-time EUR prices 15 / 29 / 59 with tax included
  (`tax_mode: internal`) and quantity 1. The product texts follow
  sokki.org/sponsor. The price ids are in `website-counter/wrangler.toml`.
- **Checkout:** PayPal, Apple Pay, Google Pay and card, plus iDEAL,
  Bancontact, BLIK and MB WAY. The statement descriptor is `SOKKI.ORG`.
  Default payment link: `https://sokki.org/sponsor/`.
- **Verification order** ([Paddle][7]): domain review first, then identity.
  There is no business verification for sole traders. Domain review starts
  only after the account setup form is submitted. sokki.org went into
  review on 7 Dec 2026, with footer links to Terms, Refunds
  (`/terms/#refunds`) and Privacy on every page.
- **Sandbox end-to-end test:** a local copy of sokki.org/sponsor with a
  sandbox token, `wrangler dev` running `src/supporter.js` with sandbox
  prices, and a €29 Community purchase paid with Paddle's test card. The
  overlay checkout showed €29.00 including €4.63 VAT (DE 19 %), and the
  transaction completed. `/api/supporter/claim` returned a `community` code,
  and its Ed25519 signature checks against the app's `PUBLIC_KEY`
  (`crates/sokki-engine/src/supporter.rs`). The "Lost your code?" form
  brought the same code back from the order id. Worker tests: 30/30.
- **Go-live** is the separate branch `claude-r/paddle-go-live`: the live
  client token and price ids in `website/sponsor/index.html`, and
  `PADDLE_ENV = "live"`. It may only merge after Paddle has approved the
  domain and the identity check.

## Sources

1. Polar — Payment methods (confirms Apple Pay, Google Pay, Link, local EU methods; "PayPal is the most common request. There's no timeline to share."): https://polar.sh/docs/features/checkout/payment-methods
2. Polar — Embedded checkout & wallet domain verification: https://polar.sh/docs/features/checkout/embed
3. Polar — Fees (Starter 5% + $0.50 from 27 May 2026, +1.5% non-US cards) & payouts: https://polar.sh/docs/merchant-of-record/fees · https://www.transactbridge.com/blog/polar-vs-transact-bridge-2026
4. Paddle Developer Docs — Payment methods, PayPal, and Express Checkout (Apple Pay & Google Pay 1-click): https://developer.paddle.com/concepts/payment-methods · https://developer.paddle.com/concepts/payment-methods/paypal · https://developer.paddle.com/concepts/sell/express-checkout · https://developer.paddle.com/changelog/2026/google-pay-express-checkout
5. Paddle — Pricing (5% + $0.50 all-inclusive, monthly payouts, <$10 custom pricing) & Paddle Billing fulfillment (license keys deprecated in Billing, webhook-based): https://www.paddle.com/pricing · https://goodpay.dev/articles/paddle-pricing/ · https://developer.paddle.com/migrate/start
6. Paddle — Acceptable Use Policy (updated 13 Apr 2026): https://www.paddle.com/help/start/intro-to-paddle/what-am-i-not-allowed-to-sell-on-paddle
7. Paddle — Account, Identity (individuals/sole traders), and Domain verification: https://www.paddle.com/help/start/account-verification/what-is-account-verification · https://www.paddle.com/help/start/account-verification/what-is-identity-verification · https://www.paddle.com/help/start/account-verification/what-is-domain-verification
8. Stripe — Managed Payments pricing (+3.5% on top of processing fees, tax-inclusive): https://stripe.com/pricing · https://support.stripe.com/questions/stripe-managed-payments-pricing-and-payment-methods
9. Stripe Managed Payments — Germany eligibility, payment methods (no PayPal), and "merchant of record, not seller of record" terms: https://canigetpaid.org/stripe-managed-payments/germany/ · https://subporter.com/knowledge/stripe-managed-payments · https://paymentpick.com/providers/stripe-managed-payments/
10. Stripe — PayPal payments (supported in EU/DE for standard Checkout/Elements, not Managed Payments): https://docs.stripe.com/payments/paypal · https://support.stripe.com/questions/paypal-payment-method-availability
11. Stripe — Checkout & Express Checkout Element (Apple Pay, Google Pay, Link, PayPal): https://stripe.com/payments/checkout · https://docs.stripe.com/elements/express-checkout-element/accept-a-payment
12. Stripe — Germany pricing (1.5% + €0.25 EEA standard cards, 3.15% + €0.25 intl., €0.35 SEPA, €20 dispute): https://platformdtc.com/fees/stripe/germany · https://kosten.org/rechner/stripe-gebuehren-rechner
13. PayPal — Germany business fees (2.99% + €0.39 Checkout, 2.49% + €0.35 standard, €14/€16 disputes): https://platformdtc.com/fees/paypal/germany · https://www.how-to-germany.com/tools/paypal/
14. PayPal Germany market adoption (>30M accounts): https://www.stark.marketing/stripe-vs-paypal/
15. PayPal conversion lift (Nielsen UK data): https://www.businessexpert.co.uk/payment-processing/stripe-vs-paypal/
16. Dodo Payments — Pricing (4% + 40¢ US, +1.5% intl., +3% PayPal, $5 payout <$1k, $30 dispute): https://dodopayments.com/pricing
17. Dodo Payments — License Keys (public activate/validate/deactivate endpoints, `license_key` in `return_url`): https://docs.dodopayments.com/features/license-keys
18. Dodo Payments — Entitlements (GitHub, Discord, etc., v1.97.6): https://docs.dodopayments.com/changelog/v1.97.6
19. Creem — Pricing (3.9% + $0.40 flat, no intl. surcharge): https://www.creem.io/pricing
20. Creem — Payment methods (Cards, Apple Pay, Google Pay, iDEAL; PayPal "coming soon"): https://docs.creem.io/merchant-of-record/finance/payment-methods
21. Ko-fi — Payment methods (PayPal + Stripe: Apple Pay, Google Pay, cards): https://help.ko-fi.com/hc/en-us/articles/24482435253661-What-payment-methods-are-available-on-Ko-fi
22. Ko-fi — Fees (0% on one-time tips in Free mode; 5% default Standard mode): https://help.ko-fi.com/hc/en-us/articles/360002506494-Does-Ko-fi-take-a-fee
23. Ko-fi — Guest checkout (no account required for tips): https://help.ko-fi.com/hc/en-us/articles/360009392953-What-information-do-supporters-share-Public-and-private-options
24. GitHub Sponsors — Payment methods (no PayPal since 23 Feb 2023), fees (0% personal, up to 6% org, 3% invoice): https://docs.github.com/en/sponsors/sponsoring-open-source-contributors/about-sponsorships-fees-and-taxes · https://github.blog/changelog/2023-01-23-github-sponsors-will-stop-supporting-paypal
25. GitHub — Accepted payment methods (no Apple Pay, no Google Pay): https://halocard.co/merchants/github
26. Lemon Squeezy — Winding down (closed to new sign-ups 16 Nov 2026, shuts down 31 Mar 2027): https://docs.lemonsqueezy.com/migration
27. FastSpring — Custom quote pricing: https://fastspring.com/pricing/ · https://paymentpick.com/merchant-of-record
28. Germany Kleinunternehmerregelung (§ 19 UStG, €25k / €100k since 2025) & Stripe vs MoR: https://www.gesetze-im-internet.de/ustg_1980/__19.html · https://yasers.de/rechner/kleinunternehmerregelung
29. Germany EU-OSS €10,000 threshold (§ 3a Abs. 5 Satz 3 UStG) & Kleinunternehmer + § 19a UStG: https://www.cope.com/de/blog/umsatzsteuer-bei-digitalen-produkten-in-der-eu-so-rechnest-du-richtig-ab · https://count.tax/oss-verfahren · https://vatgpt.de/oss-kleinunternehmer
30. Accountable — OSS for German Kleinunternehmer: https://www.accountable.de/help-center/one-stop-shop-oss-fuer-deutsche-einzelunternehmerinnen-leitfaden-fuer-freiberuflerinnen-gewerbetreibende-und-kleinunternehmerinnen
31. UK VAT on digital services for overseas sellers (£0 threshold from first B2C sale): https://accountingstack.co.uk/tax-hmrc/vat/vat-on-digital-services/ · https://avask.com/blog/vat-for-digital-services/
32. Solo Product Office — UK HMRC digital-services VAT threshold record: https://soloproductoffice.com/archive/uk-vat-digital-services-post-brexit-2021
33. Stripe Support — Requirements for accepting tips or donations (tip = for good/service already provided; donation = charitable purpose): https://support.stripe.com/questions/requirements-for-accepting-tips-or-donations
34. Stripe — Prohibited and Restricted Businesses (charitable fundraising restricted to AU/CA/UK/US, prohibited in DE/EU): https://stripe.com/legal/restricted-businesses · https://live.tips/blog/tips-are-not-donations
35. Hortmann Law — Open Source und Geld: Spende, Sponsoring oder Support versteuern (Rechtsstand 18 Oct 2026): https://www.hortmannlaw.com/articles/open-source-spende-sponsoring-support-steuer
36. Finanzbaron — Spenden, Trinkgeld, Patreon: Was Creator versteuern (FG Berlin-Brandenburg 14 K 14067/24, BFH VIII R 18/25): https://www.finanzbaron.com/spenden-trinkgeld-creator-steuern
37. CAPSIVERA — Donations & Trinkgeld für Creator versteuern 2026 (BFH V R 10/25, § 3 Nr. 51 EStG): https://capsivera.de/donations-trinkgeld-creator-2026.html
38. Haufe — Trinkgeld an Unternehmer (not tax-free under § 3 Nr. 51 EStG): https://www.haufe.de/finance/buchfuehrung-kontierung/trinkgelder-an-arbeitnehmer-und-unternehmer/trinkgeld-an-unternehmer_186_421632.html
39. Stripe — Payment Links (Pay what you want / tips): https://stripe.com/payments/payment-links · https://www.paycove.io/blog/stripe-donations

All pages were read or verified on 1 Dec 2026.
