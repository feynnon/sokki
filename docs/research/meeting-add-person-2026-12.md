# Adding someone who said nothing to a meeting (2026-12-04)

**Task (Robin, 4 Dec 2026):** in a Google Meet call someone was brought
in unplanned; they weren't in the invite and said almost nothing, so they
showed as no speaker. Robin wanted a small way to add them in the
meeting's view. Design, then build.

**Where they land:** a list of their own on the meeting
(`MeetingRecord.present`), not the speakers: they have no lines and no
voice, so adding them as a speaker would put an empty speaker into the
transcript, the voice offer and the coach. Downstream they count as
participants: note frontmatter (index, tags, workflows, hooks) and the
notes mail. The summary isn't rewritten: they said nothing.

**Four designs** (photographed from the fake app, made-up names):

| | Design | Result |
|---|---|---|
| A | "+ Person" chip at the end of the speakers; the speaker card's look | **Picked** (Robin: "top, A rein so") |
| B | A second row "Auch dabei" under a labelled "Sprechen" row | Dropped: one more row in every meeting, for a rare case |
| C | "3 dabei ▾" in the meta line opens a list of everyone, invitees to tick | Dropped: more power (tick invitees) but hidden away |
| D | "Person hinzufügen …" in the ⋯ menu, then a small window | Dropped: nobody finds it there |

Design spec: `DESIGN=1 bunx playwright test tests/add-person-versions.spec.ts`.
