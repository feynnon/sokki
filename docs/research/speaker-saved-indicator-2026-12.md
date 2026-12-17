# "Gespeichert" in "Sprecher bearbeiten" (17 Dec 2026)

**Task.** Robin (17 Dec 2026, on 0.2.164): "when editing a speaker, an
indication that this was "saved" would be nice". The edit view saved as you
went but never said so; the addresses were only saved when the view closed.

**Versions shown** (canvas page "Offen · Sprecher: Gespeichert-Anzeige",
each the real edit view from the fake app, saved and failed;
`tests/speaker-saved-versions.spec.ts`, `DESIGN=1`):

- A · "Gespeichert ✓" at the field that changed, fading after 2 s;
  failed: "Nicht gespeichert · Nochmal" stays there. **Picked** (Robin:
  "A, top!").
- B · in the card's head ("Mara Lind · gespeichert"). Dropped: far from
  the field, and it hides "gilt überall, in 4 Meetings".
- C · the field turns green for a moment. Dropped: only works for text
  fields, not for the boxes and tags.
- D · a check on the back button. Dropped: says nothing about *what* was
  saved; the failure needs its own line anyway.

**What was built.** The mark appears only after Sokki answered (no
optimistic mark); the addresses are now saved when the focus leaves them
or on ×, not only on close; boxes and tags as before, at once. A failure
shows at the field instead of a notice; once the view is gone, a failure
is a notice as before. The name is still saved on close: a new name renames
the person everywhere and closes the card, so there is no field left to
mark. Tests: `tests/speaker-card.spec.ts` ("Gespeichert ✓ …", "Nicht
gespeichert · Nochmal …").

Sources: Robin's request and pick in the session chat; norms
`docs/design/disappearing.md` (hover stops the timer), `fix-in-place.md`.
