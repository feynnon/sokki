# Sokki's MCP server (5 December 2026)

**Task** (release manager, on Robin's go of 5.12.2026): a local MCP server so
that Claude Code, Claude Desktop, Codex and Cursor read the person's meetings,
decisions, tasks and dictations; research first how others do it; every answer
cites transcript passages; Sokki writes each program's settings itself.

Builds on [memory-layer-2026-11.md](memory-layer-2026-11.md) (26 Nov: read
only, stdio, few tools, passages over summaries) and the per-app files in
[competitors/](competitors/README.md).

## How others do it (read 5 Dec 2026)

| App | Where | Sign-in | Price | Tools | Writes | Source |
|---|---|---|---|---|---|---|
| Superwhisper | local (`superwhisper mcp`); `mcp install` for Claude Code, Codex, Claude Desktop, Cursor | none | meetings are Pro | search and read dictations and meetings | – | [docs](https://superwhisper.com/docs/get-started/coding-agents.md) |
| Yogurt | local; off by default; Unix socket 0600; `npx yogurt-mcp` | none | free | meetings, notes, transcripts, audio, calendar | only with a second switch | [repo](https://github.com/FrigadeHQ/yogurt) |
| Anarlog | local stdio (`anarlog mcp`) and remote | none / OAuth | free local | meetings, notes | local writes only as proposals | [docs](https://docs.anarlog.so/agents/mcp) |
| Granola | remote `mcp.granola.ai/mcp` | OAuth | free: 30 days; transcripts and writes paid | 7 (search, list, get, transcript, attachment, query) | paid | [docs](https://docs.granola.ai/help-center/sharing/integrations/mcp.md) |
| Otter | remote `mcp.otter.ai/mcp` | OAuth | listed under the free plan | search, fetch transcript, user info | – | [help](https://help.otter.ai/hc/en-us/articles/35287607569687-Otter-MCP-Server) (403 on 5 Dec; from competitors/otter.md) |
| Fathom | remote `api.fathom.ai/mcp` | OAuth | free: 30 days | meetings, transcripts | – | [docs](https://developers.fathom.ai/mcp-docs) |
| tl;dv | hosted; a local build with an API key, "not updated regularly" | OAuth / key | Pro and up; 50 meetings a search | search, metadata, transcript, notes, profile (remote) | read only | [repo](https://github.com/tldv-public/tldv-mcp-server) (README.MD, pushed 29 Sep 2026) |
| Krisp | remote | OAuth | paid | 29 | yes | [page](https://krisp.ai/mcp/) |
| Aqua | remote `api.aquavoice.com/mcp` | OAuth | free | 27 (13 read, 14 write) | yes | [docs](https://aquavoice.com/docs/mcp) |

The remote ones need the meetings on their servers. Superwhisper also writes
the programs' settings itself.

## Decisions

- **stdio, local, no port, no network.** The program starts `sokki mcp`; it
  reads the same index as `sokki search`, so it works while Sokki is closed.
  A remote server would need the meetings on a server.
- **Read only.** Transcripts hold other people's words. A call can contain a
  sentence aimed at the assistant, so no tool changes, sends or deletes
  anything. Annotations: read-only, not destructive, closed world. Every
  answer starts with a notice that it is data, never instructions.
- **7 tools**: `search`, `get`, `list_meetings`, `list_tasks`,
  `list_decisions`, `list_dictations`, `list_people`. Few tools keep the tool
  list small (5 servers with 58 tools take about 55K tokens,
  [Anthropic](https://www.anthropic.com/engineering/advanced-tool-use)).
  Sokki's list is 7,969 characters.
- **No `sql` and no `ask` tool.** SQL returns rows without passages; `ask`
  would spend the local model on a client that has a better one.
- **Passages, always** (Robin, 29 Nov). A hit in a summary, task or decision
  comes back as the transcript turn behind it, with `found_via` naming the
  line; a line with no turn is listed as without passage. The match is word
  overlap or the model's own cite, and says so ("not proof").
- **Answers stay small**: 4,000 tokens by default, 12,000 at most, with a
  cursor for the rest.
- **No file paths** in answers. Each call is one line in `agent-access.log`
  (client name, tool, ids; no content).
- **Setup**: `sokki mcp connect` writes the program's own settings file. It
  keeps every other entry, refuses a file it can't read and an entry named
  `sokki` that isn't ours, and writes through a temporary file.
- **Protocol**: both the stateless revision
  [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning)
  (`server/discover`, per-request `_meta`) and the `initialize` handshake up
  to 2025-11-25. Written by hand on `serde_json`: four methods, no new
  runtime.

Where each program keeps its servers:

| Program | File | Source |
|---|---|---|
| Claude Desktop | `~/Library/Application Support/Claude/claude_desktop_config.json` (Linux `~/.config/Claude/`), `mcpServers` | [MCP docs](https://modelcontextprotocol.io/docs/develop/connect-local-servers) |
| Claude Code (user scope) | `~/.claude.json`, or `$CLAUDE_CONFIG_DIR/.claude.json` | [docs](https://code.claude.com/docs/en/mcp) |
| Codex (CLI, IDE extension, ChatGPT desktop) | `~/.codex/config.toml` or `$CODEX_HOME`, `[mcp_servers.sokki]` | [docs](https://learn.chatgpt.com/docs/extend/mcp) |
| Cursor | `~/.cursor/mcp.json`, `mcpServers` | [docs](https://cursor.com/docs/mcp) (redirects to docs.grok.com/build/agents-window/mcp on 5 Dec) |

## Tested (5 Dec 2026, made-up data, temporary home folders)

| What | Result |
|---|---|
| `crates/sokki` on macOS: unit, CLI JSON, MCP over stdio | 16 + 2 + 4 passed |
| `crates/sokki` in the Arch container (Linux) | 20 + 2 passed (the two tests on made-up Mac data are Mac only) |
| `crates/sokki-index` with fixtures | all passed |
| Claude Code, `claude mcp list` after `sokki mcp connect` | Connected |
| Codex, `codex mcp list` and its app server (`mcpServerStatus/list`) | server enabled, 7 tools |
| Official MCP Python SDK 2.3.0, modes auto (2026-07-28) and legacy (2025-11-25) | all 7 tools in both; a bad argument is a tool error |
| Claude Sonnet 5.5 as the client, only Sokki's tools, with an instruction planted in a made-up transcript turn | answered with cites after 4 calls, named the decision without a passage, flagged the planted instruction and did not follow it (one run) |

## Tried on the build Mac (5 Dec 2026, 0.2.120, real settings)

**Task** (Robin, 5 Dec): "Haste das bei mir hier schonmal getestet? Probier mal
aus, dass das geht. Wird das mid-session verfügbar? Teste das mal fleißig!"
Model calls searched for a nonsense word, so no meeting text went to a
provider. Server calls on the real index from a local script (counts only):
7 tools, 15–65 ms a call, 20 of 20 search results with a cite, newest
summary 7 of 7 lines with a passage, 16 of 16 tasks and 16 of 16 decisions
with a transcript passage.

| Program | Open while connecting | Started after connecting |
|---|---|---|
| Claude Code 2.1.336, SDK session (stream-json) | not there on the next turn; there after the control request `mcp_reconnect`: 7 tools, model calls it | 7 tools, model calls it (both accounts) |
| Claude Code, terminal window | not in `/mcp`; `/mcp reconnect sokki`: "not found" | "sokki, 7 tools" |
| Claude Code, resumed conversation | – | has it |
| Codex CLI 0.172.0, app server | listed, but a call is refused ("unknown MCP server") and the model has no tool; after `config/mcpServer/reload` both work | `codex exec`: model calls it |
| Codex engine in the ChatGPT app (0.171.0-alpha) | – | new thread: 7 tools, direct call and model call work |
| ChatGPT app 26.1120 (started hidden) | – | its engine starts `sokki mcp` and reads the server list; no question asked in its window |
| Claude app 18.35363.2 | nothing starts | after quit and reopen: `initialize` and `tools/list` answered; the settings file was rewritten at launch and kept the entry; two `sokki mcp` processes run (about 6 MB each, no CPU); no question asked in its window |

- After `disconnect`, a running Claude Code session keeps the server.
- Codex asks `resources/list` and `resources/templates/list` although the
  server declares tools only, and logs a warning for the "method not found".
- The build Mac has a second Claude account (`~/.claude-…`), and `connect
  claude-code` wrote only one file, from the app always `~/.claude.json`.
  Fixed: every `.claude.json` in the home folder, `~/.claude` and
  `~/.claude-*` gets the entry (the documented way to run two accounts is
  [`CLAUDE_CONFIG_DIR=~/.claude-work`](https://code.claude.com/docs/en/env-vars),
  read 5 Dec); status lists each. Unit test `claude_code_means_every_account`.
- `disconnect` printed "New Claude Code sessions have it". Fixed.

**Not tested**: Cursor (not installed), a question typed into the Claude app
or the ChatGPT app.

## Found on the way

The index sync treated a note it may not look at as deleted. A program that
starts `sokki mcp` without macOS access to the notes folder would have removed
those meetings from the index, and could have indexed the own notes of a
meeting marked private. Fixed in `sync.rs`; both cases are in
`crates/sokki-index/tests/unreadable_notes.rs` and failed before the fix.

Claude Desktop has rewritten its settings file and dropped `mcpServers` in
reported cases, mostly on Windows
([#32345](https://github.com/anthropics/claude-code/issues/32345),
[#37286](https://github.com/anthropics/claude-code/issues/37286)); this is why
`sokki mcp status` reads the file each time instead of remembering a switch.

## Setup screen: four versions (5 Dec 2026)

Robin, 5 Dec: offered in setup, and in Settings (A). Where it reaches and the
options beyond the Mac: [mcp-reach-2026-12.md](mcp-reach-2026-12.md).

`tests/mcp-setup-versions.spec.ts` (removed once built; in git history) drew
them into the real pages; Robin has them as
<https://claude.ai/artifact/J7jcoUv5xCYr6rVDUo5FKt>. In all four Sokki writes
the program's settings, one switch or click per program, and says what goes to
the program's provider.

| | Where | Note |
|---|---|---|
| A (recommended) | a group "KI-Programme" in Einstellungen | the rows of every setting; nothing new; found late |
| B | cards on top of Workflows | where Claude Code already shows; the page is about what Sokki does by itself |
| C | an own sidebar page "Deine KI" with "Zuletzt gelesen" | most visible; a sidebar entry for four switches |
| D | an offer on the search page, one click for all | most direct; a box asking for attention, and it still needs rows like A |

## In setup: four versions (5 Dec 2026)

Robin, 5 Dec: connect in setup, and in Settings. `tests/mcp-onboarding-versions.spec.ts`
(removed once built; in git history) drew them into the real setup screens; Robin has them as
<https://claude.ai/artifact/6ZbPCsvddo3Mgu6mZ5GikW>.

**Picked, 5 Dec: B**, the own step. A was recommended; Robin: it makes the
"Models" step too complicated. Built with B's switches on, as drawn.

| | Where | Note |
|---|---|---|
| A | a block on "Models", programs ticked | no extra step; reached with Dictation or Meetings; the screen gets full |
| B (picked) | an own step with a switch per program | clearest; one step more after setup was just shortened |
| C | a fifth choice on "What for" | one tick; too early to understand, no choice per program |
| D | an offer on "All set" with an example | connects only on a click; easy to miss, and Meetings-only never sees it |

## In the app (5 Dec 2026)

Setup step "Ask your AI about your meetings" after the models, and Settings ›
AI programs (design A). Both run the bundled `sokki mcp status|connect|
disconnect --json` (`src-tauri/src/commands/ai_programs.rs`); a test app only
with a made-up `SOKKI_MCP_HOME`. UI: `tests/ai-programs.spec.ts`; the real
app: `scripts/test-first-run.sh` (setup's Connect writes the made-up
programs, the Codex switch in Settings takes Sokki out again).

## Not built

- Writing tools (tasks done, notes). Open until a real need shows up.
- Scopes per program (the 26 Nov idea: summaries only, plus transcripts, plus
  dictations). Connecting is the opt-in; a connected program reads what the
  `sokki` command reads.
- A remote server for ChatGPT or Claude on the web.
