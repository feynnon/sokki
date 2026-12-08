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

## Follow-up, 8 Dec 2026: Personen and Wörterbuch into Einstellungen

**Task (Robin, 8.12.2026):** "Ich glaub ich würde die People doch lieber
finden wenn ich eine Person anklicke, dann sehe ich ja Namen und email. Was
wenn ich dort auf ‚alle personen‘ gehen kann. Und dann öffnet das ne Page in
den settings." Then: Wörterbuch there too ("eh sauberer"), every entry in
Einstellungen's sidebar alike ("All the same, no?"), icons, and fewer
entries ("zu viele Unterpunkte").

Where a person can be clicked (read from the code): the speaker chip in a
meeting (name card, `SpeakerChips.tsx` `NamePanel`), the dashed chip of
someone present who said nothing (`PresentPanel`), the rows of the Personen
page itself, and Coach › "Du und eine Person" (coach view, no name or
address: no link there). "Alle Personen" went into the first two.

**Built (Leiste 1, "ok passt"):** "Alle Personen" at the foot of both
cards opens Einstellungen › Personen with that person shown; breadcrumbs
"‹meeting› › Personen" lead back. The "Meetings | Personen" switch is gone,
Wörterbuch left the Sokki sidebar. Einstellungen's sidebar has nine
entries with lucide icons: Allgemein (Darstellung, Ton, App), Diktat (with
Tippen), Wörterbuch, Meetings, Personen, Coach, Daten & Teilen (Teilen,
Deine Daten), Prompts (the three prompts behind one entry), Entwickler
(KI-Programme, Entwicklermodus). Was 13 entries plus 3 prompts.

Versions shown on the canvas page "Offen", and why they were dropped:

- Round 1, where Personen lives: A (picked) a page in Einstellungen beside
  its sidebar; B the whole width, Einstellungen' sidebar hidden (another
  look than the rest of Einstellungen); C one column of rows that open in
  place (little room for what a voice said); D the person's page first,
  everyone as a table (two clicks to the list).
- Round 2, where the two entries go: A1 by topic (Wörterbuch under Diktat,
  Personen under Meetings), A2 both on top, A3 groups with headings, A4
  every entry its own page (a larger rebuild). Robin asked for icons and
  fewer entries instead, so round 3 followed.
- Round 3, the sidebar: 1 (picked) icons, nine entries; 2 eight entries
  with the prompts on their topic's page; 3 icons in three headed groups;
  4 coloured macOS-like tiles with a line each (louder than the rest of
  Sokki).

The first drafts drew the Sokki sidebar's icons by hand; Robin noticed the
gear and Slack icons were off. The drawings now take every icon from
`lucide-react`, the app's own source.
