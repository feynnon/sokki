# Where Sokki's MCP server reaches: Mac, phone, cloud (5 December 2026)

**Task** (Robin, 5 Dec 2026): "ich glaube den sokki MCP aktiviert man am
besten beim onboarding schon. also settings sind auch gut! und erklär mir noch
die UX: Man setzt das in Sokki, und wir können den MCP für Claude oder
whatever einfach einrichten? Oder geht das nur lokal? Was ist mit Claude code
cloud? Wie machen das die anderen Anbieter? Was sind unsere Optionen?"

Builds on [mcp-server-2026-12.md](mcp-server-2026-12.md) (the local server).

## Decided

Sokki offers the connection in setup, and in Settings (version A of the setup
screen). Not built yet.

## What reaches Sokki's local server

Documented behaviour, read 5 Dec 2026. "Tested" means tried for real with
made-up data.

| Where the person asks | Reaches Sokki | Condition | Source |
|---|---|---|---|
| Claude Code on the Mac | yes, tested | `sokki mcp connect` | – |
| Codex CLI on the Mac | yes, tested | same | – |
| ChatGPT app | yes: it starts the server and its Codex engine calls it (tested); Codex IDE extension by the docs (same file) | new sessions | [OpenAI](https://learn.chatgpt.com/docs/extend/mcp) |
| Claude app on the Mac | yes: starts the server and gets the tool list (tested) | restart the app | [MCP docs](https://modelcontextprotocol.io/docs/develop/connect-local-servers) |
| Cursor on the Mac | yes by the docs, not tried | restart | [docs](https://docs.grok.com/build/agents-window/mcp) |
| Phone or web → Claude Code on the Mac (Remote Control) | yes by the docs | Mac on, `claude` running; Pro and up; can be on for all sessions, or the desktop app lets the phone start sessions | [docs](https://code.claude.com/docs/en/remote-control) |
| Phone or web → Cowork through the Claude desktop app | unclear: Anthropic's pages disagree | Mac on, app open | [yes](https://support.claude.com/en/articles/15520349-use-claude-cowork-on-web-desktop-and-mobile) ("Local connectors and plugins that include local MCP servers work through the desktop app only"), [no](https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp) (local servers "aren't available in claude.ai or in Cowork sessions that run in the cloud") |
| Phone → Codex on the Mac (remote connections) | yes by the docs | Mac awake, app open, same account | [docs](https://learn.chatgpt.com/docs/remote-connections) |
| Claude Code on the web (cloud session) | no: it runs on Anthropic's machine; claude.ai connectors come along | a connected computer can run commands there (so `sokki search`, not MCP): two switches in the desktop app, Pro or Max; not tried, docs silent on MCP | [docs](https://code.claude.com/docs/en/claude-code-on-the-web) |
| claude.ai chat, Claude on the phone | no | only a custom connector: public HTTPS on port 443, reached from Anthropic's addresses; all plans, Free one connector | [help](https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp) |
| ChatGPT on the web | no | remote server or Secure MCP Tunnel (platform API key); custom MCP for Business, Enterprise, Edu, Pro read only; not on phones | [help](https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt), [tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels.md) |
| Cursor cloud agents | no: "Hosted Cloud Agents don't read ~/.cursor/mcp.json" | team or web-configured servers | [docs](https://docs.grok.com/build/agents-window/mcp) |
| Codex cloud | no: "Local MCP servers and transports may not be available in the cloud" | – | [docs](https://learn.chatgpt.com/docs/extend/mcp) |

Anthropic's MCP tunnels don't help: "not available as connectors in claude.ai"
([docs](https://platform.claude.com/docs/en/agents-and-tools/mcp-tunnels/overview)).
Claude Code can add a remote server to the claude.ai account from the terminal
(`claude mcp add --web NAME https://…`, Pro and up,
[docs](https://code.claude.com/docs/en/mcp)).

## How others set it up

| App | Server | What the person does | Data | Source |
|---|---|---|---|---|
| Granola | hosted | in Claude: connector directory, Connect, sign in | theirs | [docs](https://docs.granola.ai/help-center/sharing/integrations/mcp.md) |
| Fathom | hosted | same | theirs | [docs](https://developers.fathom.ai/mcp-docs) |
| Krisp | hosted | add in the client's connector settings, sign in | theirs | [page](https://krisp.ai/mcp/) |
| Aqua | hosted | in Aqua: Connections → MCP → pick the app, which opens its listing; sign in | theirs | [docs](https://aquavoice.com/docs/mcp) |
| Wispr Flow | hosted | in Wispr: Settings → MCP → "Add to Claude"; sign in | theirs; no dictations | [docs](https://docs.wisprflow.ai/articles/9551372685-connect-an-mcp-client-to-wispr-flow-remote-mcp-server) |
| Superwhisper | local plugin | Settings → Agent Plugins → Install per detected agent | the Mac | [docs](https://superwhisper.com/docs/get-started/coding-agents.md) |
| Yogurt | local | Settings → AI apps: switch on, copy the command into the assistant | the computer | [repo](https://github.com/FrigadeHQ/yogurt) |
| Anarlog | local, and hosted for Pro | local: edit the client's config; hosted: switch that "uploads a separate server-readable copy" | both | [local](https://docs.anarlog.so/agents/mcp), [cloud](https://docs.anarlog.so/reference/api-cloud.md) |

None of the pages read offers it during setup. Otter's help page answered 403
(see [competitors/otter.md](competitors/otter.md): hosted).

## Options for cloud and phone

| | What | Mac off? | Where meetings lie | Effort | Reaches |
|---|---|---|---|---|---|
| 1 | Local server, phone through the Mac (built) | no | the Mac | small: setup step and switch | Mac apps, Remote Control, Codex remote, probably Cowork |
| 2 | Sokki puts the notes into the person's private GitHub repository | yes | GitHub too | medium | cloud coding sessions, by reading files; no chat |
| 3 | A relay: sokki.org gives each Mac an address, TLS ends on the Mac, the Mac approves each sign-in | no | the Mac | large: a service to run, OAuth in the app, certificates | claude.ai chat and phone, cloud sessions as a connector, ChatGPT on plans that allow it |
| 4 | Sokki Cloud with a copy of the meetings | yes | Sokki's servers | largest: accounts, hosting, other people's words on our server | everything remote |

For 3, Tailscale Funnel is the precedent: the relay "cannot decrypt" and the
device ends TLS ([docs](https://tailscale.com/docs/features/tailscale-funnel)).
Sokki's phone link (iroh, `sokki-link`) can't be used by claude.ai, which
speaks HTTPS only.

Recommended: 1 now; 3 only once people ask for claude.ai chat or the phone
without their own Mac session; not 4.

## Not tried

A question typed into the Claude app or the ChatGPT app, and Cursor (not
installed). What was tried on the build Mac, and what a running session sees:
[mcp-server-2026-12.md](mcp-server-2026-12.md).
