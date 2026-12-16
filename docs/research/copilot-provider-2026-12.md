# GitHub Copilot CLI as Sokki's language model

16 Dec 2026, on Robin's Mac (M1 Pro, 32 GB), Copilot CLI 1.0.128. Numbers only; every transcript
used here is made up.

**Task (release manager, 16 Dec 2026):** a Handy user asked for GitHub Copilot as a meeting-notes
option next to ChatGPT, because they get Copilot for free, and pointed at the Copilot SDK
(github.com/microsoft/copilot-sdk) and the CLI. Add it the way Claude Code and Codex are added
(`cli-llm-provider-2026-11.md`), CLI first; detect installed and signed in; one sign-in in Copilot's
own flow; test end to end.

## Short version

- **Built:** provider `copilot_cli` next to `claude_cli` and `codex_cli`. One more row in Models ›
  Sprachmodell and in setup: "Copilot Auto" (Copilot picks the model; Copilot Free offers only
  Auto). Notes, titles, context sentences and answers; no workflows or tasks yet.
- **The CLI is enough; the SDK isn't needed.** The SDK drives the same agent runtime over JSON-RPC
  and bundles it; Sokki already starts CLIs and `copilot --headless --stdio` speaks the same
  protocol for the sign-in check.
- **Signed in, and has a plan, without spending anything:** server mode, `auth.getStatus` then
  `account.getQuota`; 1.0 s with nobody signed in, 1.5 s with a GitHub login that has no Copilot
  plan (gh signed in, Copilot not turned on). No model call.
- **End to end with the real binary:** Robin's GitHub account has no Copilot plan, so the real
  `copilot` ran against a stand-in OpenAI-compatible server (`scripts/fake-openai-server.py`, via
  Copilot's own BYOK variables): summary JSON back in 3.7 s, the model saw 0 tools, the transcript
  came through stdin.
- **Against GitHub, on Copilot Free (16 Dec 2026, evening):** Free turned out to be on for Robin's
  account (github.com/settings/copilot: "GitHub Copilot Free", Copilot CLI enabled); the quota
  now lists 200 chat and 2,000 completion requests a month (token-based, reset 1 Jan). The
  "Access denied" seen earlier came before that. Through Sokki's own code (`LlmSummarizer`, test
  `real_copilot_summarizes_with_github`, the made-up `de_team_meeting.txt`): a German summary with
  TL;DR, 6 decisions and 6 tasks in 23.6 s; the sign-in check with the CLI installed in
  `~/.local/bin` by GitHub's script: signed in with a plan, 2.8 s. One summary used about 0.1 % of
  the month (remaining 99.9 %). Seen in that summary: "the January newsletter is decided next week"
  listed as a decision (a postponement, not a decision). Still open: a score on the R16 set, and the
  keychain sign-in through the copied accounts (here the login came through `gh`).
- **Terms:** nothing forbids a third-party app starting the person's own CLI, and nothing allows it
  in so many words. Same footing as Codex: the person's own login, unmodified binary, opt-in.

## How Sokki calls it

`copilot` with the prompt on stdin (no `-p`: piped stdin alone runs prompt mode) and

```
--output-format json --no-color --available-tools= --no-custom-instructions
--disable-builtin-mcps --no-ask-user --no-auto-update --log-level none [--model M]
```

- `--available-tools=` (empty) hides every tool from the model: the stand-in server saw `tools: 0`.
  In prompt mode a tool that would ask is denied anyway.
- A scratch `COPILOT_HOME` per call. Copilot keeps sessions, hooks, MCP servers, plugins and
  `trustedFolders` there; the scratch folder is deleted after the call, so none of the person's
  hooks or MCP servers run and no session is kept. Sokki copies only `loggedInUsers` and
  `lastLoggedInUser` from the person's `config.json`, so Copilot finds the keychain entry (service
  `copilot-cli`, keyed `host:login`). A login Copilot kept in that file in plain text (no keyring,
  e.g. Linux; `authTokens`, `{"token": …}` per `host:login`) goes to the child as
  `COPILOT_GITHUB_TOKEN` instead, never into a file, unless the person set a token variable.
  Measured with the real CLI: a folder with the accounts alone reads "Not authenticated" for a
  plain-text login; with the token in the environment it reads signed in ("via
  COPILOT_GITHUB_TOKEN", 0.4 s), and through Sokki's own check, with `gh` out of reach, 0.8 s.
- Output: JSONL. Sokki takes the last `assistant.message` of the main agent (events of sub-agents
  carry an `agentId`), `data.model` names the model Auto picked. A `session.error` carries
  `errorType` (`authentication`, `quota`, `rate_limit`, `policy` …) and a message.
- Signed out: exit 1, stderr "Error: No authentication information found.". A GitHub login without
  Copilot: "Error: Access denied by policy settings …". Both count as signed out; Setup's
  "Einrichten" runs `copilot login` and, signed in without a plan afterwards, links to
  github.com/settings/copilot.
- Install: macOS and Linux with GitHub's script (`curl -fsSL https://gh.io/copilot-install | bash`,
  to `~/.local/bin`); Windows not automatic (WinGet asks to accept the source agreement), the
  person runs `winget install GitHub.Copilot` (Einrichten says so). Sign-in: `copilot login`.
  Without a terminal (as Sokki starts it) it opens the browser itself with a local callback
  (`http://127.0.0.1:<port>/callback`), prints "If it doesn't open automatically, visit: <url>"
  and waits; no device code to type (seen 16 Dec 2026, browser caught by a stand-in `open`). The
  device code is only for terminals over SSH or CI.
