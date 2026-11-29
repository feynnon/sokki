# Research: a one-time supporter licence through Polar

**Date:** 29 Nov 2026.

**Task:** one research agent read Polar's docs, Polar's source and VoiceInk's source. Questions:
- How do Polar's licence keys work?
- Which endpoints can a desktop app call without a secret?
- Can Sokki check a key once and then work offline?
- What are the fees?
- Is Polar the merchant of record, and does it handle EU VAT?
- How does checkout work?
- What are the alternatives?

This is option 2 of `income-ai-era-2026-11.md`: €25 / €49 / €99 once, perks only, nothing locked, no running costs.

## Result

**Polar forbids donations.** Its acceptable-use policy (in force since 1 Oct 2026) bans "donations, crowdfunding, … and sponsorship". It allows software sold with licence keys [10]. So the product has to be a software licence with real perks, never a donation. Polar reviews the account before the first payout [11]. Gifts go through Ko-fi and GitHub Sponsors (option 1).

**Licence keys** [1][2][3][4]
- A "License Keys" benefit gives each buyer one unique key. It can have a prefix (we'd use `SOKKI-`), an optional device limit, and an optional expiry. For a perpetual licence we set no expiry.
- Three public endpoints, documented as "safe for public clients, like a desktop application":
  - `POST https://api.polar.sh/v1/customer-portal/license-keys/validate`
  - `/activate`
  - `/deactivate`
- Each call sends the key and the `organization_id`, which is a public ID and safe to ship in open source. VoiceInk ships its own [6].
- The limit is 3 requests per second [5].
- Errors: 404 for an unknown, revoked or expired key; 403 when the device limit is reached.

**No offline check from Polar.** Polar has no signed or offline verification. VoiceInk validates (and activates, if there is a limit) once, stores the key in the Keychain, and never calls Polar again [6][7]. Sokki can do the same: one call when the key is entered, then offline for good.

Sokki already has an offline check of its own: `crates/sokki-engine/src/supporter.rs` verifies Ed25519-signed `sokki-…` codes. Two ways to join them:
1. **Accept the Polar key directly.** Check it once against Polar, then store the result. No server. Recommended.
2. Have the counter Worker sign a `sokki-` code from a Polar webhook. Then every check stays offline, but the Worker has to hold the private key. This adds a moving part, with no gain for users.

**Fees** [8][9]
- Starter plan: 5% + $0.50 per sale, with no monthly fee.
- Cards from outside the US (German cards included) add 1.5%.
- Payouts through Stripe cost 0.25% + $0.25, plus 0.25% cross-border, plus $2 when there was no payout in the previous 30 days.
- New sales are held 7 days.
- A €25 sale costs about €2.10 before payout fees (the agent's arithmetic).
- Refunds don't return the fee. A dispute costs $15.

**Merchant of record** [13][14]
- Polar resells the licence. It collects and pays VAT worldwide, EU reverse charge for businesses included.
- It issues invoices and receipts, and it handles refunds and disputes.
- What stays with Robin is income tax on the payouts. Whether German VAT rules apply to those payouts has not been checked; a tax adviser should confirm.

**Checkout** [15][16][17][18]
- One-time products in EUR work. Three products (€25 / €49 / €99) go in one checkout link (`https://buy.polar.sh/polar_cl_…`), and the buyer picks one.
- Polar's confirmation page shows the key, but only without a `success_url`.
- The order email links to the customer portal, which holds the key. Whether the email contains the key itself was not verified.
- No buyer account was seen.

**Alternatives** [19][20][21][22]
- Lemon Squeezy: takes no new sign-ups and shuts down 31 Mar 2027.
- Paddle: 5% + $0.50.
- Gumroad: 10% + $0.50.
- Ko-fi shop: not the merchant of record, so the VAT work would stay with Robin.

Polar fits best, and it is what VoiceInk uses.

**Not verified:** the OSS details, whether the key is in the email, checkout without an account, the exact payout fees for Germany, and the German tax situation.

## Recommendation (for Robin to pick; nothing built)

Designs on the Sokki app canvas, page "Offen", rows "Spenden" (A1–A4) and "Lizenz" (B1–B4).

- **The ask: A4.** sokki.org/sponsor shows three ways: Ko-fi, GitHub Sponsors and the licence. A1 (two ways) is built and off.
- **The licence: B2.** Sokki opens Polar's checkout. After payment the buyer copies the key on Polar's page. When Sokki comes back to the front, it finds the `SOKKI-` key on the clipboard, checks it once with Polar and turns it on. The user types nothing, in line with "Sokki does the step itself".
  - Fallback: the existing "Enter code" field under the Sokki line takes Polar keys too.
  - Privacy: Sokki looks at the clipboard only when it comes back to the front, only after the user started a purchase, and only for the `SOKKI-` pattern. Only the key goes to Polar.
- **Perks (nothing locked):**
  - €25: switch off the Sokki line, and early updates.
  - €49: also your name on sokki.org/thanks.
  - €99: also a logo, and an invoice for the company.
  - "Early updates" needs a second update feed next to `latest.json`. That's a static file, so no running costs.

**Open decision: the threshold for the ad-line perk.**
- The memory "Summary ad line" (24 Nov) says €10 or more.
- The code and texts say €20: `supporter.rs`, and the `footerSupporters` key ("Supporters who gave €20 or more…").
- With Polar the cheapest licence is €25, so the question only matters for Ko-fi and GitHub gifts.

## Sources

1. https://polar.sh/docs/features/benefits/license-keys
2. https://polar.sh/docs/api-reference/customer-portal/license-keys/activate
3. https://polar.sh/docs/api-reference/customer-portal/license-keys/validate
4. https://polar.sh/docs/api-reference/customer-portal/license-keys/deactivate
5. https://polar.sh/docs/api-reference/introduction
6. https://github.com/beingpax/VoiceInk/blob/main/VoiceInk/Infrastructure/Licensing/PolarService.swift
7. https://github.com/beingpax/VoiceInk/blob/main/VoiceInk/Features/Licensing/State/LicenseViewModel.swift
8. https://polar.sh/docs/merchant-of-record/fees
9. https://polar.sh/docs/features/finance/payouts
10. https://polar.sh/docs/merchant-of-record/acceptable-use
11. https://polar.sh/docs/merchant-of-record/account-reviews
13. https://polar.sh/docs/merchant-of-record/introduction
14. https://polar.sh/docs/features/orders
15. https://polar.sh/docs/features/products
16. https://polar.sh/docs/features/checkout/links
17. https://github.com/polarsource/polar (commit 3dca712a)
18. https://polar.sh/docs/features/customer-portal
19. https://www.lemonsqueezy.com/pricing
20. https://www.paddle.com/pricing
21. https://gumroad.com/pricing
22. https://help.ko-fi.com/hc/en-us/articles/360002506494

All pages were read on 29 Nov 2026. Source 12 (Polar's advice to validate "each session") came only from a search summary and is left out.
