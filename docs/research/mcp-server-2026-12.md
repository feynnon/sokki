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

**Not tested**: the Claude Desktop app and Cursor (neither is installed on the
build Mac). Their files are written as documented and each entry starts the
server.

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

## Not built

- Writing tools (tasks done, notes). Open until a real need shows up.
- Scopes per program (the 26 Nov idea: summaries only, plus transcripts, plus
  dictations). Connecting is the opt-in; a connected program reads what the
  `sokki` command reads.
- A remote server for ChatGPT or Claude on the web.
