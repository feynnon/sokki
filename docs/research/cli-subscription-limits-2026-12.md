# A full subscription behind the CLI provider (2 Dec 2026)

**Task (Robin, 2 Dec 2026):** "If we use the CLI of a subscription: If the
subscription is full, we need to register that, and be able to act on that."
When Sokki writes with the person's Claude Code (`claude_cli`) or Codex
(`codex_cli`) and the plan's 5-hour, weekly or usage limit is reached, Sokki
must notice it, remember it until the reset, and not run every job into it.

## What the CLIs print at a limit

Read from the CLIs' own code (Claude Code 2.1.332 bundle on this Mac;
`openai/codex` main at `ce1c27aa`, 2 Dec 2026) and bug reports. No real limit
was hit on this Mac; the first one will log "usage limit: resting until".

**Claude Code** (`claude -p`):

- Text: `` `You've hit your ${name}${" · resets " + time}` ``, name one of
  "5-hour limit" (shown as "session limit"), "weekly limit", "Opus limit",
  "Sonnet limit", "usage credit limit", "monthly spend limit". Seen:
  "You've hit your session limit · resets 2:40pm (Europe/Istanbul)"
  (#107440, 5 Nov 2026), "You've hit your weekly limit · resets 6pm
  (Europe/Paris)" (#113534, 2 Dec 2026), "… resets 12:30pm" without a zone
  (#101965). More than a day out: "resets Dec 3, 9am", plus ", 2027" for
  another year. Up to 2025: "Claude AI usage limit reached|<unix seconds>"
  (#1328, #11429), gone in 2.1.332.
- JSON: the result has `is_error: true` and `subtype: "success"`, often with
  `api_error_status: 429`. `--output-format stream-json` (needs `--verbose`)
  also sends `{"type":"rate_limit_event","rate_limit_info":{"status":
  "allowed|allowed_warning|rejected","resetsAt":<unix s>,"rateLimitType":
  "five_hour|seven_day|…"}}` before the result. Checked on this Mac with a
  real call (status `allowed`, `resetsAt` set, 2 Dec 2026). The schema answer
  (`structured_output`) is in the same result line.
- Exit code: 0 with the text on stdout (#79500), or 1 with nothing on stdout
  for a weekly limit (#103820, open). Neither is relied on.

**Codex** (`codex exec --json`), `codex-rs/protocol/src/error.rs`:

- "You’ve hit your usage limit. Upgrade to Pro (…), visit
  https://chatgpt.com/settings/usage to purchase more credits or try again
  at 3:05 PM." (typographic apostrophe). Enterprise and unknown plans: "Try
  again at Dec 3rd, 2026 9:00 AM." Free and Go, and promo texts: "… or try
  again later." Also "Quota exceeded. Check your plan and billing details."
  and "exceeded retry limit, last status: 429 Too Many Requests".
- Time: `%-I:%M %p` on the same local day, else `%b %-d<st|nd|rd|th>, %Y
  %-I:%M %p`; local time, no zone. No "in 2 hours" form on main.
- Events: `{"type":"turn.failed","error":{"message":…}}`; `error` events
  also carry retries ("Reconnecting... 1/5"), so `turn.failed` decides.

## What Sokki does (built 2 Dec 2026)

- `cli_llm::run` reads a limit from Claude's `rate_limit_event` first, then
  from the words (`classify`: "hit your … limit", "usage limit", "quota",
  "429" …), and the reset from the event or the text (`reset_from_text`).
  No reset named: 30 min (`LIMIT_WAIT`); a reset more than 8 days out isn't
  believed.
- It notes the limit per CLI binary (`note_limit`). Until the reset every
  call returns the limit at once, without starting the CLI (`held`). The
  first answer after the reset clears it. "Jetzt versuchen" in Modelle ›
  Sprachmodell clears it by hand (`retry_cli_now`).
- Summaries, titles and own-note additions (`llm::run_job`): the built-in
  Gemma does the job, as for a signed-out CLI. The host hears the limit once
  (`CliEvents::failed`, not for `held`): notice `CliLimitReached` with
  `resets_at`, "Das Limit deines Abos ist bis 18:00 aufgebraucht. Bis dahin
  nutzt Sokki das Modell auf dem Mac." The notice goes at the reset.
- Word judge (no Gemma fallback, `JUDGE_ON_DEVICE`): its words wait until
  the reset instead of 15 min. Coach: doesn't start while the limit holds;
  the meeting is read later. `sokki ask` is local only and unaffected.
- Status: `llm::check` gives `limited` with the reset (Unix seconds);
  Modelle › Sprachmodell shows "Claude Code hat sein Limit erreicht. Bis
  18:00 schreibt Gemma auf diesem Mac." with "Jetzt versuchen" (same warning
  box as "abgemeldet").

**Decided (Robin, 2 Dec 2026):** a full subscription falls back to Gemma,
not to the other signed-in CLI. Dropped: "the other subscription first,
then Gemma", because it sends the transcript to a second vendor the person
never picked for this.

**Not built, open:** a hook event for the limit; keeping the rest across restarts.

## Tests

- `crates/meeting-core/src/cli_llm.rs`: every text form above with a fixed
  clock (today, tomorrow, other day, next year, epoch, "in 2 hours 5
  minutes", none), the `rate_limit_event`, the register.
- `crates/meeting-core/tests/cli_fake.rs` with `scripts/fake-llm-cli`
  (modes `limit`, `limit_vague`): reset time from both CLIs, three jobs
  after a limit start no CLI, recovery after the reset.
- `crates/sokki-engine/tests/cli_limit_fallback.rs`: four jobs, one CLI
  start, one host event, Gemma takes every job.
- `tests/cli-llm.spec.ts` "limit reached": the row, the notice with the
  time, the button.

## Sources

- https://github.com/openai/codex/blob/ce1c27aa01f8806c45ccc0e573e991126e2cce63/codex-rs/protocol/src/error.rs
- https://github.com/openai/codex/blob/ce1c27aa01f8806c45ccc0e573e991126e2cce63/codex-rs/exec/src/event_processor_with_jsonl_output.rs
- https://github.com/openai/codex/issues/64590, https://github.com/openai/codex/issues/60993
- https://github.com/anthropics/claude-code/issues/ 79500, 103820, 113534, 107440, 101965, 20936, 1328, 11429
- https://code.claude.com/docs/en/errors.md
- Claude Code 2.1.332 binary on this Mac (strings), and one real
  `stream-json` call (2 Dec 2026).
