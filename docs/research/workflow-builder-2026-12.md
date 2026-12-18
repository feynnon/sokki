# Workflow builder people understand (card `workflow-builder-ux`)

10 Dec 2026. **Task:** user feedback to Robin (10 Dec): "Workflows aus
Meetings" is a strong idea, but the builder isn't intuitive, even after
0.2.140 ("Workflows vor dem Meeting"). Wish: a sequence builder with drag
and drop, as in marketing funnels and automation tools (Zapier, Make, n8n,
HubSpot sequences). Understand today's builder, research how good builders
do it, design four versions, build the one Robin picks.

## Today's builder, walked through as a new user (fake app, meetings 9b05757b)

Screens: `tests/workflows.spec.ts` (overview, new, draft, gear).

1. **No workflow object.** The page is one global timeline of single
   steps (before, at the start, after, on a schedule). "Neuer Workflow"
   makes one hook that lands somewhere in that timeline. Nothing on screen
   is "a workflow" with a trigger and several steps, which is what the word
   and every automation tool promise.
2. **The only way to build is chatting with Claude Code or Codex.** Without
   one of them installed the panel says so and ends there. There are no
   building blocks to pick, so a person who doesn't know what to type has
   nothing to start from beyond four suggestions.
3. **Developer words first.** The first box is "Alle Workflows sind frei
   anpassbar / Prompt kopieren / Mehr zur Sokki CLI"; own steps show as
   `crm-notiz`, `./crm-notiz.sh`, `0 17 * * fri`, "eigener Hook",
   `hooks.toml`; the gear opens a shell command with flags.
4. **No way to see what a workflow does to a real meeting.** The chat's
   card says "Probe: lief ohne Fehler", but there is no step-by-step result
   for an example meeting.
5. **Can't add a step to an existing chain, reorder, wait, or filter**
   ("only when a customer is in the meeting") without writing code.
6. **Built-in and own steps are mixed in one list**, and "Notiz fertig ·
   immer" looks like a step but can't be switched.
7. **Bug:** with the chat panel open the minute label left of the rail is
   clipped ("5 Min." instead of "−15 Min.") — see `neu.png`.

## How good builders do it (research 10 Dec 2026)

