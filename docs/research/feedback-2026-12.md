# Feedback button: challenge and design (12.12.2026)

**Task** (Robin, 12.12.): a better way for users to send bugs and feature
requests: a button (maybe above Sponsor) with a free-text box. "The
configured LLM" gathers the relevant data from the local setup; then a popup
asks whether that data may go to Sokki with the description. Maybe the LLM
even proposes an implemented feature ("noch nicht sicher"). Challenge the
idea, then design four variants.

**State (14.12.):** built (branch `claude-r/feedback-button`), see
"Decision and what was built" below. The four designs were on canvas "Sokki
Feedback" (https://claude.ai/artifact/MbxikMzvupgEj6CwaKNEhi, first Claude
account; this session couldn't reach the app canvas CgS3dPVoe…); the boards
not picked are deleted. On 17.12. the remaining boards moved to the app canvas
"Sokki app" (pages "Offen · Feedback" and "Offen · Feedback-Beitrag").

**State (15.12.):** Robin's second round built (button "Ticket vorbereiten",
badge always sent, a badge for everyone, the gathering page in the B1 look).
Open: whether and how people chip in money, canvas page "Offen ·
Feedback-Beitrag". See "Round 2" below.

## Decision and what was built (14.12.2026)

Robin picked **B** as the pattern, with changes: "User tippt was ein, lokal
schnapp sich das LLM alle Daten und bereitet einen umfänglichen Report vor
… im Hintergrund geht das weiter. Wenn das LLM alles zusammen hat gibt es
ein Popup von Sokki … Und der User muss auf der Reise mitgenommen werden."
Wishes: "den LLM step eventuell sparen", send usage and system data (how
powerful, how Sokki is used, e.g. with Claude Code, how much). And show
whether the person is a supporter ("gerne vorzeigen").

Built (`src-tauri/src/feedback.rs`, `crates/sokki-engine/src/feedback.rs`,
`src/components/feedback/FeedbackSheet.tsx`, counter `POST /feedback`):

- Sidebar row "Feedback" above Spenden → "Etwas klappt nicht" / "Ich
  wünsche mir…" and the text → "Sokki nachsehen lassen".
- **The journey:** a list of steps fills in live (computer and version,
  setup, settings, notices, log of 24 h, meetings of the week, usage, then
  "Bericht schreiben" with the model's name). "Im Hintergrund weiter"
  closes it; the sidebar row then says "Schaut nach…". When all is
  together, "Darf Sokki das senden?" opens by itself.
- **How the LLM "gathers":** code reads each source (fast, fixed, scrubbed;
  section 1 still holds), then the model on this computer reads all of it
  with the person's words, writes title, summary and steps, and names the
  log lines that belong to the problem. Those come first and are marked
  "passt dazu". The model has no tools and sends nothing, so a log line
  that tries to steer it can at worst change the draft the person reads.
- **Which model:** the summaries' model when it runs on this computer;
  with Claude Code, Codex or a cloud key set, the built-in Gemma writes it
  instead (nothing reaches a cloud model before the yes); without a local
  model the lines go without a report, and the question says why.
- **Wish:** no model step: computer, setup (language model, e.g.
  `claude_cli|sonnet`, cleanup, connected mail/calendar/phone, coding CLIs
  found) and usage (since when, meetings, hours, words dictated).
- **Supporter badge** on top of the question (tier and month), with a
  "Mitsenden" box; it goes along by default.
- **Question:** the person's words and the report are editable; every part
  has a box, every line an ×; what goes out is exactly what is shown.
- **Where:** counter `POST /feedback` → D1 table `feedback` (EU, never
  relayed to PostHog), a fresh random id with its own 24-bit proof of work
  per report (so reports can't be linked to an install), 5 a minute per IP,
  48 KB cap, deleted after 90 days by the hourly run. The app shows the
  ref ("Gesendet · F-7K2QX"). Read with `scripts/feedback-inbox.sh`.
- **Test mode** writes the body to `feedback-test-sent.json` instead of
  sending (`scripts/night/test-feedback.sh`).

Dropped, and why: A, C and D (Robin picked B). From B: the follow-up
question and the "known problem" match on the sent screen (need the triage
side first), and the status loop (`GET /feedback/<id>`) and an optional mail
field (not asked for). "Bericht löschen" isn't offered: a report has no link
to the install, so the 90 days are the deletion. Still open: the triage
agent that turns reports into board cards.

## Round 2 (15.12.2026)

**Task** (Robin, 15.12., on screenshots of the built flow): "nachsehen
lassen" is a bad button, rather "Ticket vorbereiten"; the B1 look (sparkle,
model top right, one sentence) as the next page; the supporter badge not
optional but shown on top as sent along, so people know it counts; what do
non-supporters see; maybe a bounty or "this will cost about 1.71 $ in AI,
want to chip in? 1.71 / 5 / 10 €", counted toward the tiers, and when would
people pay. Also: does Sokki need a light mode?

**Built:**
- Button "Ticket vorbereiten" / "Prepare ticket" for problems and wishes.
- The gathering page: sparkle, title, the model on the right, one sentence
  on what happens, the person's words quoted, the steps.
- The badge has no switch; it always goes along with "wird mitgesendet"
  and what it means, taken from sokki.org/sponsor: Supporter (15 €)
  "thank you", Community (29 €) "more weight", Patron (59 €) "the most
  weight". Everyone else gets a badge too: "Nutzt Sokki seit Okt. 2026 · 41
  Meetings · 6,2 Std. aufgenommen", with "Unterstützen · ab 15 €". Its
  numbers are the "usage" part's and go out only with it (the mark goes
  when that part is unticked). `feedback_send` lost `with_supporter`.

