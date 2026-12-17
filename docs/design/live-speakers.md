# Speakers in the live text

Decided 17.12.2026: Robin picked version A of four ("A ist top!"; canvas page
"Offen · Sprecher im Live-Text"). Measurements behind it:
`docs/research/live-speakers-2026-12.md`.

- Each line of the live text starts with its speaker, the way the finished
  transcript names them: the user is their name from the meeting settings
  ("Ich" by default), everyone else "Speaker 2", "Speaker 3" … in the order
  they were first heard. "Speaker" in every language, as the finished note
  writes it, so no name changes when the call ends (17.12.2026). A line
  nobody has named yet shows without a name.
- A name that is still a guess (Sortformer's stream, before a speaker window
  has covered the line) is dimmer and dotted-underlined, with a tooltip
  saying it is a guess. Once a window confirms it, it turns solid.
- A name a window changed lights up for 2.5 s, so the person sees what
  moved; nothing else jumps. At the stop every name is the transcript's.
- Not chosen: a name row at every speaker change like a chat (B), a coloured
  bar per speaker (C), A plus a row "3 von 5 Zeilen sicher" (D).

Code: `src/components/settings/meetings/OwnNotes.tsx` (`LiveName`), test:
`tests/live-speakers.spec.ts`.
