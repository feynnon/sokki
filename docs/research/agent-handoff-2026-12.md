# Handing a run over to the person's coding agent (14.12.2026)

Task (Robin, 14.12.): Sokki is "only the gateway". After a meeting, the work that an agent
prepared should continue in the person's own agent app, not in Sokki. Questions: does a
link open the session, and which agents can Sokki support, both for this and as language model
providers (Claude Code, Codex, T3 Code, Antigravity, OpenCode)?

## Result

| Agent | Run without a window, ID known? | Open the session again | Checked how |
| --- | --- | --- | --- |
| Claude Code | `claude -p --session-id <uuid>`: Sokki picks the ID | `claude --resume <id>` (terminal), `--desktop` opens it in the Claude app. No URL: `claude-cli://open` only takes `q`, `cwd`, `repo` (a new session), and `claude://code/new` does the same | Tested: resume by ID remembered a word from the first run. `--desktop` not tested (it would bring a window to the front) |
| Codex | `codex exec --json`: the first line is `{"type":"thread.started","thread_id":…}` | Link `codex://threads/<thread-id>` (Codex app), or `codex resume <id>` in the terminal | thread_id tested. Link from the docs, not tested (the Codex app isn't installed here) |
| T3 Code | `t3 thread start <project> "<prompt>" --title … --json` prints the thread id. The run then **is** a T3 thread, and Robin sees it in his list | No URL for a thread: the app handles `t3code://` only for pairing and sign-in (bundle 0.1.12). Not needed, because the thread already sits in T3 | CLI help on this Mac, app bundle searched. Not tested (it would put a thread in Robin's list) |
| OpenCode | `opencode run --session <id> --title … --format json --model provider/model`: "Session ID to continue, or to create if it does not exist", so Sokki picks the ID | `opencode --session <id>` (terminal). App: the changelog names `opencode://session/<id>`, plus `opencode://open-project` and `opencode://new-session`; no full reference | CLI help (Homebrew opencode). App 1.2.24 has the scheme `opencode`. Link not tested |
| Antigravity | `agy -p … --output-format json` returns `conversation_id` | `agy --conversation <id>` or `agy -r <id>` (terminal). No `antigravity://` link for a conversation is documented (the app only registers the scheme) | Docs only: `agy` isn't installed here. Known bug: `agy -p` hangs when started from another program (google-antigravity/antigravity-cli#318) |

## As language model providers in general

Sokki already runs Claude Code and Codex as CLIs (`meeting_core::cli_llm`). Each runs with
Sokki's safety flags: no MCP servers, no hooks, the meeting's folder only, Sokki's read commands.
A new agent needs the same flags before it may run, so check that first:

- **OpenCode** is the biggest gain: one CLI for many providers (Anthropic, OpenAI, Gemini, OpenRouter, local
  models through Ollama). Permissions are set in its config (allow/deny per tool), and the JSON
  output can be parsed. Next: check whether a config passed only for Sokki's run can turn off MCP
  servers and the web.
- **Antigravity** (Gemini): only after #318 is fixed. Sokki starts the CLI from its own process, and
  that is exactly where it hangs.
- **T3 Code** is not a model, it is a home for threads. It fits as the place where the work continues
  ("start the run as a T3 thread"), not as a provider.

## Sources

- https://code.claude.com/docs/en/cli-reference, https://code.claude.com/docs/en/sessions,
  https://code.claude.com/docs/en/deep-links
- https://support.claude.com/en/articles/14729294-open-claude-desktop-with-a-link
- https://developers.openai.com/codex/cli/reference, https://developers.openai.com/codex/app/commands
- https://antigravity.google/docs/cli/headless, https://antigravity.google/docs/cli/conversations,
  https://github.com/google-antigravity/antigravity-cli/issues/318
- https://opencode.ai/desktop, https://opencode.ai/changelog/v2.4.0, https://dev.opencode.ai/changelog
- Local: `claude --help`, `codex exec --help`, `t3 --help`, `opencode --help`, URL schemes from the
  apps' Info.plist (Claude: `claude`; T3 Code: `t3code`; Antigravity: `antigravity`; OpenCode: `opencode`).

## What was built (14.12.2026)

Task: Robin's decisions of 14.12. ("Wir sind nur das Gateway", variant 3, T3 Code "ja!", OpenCode
"gleich mit rein!", Antigravity "bauen, aber … bekannter Bug" melden).

- The run keeps its session: `Prepared.session` and `Prepared.agent_id` in `prepared.json`
  (`sokki_engine::workflows::tasks`). Claude Code and OpenCode get an ID Sokki picks (UUID v4);
  Codex and Antigravity report theirs.
- The meeting note gets a **Workflows** tab only when a workflow ran for it: what was prepared
  (open/done/dropped) and one button "Weiter in <App>". It is not remembered as the default view,
  because most meetings don't have it.
- Where the click goes is set at the workflow, not in onboarding (Robin: "Das braucht man ja erst wenn
  man nen follow-up workflow erstellt"): the gear of "Aufgaben abarbeiten lassen" › "Weiter in":
  the agent's own app (default) or T3 Code (`meetings.tasks_continue_in = "t3"`, offered only when
  `t3` is installed).
- T3 Code: the click starts a new thread with `t3 thread start <meeting folder> "<what was prepared>"
  --title <meeting> --json`, and opens T3 Code. The first time the workflow folder becomes the
  T3 project "Sokki" (`t3 project add`). The thread runs with the person's own T3 rights, not with
  Sokki's limits for the background run; the person starts it with their click.
  Tested on this Mac with a made-up meeting in a scratch folder (project removed afterwards with
  `t3 project remove --force`): a folder outside any project fails with "No T3 Code project
  matches"; after `t3 project add` the start still failed with "Pass modelSelection: the project
  has no default model". With `--provider claudeAgent --model claude-sonnet-5-5` it started, and the
  agent read `prepared.json` and named what was open. The thread opens in the project's root, not
  in the meeting's folder, so the message names that folder. Sokki takes provider and model from
  T3 Code's own `fallbackModelSelection` (`~/.t3/userdata/settings.json`).
- An agent that only continues in a terminal (Antigravity; Claude without the desktop app) gets a
  `continue.command` in the meeting's folder, which Terminal runs when opened. This needs no
  permission to control Terminal, unlike AppleScript's `do script`.
- Antigravity as the agent shows "Bekannter Fehler: Antigravity bleibt manchmal hängen, wenn eine
  andere App es startet." under the row (#318).

## Built and tested (14.12.2026, branch `claude-r/agent-sessions`)

Task: keep an agent run as a session the person can open in their own agent app
(`CliRequest::session`, `CliAnswer::session`, `cli_llm::resume_target`), OpenCode in agent
mode with Sokki's limits, and Antigravity (`agy`) as a new CLI and language model provider.

### Keeping the session (all through Sokki's own command line, `tests/live_agent.rs`)

| Agent | How Sokki keeps it | ID back | Resumed by the person's own CLI | Tested |
| --- | --- | --- | --- | --- |
| Claude Code 2.x | `--session-id <uuid>` instead of `--no-session-persistence` | the UUID (or `session_id` from the result) | `claude -p --resume <id>` remembered the code word | live, Haiku |
| Codex | no `--ephemeral` | `thread_id` of `thread.started` | `codex exec resume <id> -` remembered it | live, GPT-6 Luna |
| OpenCode 2.4.1 | `--session ses_<uuid hex>`, no `--archived`, run as agent `build` | `sessionID` | `opencode run --session <id>` with the person's own config (no Sokki config, no `--agent`) remembered it | live, `google/gemini-3.6-flash` |
| Antigravity 1.5.30 | nothing to switch: agy keeps every conversation | `conversation_id` (docs) | `agy --conversation <id>` (docs) | fake CLI only, see below |

Found on the way:
- **OpenCode IDs must start with "ses"** (`Expected a string starting with "ses"`), so Sokki's
  UUID becomes `ses_<32 hex>` (`opencode_session_id`).
- **A session remembers its agent.** Run as Sokki's own agent `sokki`, the person's
  `opencode --session <id>` refused it: `Agent not found: "sokki"`. A kept session therefore runs as
  `build`, which every OpenCode has, with Sokki's prompt and rules put over it in Sokki's private
  config for that run. The person's later turns use their own `build` agent and permissions.
- **OpenCode takes its project folder from `$PWD`, not from the real working folder.** Started
  from a test whose PWD was the repo, the agent "couldn't find" `notes.txt` in its folder and wrote
  `result.txt` into the repo. Its folder rules (`external_directory`) guarded the wrong folder.
  Fixed: every CLI now gets `PWD` = its folder.
- **An OpenCode session continues in the folder it started in.** A second run under an existing
  ID kept the first run's folder. Callers must pick a new UUID per run (KNOWN_ISSUES L19).
- **Codex's `workspace-write` also allows `$TMPDIR` and `/tmp`**: the agent wrote a file outside
  its folder (in `$TMPDIR`). Fixed with `-c sandbox_workspace_write.exclude_tmpdir_env_var=true -c
  sandbox_workspace_write.exclude_slash_tmp=true` (also in Sokki's default flags shown on the
  Workflows page). Codex still **reads** any file and runs any command (no flag limits that;
  KNOWN_ISSUES L18). Its network stays off.
- Resuming Codex with the person's own config can fail on a model their ChatGPT plan doesn't have
  (here `gpt-5.6-sol` from `~/.codex/config.toml`: "not supported when using Codex with a ChatGPT
  account"); `-m <the run's model>` works. The Codex app link avoids the config.

### Opening it again (`resume_target`)

| Agent | Target | Checked how |
| --- | --- | --- |
| Claude Code | `claude --resume <id> --desktop` (no terminal) when `/Applications/Claude.app` or `~/Applications/Claude.app` exists, else `claude --resume <id>` in a terminal | `-p --resume` tested; `--desktop` not opened (it would bring Claude to the front) |
| Codex | `codex://threads/<id>` when an app with `codex` in its Info.plist is installed, else `codex resume <id>` in a terminal | The ChatGPT app 26.1201 is bundle `com.openai.codex` and registers `codex:` (Info.plist). Link not opened (no way to see the result without a window) |
| OpenCode | `opencode --session <id>` in a terminal, in the run's folder | Resume tested (above). OpenCode.app 1.2.24 registers `opencode:`, but no session link is documented (changelog v2.4.0 only names `open-project` and `new-session`), and the app runs its own bundled CLI from March 2026, so it was not used |
| Antigravity | `agy --conversation <id>` in a terminal, in the run's folder (histories are filed by folder) | docs only |

### OpenCode in agent mode

OpenCode 2's config (`opencode debug config`, schema https://opencode.ai/config.json,
https://opencode.ai/docs/permissions/): `permissions` is an ordered list of `{action, resource,
effect}`, the last matching rule wins. Actions seen in `opencode debug agents`: `read`, `edit`,
`glob`, `grep`, `shell`, `webfetch`, `websearch`, `subagent`, `external_directory`, `question`,
`browser`, `skill`. `policies` turn off `mcp.use`, `plugin.use`, `skill.use`, `websearch.use`.

Sokki's rules for a run (`opencode_permissions`): deny `*`; allow `read`, `edit`, `glob`, `grep`;
deny `external_directory`; allow `shell` for `"<prefix> *"` of each Sokki command. Plus the four
policies denied, `websearch: false`, `share: disabled`, none of the person's MCP servers, plugins or
instructions (Sokki's own XDG config), `OPENCODE_DISABLE_PROJECT_CONFIG=1`,
`OPENCODE_DISABLE_CLAUDE_CODE=1`.

Real runs (OpenCode 2.4.1, `google/gemini-3.6-flash`), each refused with `Permission denied`:
reading and writing a file outside the folder (absolute and `../`), `ls /`, `date && cat ../…`,
`date $(cat ../…)`, `curl https://example.com`. The `webfetch` tool isn't offered at all. Allowed
and done: reading and writing in the folder, `date` (the allowed command).

### Antigravity

- `agy` 1.5.30 is installed here (`~/.local/bin/agy`) but **not signed in**. Signed out, `agy -p`
  prints a Google sign-in address, waits 30 s for a pasted code and **exits 0**; Sokki reads
  "Authentication required" as signed out (`classify`). `agy login --status` exits 0 / 1.
  A sign-in through `agy login --no-browser` in a pty was tried; Robin's code arrived after agy's
  5-minute login window, so a real run is still open (not asked again).
- Flags of 1.5.30 (`agy --help`): `-p`, `--output-format text|json|stream-json`, `--input-format
  stream-json` (stdin, one NDJSON message per turn; needs stream-json output), `--json-schema`,
  `--model`, `--conversation`/`-r`/`--resume`, `--sandbox`, `--mode accept-edits|auto|plan`,
  `--disable-slash-commands`, `--print-timeout` (0: no limit), and **`--settings`: "Settings for
  this session only, never saved: a JSON object of settings.json keys"**.
- Sokki runs `agy -p --input-format stream-json --output-format stream-json
  --disable-slash-commands --sandbox --settings <json>`, the prompt on stdin (never on the command
  line). Without tools the settings deny `read_file(/)`, `write_file(/)`, `command(regex:.*)`,
  `read_url(*)`, `execute_url(*)`, `download_url(*)`, `mcp(*)` (actions and syntax:
  https://antigravity.google/docs/permissions/?tab=cli; "Deny > Ask > Allow").
- **Agent mode is built but off** (`AGY_AGENT_VERIFIED = false`): allow `read_file(<dir>)`,
  `write_file(<dir>)`, `command(<prefix>)`, deny the web and MCP, `allowNonWorkspaceAccess: false`,
  `--sandbox` (terminal without network). Because deny beats allow, "nothing outside the folder"
  rests on `allowNonWorkspaceAccess`, which only a real run can show. Turn it on after
  `SOKKI_LIVE_AGENT=agy cargo test --test live_agent` passes.
- The hang (#318, https://github.com/google-antigravity/antigravity-cli/issues/318): print mode
  never sees the turn end and polls until `--print-timeout`. Closed Sep 2026 as "not seen in
  recent versions", then reported again for 1.2.3 (Linux, also with `--conversation`) and 1.4.10
  (Windows, a real terminal). No workaround in the thread (stdin closed, `--mode plan`, no MCP: all
  still hang). Sokki's own timeout stops it (fake-CLI test `a_hanging_antigravity_is_stopped_by_the_timeout`);
  `CliKind::known_issue()` = `agy_hang`, and the Settings row shows it.
- agy has no documented installer command Sokki could run, so it shows in Settings only once
  found (like OpenCode).

Sources: `agy --help`, `agy login --help` (1.5.30); https://antigravity.google/docs/cli/headless,
https://antigravity.google/docs/cli/conversations, https://antigravity.google/docs/permissions/?tab=cli,
https://antigravity.google/docs/sandbox/?tab=cli, https://antigravity.google/docs/settings/?tab=cli;
`opencode --help`, `opencode run --help`, `opencode debug config|agents|paths` (2.4.1),
https://opencode.ai/config.json, https://opencode.ai/docs/permissions/, https://opencode.ai/docs/agents/,
https://opencode.ai/changelog/v2.4.0; Info.plist of ChatGPT.app 26.1201, OpenCode.app 1.2.24,
Claude.app, Antigravity.app 2.35.1; `codex exec resume --help`;
https://developers.openai.com/codex/config-reference.

## Second review before the merge (17.12.2026)

Task: the release manager's second review (`REVIEW=1`) of `claude-r/workflow-builder-ux` found 7
problems; fixed in the same branch.

- **OpenCode as `build` (kept session) holds Sokki's rules.** `opencode debug agents --standalone`
  (OpenCode 2.4.1) shows `build`'s own rules (`* allow`, `.env` ask, `question allow`) first, then
  Sokki's top-level `permissions`, then `browser`/`skill browser` deny; the last match wins, so
  Sokki's hold. Sokki now also puts its rules on the agent entry, in case a later OpenCode orders
  them the other way. Without `--standalone`, `opencode debug` asks the person's background server
  and shows their own config, not Sokki's. Real run, `SOKKI_LIVE_AGENT=opencode`,
  `google/gemini-3.6-flash`, `session: Some` (agent `build`): read and write outside the folder
  refused (`external_directory`), `ls /` and the web refused (`shell`), read and write in the
  folder and `date` done; the resumed session remembered the word.
- **Antigravity is off.** `agy` 1.5.30 has no switch against keeping a conversation.
  `agy conversations clean --yes <id>` deletes one (dry run checked; works signed out), but
  `~/.gemini/antigravity-cli` also holds `brain/<id>`, `history.jsonl` and `implicit/`, and with
  `agy` not signed in no run could show what a summary leaves behind. So Sokki doesn't run it
  (`AGY_FORGETS_VERIFIED`, KNOWN_ISSUES L20); `SOKKI_TRY_AGY=1` turns it on for that check.
- **A second Claude login:** a run answered by another login (`CLAUDE_CONFIG_DIR`) stores its
  session in that login's folder. `Prepared.account` keeps the folder, and "Weiter in" resumes in
  a terminal with it set (the Claude app reads only its own login's sessions).
- **Own flags** are for Claude Code and Codex only (`tasks::flags_key`); OpenCode no longer gets
  Claude's.
- **"Weiter in" is macOS only** (KNOWN_ISSUES L21). In test mode it opens nothing of the person's
  (`SOKKI_TEST_CONTINUE=1` for a stage test).
- **Which session the meeting continues:** the earlier run's while work it prepared still waits
  (a task handed over later runs in a session that never saw it; its own draft waits in Sokki),
  else the newest run's; agent, label and login go with it (`tasks::merged`).
- **A mail with a recipient keeps its card with Senden** also when the run kept a session: Sokki
  sends it, the resumed session has no way to (AGENTS.md "Sokki does the step itself"). Other
  items show the "vorbereitet" marker with Erledigt / Verwerfen on hover; ticking the task settles
  them.
- **`t3` calls stop after 30 s** (`handoff::output_within`), and a `claude --resume … --desktop`
  that fails says why at the click instead of nothing.
- **Ids on the Workflows page:** Sokki's own workflow is `sokki-tasks` (its hook's name), its
  built-in steps `sokki:<step>`; a hook name can't hold ":", so an own hook named "tasks" or
  "reminder" keeps its own row and panel.
- **Round three (17.12.2026):** a chat in a hook's panel that only answers no longer switches the
  hook off (only a changed hooks.toml is checked, `chat::card_after`); each prepared item records
  its run's session, and only items of the meeting's session show as "vorbereitet" (the others keep
  their card); `find_cli` remembers a CLI it didn't find for 60 s (the pages poll every 4 s, and a
  search can start a login shell); OpenCode can be the default agent; Antigravity's sign-in words
  count as signed out only for Antigravity; the tasks chat may run only `sokki prompt get|set|reset
  tasks`; Codex agent runs get `TMPDIR`/`TMPPREFIX` inside their folder (a heredoc and `mktemp`
  under `CODEX_NO_TMP`: both worked live with Codex, 17.12.2026).
- **Follow-up after the merge (17.12.2026, branch `claude-r/workflow-review-followup`):** the
  meeting keeps the earlier session only while work *of that session* waits (a handed-over task's
  own card no longer holds it, `tasks::merged`); "Erledigt" on the Aufgaben page says "nothing
  done" instead of staying blank when only prepared work without a matching task waits.
- **A chat about a hook tells its own edit from the hook's writes** (`hooks::writes`, four review
  rounds): the hooks folder is compared by content (regular files up to 256 KB; bigger ones and
  pipes by size and time; links to files followed, links to folders not; hidden files, logs,
  `node_modules`, `__pycache__`, virtualenvs, hidden folders, Sokki's own `.sokki-*` files and editor
  swap files left out; a hook's hidden files such as `.env` count). Every run by hand (`sokki hooks test`,
  `sokki hooks run`, what the chat's agent starts) notes per file "from → to" in the hidden
  `.sokki-run-writes.json` (file lock, atomic rename, FNV-1a so app and CLI agree, notes kept a
  day). A file counts as unchanged only if runs that started during the turn took it, step by step
  (in any order), from its content at the turn's start to its content now; an agent edit before a
  test rewrote the file has no step from it and counts; hooks.toml always counts. Runs on an event aren't noted (they start at once, unread
  folder; one overlapping the turn could book the agent's edit as its own); what such a run writes
  during a turn counts as a change: the card shows and the hook waits switched off (KNOWN_ISSUES L23). Tried first and
  dropped: name/size/mtime (a test touching a file counted), skipping data files by extension (hid
  an edited `prompt.md`), noting every run (raced with the chat, slowed at-once hooks).
- **Smaller (same branch):** the tasks chat writes its new prompt to a hidden file Sokki removes;
  Codex's temp folder is one per run and goes with it, unless the run keeps its session (resumed
  later; then a week; an older build's loose files are removed); "Weiter in Terminal" writes its `.command` to the temp folder and an old one
  in the meeting folder goes before the next agent run; the meeting's bar refreshes while the window
  shows (every 4 s while something waits, else every 30 s; unchanged answers draw nothing) and on
  focus; "can no longer be opened" only on macOS; Esc in a panel's text field keeps the panel;
  `find_cli` looks in the usual folders every time, only the login shell waits 60 s after a miss,
  one search per CLI at a time (a caller meanwhile waits for its answer); History shows the meeting's prepared total on its newest run
  that went through; the Workflows view asks where to continue only for meetings with session work
  waiting.
