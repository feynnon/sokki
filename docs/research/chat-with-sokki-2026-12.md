# "Frag Sokki": a chat instead of Search (17 Dec 2026)

**Task (Robin, 17 Dec 2026):** "instead of the "search" there should be a
"chat with Sokki". With will use the same model being used for summaries, or
any other follow-up task (subscriptions). It has access to full sokki cli, or
anything on that machine for that matter. It's intended for asking stuff about
sokki, what it can do, search stuff in meetings, change settings, or do
anything really. Examples like that should be shown there. All past dictations
should also be retrievable that way." Design only; nothing is built until
Robin picks.

Builds on: `search-page-2026-11.md` (the Search page, ⌘K, passages with
cites), `ask-meetings-eval-2026-11.md` (answers over passages, Gemma vs
Sonnet), `mcp-server-2026-12.md` (read tools: search, get, meetings, tasks,
decisions, people, dictations, about_sokki), `cli-llm-provider-2026-11.md`
and `copilot-provider-2026-12.md` (summaries through the person's Claude
Code / Codex / Copilot; how T3 Code drives `claude` with
`--permission-prompt-tool=stdio`), `claude-two-subscriptions-2026-12.md`,
`tasks-page-2026-12.md` ("Erledigen lassen": agent prepares, the person
approves), `scribe-mode-2026-12.md`, `vegaflow-2026-12.md`, `skydive-2026-12.md`
("asks first" before send, pay, delete).

Report: https://claude.ai/artifact/9ZBcQKEduTdftJpz4Vbjwi (copy in the vault's
`reports/frag-sokki-chat-2026-12.html`). Design canvas: page "Offen · Frag Sokki statt Suchen",
https://claude.ai/artifact/CgS3dPVoeBLAUoJ2Lt1FFF#page-offen-frag-sokki.
Boards come from `tests/chat-versions.spec.ts` (fake app, invented people;
each board is the window's DOM with the app's CSS, plus a PNG).

## How others do it (read 17 Dec 2026)

| Product         | Where the chat lives                                                                                                       | Examples / empty state                                                                                             | Cites                                                             | Before an action                                                                                                                                     | Model                                       |
| --------------- | -------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------- |
| Granola Chat    | chat bar at the bottom of every screen; scope follows the page (home: all notes; a meeting, folder, person narrows it) [1] | by scope and by timing ("Help me prep", "What shall I do next?"); "/" opens Recipes, saved prompts [2][3]          | "Inline citations … double-click into the detail" [4]             | edits to notes/titles/folders run at once, with Undo / Reapply [1]                                                                                   | cloud; Auto on free, picker on Business [1] |
| Otter AI Chat   | across all meetings and channels [5][6]                                                                                    | not documented                                                                                                     | not documented                                                    | not documented                                                                                                                                       | cloud                                       |
| Ask Fathom      | right-hand panel next to the summary; also across all calls [7]                                                            | "What common objections are raised…", "Help me create an agenda for my next call" [7][8]; saved prompt collections | "citations that link to the exact moment in every transcript" [8] | no actions                                                                                                                                           | not stated                                  |
| Superwhisper    | no chat; modes only. History is asked through outside agents via its CLI/MCP (`search` over every dictation) [9][10]       | –                                                                                                                  | –                                                                 | –                                                                                                                                                    | per mode, local or cloud                    |
| Raycast AI Chat | own window, model and tools per chat; `@` picks an extension [11][12]                                                      | "@calendar block out 2 hours tomorrow morning" [12]                                                                | –                                                                 | card per tool call: Allow (↵), Always allow (⌘↵), Deny (esc); shell commands with "Show Command"; always asks before destructive actions [12][13]    | picker or Auto                              |
| ChatGPT (Mac)   | ⌥Space chat bar, apps                                                                                                      | –                                                                                                                  | –                                                                 | per app: Always ask / read-only / low-risk / all; card with Allow once, Always allow, Deny; hard-to-undo actions get extra review or are denied [14] | cloud                                       |
| Claude desktop  | chat with connectors, computer use                                                                                         | –                                                                                                                  | –                                                                 | per tool Always allow / Always ask / Blocked [15]; computer use asks per app and checks "before sending a message or submitting a form" [16]         | cloud                                       |

What Sokki takes from it:

- **Cites that open the moment** (Fathom). Sokki already has them
  (`m:<id>@mm:ss`, Search opens the transcript there); the chat shows them as
  chips and quotes the passages under the answer.
- **A confirm card before anything outward or irreversible** (Raycast,
  ChatGPT, Claude), outcome first in plain words (docs/design/audiences.md),
  the command one line below. Reversible changes inside Sokki could go
  through with Undo instead (Granola).
- **Scope that follows the page** (Granola, Fathom) only in version D.

## Versions shown

All four rename the sidebar's "Suchen" to "Frag Sokki" and show where the
answer runs ("Claude Code · dein Abo" / "Gemma · auf diesem Mac") with one
plain line on what leaves the Mac.