**Open (canvas page "Offen · Feedback-Beitrag", four variants, dark):**
A (pick) ask for money only after "Gesendet", pay at once in Paddle's
overlay inside the window; B the amount right in the question; C a bounty,
paid when the fix ships (Sokki says so in the app); D no money in the flow,
the badge shows the weight.

Why A: the question "May Sokki send this?" stays about data only, and
nobody reads money next to it as a price for being heard. Paying at once
fits the one-time tiers sokki.org sells and needs no list of promises; a
bounty (C) needs a second ask weeks later, and pledges often go unpaid.

Payment facts: Paddle Billing takes an amount set per transaction
("non-catalog" custom prices, made on the server), but its checkout has no
field where the buyer types an amount, so Sokki shows its own chips and the
Worker makes the transaction. Stripe Checkout has pay-what-you-want
(`custom_unit_amount`). Counting toward a tier needs the Worker to add
contributions to the supporter code's total.

The "1,71 €" estimate is a design figure. How Sokki would estimate it (size
of the ticket and the code it touches, times the price of the model that
builds it) isn't worked out.

**Light mode:** Sokki is already dark whatever macOS says (`settings.rs`
`default_theme`: "Sokki is dark whatever the OS is set to"); Settings still
offer Hell/Dunkel. NN/g finds light mode reads better, most of all for
small text and for older eyes, and recommends offering both. A survey
summary (Superhuman blog) puts preference at about a third dark, a third
light, a third switching; weak source. No usage data on Sokki's theme
(the setting isn't in the usage snapshot).

## Round 3 (16.12.2026)

**Task** (Robin, 16.12., on the four variants): "Lass mal D machen, der
softe Hinweis finde ich gut. Kopfgeld finde ich aber auch spannend.
Vielleicht: wenn jemand noch kein Geld gegeben hat und kein supporter
geworden ist: Dann kommt nach dem Absenden des Feedback noch die
Möglichkeit Kopfgeld zu senden, ähnlich wie davor mit dem Hinweis was als
KI kosten dazu zu geben? Und dann gerne ab 2 Euro, 5 Euro, 10 Euro" and
"Mit dem Hinweis, dass Kopfgeld zu den Supporter tiers dazu zählt".

**Built:**
- D on "Darf Sokki das senden?": a non-supporter sees under their badge a
  dashed box, "Unterstütze Sokki einmalig ab 15 €, kein Abo. Ab Community
  (29 €) haben deine Tickets mehr Gewicht." with "Supporter werden". The
  badge's own "Unterstützen · ab 15 €" link is gone. Supporters see only
  their badge.
- After "Gesendet", only for someone whose stored code is neither a
  supporter code nor a bounty credit (Rust decides: `bounty_offer`,
  `supporter::gave_nothing`): "Kopfgeld setzen?", that it counts toward
  the tiers (from 15 € in total you're a Supporter), chips 2 / 5 / 10 €,
  none chosen at first, "Nein, danke" and "Kopfgeld senden · 5 €".
- Every sponsor link from the sheet and the sidebar's "Spenden" comes from
  Rust (`sponsor_url`): `?s=<source>`, and `#credit=<code>` once a bounty
  credit is stored.

**Payment flow:**
1. `feedback_bounty_start(euros)` (only 2, 5, 10; only right after sending,
   only with `bounty_offer`) makes a random 32-character token and opens
   `sokki.org/sponsor/#bounty=5&ticket=F-…&t=<token>` in the browser. All
   in the fragment, so nothing reaches server logs or analytics; the page
   clears it from the address bar.
2. The page opens Paddle's overlay for the bounty's price with
   `customData {t, ticket}`; on `checkout.completed` it posts the order to
   `/api/supporter/claim`, which signs a v2 credit code and keeps it under
   `bounty:<t>` (1 day). The page says "Sokki picks it up by itself, you
   can close this tab" and never shows the code.
3. The app asks `POST /api/supporter/bounty {t}` every 3 s for up to 20
   minutes (it keeps asking after the window closes). On a valid credit
   code it stores it as `meetings.supporter_code` if none is stored and
   shows "Danke! 5 € Kopfgeld auf F-…. Noch 10 € bis Supporter."; after 20
   minutes "Noch keine Zahlung angekommen." with a retry.
4. Later, `sokki.org/sponsor/#credit=<code>` asks `/api/supporter/credit`
   for a one-use Paddle discount of the amount paid, shows each tier's
   price minus it, and passes `discountId` to the tier's checkout.

Test mode (Sokki Test, `SOKKI_TEST_MIC`): no browser, no polling; the URL goes to
`feedback-test-bounty.json` and the bounty counts as paid after 1 s.

Not live yet: `data-paddle-bounty` on the page holds empty price ids, so
the bounty button says "Opens soon" (go-live steps in
`docs/supporter-licences.md`, "Bounties").

Sources:
- Paddle, create a discount (flat amount, `usage_limit`, `restrict_to`):
  https://developer.paddle.com/api-reference/discounts/create-discount/
- Paddle.js `Paddle.Checkout.open()` (`discountId`, `customData`):
  https://developer.paddle.com/paddle-js/methods/paddle-checkout-open/

## Round 4 (16.12.2026)

**Task** (Robin, 16.12., on the Round 3 summary):
- Bounty only for people who gave nothing yet: "nein, immer".
- What was given comes off the sponsor page's tiers: "top! Und vielleicht
  sowas wie ein Progress bar richtung patreon?"
- If Paddle doesn't confirm, the page asks to mail hello@sokki.org: "hmm,
  warum sollte paddle das nicht bestätigen?"

**Changed:**
- The bounty is offered after every sent ticket, to everyone, supporters
  too (`bounty_offer` and `supporter::gave_nothing` are gone).
- Bounties really count toward the tiers. A bounty's code goes into the
  new setting `meetings.supporter_credit`, never into `supporter_code`.
  After a payment the app sends the stored supporter code and credits to
  `POST /api/supporter/merge`; the Worker adds them up (tiers worth 15 /
  29 / 59 €), answers with the highest tier the total pays for (a v1 code
  `"via":"bounty"`) and the rest as a new credit, and marks every credit
  it took as merged. Someone whose bounties reach 15 € becomes a Supporter
  by themselves (Sokki line off and the rest).
- `/api/supporter/credit` takes `{credit?, code?}`: the discount is the
  code's tier value plus the credit, on the tiers above the code's only,
  so an upgrade pays the difference. A tier bought with it spends the
  credit.
- A bar toward Patron, pink for what was given, the accent for the chosen
  bounty, marks at Supporter 15 €, Community 29 €, Patron 59 €, in the
  app's bounty box and paid state ("Bisher 29 € · mit 10 € sind es 39 €,
  noch 20 € bis Patron") and on sokki.org/sponsor/ ("You've given €20 so
  far").
- No manual path: Paddle's webhook (`POST /api/paddle/webhook`,
  `transaction.completed`, signature checked) stores a bounty for the app
  as the page's claim does. The page thanks after checkout whatever its own
  claim call says; the hello@sokki.org text is gone.

Sources: Paddle webhook signature (`ts=…;h1=…`, HMAC-SHA256 over
`ts:raw body`, several h1 while a secret rotates; SDKs allow 5 s, we allow
5 min for retries and clock skew):
https://developer.paddle.com/webhooks/signature-verification ·
transaction.completed payload (`data.id`, `custom_data`, `items[].price.id`,
`discount_id`): https://developer.paddle.com/webhooks/transactions/transaction-completed

## Result

### 1. Collect with code, let the LLM only write

No app we looked at lets an LLM on the user's machine gather diagnostics.
Every developer tool collects with code and shows the report before it goes
(VS Code "Report Issue" checkboxes and preview, Zed's system specs, Granola's
"Include recent app diagnostics" switch). LLMs sit on the receiving side
(Sentry spam filter and summaries, Linear triage suggestions, Jam.dev root
cause). Reasons that hold for Sokki too:

- **Prompt injection.** Logs hold text others control: window titles,
  meeting titles from calendar invites, file names. An LLM that can read
  files and decide what goes out has all three legs of Willison's "lethal
  trifecta". Cut one: the LLM gets no tools that send and no file access;
  a fixed collector builds the bundle.
- **Redaction by LLM misses.** One study: an LLM redaction tool missed at
  least one name in 22.8 % of documents; regex plus name detection caught
  them all on its set. Sokki's logs are its own, so an allowlist of known
  fields plus the existing scrub (`voice_data::scrub`: quoted text and the
  home folder blanked, used for "Help improve" since November) is the
  right filter.
- **Speed.** Code collects version, settings, notices and scrubbed log lines
  in well under a second. A local model takes seconds (Gemma 4 E4B) and may
  not be loaded. "Every action feels instant": the consent sheet appears at
  once, the model's part follows and can be skipped.

What the LLM is good for, on the client: turn the free text plus the
already-scrubbed bundle into a sharp report (title, area, steps, the
matching log lines), and ask **one** follow-up question while the user is
still there ("Slack as Mac app or in the browser?"). It only ever sees what
the user will see in the consent sheet.

### 2. Which LLM

| Setting (`llm_provider`) | What happens |
|---|---|
| `builtin` (Gemma 4 E4B) or `local` (Ollama) | The report is written on the Mac; on by default; the bundle is shown at once, the report fills in after a few seconds; sending without it is fine. |
| `claude_cli`, `codex_cli`, `anthropic`, `openai`, `openrouter` | Writing the report would send the bundle to that vendor before the user agreed to anything. So the row is **off** by default and says so ("Dafür geht das hier oben vorher an Anthropic"). Board A5. |
| none / Intel Mac without a model | No report row; the code-built bundle goes alone. The triage agent writes the report on the receiving side anyway. |

### 3. Never sent, and shown on the sheet

Never: transcripts, dictations, notes, meeting titles, names, audio, calendar
entries, file names. Sent (each with its own checkbox, each line
removable): the user's text, Sokki/macOS version and machine (as "Help
improve" already sends), switches and model names from settings (the
`usage.rs` allowlist: switches and fixed choices, never text or paths),
today's notices by code and time, the last 24 h of WARN/ERROR log lines
through `scrub`. Consent per report, specific purpose (GDPR Art. 6(1)(a),
EDPB 05/2020); deleting a report must be as easy as sending it (Art. 7(3)):
"Bericht löschen" on the sent sheet. Retention named on the sheet (90 days
proposed; the law gives no number, Art. 5(1)(e)).

