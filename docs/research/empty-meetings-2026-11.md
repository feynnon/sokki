# Meetings with nothing in them (2026-11-29)

**Task:** Robin still saw meetings where nobody said anything (example: an
in-person meeting, 27.11. 06:31, 41 s, titled "Treffen ohne Inhalt"). List
every meeting start since 0.2.36 with its trigger and whether it had speech,
then stop empty meetings from staying in the list.

**Sources:** `~/Library/Logs/org.sokki.app/sokki*.log` ("Meeting start via",
"Auto meeting:", "Live transcript:", "No speech found"), the meeting index
and the notes' transcript sections (word counts only, no text). Log times are
UTC; meeting ids are local time (UTC+1).

## The 06:31 meeting

- Started by ⌥M while typing in another app (autocorrect fixed a word 2 s
  before, typing went on 12 s after), on 0.2.30. That is the umlaut rollover
  fixed in 0.2.31 (`meeting-shortcut-typing-2026-11.md`), not the call or
  in-person detection.
- Stopped from the pill after 41 s. Mic only, no system audio.
- Transcript: one turn of 2 words at 0:40 (live: 2 pieces, 1 with words).
  The no-speech rule (0 words) didn't apply, so a note was written and the
  summary model titled it "meeting without content".

## Every start since 0.2.36 (27.11. 15:38 – 29.11. 08:40)

| Trigger | Starts | Speech | Kept in the list |
|---|---|---|---|
| Call detection (Slack) | 1 | 42 min, 151 pieces with words | yes, a real call |
| In-person auto meeting, listening in | 2 | dropped after 123 s and 206 s (no speech for 30 s) | no, nothing kept |
| In-person auto meeting, not started | many | own voice in 0 of 4 pieces, or sound from Chrome | – |
| Phone | 1 | 7 s, 0 words | no, to the Trash |
| ⌥M (clean press, 0.2.43) | 1 | 7 s, 0 words, stopped from the pill | no, to the Trash |
| Local API (night test `test-pill-click.sh`, not counted) | 1 | nothing recorded: the mic never delivered | yes, as "Nothing was recorded" |

False starts kept since 0.2.36: **0**. Before it, on 26.–27.11., ⌥M starts
while typing left one near-empty note (06:31); the others had 0 words and
went to the Trash.

## Change

- A meeting with fewer than 5 words in total counts as no speech
  (`sokki_engine::MIN_WORDS`): no note, audio to the Trash, the record bar
  says "No speech, nothing saved." The shortest real meeting so far: 49 s,
  about 80 words. A meeting whose transcription failed
  (`PARTS_NOT_TRANSCRIBED`) is never dropped.
- A meeting with no track at all ("Nothing was recorded") goes to the Trash
  at the stop.
- At start, older meetings of both kinds go to the Trash (audio and note;
  Finder can put them back). Kept: meetings named by hand, and notes whose
  transcript lines can't be read back.
- `sokki meeting delete ID`: the app's Delete from the command line.
