# A shorter first-run setup (card `onboarding-shorter`)

30 Nov – 3 Dec 2026. **Task (Robin, 30 Nov 2026, "This is a long
onboarding"):** cut setup to about 5–6 screens. Merge the speech model and
the summary model into one "Models" step, offering the person's own Claude
Code / Codex beside the on-device Gemma, with the consent that transcripts go
to Anthropic/OpenAI. Move "Your data" to Settings. Stop asking for Screen
Recording in setup (macOS reopens Sokki after it). Keep Calendar. Fix the
"Welcome back" note covering the progress bar and the relaunch line running
under Continue. 3 Dec: "What for" also offers typo fixes and workflows after
meetings, all picked at first.

## Result

| Before (0.2.10x) | After |
|---|---|
| What for, Permissions (4–5 rows incl. Screen, then a forced reopen), Calendar, Speech model, Notes, Your data, Try, Done | What for, Permissions (Microphone, Accessibility, System sound; Gmail optional), Calendar, Models, Try, Done |

- **What for** (`screens/Purpose.tsx`): four cards in 2×2, all picked
  (Workflows unpicked since 3 Dec: they send tasks to a coding CLI, an
  opt-in; the card says "Your tasks go to Anthropic (Claude plan)"):
  Dictation, Meetings, Fix typos, Workflows after meetings. One line each
  ("Speak instead of typing, in any app", "Transcript, summary, speakers",
  "In Chrome, Slack, Gmail and more", "Gets your meeting tasks done"), and
  below what each needs, as before. Subtitle "Everything can run locally on
  your Mac." Robin, 3 Dec: "Mir ist mehr als 1 Zeile eig oft zu viel, das
  les ich eher nicht"; "By default sollte alles angewählt sein".
  - Unpicked means off: Fix typos sets `autocorrect_enabled` and
    `autocorrect_add_words`; Meetings sets `detection_enabled` (as before).
  - Workflows turn on "Aufgaben abarbeiten lassen" (`workflows_set_tasks`)
    with the signed-in CLI (Claude Code first); with none it stays off and
    the Workflows page says what it needs. Workflows need Meetings: picking
    them picks Meetings, dropping Meetings drops them.
  - Fix typos alone asks only for Accessibility, no microphone.
- **Models** (`screens/Models.tsx`, with Meetings on a Mac): "Speech → text"
  row with Change, and "Meeting notes" as two tiles, Gemma (picked) and the
  found CLI (or a dashed "not found, search again" tile). Picking the CLI
  shows where transcripts go. 8 GB Macs get nothing picked ("later").
  A signed-in Claude Code or Codex is picked, with where the transcript
  goes beside it (Robin, 3 Dec, card notes-paths-styles).
  Dictation alone keeps the speech-model screen.
- **Screen Recording**: never asked in setup or mid-meeting. A "Meeting with
  screen" without it records at once without the screen
  (`video::start` returns `screen_not_allowed` without prompting; every
  caller falls back to `start_meeting`); afterwards the idle bar says "This
  meeting ran without the screen. Include it next time? macOS reopens Sokki
  once for it." with "Allow now" (`screen_offer`, `screen_offer_dismiss`,
  `request_screen_permission`).
- **Usage counts**: `SETUP_STEPS` lost "voice" (Your data); "calendar" stays
  uncounted.

## Dropped (canvas page "Offen", deleted 3 Dec 2026)

- Models B (one suggestion with "Change", CLI preselected), C (two paths:
  "everything on this Mac" vs "with your Claude plan"), D (two columns of
  radio rows). Robin took A: closest to 0.2.72's choice, Gemma stays first,
  the CLI is an equal tile.
- Screen 1 (hint with a button, nothing recorded), 2 (records without the
  screen, hint during the meeting), 3 (asks first in a dialog). Robin took
  4: a recording is never ended by macOS's reopen.
- What for B (two groups: writing, meetings), C (list of switches), D (four
  columns with an example each), and two-line texts per card. Robin took A
  with one line per card and "local" once under the title.

## Next candidate

Calendar is the next step to cut if setup should be shorter still (Robin
kept it on 30 Nov).

## Sources

- Robin's messages in the session thread, 30 Nov – 3 Dec 2026.
- `KNOWN_ISSUES.md` "Meeting with screen": macOS asks to quit and reopen
  after Screen Recording is allowed (observed; no Apple document found).
- Tests: `tests/setup.spec.ts`, `tests/main-window.spec.ts` ("setup",
  "screen offer").