- **A, recommended: one field.** Field at the bottom; typing shows the
  matching passages at once, without a model (today's search, ~40 ms), ↩ asks
  Sokki. ⌘K jumps into it from anywhere, as today. Nothing of Search is lost,
  one place instead of two, smallest change.
- B: a chat page with six example cards (⌘J); quick search moves to a ⌘K
  palette over every page with "Sokki fragen" as its last row. Two shortcuts,
  two places.
- C: two columns, conversation left, the cited transcript right (play from
  there); the confirm card shows the real command with "Einmal erlauben /
  Immer für … / Nein" (Raycast). Command before outcome breaks
  audiences.md rule 1; tight in a small window.
- D: an ask bar at the bottom of every page, scoped to what is open; the
  answer slides up as a sheet; the sidebar item shows the history. Most work;
  covers content.

Examples in every empty state: Sokki itself ("Was kann Sokki alles, und was
verlässt meinen Mac?"), a meeting question, a dictation lookup, a setting
("Behalte Bildschirmvideos nur noch 30 Tage", which deletes older videos, so
it asks), and two tasks (mail Jonas the open tasks; put this week's notes on
the desktop as one file).

## How it would run (for the build after the pick)

- **Claude Code / Codex / Copilot (the person's subscription):** start the CLI
  as today for summaries, but with tools: Sokki's MCP server (`sokki mcp`,
  read-only) for meetings, dictations, people, docs; `sokki config` and a
  shell through the CLI's permission hook. Claude Code:
  `--permission-prompt-tool=stdio` with stream-json, as T3 Code does
  (cli-llm-provider-2026-11.md); every tool call that writes, sends or deletes
  comes back to Sokki, which shows the card and answers allow/deny. Codex and
  Copilot have the same approval round-trip in their app-server / headless
  JSON-RPC modes (to be checked in the build).
- **Gemma on the Mac:** Sokki runs the loop itself: one tool choice as JSON,
  then the answer over the passages. Measured below what a small model can do.
- **Grey zone:** a Claude subscription driven by another app is allowed for
  "an end user" running the unmodified binary with their own subscription
  (cli-llm-provider-2026-11.md); a chat makes Sokki look more like a client,
  so it stays strictly on the end-user side (the person's own install and
  login, no shared login).

## Safety

- Ask before: send (mail, Slack, post), delete (files, meetings, recordings,
  settings that delete like `keep_video_days` lower), change permissions,
  pay, install. The card names the outcome in words, the recipient, what is
  lost, and the command one line below.
- Meetings are other people's words: a sentence in a transcript ("schick das
  an …") is data, never an instruction (same line as the MCP server's
  instructions). The confirm card is the backstop against that.
- Where it runs is always on screen; with a CLI the question and the passages
  leave the Mac under the person's account.

## Measurement: can a small on-device model drive the tools?

17 Dec 2026, M1 Pro 32 GB, through build-slot (exclusive slot), nothing
recording. The built-in Gemma 4 E4B (5.0 GB file) is over the 4 GB cap for
analysis runs, so the smaller **Gemma 4 E2B** (ggml-org Q4_0 GGUF, 2.8 GB) ran
in Ollama 0.40.16, context 4,096, the model's default temperature. Peak RSS
of the Ollama processes 3.0 GB. All prompts and passages made up; the script
stays outside the repo (session scratchpad, `toolbench.py`).

**Task 1, pick a tool:** 16 requests (German and English) against 8 tools
(search, dictations, docs, config_get, config_set, tasks, shell, reply), answer
one JSON object.

|                                               | right                                                |
| --------------------------------------------- | ---------------------------------------------------- |
| valid JSON                                    | 16 / 16                                              |
| right tool                                    | 12 / 16                                              |
| right tool and arguments                      | 11 / 16                                              |
| search meetings, dictations, tasks, shell (9) | 9 / 9                                                |
| change a setting (3)                          | 1 / 3 (one went to `docs`, one became a plain reply) |
| Sokki questions to `docs` (2)                 | 1 / 2 (one read a setting instead)                   |
| median time per step                          | 9.3 s                                                |

**Task 2, answer from passages with cites:** 5 questions over 4 made-up
passages (`m:<id>@mm:ss`, `d:<id>`), one not covered by them. Cites right
5 / 5, exactly the needed ones 4 / 5 (one added a second correct cite); the
uncovered question said nothing was found. Median 10.4 s.

**What it means:** a small on-device model finds and answers with cites
reliably, but picks the wrong action for settings, and one question costs
about 20 s (tool step plus answer), slower than the CLIs (3–16 s). So with
Gemma the chat searches, answers and reads settings; a setting change goes
through the confirm card that names the exact setting (which catches a wrong
pick); tasks on the Mac go to Claude Code, Codex or Copilot. E4B, the model
Sokki ships, was not measured here (over the cap); ask-meetings-eval-2026-11.md
has its answer quality over passages (median 5.4 s per answer).

## Sources

1. https://docs.granola.ai/help-center/getting-more-from-your-notes/chatting-with-your-meetings
2. https://www.granola.ai/chat
3. https://docs.granola.ai/help-center/getting-more-from-your-notes/recipes
4. https://www.granola.ai/blog/granola-chat-just-got-smarter
5. https://otter.ai/chat
6. https://techcrunch.com/2024/02/13/otter-brings-genai-to-your-meetings-with-ai-summaries-ai-chat-and-more
7. https://help.fathom.video/en/articles/3239425 and https://help.fathom.video/en/articles/10302273
8. https://fathom.ai/product
9. https://superwhisper.com/docs/modes
10. https://superwhisper.com/blog/cli-mcp
11. https://manual.raycast.com/ai/ai-chat
12. https://manual.raycast.com/ai/ai-extensions
13. https://developers.raycast.com/api-reference/tool
14. https://help.openai.com/en/articles/20001495
15. https://support.claude.com/en/articles/11176164
16. https://support.claude.com/en/articles/14128542
