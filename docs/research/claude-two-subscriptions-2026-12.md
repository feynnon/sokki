# Two Claude subscriptions on one Mac (11 Dec 2026)

**Task (Robin, 11 Dec 2026):** "I have 2 subscriptions for claude running on
my machine. I'd like to enable both subscriptions (t3code somehow manages to
make that work). Could we set this up in a way, such that sokki can on its
own find the subscription that is active and is usable?" Seen: Models ›
Sprachmodell said "Claude Code has hit its limit. Until Sat 7:00 AM, Gemma on
this Mac writes", while the other subscription had room.

## How T3 Code keeps two Claude logins apart

Read from T3 Code's server bundle (T3 Code (Beta).app, `app.asar`,
`apps/server/dist`, 11 Dec 2026):

- A provider instance (`~/.t3/userdata/settings.json` →
  `providerInstances.<id>`, `driver: "claudeAgent"`) may have
  `config.homePath`. `ClaudeHome.ts` `makeClaudeEnvironment` then starts
  Claude Code with `CLAUDE_CONFIG_DIR=<homePath>` (`~` expanded, resolved);
  without a `homePath` the environment is left as it is. Nothing else (no
  `HOME`, no token copy).
- Claude Code keeps every config folder's sign-in apart. On macOS the
  Keychain item is "Claude Code-credentials" plus, when `CLAUDE_CONFIG_DIR`
  is set, "-" and the first 8 hex digits of sha256(folder) (Agent SDK bundle,
  `h5()`); `.claude.json` moves into the folder. So the default login must
  run **without** the variable: `CLAUDE_CONFIG_DIR=~/.claude` would look for
  another Keychain item.
- `claude auth status --json` under each folder says whether it is signed in,
  with `email`, `orgName` and `subscriptionType`, and spends no tokens.
  Checked on this Mac: both folders signed in, both `max`. Sokki reads only
  that output, never the Keychain.

## How the CLI reports a full subscription (first real capture)

`claude -p --output-format stream-json --verbose --model sonnet`, one short
made-up question per login, 11 Dec 2026 09:58:

| Login | `rate_limit_event` | result |
|---|---|---|
| `~/.claude` | `status: allowed`, `rateLimitType: seven_day`, `utilization: 0.27` | `OK`, 0.56 s |
| second folder | `status: rejected`, `seven_day`, `utilization: 1`, `resetsAt: 1797055200` | `is_error: true`, "You've hit your weekly limit · resets 7am (Europe/Berlin)", 0.33 s |

`cli_llm::claude_limit` reads `resetsAt` from the event (Sat 12 Dec 07:00),
which matches the text; both forms were covered by tests already
(`cli-subscription-limits-2026-12.md`).

## Why Sokki said "limit" although one subscription had room

The installed Sokki (started 10 Dec 23:29) had `CLAUDE_CONFIG_DIR=
~/.claude-sokki` and `CLAUDE_CODE_ENTRYPOINT=t3-code` in its environment
(`ps eww`): it was started from an agent session running on the second
subscription, and a Mac app started that way keeps the caller's variables.
Every `claude -p` it ran used the second login; its log shows "usage
limit: resting until 1797055200", the second login's reset. `~/.claude` had
73 % of its week left.

## What Sokki does now

- **Finds the logins** (`sokki_engine::llm::claude_dirs`): `~/.claude`
  (always first, run without `CLAUDE_CONFIG_DIR`), then T3 Code's enabled
  Claude instances with a `homePath`, then `CLAUDE_CONFIG_DIR` if Sokki has
  one, then `meetings.cli_claude_config_dirs`. Only folders that exist, each
  once. Signed-out folders (found at app start and on Models › Sprachmodell)
  are left out.
- **Asks them in turn** (`meeting_core::cli_llm::run`): a login at its limit
  or signed out hands the same request to the next. Each login's limit is
  remembered with its own reset (`account_limited_until`); an answer clears
  only that login's. The CLI rests (`limited_until`) only when every login
  does, until the first of them resets; only then does the host hear of it
  (one notice) and Gemma write. Dictation cleanup's processes started ahead
  run under the first login with room, and hand their request on if theirs
  fills up while they wait.
- **Shows it**: Models › Sprachmodell lists the subscriptions when there are
  two or more: address, plan, "Schreibt jetzt" / "Übernimmt beim Limit" /
  "Limit bis 18:00". The warning only when all are at their limit ("Alle 2
  Claude-Abos haben ihr Limit erreicht …"). One subscription: the page is as
  before.
- **Order:** the default login first, always. No rule picks "the fuller
  one": the limit message is the only signal (`utilization` arrives only with
  a request).

## Tests (made-up data, no tokens)

- `crates/meeting-core/tests/cli_two_logins.rs`: `scripts/fake-llm-cli` as
  `claude`, a second config folder with its own mode file. The default login
  hits its limit, the same request is answered by the second; the next ones
  go straight to the second; the started-ahead process runs under it; both
  full → one non-held limit with the earlier reset, then nothing is started;
  "Try now" clears both; a waiting process whose login fills up hands over;
  a signed-out second login is skipped.
- `crates/sokki-engine/tests/cli_two_logins_fallback.rs`: the second folder
  found through a made-up T3 settings file (`SOKKI_T3_SETTINGS`; disabled
  and Codex instances ignored); `run_job` writes with the second login and
  raises nothing; once both are full, Gemma takes over and the host hears it
  once; `claude_accounts` reports address, plan, limit and who writes.
- `tests/claude-logins.spec.ts` (fake app): one login → page unchanged; two
  → the list; all full → the warning with "Jetzt versuchen".

Tests that use the fake CLI set `SOKKI_CLI_DIRS`, which also keeps this Mac's
T3 settings and `CLAUDE_CONFIG_DIR` out of them.

## Design options shown to Robin, and his pick

Shown on 11.12. as four boards (review page, since the canvas account was at
its limit): A a list under the model, one row per subscription with its
state (recommended); B one sentence "Schreibt mit …", details on click;
C the list with the order set by hand; D a segmented "Abo: Automatisch | …"
picker to pin one subscription.

Robin picked **A** on 11.12.2026 ("A passt"). Dropped:

- B hides when the full subscription is free again; that is the one thing a
  business user wants to know when a limit shows up.
- C and D add a setting nobody has asked for yet ("as few rules as
  possible"): Sokki already takes whichever login has room. Revisit if
  someone wants to save one subscription for other work.

The canvas board "Claude-Abos" on "Sokki heute" is photographed from
`tests/claude-logins.spec.ts`.

## Sources

- T3 Code (Beta).app, `Contents/Resources/app.asar`:
  `apps/server/dist/runtimeLayer-*.mjs` (`resolveClaudeHomePath`,
  `makeClaudeEnvironment`), `apps/server/dist/sdk-*.mjs` (`h5`, Keychain
  service name). Read 11 Dec 2026.
- Claude Code 2.1.336 on this Mac: `claude auth status --json`, `claude -p
  --output-format stream-json --verbose`.
- `docs/research/cli-subscription-limits-2026-12.md` (limit formats).