### 4. Where reports land

- **Not a public GitHub issue**: logs and settings in the open, and spam
  goes straight to the public tracker.
- **Proposal:** a new `POST /feedback` on Sokki's existing counter Worker
  (`counter/`): D1 for the text and bundle (free plan: 100k row writes a
  day), EU, private. The Worker already has what an account-free endpoint
  needs: a proof of work per install id (24 bits, ~1 s), rate limits per
  key (Workers Rate Limiting binding; Cloudflare advises a stable id over
  IPs), size caps, no IP stored. Cost: 0 € on the free plan at expected
  volume.
- **Triage:** an agent reads new reports (`GET /feedback` with a secret, or
  `wrangler d1 execute`), dedupes them, and files cards on the Sokki Board
  or issues in a private repo (GitHub: 80 content requests a minute, token
  stays in the Worker). Turnstile doesn't fit: it needs a configured
  hostname, and Tauri's origin isn't one.
- **Loop back to the user:** the report id lets the app ask
  `GET /feedback/<id>` for a status ("geplant", "behoben in 0.2.x") and
  show it. Optional mail for follow-up questions, never required.

### 5. "Feature vorgeschlagen / implementiert"

Not on the user's machine. curl ended its bug bounty after ~20 % of
reports were AI slop; maintainers asked GitHub for a way to block
Copilot-written issues; a study found vague issues make Copilot's PRs miss
what the user meant. A model that has never seen Sokki's code proposing a
patch adds noise. The same idea on Robin's side works: the triage agent has
the repo, the report and the logs, and can open a branch for a clear bug.
So: a sharp, reproducible report from the user; the implementation proposal
on the receiving side. Path stays open: the report format is what an
agent needs to start a branch.

