# Compact sidebar (Leiste A), 7 Dec 2026

**Task (Robin, 7 Dec 2026):** "compress the left sidebar a bit. Too much stuff
in there. … the upper half should only contain items you really want to look
into: Search, Meetings, Notes, Coach, Workflows. Your data: can be removed
entirely. Speaker: can be in settings, maybe? … Vocabulary: below settings."

## What the two pages did that nothing else did (read from the code)

| Page                                  | Unique                                                                                                                              | Where it went                                                                                                             |
| ------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| Deine Daten (`VoicePage`, `Overview`) | Show the folder of the user's own voice clips; delete them; "Geteiltes löschen" (deletes what the counter holds, GDPR)              | Settings › Deine Daten (`DataGroup.tsx`), right under Teilen, with its own sub-nav entry                                  |
|                                       | All-time tiles (hours, words, meetings, size), latest meeting, the empty "two ways" start                                           | Dropped (Robin: "removed entirely"); the latest meeting is the top of Meetings                                            |
|                                       | Start page of the window                                                                                                            | Meetings (Search where there are no meetings); a saved "voice" opens Meetings                                             |
| Sprecher (`SpeakersPage`)             | Every voice across meetings, "Überall benennen", hearing what a voice said, "Stimme vergessen" (delete a voice profile), tag filter | Kept as is, reached by "Meetings \| Personen" over the Meetings list (`PeopleSwitch.tsx`); the sidebar keeps Meetings lit |

Naming, merging, addresses, tags and the mail switch already worked in the
meeting's person card, so they needed no move.

## Versions shown (canvas "Offen", 7 Dec 2026), and why A

- **A, picked ("A passt", Robin 7.12.):** five on top; Einstellungen, Modelle,
  Wörterbuch apart below; Sprecher becomes "Personen" inside Meetings. Keeps
  every Sprecher function next to where people get named.
- B, dropped: Wörterbuch, Sprecher and Modelle fold out under Einstellungen.
  One more level, and Sprecher would sit with settings although it is content.
- C, dropped: Sprecher page removed, "Stimme vergessen" in the person card,
  "2 Stimmen noch ohne Namen ›" over the list. Loses "Überall benennen" and
  the overview of all voices.
- D, dropped: only Einstellungen below, Wörterbuch/Sprecher/Modelle/Daten as
  tabs in it. Tidiest, but Wörterbuch and Modelle a click further away.

## Coordination

The session "Persönlichkeit, Workflows & Community-Skills" designs a
collapsible "Plugins" block (Coach, News) that Robin picked the same day; it
goes between the top group and the lower one, and Coach moves into it. Not
built here.
