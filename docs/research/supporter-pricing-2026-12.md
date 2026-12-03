# Research: supporter pricing from scratch

**Date:** 2 Dec 2026.

**Task.** Robin (2 Dec 2026): research the market and tools that work like Sokki,
then propose good pricing for the supporter tiers, thinking from scratch rather
than from his earlier ladder (€9.90 line off / €29 community / €49 patron, see
`supporter-tiers-2026-11.md`). Checkout is Paddle (`frictionless-checkout-2026-12.md`),
Ko-fi is dropped. Two research agents ran in parallel: (1) prices of comparable
tools, (2) evidence on voluntary and pay-what-you-want pricing.

## Result

### What comparable tools charge (vendor pages, 2 Dec 2026)

| Tool | Model | Price |
|---|---|---|
| VoiceInk (GPL, local dictation) | one-time signed build | $25 / $39 / $49 (1/2/3 Macs) |
| Spokenly (local dictation) | one-time "Local+" | $39; cloud Pro $15/mo |
| MacWhisper (local) | one-time | €64 |
| Superwhisper | subscription / lifetime | $84.99/yr, $249.99 lifetime |
| Voibe (local + meetings) | subscription / lifetime | $149/yr, $399 lifetime (with meetings) |
| Wispr Flow, Willow, Aqua (cloud dictation) | subscription | $10–15/mo yearly-billed |
| Meetily (local meetings) | subscription | $120/yr per device |
| Alter (local meetings) | subscription | Local+ $29/yr |
| Granola, Otter, Fathom, Fireflies (cloud meetings) | subscription | $8–20/mo yearly-billed |
| Handy (Sokki's upstream) | free | company sponsors only |
| Obsidian Catalyst (supporter) | one-time | $25 / $50 / $100 |
| Bitwarden Premium | yearly | $19.80/yr |
| Signal (donation) | monthly | $5 / $10 / $20 |

- Local apps sell one-time licences at $25–65; subscriptions mostly pay for hosted cloud models.
- Local meeting apps charge $29–120 a year; Sokki does dictation and meetings, so its
  "market value" sits around one MacWhisper plus one Meetily.
- Supporter tiers cluster at about $20–25 once (or a year) and give badges, betas, small extras.

### What voluntary payers actually pay

- Thunderbird 2024: average donation $18.88, median $16.66; 95% of gifts ≤ $35 (2023); "only 3% of users support".
- Wikipedia FY24-25: average $10.15 (pulled down by small recurring gifts).
- elementary AppCenter with $0 allowed: ~1% pay, average ~$2.30 (2018).
- In Rainbows: 62% paid nothing; payers averaged $6.
- Bandcamp: fans pay above the minimum 40% of the time, raising the average by ~50%.
- Defaults: a low default brings more payers but smaller amounts; on revenue the two often cancel (Goswami & Urminsky 2016). Anchors work much weaker in real payments than in surveys (Jung et al. 2016).
- Caleb Porzio: "too small of a first tier" is the biggest mistake; he raised his entry tier from $9 to $14.
- Decoy effect: a third, higher option shifts choices to the middle one (Ariely, Economist test).

### Paddle fee (5% + $0.50 ≈ €0.45)

| Price | Fee | Lost |
|---|---|---|
| €5 | €0.70 | 14.0% |
| €10 | €0.95 | 9.5% |
| €15 | €1.20 | 8.0% |
| €25 | €1.70 | 6.8% |
| €49 | €2.90 | 5.9% |

Paddle asks sellers under $10 to contact it for bespoke pricing, so €5 may not get standard terms.
Paddle supports per-country price overrides; purchasing-power pricing needs a third party (ParityDeals).

## Recommendation (Robin decides)

Keep everything free; the supporter licence stays voluntary, one-time, three tiers, middle pre-selected:

- **€15, Unterstützer:** the Sokki line under summaries goes away, and Sokki never asks again.
  (Anyone who paid anything should stop being asked.)
- **€29, Community (pre-selected):** everything above, plus the supporters' space
  (private GitHub repo), early builds, one roadmap vote.
- **€59, Förderer:** everything above, plus name in the credits. Mainly an anchor that
  makes €29 the natural pick, and room for people who want to give more.

Why not Robin's €10 entry: real voluntary payers settle at about €15–19 (Thunderbird
median/average), the fee share falls from 9.5% to 8%, and a cheap entry tier pulls
buyers down from the middle one (Porzio). Why not higher across the board: the app is
free and complete, so this is a thank-you, not a purchase; €29 sits at Obsidian
Catalyst / VoiceInk level. Why €59 instead of €49: a top tier about 2× the middle is a
clearer anchor; €49 is also fine. No subscription for now (evidence weak; recurring
gifts average ~$6/mo at Thunderbird). Per-country prices later, only if buyers outside
EU/US show up.

