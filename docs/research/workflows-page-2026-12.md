# Workflows page: what Sokki sets off after a meeting (card `workflows-page`)

2 Dec 2026. **Task (Robin, 2 Dec 2026):** new users don't know that Sokki can
start anything after a meeting; it isn't on the website or in the app. Build a
"Workflows" page that explains it, with example workflows (the default: after
every meeting hand it to a Claude agent, scan for my tasks, work them off
until only a final approval is left), a chat to set up new ones, the hint that
any LLM with access to the Mac can set up automations, and that data can go to
the cloud or the team. Same examples on sokki.org/workflows.

## What exists today (meetings 90fe8fca)

| Piece | Where | Who sees it today |
|---|---|---|
| Hooks: own commands on `meeting.started/recorded/note_ready/speakers_named/deleted`, `dictation.started/done`, `own_notes.saved`, `schedule` (cron); JSON on stdin, `scope`, `match` | `HOOKS.md`, `crates/sokki-engine/src/hooks/`, `~/.config/sokki/hooks.toml` | people who read HOOKS.md; no UI ("Hooks list in Settings" is under "Later") |
| Example hooks: tasks → Reminders, weekly retro, notes → git | `examples/hooks/` | same |
| `sokki` CLI: `search/get/meetings/tasks/decisions/sql`, `note append`, `item add`, `ask` (local model), `hooks list/run/test/log` | `CLI.md` | developers, agents |
| `sokki` skill for agents | `docs/skills/sokki/SKILL.md` | agents it was installed for by hand |
| Notes to everyone by mail (Gmail / Apple Mail) | MEETINGS.md "Notes to everyone" | Settings › Meetings |
| Notes into the Slack huddle thread | MEETINGS.md, `crates/sokki-slack` | Settings › Meetings after "Connect Slack" |
| The person's Claude Code / Codex / OpenCode as language model (`claude_cli`, `codex_cli`, `opencode_cli`) | `docs/research/cli-llm-provider-2026-11.md` | Models › Language model |
| Tasks and decisions per meeting (`items`) | `crates/sokki-index` | note, Search |

Missing for a new user: one place that says all this, a default that works
with one switch, and a way to make a hook without writing TOML.

## How others present it (research, 2 Dec 2026)

