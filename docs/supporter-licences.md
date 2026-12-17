# Supporter licences (Paddle)

Decided by Robin on 2 Dec 2026: Sokki stays free; people can buy a supporter
licence once through Paddle (merchant of record: PayPal, Apple Pay, Google Pay,
cards, VAT handled). Research: `docs/research/frictionless-checkout-2026-12.md`,
`docs/research/supporter-pricing-2026-12.md`.

| Tier | Price | Gives |
|---|---|---|
| Supporter | €15 | supporter code: Sokki line off, never asked again |
| Community | €29 | + Sokki's supporters' Slack (invite by mail), higher weight on their bugs & feature requests |
| Patron | €59 | + answers within 2 business days in Sokki's Slack, highest weight on their bugs & feature requests, name in the credits |

Changed 7 Dec 2026 (Robin; research `docs/research/patron-tier-2026-12.md`):
Patron was only "name in the credits". The roadmap vote, early builds and "soon:
private skills" are gone from Community (skill library on hold).

**Patron process (Robin keeps it):** the Worker's Slack post for a Patron says
"invite to Slack + mark as Patron". Robin invites them and marks them in Slack
("Patron" in their Slack title; user groups need a paid plan), so
their messages stand out. Bugs and wishes from Patrons, then from Community
members, come before everything else; every Patron report gets an answer
within 2 business days. "Weight" means attention and order of looking, never a
promise to build: the terms say an answer isn't always a fix.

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
5. Community/Patron: the Worker reads the order's mail address from Paddle
   once and posts it to a private channel in Sokki's Slack (incoming webhook,
   secret `SLACK_WEBHOOK_URL`); Robin invites the address there. The free
   Slack plan has no invite API, so this step stays manual (decided 3 Dec
   2026; GitHub space dropped, Discord not used). Patron also enters a
   credits name, `POST /api/supporter/perks`, kept in KV `perk:<txn>`
   (`website-counter/scripts/perks.sh`).
6. "Join us on Slack" in the app's sidebar (under Sponsor): the app sends
   the stored code to `POST /api/supporter/slack`; for a Community or Patron
   code the Worker answers with Sokki Slack's join link (Worker secret
   `SLACK_INVITE_URL`, from `~/.config/sokki/slack-invite.txt`; never in the
   repo, the website or the app). Other codes get the sponsor page.

Tests: `node --test website-counter/test/*.test.mjs`,
`cargo test -p sokki-engine supporter`.

Private skills (planned 3 Dec 2026) are off the page and the terms since
7 Dec 2026; codes still carry `"tier"`, so they can come back.

## Bounties (Kopfgeld)

Decided by Robin on 16 Dec 2026 (`docs/research/feedback-2026-12.md`,
Rounds 3 and 4): after every bug or wish sent with "Feedback", anyone,
supporters too, may put 2, 5 or 10 € on the ticket. Bounties count toward
the tiers (Supporter 15 €, Community 29 €, Patron 59 €): whoever reaches a
tier's price by bounties gets that tier's code by themselves.

- Paddle: product "Sokki Kopfgeld" with three one-time prices 2 / 5 / 10 €.
- Codes: a bounty gives a v2 credit code `{"v":2,"via","at","paid":<cents>}`,
  stored in the app's `meetings.supporter_credit` (never in
  `supporter_code`; `supporter::verify` is v1 only). A tier reached by
  bounties gives a v1 code `{"v":1,"via":"bounty","at","tier"}`.
- Endpoints (`website-counter/src/supporter.js`):
  - `POST /api/supporter/claim {txn}`: the page's fast path; a bounty order
    gives the credit code and keeps it 1 day in KV under `bounty:<t>` (`t` =
    the app's token from the checkout's `custom_data`); Robin gets one Slack
    line with the ticket.
  - `POST /api/paddle/webhook`: Paddle's `transaction.completed`, signature
    checked (`Paddle-Signature`, secret `PADDLE_WEBHOOK_SECRET`); stores a
    bounty exactly as the claim does, so nothing depends on the tab staying
    open.
  - `POST /api/supporter/bounty {t}` → `{code}`, or 409 `pending`: the app
    asks every 3 s for up to 20 minutes.
  - `POST /api/supporter/merge {code?, credits}` → `{code?, credit?, total}`:
    the code's tier value plus the credits; the highest tier that fits and
    the rest as a credit. Every credit taken is marked `merged:<sha256>` and
    refused afterwards (409 `merged`).
  - `POST /api/supporter/credit {credit?, code?}` → `{given, paid, tier,
    discount}`: a one-use Paddle discount of what was given, on the tiers
    above the code's only (an upgrade pays the difference), one per (code,
    credit) pair. A tier bought with it marks the credit merged.