### 6. Platforms

The collector is engine code (`crates/sokki-engine`): versions, settings
allowlist, notices and log scrub are the same on every host; only the log
folder and the machine line differ (macOS: `~/Library/Logs/org.sokki.app`,
Linux: the XDG state dir, Windows: `%LOCALAPPDATA%`). The sheet is React,
so it ships to Windows and Omarchy as is. The sidebar row sits above
Spenden on every host.

## The four variants (canvas page "Offen · Feedback")

- **A (Empfehlung): one sheet, sendable at once.** Sidebar row "Feedback"
  above Spenden → sheet with Fehler/Wunsch and the text → "Das geht an
  Sokki": every part with a checkbox, shown at once; the model's report
  fills in; Senden works before it's done → "Angekommen, F-2041", optional
  mail, "Bericht löschen". A5: with Claude as model, the report row is off.
- **B: Sokki schaut nach.** Closest to Robin's wording: a dialog shows the
  model's steps live and asks one follow-up question; then a separate
  "Darf Sokki das senden?" popup; the sent state shows a matching known
  problem ("behoben in 0.2.158"). Slower (waits on the model), and the
  steps are theatre: code does the looking.
- **C: own page.** "Feedback" as a sidebar page: text left, "Was mitgeht"
  live on the right, "Deine Meldungen" with status below. Best follow-up
  loop, heaviest to build, a whole page for something used rarely.
