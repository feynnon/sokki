# Workflows before a meeting (card `workflows-before-meeting`)

3 Dec 2026. **Task (Robin, 3 Dec 2026):** "in the workflows there is no
'before a meeting'. If a meeting is in the calendar, we know who joins and
basically our showing the sokki starter to the meeting is a 'before meeting'
hook if you will. Would also show that, with a timer before the meeting (I
think rn 1 min, should be 2.5 mins, I think)." Design now (four versions,
canvas page "Offen"); build from 11 Dec (launch freeze 4–10 Dec), except
the lead-time default if Robin confirms it.

## What exists today (meetings 1f2a4fe6)

| Piece | Where | Today |
|---|---|---|
| Reminder before a calendar meeting | `crates/meeting-mail/src/reminder.rs` `LEAD_S = 60.0`; watcher `src-tauri/src/meeting/reminder.rs` (5 s tick, `calendar::fetch(now − 6 h, now + LEAD_S + 10 s)`) | **Fixed 60 s before the start, not adjustable.** Only the on/off switch `reminders_enabled` (Settings › Meetings, on by default). Robin's guess of 1 min is right. |
| Calendar events | `src-tauri/src/meeting/calendar.rs` (EventKit) | title, start, end, URL, location, notes, attendees (name, email), account; test mode `SOKKI_TEST_CALENDAR=<events.json>` |
| Hook event before a meeting | `crates/sokki-engine/src/hooks/event.rs` `LATER = ["calendar.upcoming"]`; HOOKS.md "`calendar.upcoming` … comes later" | Reserved: a hook on it is refused with a clear message. |
| Workflows page | `src/components/settings/workflows/WorkflowsPage.tsx` | groups "Nach jedem Meeting", "Beim Start eines Meetings", dictation, schedule. Nothing before a meeting. |
| People and tags | `meta.people` (name, emails, tags internal/external + own), `sokki tasks --person P --status open`, `sokki meetings --person P` | All a before-hook needs to find "what's open with these people". |

## How others do it (research 3 Dec 2026)

| Tool | Reminder lead | Brief before the meeting | "X min before" trigger |
|---|---|---|---|
| Granola | own pop-up 1 min before, 2+ attendees, only on/off [1] | overnight, top of the upcoming meeting's note: open threads, agenda, mails; Business plan, external meetings [2] | – |
| Fireflies | – | ~3 h before (1 h for recurring), card in the app + optional mail: earlier meetings, attendees, mails [7][8] | webhooks only after the meeting [9] |
| Otter | Slack reminder, lead not stated [5] | brief on request; automatic delivery "soon": past calls with the customer, open action items [6] | – |
| Read.ai | – | recurring meetings: recap of the last one ~1 h before, mail/Slack/Teams [10] | – |
| Fathom | – (consent mail 24 h before) [3] | – | webhook after the meeting [4] |
| MeetingBar (macOS) | at start, 1, 3 or 5 min; full-screen option [17] | – | AppleScript at event start (same leads): id, title, start, end, location, attendee count, meeting URL, service [17] |
| Notion Calendar | "upcoming meeting notifications", lead adjustable [13] | – | – |
| Google Calendar / macOS Calendar | per calendar; macOS no alert by default [18][21] | – | – |
| Zapier / Make / Workato | – | – | Zapier "Event Start" with "Time Before" (polls, ≥ 16 min reliable) [22][23]; Make only at start [25]; Workato ≥ 5 min, with attendees and meet link [26] |

**Patterns:** a join reminder is short and fixed (1–5 min); a brief is
separate and shows where the person looks anyway (the note, an app card,
mail); brief = last meeting with the same people + open action items;
"before" automations come from the calendar, not from the meeting tool's
webhooks; all opt-in. No meeting-notes tool offers its users a local hook
before a meeting; MeetingBar's AppleScript is the closest.

## Proposal

1. **Lead time** becomes a setting `meetings.reminder_lead_s`, default
   **180 s** (Robin picked 3 min, see below), choices 1, 3, 5, 10 min. One setting,
   shown at the reminder's switch in Settings › Meetings and on the
   Workflows page. Until it's built, the default is the constant
   `LEAD_S = 180.0` (shipped before the launch, 3 Dec 2026).
2. **Workflows page** gets "Vor dem Meeting" as the first group; the order
   follows the meeting: before → at the start → after. Its first row is the
   built-in reminder with the lead time and the switch.
