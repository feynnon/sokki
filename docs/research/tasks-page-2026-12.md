# Aufgaben in the sidebar, 10–14 Dec 2026

**Task (user feedback to Robin, 10 Dec 2026, passed on by the release
manager):** (1) dictations were found only by chance through Search; a
sidebar entry with the last five, to get a lost dictation back. (2) Tasks
from meeting notes are good, but they sit under Workflows in the last step
("there is an inbox, you review them, and on the right another sidebar
opens"); a tab of their own in the sidebar with every task from every
meeting.

## Dictations: no sidebar entry

Robin (10 Dec): a lost dictation is a bug, not a navigation problem; fix the
root cause (under load the old clipboard was pasted), no workaround. That
fix runs in its own session ("Diktat unter Last"). The four dictation
versions (recent list under Suchen, "Zuletzt" panel, pill history, Search
start page) were deleted from the canvas.

## Tasks: versions shown (canvas "Offen", 10 Dec 2026)

- **1, picked ("An sich ok", Robin 10.12.):** one list grouped by meeting,
  newest first; tick off at once (written into the note); "Erledigen
  lassen" on hover hands one task to an agent; what it prepared waits at the
  task itself with Senden / Verwerfen.
- 2, dropped: "Meine" on top, "Worauf du wartest" below with "Nachfragen"
  (Sokki mails the person). A second feature; can come later on this page.
- 3, dropped: columns Offen / Beim Agent / Erledigt. Too wide for the
  window, and most tasks never go to an agent.
- 4, dropped: list plus a detail pane on the right. That pane is exactly
  the "another sidebar" the feedback complained about.

Reviewing moved from Workflows to the task (proposal of the Workflows
session, 10 Dec): Workflows keeps the switch "Aufgaben abarbeiten lassen"
and a button "2 prüfen › Aufgaben"; its review panel is gone.

## The default for new tasks (Robin 10.12.)

"Der Default to start with: Nichts passiert. Der Mensch kann die abhaken,
oder auch nicht." Whoever wants an automatic run sets it up, and it has to
be plainly visible. Four places were drawn:

- **A, recommended and built (Robin answered "continue" on 11.12. without
  picking; A was first and marked "Empfehlung"):** one line on top of
  Aufgaben, "Neue Aufgaben: Nichts tun ⌄", with the choices and the command
  behind each. It is the same switch as Workflows › Aufgaben abarbeiten
  lassen (`workflows_set_tasks`), so both always agree.
- B, dropped: a question with three answers on the first visit, then a small
  line. Easy to overlook afterwards.
- C, dropped: only in Settings, a "Automatisch: aus ›" button on the page.
  One click further away.
- D, dropped: rules per kind of task (code to T3 Code, the rest stays).
  Powerful, too much for most.

## What is built, what is not yet

- Built: sidebar entry "Aufgaben" under Meetings (`tasks` in
  `Sidebar.tsx`); the list from the index (`commands/tasks.rs`,
  `sokki_index::query::items`); ticking writes `- [x]` into the note
  (`sokki_index::write::task_set_done`); "Erledigen lassen" with Claude Code
  or Codex runs `sokki workflow tasks` for that one task, and what an earlier
  run prepared for the meeting's other tasks stays
  (`workflows::tasks::merged`).
- Not yet: "In T3 Code angehen" (a thread per task via `t3 thread start`)
  was in the drawings but has no backend; the menu offers Claude Code and
  Codex only. "Ändern" on a prepared mail is not built either (Senden,
  Öffnen, Erledigt, Verwerfen are).

## Round two, 14 Dec 2026 (shipped page in daily use)

**Task (Robin, 14.12., with 210 open tasks on his Mac):** drop the footnote
in the "Neue Aufgaben" menu; quotes made the list look cluttered, show them
on hover; a one-click clean slate ("ignore all old, mark ALL as done or
something"); a task started with Claude counts as done; a switch to turn
the page off, on the page itself; usage numbers.

Four versions of the row plus the clean-slate control (private Claude Design
canvas):

- **V1, picked and built ("Empfehlung"): quiet row + "Neu anfangen".** One
  line per task. Time and quote show on hover or focus, the quote over the
  rows below (so the list doesn't jump), and the time is the one click
  into the transcript. "Neu anfangen" sets `meetings.tasks_since` to now:
  open tasks of earlier meetings leave "Offen", stay under "Alle", and
  "Wieder zeigen" brings them back. Nothing is written into notes, so it is
  instant and can't touch 200 files on the main thread.
- V2, dropped: a chevron opens time and quote inline; a banner "Alles vor
  heute abhaken" ticks the boxes in the notes in the background. Writing
  "done" into notes for tasks nobody did makes the notes (and `sokki
  tasks`, the MCP tools) wrong.
- V3, dropped: time always visible, quote on hover over the time; clean
  slate, standard and turning off in a ⋯ menu. Robin asked for the switch
  to be "super straightforward", not behind a menu.
- V4, dropped: split into "Diese Woche" and a collapsed "Älter" with "Alle
  abhaken". Hides the old tasks only visually and still marks them done.

**Second review (16.12.), fixed:** "Neu anfangen" sets the date just
before the start of a meeting that is still recording or processing, so the
tasks its note brings after the click stay in "Offen". Settings are written
as a patch over what is stored at that moment (`patchMeetings`), so the
notice's "Wieder einblenden" can't undo another change made meanwhile. A
hidden page stays reachable through Workflows' "N prüfen" (prepared work
waits there), and its own switch turns it back on. `tasks_opened` counts
once a day; ticks count actions. Plural keys stay `_one`/`_other`
(`check:translations` allows no more); i18next falls back to the English
text for other forms, never to the raw key (checked for ru).

**Second review, round three (16.12.):** a failed hand-over unticks only
when its own tick changed the box (`write::task_set_done` returns whether
it did), so a task done before stays done. Hand-overs count once the run
went through. `tasks_count` runs off the main thread. A settings write that
fails says so ("Änderung nicht gespeichert.", with "Erneut versuchen") and
the page shows what is saved. A window left on Aufgaben opens Meetings at
launch when the page is off. Accepted: "Neu anfangen" cuts by the
meeting's start (KNOWN_ISSUES X30); the note shows the handed-over task
ticked while the agent runs, the event's task list (`done: false`) tells
the agent it is its own.

**Round four (16.12.), fixed:** with two tasks of one text, the one whose
box differs changes; a tick counts only when the box changed; turning the
page off goes, says so and counts only once it is saved; "once a day" is
the local day. Accepted: an untick after a failed run can meet a re-tick
the person made meanwhile (minutes, rare; the failure shows on the row);
`patchMeetings` is still a read-then-write over two calls (a backend patch
command would close it); the Neu-anfangen cut trusts the meeting list of
the moment; the restore check runs at launch only, because a hidden page
stays reachable on purpose (Workflows' review).

**Round five (16.12.), fixed:** the hand-over remembers the line it ticked
and a failed run unticks exactly that line (a twin task stays as it was).
A cap for meetings "running" for more than 12 hours (stuck) is in the
code but switched off: no real case yet (AGENTS.md "As few rules as
possible"). The retry of a failed turn-off does the
whole turn-off. The hover button is as high as the line, so a row no longer grows
3 px on hover (measured in the fake app, 1280 and 900 px wide; no
re-wrap). Accepted: the Standard menu's
footnote is a tooltip now (Robin asked to remove it, 14.12.); a failed
pre-tick lets the run go ahead and the row shows open again afterwards
(the run is what counts).

**Ignored vs done:** two states, kept simple. Done is a tick in the note.
Ignored is only a date on this Mac, not written anywhere else. Linear works
the same way: issues it closes for being stale are "canceled", not
"done". Todoist's "Reschedule overdue" moves dates instead of
ticking.

**Handed over = done (Robin's question):** there is no hook into Claude
Code, Codex or T3 for when a session ends. Sokki's runs are ephemeral on
purpose (`--no-session-persistence`, `codex exec --ephemeral`), so there is
no session to resume either. Sokki's part ends at the hand-over:
`task_hand_off` ticks the task in its note at once, and unticks it only if
the run fails. A task whose prepared item still waits stays under "Offen"
until the item is sent or dropped. A "continue in Claude Code" link would
need saved sessions (a privacy choice: the run would land in the person's
Claude history); not built.

**Turning it off:** `meetings.tasks_page` (default on), a switch on top of
the page and in Einstellungen › Meetings. Off removes the sidebar entry;
notes keep their tasks.

**Usage numbers** (with "Help improve Sokki" on, in the daily `app_daily`
event as `count_*`; `src-tauri/src/usage.rs`): `tasks_opened`,
`task_ticked`, `tasks_clean_slate`, `task_handed_off_claude` /
`_codex`, `tasks_turned_off`, `tasks_new_nothing` / `_claude` /
`_codex`; settings `setting_tasks_page`, `setting_tasks_clean_slate`.
Numbers only, no task text. Weekly installs per action: PostHog insight
"Aufgaben-Seite: Nutzer pro Woche"
(https://eu.posthog.com/project/367071/insights/7GjkzBaF), HogQL:

```sql
SELECT toStartOfWeek(timestamp, 1) AS week,
  uniqIf(distinct_id, coalesce(toFloat(properties.count_tasks_opened), 0) > 0) AS page_opened,
  uniqIf(distinct_id, coalesce(toFloat(properties.count_task_ticked), 0) > 0) AS ticked_off,
  uniqIf(distinct_id, coalesce(toFloat(properties.count_tasks_clean_slate), 0) > 0) AS clean_slate,
  uniqIf(distinct_id, coalesce(toFloat(properties.count_task_handed_off_claude), 0) > 0) AS handed_claude,
  uniqIf(distinct_id, coalesce(toFloat(properties.count_task_handed_off_codex), 0) > 0) AS handed_codex,
  uniqIf(distinct_id, coalesce(toFloat(properties.count_tasks_turned_off), 0) > 0) AS turned_off,
  uniqIf(distinct_id, coalesce(toFloat(properties.count_tasks_new_nothing), 0) > 0) AS new_nothing,
  uniqIf(distinct_id, coalesce(toFloat(properties.count_tasks_new_claude), 0) + coalesce(toFloat(properties.count_tasks_new_codex), 0) > 0) AS new_agent,
  uniqIf(distinct_id, properties.setting_tasks_page = false) AS page_off_now,
  uniq(distinct_id) AS all_reporting
FROM events
WHERE event = 'app_daily' AND timestamp > now() - INTERVAL 12 WEEK
GROUP BY week
ORDER BY week
```

## Sources

- Linear hands issues to Cursor, Claude Code or Codex the same way:
  https://linear.app/docs/agents-in-linear.md
- Linear auto-close marks stale issues canceled, not done:
  https://linear.app/docs/delete-archive-issues,
  https://linear.app/changelog/2020-08-19-auto-close-and-auto-archive
- Todoist "Reschedule overdue" (dates, not ticks):
  https://www.macstories.net/news/todoist-launches-smart-schedule-an-ai-based-feature-to-reschedule-overdue-tasks/
- Granola sends tasks to Todoist or Linear, no list across meetings:
  https://www.producthunt.com/products/granola-tasks