- **D: report where it happens.** A "Melden" button on every error notice,
  prefilled with the notice; a small popover collects and sends. Catches
  bugs at the moment they happen, but feature requests need another door.

Pick: A, plus D's "Melden" button on notices as a second door. A is the
only one that never waits on a model and works with no model at all.

## Sources

- Paddle, bill for custom items, prices and products:
  https://developer.paddle.com/build/transactions/bill-create-custom-items-prices-products
- Stripe, pay what you want:
  https://docs.stripe.com/payments/checkout/pay-what-you-want
- NN/g, Dark Mode vs. Light Mode: https://www.nngroup.com/articles/dark-mode/
- Superhuman, why people use dark mode:
  https://blog.superhuman.com/why-do-people-use-dark-mode/
- sokki.org/sponsor (tiers 15 / 29 / 59 €, one-time): website/sponsor/index.html

- VS Code issue reporter: https://raw.githubusercontent.com/microsoft/vscode/HEAD/CONTRIBUTING.md
- Zed: https://zed.dev/docs/troubleshooting.html · https://zed.dev/releases/stable/0.209.4
- Warp: https://docs.warp.dev/support-and-community/troubleshooting-and-support/sending-us-feedback
- Raycast: https://www.raycast.com/blog/feedback
- Cursor: https://docs.cursor.com/troubleshooting/request-reporting
- Arc: https://resources.arc.net/hc/en-us/articles/25627548553367-How-to-Find-Your-Arc-Details-When-Reporting-a-Bug
- Wispr Flow: https://docs.wisprflow.ai/articles/7837779518-getting-help-with-wispr-flow-reporting-flagging-and-contacting-support
- Superwhisper: https://superwhisper.com/docs/get-started/report
- Granola: https://granola.support.site/article/contact-us
- Apple Feedback Assistant and AI training: https://appleinsider.com/articles/25/04/18/when-you-report-bugs-on-ios-some-content-may-be-used-for-ai-training
- Sentry user feedback, spam filter, scrubbing: https://blog.sentry.io/introducing-screenshots-and-spam-detection-to-user-feedback · https://docs.sentry.io/security-legal-pii/scrubbing/server-side-scrubbing/
- Linear triage: https://linear.app/docs/triage-intelligence
- Jam.dev: https://jam.dev/docs/product-features/jamgpt
- curl AI slop: https://daniel.haxx.se/blog/2025/07/14/ · https://thenewstack.io/drowning-in-ai-slop-reports-curl-ends-bug-bounties/
- Copilot issues/PRs: https://socket.dev/blog/oss-maintainers-demand-ability-to-block-copilot-generated-issues-and-prs · https://arxiv.org/html/2512.21426
- Redaction: https://arxiv.org/pdf/2611.07633 · https://arxiv.org/pdf/2609.13174
- OpenTelemetry redaction: https://opentelemetry.io/docs/security/handling-sensitive-data/
- Prompt injection: https://genai.owasp.org/llmrisk/llm01-prompt-injection/ · https://simonwillison.net/2025/Jun/16/the-lethal-trifecta/
- Cloudflare pricing, rate limits, Turnstile: https://developers.cloudflare.com/workers/platform/pricing/ · https://developers.cloudflare.com/workers/runtime-apis/bindings/rate-limit/ · https://developers.cloudflare.com/turnstile/additional-configuration/hostname-management/
- GitHub rate limits: https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api
- GDPR text: https://eur-lex.europa.eu/eli/reg/2016/679/oj · EDPB consent 05/2020: https://edpb.europa.eu/our-work-tools/our-documents/guidelines/guidelines-052020-consent-under-regulation-2016679_en