- **Zapier:** vertical trigger → actions; each step's panel Setup /
  Configure / Test, the test shows Data in / Data out with a real record;
  Copilot drafts, the person publishes; Paths for branches; visual editor
  adds drag and drop of steps.
  [steps](https://help.zapier.com/hc/en-us/articles/8496257774221),
  [test](https://help.zapier.com/hc/en-us/articles/8496310366093),
  [Copilot](https://help.zapier.com/hc/en-us/articles/23503999825421-Build-Zaps-faster-using-AI-powered-Copilot-Beta),
  [visual editor](https://zapier.com/blog/introducing-visual-editor/)
- **Make:** canvas of modules; "Run once" puts a bubble on each module with
  its input and output; Maia drafts but can't activate.
  [run data](https://help.make.com/view-module-run-data),
  [Maia](https://help.make.com/introduction-to-maia-by-make)
- **n8n:** "Add first step" lists only triggers, "+" on each node opens the
  same panel; pinned data per node for testing; AI builder lists what's
  still missing. [nodes](https://docs.n8n.io/build/understand-workflows/workflow-components/work-with-nodes),
  [pin data](https://docs.n8n.io/build/work-with-data/pin-and-mock-data),
  [AI builder](https://docs.n8n.io/build/ways-of-building-workflows/ai-workflow-builder)
- **HubSpot / ActiveCampaign / Mailchimp:** vertical flow, "+" between
  steps opens a grouped, searchable action panel; delays are their own
  step; templates open with placeholders; "Review and publish".
  [HubSpot delays](https://knowledge.hubspot.com/workflows/use-delays),
  [HubSpot create](https://knowledge.hubspot.com/workflows/create-workflows),
  [ActiveCampaign](https://help.activecampaign.com/hc/en-us/articles/222921988)
- **Apple Shortcuts:** drag actions from a searchable library into a list,
  reorder by dragging, also by keyboard; outputs become blue "Magic
  Variable" tokens. [Mac](https://support.apple.com/guide/shortcuts-mac/apdc33e4f4da/mac),
  [variables](https://support.apple.com/guide/shortcuts/apdd02c2780c/ios)
- **Meeting tools:** Zoom Workflows (triggers before, during, after a
  meeting; AI, drag-and-drop nodes, templates) and Attio (trigger block,
  "Add block", run viewer) have builders; Fireflies, Fathom, Otter, tl;dv,
  Read.ai, Granola send people to Zapier/Make.
  [Zoom](https://www.zoom.com/en/products/ai-assistant/features/workflows/),
  [Attio](https://attio.com/help/reference/automations/workflows/create-a-workflow)
- **List vs canvas:** a 2025 UBC study found end users did better with
  plain blocks than a block-and-graph hybrid
  ([paper](https://www.cs.ubc.ca/~rtholmes/papers/iwc_2025_ritschel.pdf));
  Customer.io moved from a list to a canvas because editing a step hid the
  rest and branching was missing
  ([blog](https://customer.io/learn/how-we-work/evolution-of-our-visual-workflow-builder)).
  WCAG 2.2 2.5.7 needs a non-drag way for every drag
  ([W3C](https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements)).

**Patterns:** trigger as the first card in plain words; "+" between steps
opens a grouped block picker; a step's settings in a side panel, flow
stays visible; test on a real sample with each step's output; outputs as
tokens; waits and approvals as their own steps; templates before an empty
builder; AI drafts, the person switches on; branches only when needed;
every drag also by click/keyboard.

## Four versions (canvas page "Offen", 10 Dec 2026)

Boards `Workflow-Builder-A…D` (made-up data, generator in the session
scratchpad). All share: a workflow = trigger + steps; Sokki's built-in
steps appear as "Sokki-Standard" workflows (reminder, mail to all,
"Aufgaben abarbeiten lassen") with the same settings as today; blocks Sokki
(mail to all, Slack, note, reminder), KI (prompt step with tokens, tasks
agent), Apps (folder, webhook to Zapier/Make/n8n; no to-do app sync, Robin 10 Dec), flow
(only when, wait, I approve), own command; "Probe" on the last matching
meeting never sends; a new workflow is off until switched on; today's chat
fills the same builder.

- **A · Sequenz mit Bausteinen** (Empfehlung): overview list with
  templates; builder = trigger card, steps below, "+" between them, block
  library on the right to drag from, grip to reorder; probe shows each
  step's output under it, the clicked step in a side panel.
- **B · Freie Leinwand** (Make, n8n): nodes and edges, visible branches,
  "Einmal ausführen" bubbles.
- **C · Meeting-Zeitstrahl:** each workflow a lane on a meeting's timeline
  (−15 min … +1 day), blocks dragged onto their time.
- **D · Ein Satz pro Workflow:** "Wenn … und …, dann …", every part a menu.

Robin's pick and what was dropped: below, once decided.

**With the tasks tab (session sidebar-dictations-tasks, 10 Dec):** the user
wants approval out of Workflows (feedback point 4). Proposal, both sessions
agree, Robin to decide: what a workflow prepares shows as "Wartet auf dich"
on top of its meeting's note and on the tasks page, one shared component
`src/components/waiting/WaitingCard.tsx` (`{ item: WaitingItem; compact?:
boolean }`, actions through `workflows_item`); whichever session builds
first creates it. Workflows keeps only the switch and "2 prüfen → Aufgaben".

### Round 2: chat with the person's own LLM (Robin, 10 Dec 2026)

Robin, on A–D: "Baukasten sind immer limitierend! Chat interface & code
erlauben alles. dafür braucht man gute LLMs. wir können auch das chat
interface dafür direkt in sokki reinbringen, weil die Leute ja eh auch ihre
subscription drin haben". People build workflows with their LLM, and the
LLM visualises them for them. **Dropped:** all four block builders (A
sequence, B canvas, C timeline, D sentence): a fixed set of blocks limits
what a workflow can do, while the LLM writes code that can do anything.

Subscription: Sokki already runs the person's own Claude Code / Codex
(`cli-llm-provider-2026-11.md`); Codex `exec` with the ChatGPT login is
documented, Claude Code with a Pro/Max login started by Sokki is the grey
zone noted there. A chat the person types into is closer to "ordinary,
individual usage" than background jobs.

Four versions (canvas page "Offen", boards `Workflow-Chat-1…4`):

1. **Chat left, the LLM's picture right** (Empfehlung): the LLM returns the
   workflow as a fixed shape (trigger, steps, result per step) besides its
   script; Sokki draws it live while it builds, then the probe result
   under each step.
2. **Chat in the middle, workflow as a card in the reply** (like Claude);
   one chat per workflow, kept as its memory; overview as cards.
3. **The LLM draws freely**: a small HTML picture next to the script,
   shown sandboxed like an artifact (branches, timeline, a table of what
   it would have done last week).
4. **Chat at the meeting**: "Workflow daraus machen" in a note; the LLM
   proposes from the meeting and what the person did in Sokki afterwards.

## Round 3: keep the list, make changing easy (10 Dec 2026)

Robin, after seeing the chat versions: "Zu komplex, die UI erschlägt mich – neu denken. Ich fand das alte UI eigentlich ganz gut, nur wenn man was verändern will muss man leicht in ein chat interface kommen mit Visualisierung."

Dropped: the round-2 chat-first pages (chat as the page's hero, LLM drawing freely, chat in the middle with a card). They replaced a page Robin likes.

Kept: the Workflows page as it ships (groups by time, switches, gear). New is only the way from one workflow into a chat with the person's own LLM (Claude Code or Codex, their subscription), and a picture of the workflow in which the change shows before it counts: green for a new step, yellow for a changed one, a probe run on the last matching meeting, then "Übernehmen" or "Verwerfen".

How others do it (checked 10 Dec 2026):

- Zapier Copilot edits published Zaps: open the Zap, describe the change in the Copilot panel; it adds, replaces or reconfigures steps; re-test after. https://help.zapier.com/hc/en-us/articles/45327353705997-Best-practices-for-using-Zapier-Copilot, https://help.zapier.com/hc/en-us/articles/26343431960461-Announcing-more-Copilot-features
- Make's Maia: chat on the left of the Scenario Builder; changes appear as modules you can review; nothing persists until Save. https://help.make.com/introduction-to-maia-by-make, https://help.make.com/maia-by-make-system-card
- n8n Assistant: chat agent that creates, edits, tests and troubleshoots workflows. https://docs.n8n.io/build/ways-of-building-workflows/n8n-assistant
- Notion Custom Agents: AI chat drafts instructions and triggers, the person reviews before saving; version history restores. https://www.notion.com/help/custom-agent

Common pattern: the chat sits next to the existing flow, never replaces it, and the change is visible in the flow before it is saved.

Six ways in, drawn on the canvas page "Offen" (made-up data):

1. Recommended: "Ändern" on each row (on hover), opening the same right panel as "Neuer Workflow" today, with the picture on top and the chat below.
2. The row expands in place with picture, one input line and suggestions (inline edit, as in code editors).
3. Clicking a row shows the picture instead of code; a single line at the bottom starts the chat.
4. One input line on top replaces the "Prompt kopieren" info box; the LLM finds the workflow and the row lights up with the change.
5. A ⋯ menu (and right click) per row with "Mit Claude ändern …"; the chat opens as a sheet.
6. Complementary: the meeting note lists which workflows ran, with "Beim nächsten Mal anders …" opening the panel from 1 with this meeting as the example.

### What "+ Neuer Workflow" shows (10 Dec 2026)

Robin: what does the person see after "+ Neuer Workflow", how is the person primed? Today: "Was soll Sokki von selbst tun?" and four fixed example sentences.

Dropped the same day: suggestions derived from the person's meetings (people tags, recurring meetings), a trigger picker first, an empty dashed picture, Claude asking first, a replayed example. Robin: "woher kommen die Vorschläge? Lass das mal nicht übertreiben. Die Leute wissen schon was sie wollen … Wann soll das passieren? … Was soll passieren? Jeder code kann im Terminal ausgeführt werden … Wann und welcher code ausgeführt werden soll … Dann sollten wir das so rüberbringen."

That is exactly what a workflow is in hooks.toml: `on` (+ `cron` or `before`) is the when, `run` is any shell command, and the command gets the meeting on stdin (crates/sokki-engine/src/hooks/config.rs, event.rs).

Four empty states that say "when + which command" (canvas "Offen", made-up data); after the first sentence all show the same picture, WANN (with the cron line) and WAS (the script and the commands it calls), plus the probe run:

1. Recommended: heading "Wann soll welcher Befehl laufen?", a WANN box with the five triggers and a WAS box ("any command that runs in the terminal: a script, an API call, a CLI like gh or curl, a language model; it gets the meeting; Claude Code writes it"), then the input.
2. Two fields, "Wann?" and "Was soll passieren?", and "Bauen lassen".
3. The three hooks.toml lines (on, cron, run) with when/what comments.
4. Only the question and two example sentences.

Robin picked 1 (10 Dec 2026): "Finde ich erstmal gut! Das Wann ist gut für techies und business bros alike. Das Was ist nur für techies geeignet. Bitte auch business user enablen." The WAS box now says the outcome in everyday words first (mail to the customers, Slack, CRM, team folder) and the technical side muted below; the picture shows each step as a sentence with its command small beside it. Versions 2–4 dropped. The rule now holds for all of Sokki: docs/design/audiences.md.

### Opening an existing workflow (10 Dec 2026)

Robin on the panel from version 1 (block picture with "Auslöser", a filter block and NEU/GEÄNDERT badges above the chat): "Nach 2 Minuten verstehe ich es langsam, der Filter etc. Aber ich finde das Sau unintuitiv. Bitte überarbeiten."

Why it failed: the change sat above the request that caused it, and it used its own words (Auslöser, Filter, NEU/GEÄNDERT) instead of the WANN/WAS of "Neuer Workflow". Dropped.

Four versions, all in WANN/WAS sentences, new text marked green like tracked changes, the technical name small beside it (docs/design/audiences.md):

1. Recommended: reading order as in any chat. One sentence how it runs now, then the request, then Claude's answer holding the changed card, the probe in one sentence, and "Übernehmen".
2. The card stays on top and changes in place ("Vorschlag, noch nicht übernommen"), chat below.
3. "Jetzt" as one small sentence above a large "Neu" card.
4. The whole workflow as one sentence with the changes marked green in it.

## The whole flow, step by step (10.12.)

Task: Robin picked "Öffnen 1" and asked to see every step: empty state, typing, Claude
working, changing a step, and so on. He also settled the principle: "man sollte das IMMER mit
LLM erstellen … Drag and drop ist nett, aber LLMs sind das bessere interface … LLM interface um
workflows aufzusetzen, und dann UI um das zu visualisieren und anzuschauen und reviewen. Das
Interface muss nur intuitiv sein."

Result: three canvas boards with 16 frames (`Workflow-Ablauf-1-Anlegen`, `-2-Aendern`,
`-3-Sonderfaelle`), built from Neu 1, Öffnen 1 and Ändern 1 + 6. These replace the separate Neu
and Öffnen boards. Öffnen 2–4 were dropped because Robin chose 1. Decisions taken along the way:

- No builder controls (drag and drop, block editors). Workflows are only built and changed in the
  chat. The panel shows the result as the WANN/WAS card in sentences.
- New and change use the same reading order. The chat runs top to bottom, and the card sits in
  Claude's answer with the probe and "Übernehmen". Neu 1 B had the picture above the chat; that
  is now aligned with Öffnen 1.
- When something is missing, Claude asks once, without suggestion chips.
- The WAS sentences are written by Claude Code when it writes the code. They are stored next to
  `run` in hooks.toml (`steps = [...]`). If the code changes by hand, the sentences are rewritten
  the next time the workflow is opened. WANN is derived from `on`/`cron`/`before` without a model.
- After "Übernehmen" there is "Rückgängig". A failed run says in one sentence what happened and
  offers the one click that fixes it. Switching off uses the switch; copy, code and delete live
  in ⋯.
- The info box "Prompt kopieren" goes, because the chat is now built in.

## The time goes into the card (11.12.)

Robin, on the flow boards: "das mit den 15 min etc. ist hier immer noch außerhalb der workflows?
Das find ich kacke, bitte überarbeiten! Sonst gehen wir in ne gute Richtung!"

Change: the rail goes, with its dots and the times to the left of the cards ("−15 Min.", today's
`WorkflowsPage.tsx`, `Row` with `dot` and the label left of the rail). The time now starts the
card's second line, in plain words and slightly bolder: "15 Min. vorher · ./crm-notiz.sh",
"montags 5:00 · deine offenen Aufgaben …". This is the same WANN that the workflow card shows. Rows
"nach jedem Meeting" need no time, because the group heading says it. The boards were updated
(Workflow-Ablauf 1–3; on 11.12. also on the canvas "Sokki Workflows"
on Robin's first account; since 17.12. on the "Sokki app" canvas, pages "Offen · Workflows …"). The build drops the rail.

## Few words on the overview (14.12.)

Robin: "zu viel text … weniger gelaber auf den Descriptions. Sleek und clean halten! Auch dieses
'./crm-notiz.sh' muss man doch nicht auf dem overview lesen! Ne ganz kurze beschreibung in ganz
ganz wenig worten was das tut … Details, wenn man den Workflow anklickt."

Change: each row now has a title and, under it, the time (if there is one) plus two or three words
about what it does: "Kunde im CRM · 15 Min. vorher · holt die Kundeninfos", "Erinnerung · 3 Min.
vorher · zum Beitreten", "Notiz · Zusammenfassung und Aufgaben", "An alle mailen · schickt die
Notiz", "Wochenplan an dich · montags 5:00 · deine Aufgaben per Mail". Removed from the row: script
names, the "eigener Hook" tag and the tick for the last run with its date. The last run is shown
on the workflow's own page; the row shows it only when it failed. "2 prüfen" is now "2 prüfen ›"
and opens the Aufgaben page, as in the branch claude-r/sidebar-dictations-tasks.

Later the same day Robin went further: "Ich glaube es braucht eigentlich nur den Titel vom
workflow, die beschreibung darunter ist fast immer pointless comment." Since then each row shows
only its title. The time sits on the right in grey ("15 Min. vorher", "montags 5:00", "immer"),
followed by the gear and the switch. On the tick for the last run, Robin said: "das wusste ich nicht. Hab ich
auch nicht gecheckt aus der UI raus. Mach das gerne raus." So the row shows a run only when it
failed (red dot, "Fehlgeschlagen, Mo. 5:00").

## Prepared tasks continue in Claude, not in Sokki (14.12.)

Robin, on "Aufgaben abarbeiten lassen" and "2 prüfen": "aber das was Claude vorbereitet sollte dann
doch in Claude, oder t3code oder whatever nachbearbeitet werden... nicht bei uns. Wir sind nur das
Gateway!"

Facts checked on 14.12.:
- Today the run cannot be continued. `cli_llm` starts Claude Code with `--no-session-persistence`
  (crates/meeting-core/src/cli_llm.rs). The session is lost after the run.
- Claude Code: `--session-id <uuid>` sets the ID beforehand, `-n` gives the session a name, `-r/--resume <id>`
  continues it, and `--desktop` "Open in the Claude Desktop app instead of the terminal (with
  --continue or --resume <id> to pick the session)" (`claude --help`, Claude Code on this Mac;
  https://code.claude.com/docs/en/cli-reference, https://code.claude.com/docs/en/sessions).
- Codex: `codex resume <SESSION_ID>` continues a session in the terminal
  (https://developers.openai.com/codex/cli/reference, https://developers.openai.com/codex/cli/features).
- T3 Code: found no documented way to open a Claude session from outside. Left open.

So: Sokki keeps the session (set ID and name, `--no-session-persistence` dropped for this one
run), and one click opens it in Claude. Canvas "Sokki Workflows", board
`Aufgaben-Weiter-in-Claude`, has four places for that click: 1 at the Workflows row (Empfehlung),
2 only a macOS notification, 3 in the meeting note, 4 at each task on the Aufgaben page. It waits
for Robin's choice. The review list in Sokki (branch claude-r/sidebar-dictations-tasks, being
released on 14.12.) would then become this click.

Robin asked how Sokki would get the link to the session, and whether it gets it when the run starts. Tested on 14.12. on this Mac:
- Claude Code: Sokki picks the ID itself. `claude -p --session-id <uuid> "Merke dir das Wort Plakat…"`, then
  `claude -p --resume <uuid> "Welches Wort…?"` answered "Plakat". So the ID is known before the run starts.
- Codex: `codex exec --json` prints `{"type":"thread.started","thread_id":"…"}` as its first line. This is
  the ID for `codex resume`.
Robin's idea: no button on the Workflows row. The meeting gets a Workflows tab instead, showing what ran
for it, and one click continues the session in Claude. That is variant 3 on the board.

**Deleting a workflow (14.12.).** Robin: "right now, I cannot easily delete a workflow. At least when
clicking options, that needs to be possible". An own hook's gear now ends with "Löschen". It is gone
at once, without a question (like deleting a meeting), and the toast offers "Rückgängig", which puts the
entry back into hooks.toml. Its scripts stay where they are. Sokki's own steps (mail, Slack, the tasks
workflow) are switched off, not deleted.

## Built 17.12.: 1A 2A 3A+B 4A

Robin, 17.12.2026, on the four questions of the "Sokki app" canvas (pages "Offen · Workflows …"):
"1A 2A 3A+B 4A, wie von dir vorgeschlagen". Built on branch claude-r/workflow-builder-ux, tested on
the fake app (tests/workflows.spec.ts, tests/tasks.spec.ts, tests/meeting-workflows.spec.ts) and the
engine's unit tests. Data in tests and screenshots is made up.

- **1A, a clear name.** The built-in row "Notiz fertig" is "Zusammenfassung und Aufgaben schreiben"
  (en "Write summary and tasks"; the workflows strings stay English in the other locales, as before).
  Its panel says that everything else under "Nach jedem Meeting" runs once it is done. Own hooks on
  `meeting.note_ready` read "Sobald Zusammenfassung und Aufgaben fertig sind" in their panel, and the
  chat's rules tell the agent to write the card's "Wenn" that way (`workflows::chat::system`).
- **2A, a click opens the panel; the gear is gone.** Every row is a button named by its title; its
  switch and choices work without opening anything. The panel, top to bottom: when and what (for
  "Aufgaben abarbeiten lassen" the agent, "Weiter in", and command and prompt folded under "Befehl und
  Prompt"; for an own hook its `run` line and its hooks.toml entry under "Befehl ansehen" with the
  `sokki hooks test|log` lines), "Verlauf", "Löschen" (own hooks only; at once, "Rückgängig" in the
  toast), and the same chat as "Neuer Workflow", now about this workflow (`workflows_chat` takes
  `about`): for an own hook the agent changes only that hook and Sokki switches it off until the
  person switches it on again (the builder never switches anything on); for "Aufgaben abarbeiten
  lassen" it may only change the prompt with `sokki prompt get|set|reset tasks` and never touches the
  hook. Sokki's own steps open a panel that says when and what, without a chat. Esc or the X closes
  it, and the focus goes back to the row.
- **3A, did it work?** Every row with runs shows the last one: a tick and "heute 11:42", or a cross and
  "gestern 15:31 fehlgeschlagen" in red. The panel's "Verlauf" lists the last 20 runs
  (`workflows_runs`, from the runner's store): time, the meeting's title, for the tasks workflow how
  many things it prepared, for a failed run the last line of its log and "Protokoll", which opens that
  run's log (`workflows_open_log` takes the run). This takes back the 14.12. rule above ("the row
  shows a run only when it failed"): Robin picked 3A.
- **3B, a failed run is a notice.** `NoticeCode::HookFailed` existed (a hook that fails twice, run
  and retry). Its title is now "Workflow fehlgeschlagen" in every locale, its detail "<name>: <what
  happened>" (the log's path went to Sokki's log), and it carries `Fix::OpenWorkflow`: "Workflow
  öffnen" shows the window at Workflows with that workflow's panel open (the tasks hook opens
  "Aufgaben abarbeiten lassen").
- **4A, "Weiter in Claude" once per meeting.** One agent session works through all of a meeting's
  tasks, so the button is the meeting's: on Aufgaben in the meeting's heading ("Claude Code hat 2
  vorbereitet · Weiter in Claude"), each task only a quiet "vorbereitet"; and a slim bar on top of the
  meeting's note with the same button. The note's "Workflows" tab is gone. A session that can't be
  opened any more says so in the bar. The bar keeps prepared work one click away when the Aufgaben
  page is switched off (`meetings.tasks_page`), which replaces the two tests of Workflows' old review
  button. Work from a run without a session still waits at its task with its own actions.

Not built, on purpose:
- A last run on Sokki's own steps (mail, Slack, reminder): they keep no run history today; only
  hooks and "Aufgaben abarbeiten lassen" do.
- "Weiter in Claude" inside "Verlauf": the meeting's bar and heading already carry it.
- The panel's chat doesn't keep its conversation when the panel closes (stateless, like "Neuer
  Workflow").
