# The person's own Claude Code or Codex as Sokki's language model

30 Nov 2026, on Robin's Mac (M1 Pro, 32 GB). Numbers only; every transcript used here is made up.

**Task (Robin, 30 Nov 2026):** "if these tools are already installed, we might just as well let an
opus model run the call summary and stuff, instead of the on device model … the whole 'data doesn't
leave your device' is no longer the case. But we could leave this decision to the user. Could also be
used for all the 'analytics' use-cases … similar to how t3code does things." Plus: how a person
learns the option exists, the opt-in, model and task choice, the failed or signed-out state.

## Short version

- **It works, headless, with everything but the model off.** Sokki starts `claude -p` or
  `codex exec` as a child process, the prompt on stdin, JSON back. No tools, no MCP, no hooks, no
  settings files, no saved session, an empty working folder, no window.
- **Faster and better than the on-device model on the made-up meetings.** Claude Opus 5.5 through
  Claude Code: median 16.0 s per summary (10.6–19.5 s) against 33.3 s for Gemma 4 E4B (27 Nov).
  Codex (its default model): 22.1 s. A blind judge found 100 % of Opus's 110 points fully supported,
  99 % of Codex's 105, 92 % of Gemma's 75.
- **Not for dictation cleanup.** A short dictation through the CLI takes 3.0–6.4 s (Haiku, Codex low
  effort); on the Mac it takes well under a second. Dictations stay on the Mac.
- **Terms:** Codex with a ChatGPT login in `codex exec` is documented and allowed. Claude Code on a
  Pro/Max login started by another app is a **grey zone**: Anthropic forbids apps to offer Claude
  login or route requests through subscriptions "on behalf of their users", but doesn't stop "an end
  user" from running "the unmodified Claude Code binary with their own Claude subscription". Sokki
  stays on the end-user side (below). Gemini CLI is out: its free Google login ended 18 Jun 2026.
- **Built:** provider kinds `claude_cli` and `codex_cli` next to `builtin`, `local` and the API-key
  providers; fallback to Gemma with a notice; a fake CLI for the tests. UI (Robin picked A and D):
  a group "Mit deinem Abo" in Models › Language model, and the CLI next to Gemma in setup.

## How T3 Code drives the CLIs

From the running processes on this Mac (`ps`, 30 Nov):

- **Claude:** `claude --output-format stream-json --verbose --input-format stream-json --model=… --permission-prompt-tool=stdio --allowedTools=… --settings {…}`,
  started through a small `/bin/sh` supervisor that kills the whole process group when T3 closes its
  pipe. One long-lived process per chat, messages in and out as JSON lines. T3's code also passes
  `--setting-sources ""` in some modes.
- **Codex:** `codex app-server` (JSON-RPC over stdio), one per session.

Sokki needs one answer per job, not a chat, so it uses the one-shot forms (`claude -p`,
`codex exec`) and borrows the process-group idea: each call runs in its own group, and a timeout
stops the group.

## Flags

Claude Code 2.1.332:

| Flag | Why |
|---|---|
| `-p --output-format json` | one result object: `result`, `structured_output`, `is_error`, `modelUsage` (the model that answered) |
| `--tools ""` | no built-in tools (no Bash, no file reads) |
| `--strict-mcp-config` | no MCP servers (none are passed) |
| `--setting-sources ""` | no user, project or local settings |
| `--settings {"disableAllHooks":true}` | no hooks, also the person's own |
| `--no-session-persistence` | nothing saved under `~/.claude/projects` (Claude Code otherwise keeps every session's text there for 30 days) |
| `--disable-slash-commands` | no skills |
| `--system-prompt …` | Sokki's prompt replaces Claude Code's; checked: no CLAUDE.md or memory reaches the model, ~1,000 prompt tokens of overhead |
| `--model opus` (or `sonnet`, `haiku`) | the alias follows Anthropic's newest model |
| `--json-schema …` | the summary's schema; the answer comes in `structured_output` |
| not `--bare` | `--bare` reads only `ANTHROPIC_API_KEY`, never the subscription login |

Codex 0.172.0:

| Flag | Why |
|---|---|
| `exec --json -` | events as JSON lines, prompt on stdin; the answer is the last `agent_message`, a failure `turn.failed` |
| `--ephemeral` | no session files |
| `--ignore-user-config --ignore-rules` | not the person's `config.toml` (their model, `xhigh` effort, MCP servers) |
| `--sandbox read-only --cd <empty folder> --skip-git-repo-check` | Codex can't turn its shell tool off; it gets an empty folder it can't write to |
| `-c approval_policy="never" -c web_search="disabled"` | never waits for an approval, no web |
| `--model …` | empty: Codex's built-in default |
| `--output-schema <file>` | the summary's schema |

OpenCode 2.4.1 (added 1 Dec 2026, provider id `opencode_cli`, no row in the settings window yet;
Robin asked for it for the context sentences of search by meaning, with Gemini):

| Flag or setting | Why |
|---|---|
| `run --format json` | events as JSON lines (`step_start`, `text`, `step_finish`, `error`); the answer is the `text` parts after the last `step_start` |
| `XDG_CONFIG_HOME=<scratch>/xdg` with Sokki's own `opencode/opencode.json` | the person's config (plugins, MCP servers, instructions, agents) is never read; sign-ins live in the data folder and stay the person's |
| `"permissions": [{"action":"*","resource":"*","effect":"deny"}]` | every tool denied ([permissions](https://opencode.ai/docs/permissions/): "configured `deny` rules always remain enforced") |
| agent `sokki` with `system` = Sokki's prompt, `--agent sokki` | "A non-empty value replaces the provider's base prompt" ([agents](https://opencode.ai/docs/agents/)); measured: 371 prompt tokens instead of ~20,000 with OpenCode's own agent |
| `--standalone` | a private server, not the person's background one, which runs with their config |
| `OPENCODE_DISABLE_PROJECT_CONFIG=1`, `OPENCODE_DISABLE_CLAUDE_CODE=1` | no `AGENTS.md`, `CLAUDE.md` or `.claude` skills ([instructions](https://opencode.ai/docs/instructions/)) |
| `--archived` | the run stays out of the person's session list |
| `--model provider/model` | empty: the `"model"` line of the person's own config |
| no schema option | the schema goes into the agent prompt in words; a fenced answer is unwrapped |

A missing sign-in shows as `{"type":"error","error":{"type":"provider.no-route","message":"Model
unavailable: …"}}` with exit code 0; Sokki reads it as a failure. `logged_in` answers "unknown"
for OpenCode (many providers, each signed in its own way). Cost: OpenCode bills the provider's API
(Google: pay per token), not a subscription.

Both: Sokki removes the `CLAUDECODE` / `CLAUDE_CODE_*` variables a Claude Code session sets (so a
Sokki started from a terminal inside Claude Code doesn't start a child session of it), and builds
`PATH` from the CLI's own folder first (Homebrew's `codex` is a Node script and needs the `node`
next to it). Temperature is never set (Sokki's rule; neither CLI offers it).

Never during recording: summaries and own-note additions run after the meeting; a title while a
meeting records runs the CLI under `taskpolicy -b` (macOS background band).

### Errors, seen and classified (`cli_llm::classify`)

| Case | Claude Code | Codex |
|---|---|---|
| Signed out | exit 1, `is_error: true`, `result: "Not logged in · Please run /login"`, in ~1 s | five reconnects with `401 Unauthorized: Missing bearer…`, then `turn.failed`, ~10 s |
| Unknown model | `[claude-code:unrecognized_model]` | `turn.failed: "The 'x' model is not supported when using Codex with a ChatGPT account."` |
| Usage limit | `rate_limit_event` with `status: rejected` and `resetsAt`, result "You've hit your session limit · resets 6pm (Europe/Berlin)" (since 2 Dec: `cli-subscription-limits-2026-12.md`) | `turn.failed`: "You’ve hit your usage limit. … try again at 3:05 PM." |
| No answer in time | Sokki stops the process group (tested with a fake that sleeps) | the same |

### Detection without the shell's PATH

A Mac app started from Finder has `PATH=/usr/bin:/bin:/usr/sbin:/sbin`. Sokki looks on its PATH and
then in `~/.local/bin` (Claude Code's installer), `~/.claude/local`, `/opt/homebrew/bin`,
`/usr/local/bin`, `~/.npm-global/bin`, `~/.bun/bin`, `~/.volta/bin`, mise and asdf shims,
`~/Library/pnpm`, `~/.cargo/bin` and every `~/.nvm/versions/node/*/bin`; then it asks the person's
login shell (`$SHELL -lic 'command -v claude'`, 5 s limit; 0.2 s here), which covers nvm, asdf and
any PATH set in a shell profile; last the CLI a desktop app ships: the Claude app keeps Claude Code
under `~/Library/Application Support/Claude/claude-code/<version>/` (newest version by number), the
ChatGPT app has `codex` in its bundle (`Contents/Resources/codex-cli/bin/codex`). Found paths are
remembered while they exist; the search runs once at startup in the background and logs what it
found. Checked with a Finder-like environment (`env -i PATH=/usr/bin:/bin`,
`crates/sokki-engine/examples/find_clis.rs`): both CLIs and their login state in 0.6 s. A path can
be set by hand (`meetings.cli_path`).

### Signed in? Without spending tokens

`claude auth status --json` (`loggedIn`, plan) and `codex login status` (exit code), ~0.5 s each.
Sokki asks before every job and in the settings status ("ready", "no_cli", "logged_out").

## Terms of use

Read 30 Nov 2026.

**Anthropic.**
- Claude Code's [Legal and compliance](https://code.claude.com/docs/en/legal-and-compliance):
  - "OAuth authentication is intended exclusively for purchasers of … subscription plans and is
    designed to support ordinary use of Claude Code and other native Anthropic applications."
  - "Developers building products or services that interact with Claude's capabilities, including
    those using the Agent SDK, should use API key authentication."
  - "Anthropic does not permit third-party developers to offer Claude.ai login into their own
    applications, or to route requests through Free, Pro, Max, or Ultra plan credentials on behalf
    of their users. Moreover, developers may not collect, store, or intermediate Claude.ai
    credentials or session tokens."
  - It doesn't prevent "an end user from signing in to the unmodified Claude Code binary with their
    own Claude subscription".
- [Consumer Terms](https://www.anthropic.com/legal/consumer-terms) bar access "through automated or
  non-human means, whether through a bot, script, or otherwise" except "where we otherwise
  explicitly permit it". The [Agent SDK overview](https://code.claude.com/docs/en/agent-sdk/overview)
  documents running the CLI as a subprocess. Usage limits "assume ordinary, individual usage".
- The [Usage Policy](https://www.anthropic.com/legal/aup) names "services that route requests
  through consumer subscriptions".

**OpenAI.**
- [Non-interactive mode](https://learn.chatgpt.com/docs/non-interactive-mode): "`codex exec` reuses
  saved CLI authentication by default"; API keys are "the right default for automation". The
  pricing page lists `codex exec` and "scriptable workflows" as a plan feature.
- The [Terms of Use](https://openai.com/policies/row-terms-of-use/) forbid sharing an account; no
  rule against a local app running the person's own Codex was found.

**Google.** [Gemini CLI](https://geminicli.com/docs/resources/quota-and-pricing/): "Unpaid tier and
Google One users: Gemini CLI was replaced by Antigravity CLI on June 18th, 2026." Not built.

**What Sokki does to stay on the end user's side:** the person installs and signs in to the vendor's
unmodified CLI through the vendor's own flow; Sokki has no login screen for it, never reads
`~/.claude` or `~/.codex/auth.json`, sends only that person's own meetings, one job at a time, and
only after the person turned it on. The setting is named for the CLI ("dein Claude-Abo über Claude
Code"), not as a Sokki feature. **Open:** whether Anthropic sees a background summary after every
meeting as "ordinary, individual usage". Before Sokki advertises this, ask Anthropic.

## Privacy: the honest wording

The transcript (text, never audio) goes to Anthropic or OpenAI under the person's own account, with
that account's settings:
- **Anthropic** ([data usage](https://code.claude.com/docs/en/data-usage)): Pro and Max chats,
  Claude Code included, are used for training when "Help improve Claude" is on, and kept 5 years;
  with it off, 30 days. Set at claude.ai › Settings › Privacy.
- **OpenAI** ([help](https://help.openai.com/en/articles/5722486-how-your-data-is-used-to-improve-model-performance)):
  Plus and Pro content may be used for training unless "Improve the model for everyone" is off; that
  setting covers Codex.

The words the designs use: „Transkripte gehen an Anthropic, unter deinem Claude-Konto. Ob Anthropic
sie behält oder damit trainiert, regelst du dort … Sokki liest deine Anmeldung nicht und schickt
nichts an Sokki. Aufnahmen bleiben auf diesem Mac, nur Text geht raus." Notes written this way end
with the cloud variant of the Sokki line (as with the API-key providers); a summary the fallback
wrote keeps the local line.

## Quality and speed

**Set:** `summary-citations-made-up` (4 meetings, German and English, 8–26 min, 110–211 lines;
sample `all4`, `docs/evals.md`). **Runs:** Sokki's summary code end to end
(`crates/sokki-engine/examples/summary_bench.rs` with `claude_cli` / `codex_cli`), 2 runs per
meeting and model, 3 at a time. Outputs: `$SOKKI_EVALS/runs/cli-llm/2026-11-30/`. All 24 calls
answered on the first try (no JSON retries).

| Seconds per summary | m1 | m2 | m3 | m4 | median |
|---|---|---|---|---|---|
| Claude Opus 5.5 (CLI) | 16.2 / 17.7 | 16.3 / 15.0 | 17.7 / 19.4 | 14.6 / 14.6 | 16.0 |
| Claude Sonnet 5.5 (CLI) | 16.2 / 12.5 | 17.6 / 18.0 | 19.5 / 17.3 | 10.6 / 11.1 | 16.7 |
| Codex default (CLI) | 21.8 / 22.4 | 25.3 / 26.0 | 24.1 / 20.8 | 21.3 / 20.1 | 22.1 |
| Gemma 4 E4B on the Mac (27 Nov, `summary-citations-2026-11.md`, cited prompt, cache warm) | | | | | 33.3 |

About 4 s of every CLI call is the CLI starting and signing in (a one-word answer takes 4.6 s
with Claude Code, 9.1 s with Codex).

**Reliability:** one blind judge (Claude Opus 5.5 through `claude -p`, no tools), per meeting all
points of three summaries shuffled together with the numbered transcript: run 2 of Opus and Codex
(30 Nov) and Gemma's run 2 with the cited prompt (27 Nov). Per point: supported yes / partly / no.

| Summary | points | yes | partly | no |
|---|---|---|---|---|
| Claude Opus 5.5 | 110 | 100 % | 0 % | 0 % |
| Codex default | 105 | 99 % | 1 % | 0 % |
| Gemma 4 E4B | 75 | 92 % | 5 % | 3 % |

The judge also named important outcomes no summary stated: 7 over the 4 meetings. **Limits:** the
judge is a Claude model judging a Claude model; made-up meetings are easier than real ones; Gemma's
summaries are from the 27 Nov prompt run, not re-run today. The CLIs write more points (27 per
meeting against 19).

**Dictation cleanup** (one German sentence with fillers, 3 runs each): Claude Haiku 5.9 / 4.2 /
3.0 s, Codex low effort 6.4 / 4.9 / 4.5 s. The on-device cleanup model costs 0.25 s plus about
32 ms per written token (`dictation-formatting-and-cleanup-2026-11.md`). Not offered for dictations.

## Built (30 Nov 2026)

- `meeting_core::cli_llm`: runs one request (flags above), classifies failures (`CliFailure`:
  missing, logged out, limit, timeout, failed), `logged_in`. `summary::Backend::Cli(kind)`; every
  call logs the CLI, the model that answered, the time and the prompt size.
- `sokki_engine::llm`: providers `claude_cli` and `codex_cli` (`CLI_PROVIDERS`), `find_cli`,
  `found_clis`, `default_cli_model` (Claude: `opus`; Codex: its own default), the status check, and
  `run_job`: a failed CLI job tells the host and the built-in model does the job instead.
- Uses it: summaries, titles, own-note additions, and every later job that goes through `run_job`
  ("ask" and analytics). Never: dictation cleanup (own provider list, latency), word learning (typed
  text stays on the Mac), `sokki ask` (documented as local).
- Mac app: settings `meetings.cli_model`, `meetings.cli_path`; notices `CliSignedOut`,
  `CliLimitReached`, `CliFailed` (warnings: the note came from Gemma); command `find_llm_clis`.
- Tests: `scripts/fake-llm-cli` answers like `claude` or `codex` (ok, logged out, limit, hang,
  garbage) without tokens; `crates/meeting-core/tests/cli_fake.rs` (flags, stdin only, each
  failure, timeout) and the `llm.rs` tests (status, events, background band).

## Designs (30 Nov)

Four versions on the canvas, each in four states (discover, consent, model and tasks, signed out):
A, a group "Mit deinem Abo" in Modelle › Sprachmodell with the consent under the row; B, a one-time
card on "Deine Daten", then a dialog with a four-line comparison; C, a line under every summary
("Von Gemma · 31 s", "Mit deinem Claude-Abo: etwa 16 s") and a per-task table; D, a choice in the
setup step "Notizen für deine Meetings", the failed state in the footer.

**Picked (Robin, 30 Nov):** "A, generell, zum managen. Und D, damit das beim onboarding schon
gewählt werden kann." Built: A's group, consent, model choice (Opus / Sonnet; Codex: its default)
and signed-out state with "Im Terminal anmelden" (opens Terminal with `claude auth login` or
`codex login`; the person signs in through the vendor's flow). D's setup card, offered only for a
signed-in CLI, Gemma stays preselected; picking the CLI skips the 5.1 GB download.

**Dropped, and why:**
- B (hint card + dialog): advertises another vendor on the start page and adds a dialog; A and D
  already reach people where they choose a model.
- C (offer under every summary, per-task table): the most control, but the page becomes a table;
  per-task choice has no consumer yet (ask and analytics aren't built), so one provider for all
  jobs stays. The task list shows as one line ("Schreibt Zusammenfassungen und Titel, später auch
  Antworten und Auswertungen. Diktate bleiben auf diesem Mac.").
- D's footer state: the footer is full; the notice and the row in Models carry the failure instead.
- A's dot on "Modelle" until the page was opened once: not built, D covers discovery for new users.

**Tested end to end** in Sokki Test (`LLM_PROVIDER=claude_cli scripts/test-meeting.sh`, a made-up
46-second call spoken by `say`): Claude Code (Opus) wrote the summary in 7.9 s, the meeting was
done 13.8 s after the stop. With the fake CLI signed out: the built-in model took over (15.4 s);
with the fake at its limit: the same, and the notice `CliLimitReached` was raised.

## Sources

- Runs and judge verdicts: `$SOKKI_EVALS/runs/cli-llm/2026-11-30/` (`*.txt` numbers, `judge/`).
- Terms: the pages linked above, read 30 Nov 2026.
- Code: `crates/meeting-core/src/cli_llm.rs`, `crates/sokki-engine/src/llm.rs` (`run_job`).