- Page: Sokki opens `sokki.org/sponsor/#bounty=5&ticket=F-…&t=<token>` to
  pay, and `…/sponsor/?s=…#credit=<v2>&code=<v1>` to show what was given
  (a bar toward Patron) and take it off the tiers above (fragment only,
  cleared from the address bar).

Go-live:
1. Paddle (sandbox first, then live): product "Sokki Kopfgeld", prices
   €2 / €5 / €10, one-time.
2. Paddle › Developer tools › Notifications: a destination for
   `transaction.completed` at `https://sokki.org/api/paddle/webhook`; its
   secret: `wrangler secret put PADDLE_WEBHOOK_SECRET`.
3. Worker: `PADDLE_BOUNTY = '{"pri_…":200,"pri_…":500,"pri_…":1000}'` in
   `website-counter/wrangler.toml`; the API key needs `discount.write` as
   well (for `/credit`); deploy.
4. Page: the three price ids into `<body data-paddle-bounty='{"2":"pri_…",
   "5":"pri_…","10":"pri_…"}'>` in `website/sponsor/index.html`. Empty ids
   make the bounty button say "Opens soon".
5. Test: send a ticket from Sokki Test, pay €2 with Paddle's test card and
   close the tab at once (the webhook must carry it); the app shows "Danke!
   2 € Kopfgeld …"; the sidebar's "Spenden" shows "You've given €2 so far"
   and €13 / €27 / €57.

Tests: `tests/feedback.spec.ts`, `tests/sponsor-page.spec.ts`,
`node --test website-counter/test/bounty.test.mjs`.

## Going live (checklist)

On go-live day the website's Impressum, privacy and terms get the seller's
details (branch `t3/sokki-sole-trader-website`, held out of `meetings` until
then; details private).

Robin only: sign up at Paddle (live and sandbox), set the password, pass the
identity verification, add the payout bank account.

Then, by an agent, in Robin's logged-in Chrome:
1. Sandbox first: catalog › product "Sokki supporter licence" (tax category
   standard digital goods), three one-time prices €15 / €29 / €59 (EUR base,
   Paddle converts other currencies). Price descriptions (shown in checkout):
   Supporter "Sokki line off, never asked again"; Community "+ supporters'
   Slack, more weight on your bugs and wishes"; Patron "+ answers
   within 2 business days, highest weight on your bugs, name in the credits".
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
8. Slack: incoming webhook for the private admin channel as Worker secret
   `SLACK_WEBHOOK_URL`; the Paddle API key needs `customer.read` as well.

## Test purchase (first real one, then refund)

Goal: buy, get the code into Sokki, refund; under 2 minutes, no help needed.
Run it in the sandbox first (Paddle's test card), then once live with a real
card. Who: an agent prepares and watches, the buyer pays.

| Step | What happens | Check |
|---|---|---|
| 1. Open `sokki.org/sponsor/`, click "Choose €15" | Paddle's overlay opens in the page's language | PayPal, Apple Pay (Safari), Google Pay (Chrome), card all listed |
| 2. Pay | Paddle takes mail address and payment, VAT included | No account asked for |
| 3. Back on the page | "Thank you!" panel, "Getting your supporter code…", then the code | Code within ~10 s (page retries while Paddle processes) |
| 4. Receipt mail from Paddle | Receipt with the order ID (`txn_…`) | Arrives at the buyer's address |
| 5. In Sokki: Notes › Sokki line › Enter code, paste | "Thanks for your support." The Sokki line switch appears | `meetings.supporter_code` set; no milestone ask afterwards |
| 6. "Lost your code?" with the order ID | Same code comes back | Works from another browser too |
| 7. Community/Patron: Slack note (+ Patron credits name) | Mail address appears in the Slack admin channel | Robin's invite arrives at the buyer |
| 8. Refund | In Paddle: Transactions › the order › Refund (full) | Buyer gets refund mail; money back per payment method |

Timing: steps 1–5 are the "under 2 minutes" part; measure them with a stopwatch.

Known limits (by design, no fix planned unless a real case needs one):
- **Refund doesn't revoke the code.** Codes are checked offline, without
  accounts. Someone who refunds keeps a working code. Revoking would need an
  online check, which Sokki avoids.
- **The code isn't in Paddle's mail.** It shows on the page and comes back
  with the order ID from the receipt. Mailing it ourselves would need a mail
  sender in the Worker; Paddle's receipt can't carry it.

### Fallback if Paddle isn't live in time

Branch `t3/sokki-sponsor-opens-soon` (not in `meetings`): the page shows the
three tiers with prices and disabled "Opens soon" buttons (or "Opens on <day>"
via `<body data-opens>`), plus "Supporting opens soon" with the GitHub star
button. Merge it only with Robin's OK (merging publishes the website).