3. **Hook event `calendar.upcoming`** (the reserved name), with a new field
   `before = "10m"` (1 min – 24 h, default 5 min). Fires once per hook and
   calendar event at start − `before`; skips all-day and declined events and
   events that already started (a run missed while the Mac slept is dropped
   once the meeting started: a brief after the start is worth nothing).
   - stdin: `id = cal:<start>|<title>` (the reminder's key), `meta.title`,
     `meta.started_at` (event start), `meta.app` (the service from the link),
     `meta.participants`/`meta.people` (attendees with emails and tags, the
     same internal/external logic), plus `calendar`: `start`, `end`,
     `minutes_before`, `link`, `location`, `account`.
   - The invite's text (notes) is untrusted input from whoever sent the
     invite: only with `scope = ["invite"]`, as transcripts need `transcript`.
   - Runs in the start lane (`AT_ONCE`): a before-hook is worth something
     only before the meeting, so it never waits behind other hooks or for a
     recording (back-to-back meetings). Default timeout 2 min.
   - Same rules otherwise: hooks.toml, `match` (person, tag, app), `enabled`,
     log, `sokki hooks run/test`, written by the chat on the Workflows page.
   - `show = "reminder"` (optional): the hook's stdout (Markdown, ≤ 5 lines)
     appears under the reminder row. Without it the hook acts on its own.
4. ~~**Built-in example "Was mit diesen Leuten offen ist"**~~ (dropped,
   see "Pick") (off; a
   suggestion with "Einschalten"): when the reminder shows, a card under its
   row lists open tasks and promises from earlier meetings with the same
   attendees, each with its cite (`m:<id>@mm:ss`) that opens the passage
   (rule: answers give the passage, memory `cited-passages-always`). Local,
   no language model: `sokki tasks --person … --status open`. Nothing open →
   no card. Like Granola's brief, it shows where the person looks anyway.
5. **Example hooks** (`examples/hooks/`): `open-items-before.sh` (the same
   list for one's own use, e.g. into a file or Slack DM) and
   `last-note-before.sh` (opens the last note with these people 15 min
   before). Both print what they'd do under `SOKKI_HOOK_TEST=1`.

## Designs (canvas page "Offen", row "Vor dem Meeting", 3 Dec 2026)

Screens: `tests/workflows-before-meeting-versions.spec.ts` (DESIGN=1, the
real Workflows page in the fake app with the new rows cloned from its own
elements; made-up people).

- **A · Zeitstrahl** (Empfehlung): "Vor dem Meeting" first, the times on the
  rail (−15 Min., −2,5 Min.), "Meeting beginnt" as a line, then "Beim Start",
  then "Nach jedem Meeting". The lead time is a menu in the reminder's row.
  Why: the page already is a flow by trigger (E2); minutes on the rail make
  "before" readable at a glance without a new kind of element.
- **B · Nächstes Meeting als Vorschau:** a card with the next calendar
  meeting (title, time, people) and what will run at which time.
- **C · Erinnerung als Hauptkarte:** the reminder as a large card with a
  segmented control 1 · 2,5 · 5 · 10 and the next fire time; hooks below.
- **D · Schlicht:** one more group in today's order, lead time as a link in
  the row's subline, before-meeting ideas only as chat suggestions.
- **Briefing an der Erinnerung** (shared by all four): the card under the
  reminder row on a full Mac screen.

## Pick (Robin, 3 Dec 2026)

"lass es uns auf 3 min setzen per default. UNd sonst: sieht gut aus. Den
Vorschlag: Was mit den Leuten offen ist: Lass den mal weg, das kann ja
jeder selber konfigurieren. Die CRM Notiz war ein Beispiel von dir zu
visualisierung - finde ich gut! Gerne so!"

- **Version A** (the recommendation; "sieht gut aus … gerne so"). Board
  [Vor-Meeting-A-Zeitstrahl](https://claude.ai/artifact/11YDPuqYDQYMwLA2bMcTNK#artboard-Vor-Meeting-A-Zeitstrahl),
  canvas page "Offen" until built.
- **Lead time 3 min** (not 2.5): `LEAD_S = 180.0` right away, with the
  texts in all 25 locales ("Drei Minuten vor …"), CONFIG.md, MEETINGS.md
  and `docs/design/meeting-events.md`. Menu choices when built: 1, 3, 5, 10.
- **Dropped:** the built-in "Was mit diesen Leuten offen ist" and its card
  under the reminder (anyone can build that as their own hook); B (preview
  card of the next meeting), C (reminder as a large card with a segmented
  control), D (plain group, ideas only in the chat). Their boards left the
  canvas the same day.
- **Kept:** own hooks before the meeting, shown like the "crm-notiz" example
  (time on the rail, "eigener Hook", last run, switch). An example hook
  for `examples/hooks/` when built.

## Built (9 Dec 2026, Robin: "nein, Bau das jetzt.")

- **Event** `calendar.upcoming` (`crates/sokki-engine/src/hooks/event.rs`):
  per hook and meeting, `before` ahead of the start (`hooks.toml`, 1 min to
  24 h, default 5 min), in the at-once lane next to the starts. Payload:
  `meta` (title, planned start, length, call app, invited people with
  tags) and `calendar` (start, end, `minutes_before`, link, location,
  account, `invite`). The invitation's text is someone else's words: a
  hook with a `scope` gets it only with scope `invite`.
- **Watcher** `src-tauri/src/meeting/before_hooks.rs`: every 10 s while a
  hook on the event is on, the same calendars as the reminder (Mac and
  Google, never asks for access), the reminder's rule for what is a
  meeting (`meeting_mail::reminder::upcoming`). What ran is kept in
  `<app data>/hooks/calendar-ran.json`, so a restart doesn't run it
  twice. macOS only (Linux reads no calendar yet, KNOWN_ISSUES H15).
- **Reminder lead** `meetings.reminder_lead_s` (60, 180, 300, 600; default
  180) on the Workflows page and in Settings › Meetings.
- **Page:** version A as picked; screenshot
  `test-results/workflows/vor-dem-meeting.png`.
- **Example** `examples/hooks/crm-notiz.sh` (15 min before: a note in
  `~/Documents/CRM` with when, link, who and their last three meetings).

Measured (made-up calendar, test app, `scripts/test-before-hooks.sh`, 9 Dec
2026): both hooks ran 1–4 s after the app started (event 55 s away, hooks
`before = "1m"`), each in 110 ms, once; not again after a quit and a new
start; a switched-off hook, a focus block with nobody else and a meeting
10 min away didn't run; the payload had title, Zoom link and app, the
invited person and the invitation, which the hook with `scope =
["summary"]` didn't get. Unit tests: `cargo test` in `crates/sokki-engine`
(169 + example hooks) and `crates/meeting-mail` (69); fake app
`tests/workflows.spec.ts` (31 with `meeting-reminder.spec.ts`).

## Sources

[1] https://docs.granola.ai/help-center/taking-notes/notifications ·
[2] https://docs.granola.ai/help-center/taking-notes/pre-meeting-briefs ·
[3] https://help.fathom.video/en/articles/294272 ·
[4] https://developers.fathom.ai/api-reference/webhook-payloads/new-meeting-content-ready ·
[5] https://otter.ai/blog/streamline-your-meeting-workflow-with-the-otter-app-for-slack ·
[6] https://otter.ai/blog/otter-rethinks-the-meeting-new-ai-preps-you-coaches-you-and-follows-through ·
[7] https://guide.fireflies.ai/articles/3878280311-meeting-prep-get-briefed-before-every-meeting ·
[8] https://guide.fireflies.ai/articles/1506385085-how-to-turn-on-meeting-prep-email-notifications ·
[9] https://docs.fireflies.ai/graphql-api/webhooks-v2 ·
[10] https://support.read.ai/hc/en-us/articles/26435961740691 ·
[13] https://www.notion.com/help/notion-calendar-settings ·
[17] https://github.com/leits/MeetingBar ·
[18] https://support.google.com/calendar/answer/37242 ·
[21] https://support.apple.com/guide/calendar/icl4407ddb59/mac ·
[22] https://zapier.com/apps/google-calendar/integrations/webhook/10537/post-approaching-google-calendar-events-to-a-webhook-url ·
[23] https://help.zapier.com/hc/en-us/articles/8495964746381 ·
[25] https://community.make.com/t/trigger-scenario-when-google-calendar-event-starts/40119 ·
[26] https://docs.workato.com/en/connectors/google-calendar/trigger-event-start