Expect about 1–3% of active users to pay; at an average near €25 that is roughly
€250–750 per 1,000 active users (estimate, not forecast).

Dropped option: a mandatory price for the signed build (VoiceInk model, $25–49). The
market would bear it, but it contradicts "free and complete" and the earlier
monetisation research (`monetisation-2026-11.md`).

## Decision (2 Dec 2026)

Robin: "top hört sich gut an - dann nehmen wir deine Beträge und paddle!" The
tiers are €15 / €29 / €59 as recommended above. Implementation and go-live
steps: `docs/supporter-licences.md`.

## Sources

Tool prices: https://tryvoiceink.com/pricing · https://spokenly.app/ · https://macwhisper.com/ ·
https://superwhisper.com/docs/billing/plans.md · https://www.getvoibe.com/pricing ·
https://wisprflow.ai/pricing · https://willowvoice.com/pricing · https://aquavoice.com/pricing ·
https://meetily.ai/pricing · https://www.alterhq.com/pricing · https://www.granola.ai/pricing ·
https://otter.ai/pricing · https://www.fathom.ai/pricing · https://github.com/cjpais/Handy ·
https://obsidian.md/help/catalyst · https://bitwarden.com/pricing/ ·
https://support.signal.org/hc/articles/4408365318426-Donor-Badges

Payer behaviour: https://blog.thunderbird.net/2025/10/state-of-the-bird-2024-25/ ·
https://blog.thunderbird.net/2024/10/thunderbird-annual-report-2023-2024/ ·
https://updates.thunderbird.net/en-US/thunderbird/128.0/apr25/donate ·
https://meta.wikimedia.org/wiki/Fundraising/2024-25_Report ·
https://blog.elementary.io/about-appcenter-payments/ ·
https://www.comscore.com/Insights/Press-Releases/2007/11/Radiohead-Downloads ·
https://get.bandcamp.help/en/articles/15263322-what-pricing-performs-best ·
https://haas.berkeley.edu/wp-content/uploads/Jung2016.pdf ·
https://www.chicagobooth.edu/research/rustandy/social-impact-research/research-papers/2016/when-should-the-ask-be-a-nudge-the-effect-of-default-amounts-on-charitable-donations ·
https://calebporzio.com/i-just-hit-dollar-100000yr-on-github-sponsors-heres-how-i-did-it ·
https://en.wikipedia.org/wiki/Decoy_effect

Fees and regional prices: https://www.paddle.com/pricing ·
https://developer.paddle.com/build/products/offer-localized-pricing/ ·
https://www.paritydeals.com/integrations/paddle

## Dropped from the design canvas (3 Dec 2026)

The page "Offen" held three rows of drafts from 29 Nov 2026; all were
removed once Robin decided (Paddle, €15 / €29 / €59, Ko-fi dropped):

- **Spenden A1–A4** (donation card and sokki.org/sponsor with Ko-fi and
  GitHub Sponsors): Ko-fi and GitHub Sponsors are gone; the page now sells
  the three tiers through Paddle.
- **Lizenz B1–B4** (where the supporter key is entered, via Polar): Polar was
  replaced by Paddle because Polar has no PayPal
  (`frictionless-checkout-2026-12.md`). The code is still pasted in Sokki
  under Notes › Sokki line (like B4); a one-click hand-over into the app is
  a possible later step.
- **Stufen 1–4** (tier ladders 10/20/100, 10/25/99, 25/49/99 and "space free
  for all"): replaced by the ladder above, based on the market and payer
  research in this note.