Not found (no primary source): what Superwhisper's report attaches,
MacWhisper's flow, Turnstile inside Tauri.

## How Robin hears about tickets (17.12.2026)

**Task** (Robin, 17.12.): "Wie sehe ich das dann? … Krieg ich ne email an
hello@sokki? Das wäre wahrscheinlich nice for now! Später gerne noch
anders." And: "oder ein github issue wird erstellt oder so, damit andere
auch sehen, dass das schon besteht?"

**Built:** one notice mail per ticket (counter `POST /feedback`) and per paid
bounty (website-counter, next to the Slack post) to hello@sokki.org, through
Cloudflare Email Service's `send_email` binding (`MAIL`, fixed destination).
The mail holds the ref, kind, supporter tier, Sokki version and app
language, never the text or the gathered lines: the app tells people the
ticket goes to "Sokki's server in the EU … deleted after 90 days", and a
mailbox (hello@ forwards to Gmail) keeps everything. The ticket itself is
read with `scripts/feedback-inbox.sh`. A failing mail never fails the ticket.

**Setup** (Cloudflare docs, 17.12.): the sender domain must be onboarded to
Email Sending (records on `cf-bounce.sokki.org` plus DKIM; the root MX stays
with Porkbun's forwarding) and, on the free Workers plan, the recipient must
be a verified destination address (sends to verified addresses don't count
against any quota). Neither has an API in wrangler's OAuth scopes; both are
dashboard steps.

**Public GitHub issues, not automatically:** the person agreed to send to
Sokki's server, not to publish. Auto-filed issues would put their words (and
whatever the model wrote from logs) on a public page. Projects that file
issues from apps either open a prefilled issue page the user submits
themselves (nativ) or sanitize hard and broker through a server (BugDrop,
Bambuddy). Better fit here: the triage agent writes one public issue per
confirmed problem in its own words, no logs, and dedupes further tickets
onto it ("+1"); the sent screen can later show "already known: #123".

Sources:
- https://developers.cloudflare.com/email-service/api/send-emails/workers-api/
- https://developers.cloudflare.com/email-service/configuration/send-bindings/
- https://developers.cloudflare.com/email-service/platform/pricing/
- https://developers.cloudflare.com/email-service/configuration/domains/
- https://github.com/Blaizzy/nativ/pull/43 (prefilled issue page)
- https://awesome.ecosyste.ms/projects/github.com%2Fneonwatty%2Fbugdrop (Worker brokers GitHub issues)
- https://bambuddy-wiki.pages.dev/features/bug-report (sanitized auto-reports)