- **Granola:** recipes are saved prompts run by hand (`/` menu: defaults, mine,
  workspace, Discover). Automatic only per folder (Slack posts every note filed
  in a folder); Zapier triggers "note added to folder" / "shared to Zapier";
  MCP for Claude/ChatGPT/Cursor. Nothing on by default.
  [recipes](https://docs.granola.ai/help-center/getting-more-from-your-notes/recipes),
  [integrations](https://docs.granola.ai/help-center/sharing/integrations/integrations-with-granola),
  [blog](https://www.granola.ai/blog/no-code-meeting-workflows-8000-apps)
- **Fathom:** "Automate what happens after every meeting" in three steps;
  connecting a CRM or Slack is the opt-in, then it runs on every call; Zapier
  "New AI Summary", webhooks, MCP.
  [workflow automation](https://www.fathom.ai/integrations-workflow-automation),
  [CRM](https://www.fathom.ai/integrations-crm)
- **Otter:** logo grid with category sidebar; integrations framed as named
  agents ("Otter Sales Agent"); Slack posts notes and DMs each action item to
  its owner. [integrations](https://otter.ai/integrations)
- **Fireflies:** ask AskFred something, click **Automate**, it becomes a saved
  "AI Skill"; apps gallery with Popular Skills and categories.
  [automate AskFred](https://guide.fireflies.ai/articles/9967473320-how-to-automate-askfred-apps),
  [apps](https://fireflies.ai/apps)
- **Zapier / n8n templates:** outcome-named titles plus an "Apps:" line
  (Zapier); n8n one page per template with "Use for free" and a setup list of
  4–6 logins, where people drop off.
  [Zapier](https://zapier.com/automations/executives/meeting-management/meeting-notes-distribution),
  [n8n](https://n8n.io/workflows/19780)
- **Raycast:** Automations = AI prompt on a schedule; three entries: Create
  Manually, **Create with AI** (drafts, user confirms), Browse Examples.
  [automations](https://manual.raycast.com/ai/automations)
- **Claude Code:** hooks in `settings.json` (event → matcher → command/http/
  prompt/agent); headless `claude -p` with `--permission-mode` and
  `--output-format json`; cloud "routines" triggered by schedule, API POST or
  GitHub. [hooks](https://code.claude.com/docs/en/hooks),
  [headless](https://code.claude.com/docs/en/headless),
  [routines](https://code.claude.com/docs/en/routines)
- **Chat builders:** Zapier Copilot drafts trigger + actions, then tests;
  n8n AI Workflow Builder chat panel, then asks to check logins; Make Maia
  draws the scenario but **can't switch it on**: the user runs it once and
  activates. [Zapier](https://help.zapier.com/hc/en-us/articles/44244146813453),
  [n8n](https://docs.n8n.io/advanced-ai/ai-workflow-builder/),
  [Make](https://help.make.com/introduction-to-maia-by-make)

**Patterns:** examples before an empty builder; the trigger is "meeting
ended", not an abstract picker; connecting is the opt-in, then it runs every
time; chat drafts → preview card → the person switches it on; turn something
done once into a rule.

## Design (four versions, canvas page "Offen", 2 Dec 2026)

All four share: sidebar entry "Workflows" under Coach; the default workflow
"Aufgaben abarbeiten lassen" (after `meeting.note_ready`, the person's own
tasks go to their CLI agent, which prepares but can't send; Sokki shows
"Wartet auf dich" and sends only on the person's click, which also answers the
prompt-injection risk in HOOKS.md "Safety"); a chat that writes the hook with
the person's CLI model and tries it on a made-up meeting; "Skill installieren"
for the person's own AI tool; data to team/cloud as an example.

- **A · one page** (Empfehlung): default card on top with switch and agent,
  "Wartet auf dich", example cards with one button each, chat field at the
  bottom. Closest to the patterns above (Raycast examples + create with AI,
  Fathom connect = on).
- **B · chat first:** the page is a conversation; result as a Wenn/Dann/Daten
  card with "Einschalten" (Make, Zapier Copilot).
- **C · list and detail** like Coach: one workflow as Wenn → Dann → Du gibst
  frei.
- **D · one flow** "Nach jedem Meeting" with a switch per step.
- **Website:** sokki.org/workflows draft with the same examples (English).

Screens: `tests/workflows-versions.spec.ts` (DESIGN=1, made-up data).

### Round 2 (Robin, 2 Dec 2026)

Robin: "D cool als Ansicht bestehender hooks & workflows. B rechts cool als
Ansicht um nen neuen hook / workflow zu erstellen." Dropped: A (one page with
example cards) and C (list and detail); round-1 boards left the canvas.

- **Overview (from D):** everything Sokki runs on its own, grouped by trigger
  (after every meeting as a flow, at a meeting's start, on a schedule); the
  person's own hooks from hooks.toml with an "eigener Hook" mark, last run and
  a switch; the default with its "waiting" count; "Du gibst frei" at the end.
- **Creating (from B's right side):** empty state with four suggestions and
  the own-AI-tool hint; after describing, a card Wenn / Dann / Steht in /
  Daten an with "Probe ansehen" and "Einschalten".
- Four ways to join them: **E2** chat as a panel beside the overview, the new
  workflow shown as a dashed draft in the flow (Empfehlung: you see where it
  lands while you talk); **E1** a page of its own with "‹ Workflows"; **E3**
  a sheet over the dimmed overview; **E4** the chat inline in the flow at the
  spot where the step will run.

### Pick (Robin, 2 Dec 2026)

**E2**: "Jupp E2 sieht ganz gut aus. Und gerne auch die default Sokki
workflows darin auch anzeigen, wie die Mails an alle … wenn man die darin
ein und ausschalten kann (wahrscheinlich auch in den settings, also beides,
just to be safe? Oder einfach nur in den workflows?)". Dropped: E1 (a page
of its own hides where the workflow lands), E3 (a sheet covers the flow
the person is adding to), E4 (inline chat makes the flow jump while the
agent works); round 1 A, B, C, D (see above).

Built-in steps in two places: the switch on the Workflows page and the one
in Settings › Meetings are the **same setting**, so they can't disagree.
Workflows is where people discover what runs; Settings keeps the switch
next to what it needs (Gmail, Slack sign-in, the objection list), where
people who look for it in settings find it. No second state, no sync.

## Built (2 Dec 2026)

- **Overview** as designed, with the built-in steps (notes by mail, Slack
  huddle when this build has Slack, the chat notice), the default and every
  hook in hooks.toml; switches write `enabled` into hooks.toml with
  `toml_edit` (comments and layout kept; a change that would break the file
  is refused).
- **"Aufgaben abarbeiten lassen"**: a hook Sokki writes (`sokki-tasks`,
  `"$SOKKI_BIN" workflow tasks --agent claude|codex`), so it shares the
  runner's queue, retries, log, the pause during meetings and running apart
  from Sokki's privacy grants. The agent runs in agent mode
  (`meeting_core::cli_llm::Agent`): Claude Code `--tools Read,Edit,Write,Bash
  --permission-mode dontAsk --allowedTools Read(//<dir>/**),Edit(//<dir>/**),Bash(sokki search:*),…`;
  Codex `--sandbox workspace-write --cd <dir>`; OpenCode refuses agent mode
  (its config only denies everything today). Checked by hand with Claude
  Code 2.1.332: a write inside the folder works, a write to `../` and an
  unlisted command are refused, nothing asked.
- **Neuer Workflow**: one stateless turn per message (the whole conversation
  goes along), HOOKS.md in the system prompt, the hook written switched
  off, tested with `sokki hooks test`, the card checked against hooks.toml.
- **Skill installieren**: `docs/skills/sokki/SKILL.md` into
  `~/.claude/skills/sokki/` and `~/.codex/skills/sokki/` where those folders exist.

## Measurements (2 Dec 2026, made-up meeting "Herbstaktion planen", two
tasks for "Ich": a quote request to a print shop, a budget table)

| Run | Agent | Time | Result |
|---|---|---|---|
| `sokki workflow tasks` | Claude Code (Opus 5.5) | 19 s | mail draft with the address from the note; table as a file; said what was missing (the colleague's address) |
| `sokki workflow tasks` | Codex (default model) | 26 s | mail draft; table as a file |
| `sokki hooks run sokki-tasks --note …` (runner → hook → agent) | Claude Code | 22 s | same, through the real hook runner |
| `sokki workflow new "… CSV …"` | Claude Code | 31 s | hook + Python script, switched off, tested, the real CSV untouched |
| `sokki workflow new "… customers outside beispiel.de …"` | Claude Code | 11 s | asked back: hooks get names, not mail addresses |

Not yet measured: a real meeting (needs Robin's real tasks; runs from the
first meeting after he switches it on), and sending an approved mail through
Gmail (the path is the notes mail's, `meeting/mail.rs::send_prepared`).

## Sidebar icons (Robin, 3 Dec 2026)

Robin didn't like lucide `Workflow` for Workflows or `Compass` for Coach.
Shown in the real sidebar (fake app, dark and light):

- **Workflows: `Zap`** (picked). Dropped: `Route` (a squiggle at 16 px),
  `WandSparkles` (says AI magic, many workflows are plain scripts),
  `Waypoints` (too close to the old icon).
- **Coach: `Lightbulb`** (picked from twelve). Dropped: `Speech` ("sehr
  vage bei ner App die diktieren und meetings macht"), `Target`,
  `TrendingUp`, `Sprout` (liked, but not picked), `Leaf`, `Flower2`,
  `TreeDeciduous`, `Clover`, `GraduationCap`, `Dumbbell`.

Also 3 Dec: the "New workflow" button moved into the title row in whole
pixels (size="sm" gave 11.25 px text at the 15 px root), and the heading
took `font-display` like Coach and Speakers.
