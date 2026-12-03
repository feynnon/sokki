# Supporter licences (Paddle)

Decided by Robin on 2 Dec 2026: Sokki stays free; people can buy a supporter
licence once through Paddle (merchant of record: PayPal, Apple Pay, Google Pay,
cards, VAT handled). Research: `docs/research/frictionless-checkout-2026-12.md`,
`docs/research/supporter-pricing-2026-12.md`.

| Tier | Price | Gives |
|---|---|---|
| Supporter | €15 | supporter code: Sokki line off, never asked again |
| Community | €29 | + supporters' space (private repo `feynnon/sokki-supporters`), early builds, one roadmap vote; later private skills (Robin 3 Dec 2026, not built yet: page and terms say "soon") |
| Patron | €59 | + name in the credits |

## How it works

1. `sokki.org/sponsor/` (`website/sponsor/`) opens Paddle's overlay checkout
   (Paddle.js v2). Config in `<body data-paddle-token data-paddle-prices>`;
   empty token = the page shows "opens soon".
2. On `checkout.completed` the page posts the transaction id to
   `POST /api/supporter/claim` (`website-counter/src/supporter.js`). The Worker
   reads the transaction from Paddle's API, checks it's paid and for one of
   our prices, and signs a code `{"v":1,"via":"paddle","at","tier"}` with the
   key in `~/.config/sokki/supporter-signing-key.jwk` (Worker secret
   `SUPPORTER_SIGNING_JWK`). Nothing about the buyer goes into the code.
3. The buyer pastes the code in Sokki: Notes › Sokki line › Enter code. The app
   checks it offline (`crates/sokki-engine/src/supporter.rs`); a valid code
   allows switching the line off and hides the milestone ask
   (`src-tauri/src/milestones.rs`).
4. Lost code: "Lost your code?" on the page takes the order id (`txn_…`) from
   Paddle's receipt and signs the code again.
5. Community/Patron: the page asks for a GitHub name (and Patron a credits
   name), `POST /api/supporter/perks`. Stored in KV `perk:<txn>`; with the
   secret `GITHUB_INVITE_TOKEN` the Worker invites the name to
   `feynnon/sokki-supporters` at once. List: `website-counter/scripts/perks.sh`.

Tests: `node --test website-counter/test/*.test.mjs`,
`cargo test -p sokki-engine supporter`.

Private skills (decided 3 Dec 2026, see `docs/research/skills-2026-12.md`):
skills are public by default; keeping one private needs the Community tier.
The app can tell the tier from the code: the Worker signs `"tier"` into it
(`supporter`, `community`, `patron`); `supporter.rs` ignores it today and has
to read it once skills ship. Codes bought before then already carry the tier.
It is a lock on trust (open source: anyone can patch it out locally).

## Going live (checklist)

Seller: Robin as a sole trader (decided 2 Dec 2026; details private). The
website's Impressum, privacy and terms switch to him on go-live day (branch
`t3/sokki-sole-trader-website`), after the trade registration is through.

Robin only: sign up at Paddle (live and sandbox), set the password, pass the
identity verification, add the payout bank account.

Then, by an agent, in Robin's logged-in Chrome:
1. Sandbox first: catalog › product "Sokki supporter licence" (tax category
   standard digital goods), three one-time prices €15 / €29 / €59 (EUR base,
   Paddle converts other currencies). Price descriptions (shown in checkout):
   Supporter "Sokki line off, never asked again"; Community "+ supporters'
   space, early builds, roadmap vote; soon: private skills"; Patron "+ your
   name in the credits".
2. Developer tools › Authentication: an API key with `transaction.read` only,
   and a client-side token. Save the API key to
   `~/.config/paddle/sandbox.env` (mode 600), never in chat.
3. Checkout settings: default payment link `https://sokki.org/sponsor/`;
   turn on PayPal, Apple Pay, Google Pay.
4. Worker: `PADDLE_ENV`, `PADDLE_PRICES` (JSON price id -> tier) in
   `wrangler.toml`; `wrangler secret put PADDLE_API_KEY`; deploy with
   `website-counter/scripts/deploy.sh`.
5. Page: token + price ids into `website/sponsor/index.html`, publish the site,
   buy each tier with Paddle's test card, paste the code into Sokki Test.
6. Live: request website approval for sokki.org in Paddle (needs the pricing,
   `/terms/` with refunds, `/privacy/`, Impressum), repeat 1–5 with live
   keys, `PADDLE_ENV = "live"`.
7. App: `SPONSORS_LIVE = true` in `MilestoneCard.tsx`; rename
   `.github/FUNDING.yml.off` to `FUNDING.yml`.
8. Optional: a fine-grained GitHub token with Administration write on
   `feynnon/sokki-supporters` only, as Worker secret `GITHUB_INVITE_TOKEN`.
   Without it, run `scripts/perks.sh` and invite by hand.