- Copilot's own credential order: `COPILOT_GITHUB_TOKEN`, `GH_TOKEN`, `GITHUB_TOKEN`, keychain or
  plaintext `config.json`, then `gh auth token`. A Mac with `gh` signed in is therefore "signed in"
  to Copilot once that account has a plan.

## Plans and billing (16 Dec 2026)

- Usage-based since 1 Jun 2026: GitHub AI Credits (1 credit = $0.01), charged per token at the
  model's price. "All plans include Copilot CLI." Free: an unpublished allowance, models only
  through Auto. Pro $10 (1,500 credits), Pro+ $39 (7,000), Max $100 (20,000), Business $19/seat
  (1,900), Enterprise $39/seat (3,900). No model is free of credits anymore.
- An organisation can turn the CLI off; then it can't be used.
- At the limit: `session.error` `rate_limit`/`quota` → the CLI rests (`cli_llm::limited_until`,
  30 min when no reset time is named) and Gemma writes, as with Codex.

## Terms

- Individuals: Copilot falls under Section J of the GitHub Terms of Service; Business and
  Enterprise under the Generative AI Services Terms or Microsoft Product Terms.
- ToS B.3: "Your login may only be used by one person"; ToS H: no sharing API tokens to exceed rate
  limits; Acceptable Use §4: no "excessive automated bulk activity". One summary per meeting, on the
  person's own login, is none of these.
- The CLI's licence allows shipping it unmodified inside an application; Sokki doesn't ship it, it
  starts the copy the person installed.

## Not built, and why

- Workflows and tasks (agent mode with tools): Copilot's tool permissions differ from Claude
  Code's and Codex's; the brief asked for notes and answers. `command()` says so plainly.
- A model choice: Copilot's model ids aren't documented (only display names), and Copilot Free
  has only Auto. `meetings.cli_model` takes a Copilot model id for people who know one.
- No score: "wird gemessen" until a run on the R16 set with a real plan. Until then setup doesn't
  pick it by itself when it is the only signed-in subscription (only measured models are
  preselected); it is one click.
- Second review (16 Dec 2026, three rounds) fixed: plain-text logins (environment, not a file),
  an error Copilot retried past no longer discards the answer, setup and the meeting card no
  longer offer tasks or preselect with Copilot alone, "no plan" needs both signals (no
  `copilotPlan` in `auth.getStatus` and an empty quota; field names from Copilot 1.0.128's own
  RPC schema, `copilot-sdk/generated/rpc.d.ts`), an expired login signs in again, the no-plan
  hint also after a login. Accepted as known: KNOWN_ISSUES L13–L15.

## Sources

- Install: https://docs.github.com/en/copilot/how-tos/set-up/install-copilot-cli,
  https://github.com/github/copilot-cli
- Sign-in: https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/authenticate-copilot-cli
- Plans: https://docs.github.com/en/copilot/get-started/plans
- Billing: https://github.blog/changelog/2026/04/27/github-copilot-is-moving-to-usage-based-billing/,
  https://docs.github.com/en/copilot/concepts/billing-and-usage/individuals/billing,
  https://docs.github.com/en/copilot/reference/copilot-billing/models-and-pricing
- Terms: https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features,
  https://docs.github.com/en/site-policy/acceptable-use-policies/github-acceptable-use-policies
- SDK: https://github.com/microsoft/copilot-sdk (MIT, GA; README, docs/setup/)
- `copilot --help` and `copilot help environment`, v1.0.128; server-mode calls tested here.
- Tests: `crates/meeting-core/src/cli_llm.rs` (`copilot_*`), `crates/meeting-core/tests/cli_fake.rs`
  (`copilot_*`, and the ignored `real_copilot_*` with `COPILOT_REAL_BIN`), `tests/cli-llm.spec.ts`.
