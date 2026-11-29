# Announcing meeting events (norm, 29 Nov 2026: part decided, part open)

How Sokki tells the person that something happened with a meeting: a call
was found, a calendar meeting is about to start, a call ended, a recording
runs, a meeting held nothing, something failed. Robin, 29 Nov 2026: "ich
glaube hier konvergiert gerade ein Design, was gut ist, das sollte aber auch
entsprechend dokumentiert sein."

What's **decided** below comes from a shipped version or a pick of Robin's.
What's **open** (D1–D5) differs between shipped surfaces; each has four
versions on the design canvas, page "Normen", and a recommendation. Code
changes to align the surfaces come after Robin picks.

Inventory, measurements and sources: `docs/research/meeting-events-2026-11.md`.

## Which event uses which surface (decided)

| Event | Surface | Stays | Source |
|---|---|---|---|
| A call app takes the microphone ("Call in Zoom") | **Meeting card** top right (`meeting/prompt.rs`, `Kind::Started`) | 45 s, then counts as "Nicht jetzt" | Shipped 0.2.30; Sokki icon and name since 0.2.35 (Robin 27.11.: "Da muss unbedingt unser Icon rein, und sokki mit Namen, sonst checkt man das nicht!") |
| A calendar meeting starts in a minute | **Meeting row** top right (`meeting/reminder.rs`) | From 60 s before the start until the meeting ends, or a click | Design 1N, Robin's pick 29.11.; ships in 0.2.51 |
| The call ended while Sokki records ("Aufnahme beenden?") | **Meeting card** top right (`Kind::Ended`) | 20 s, then stops | Shipped 0.2.30 (`docs/research/call-prompt-and-call-end-2026-11.md`) |
| A meeting started by itself (Auto-Start) | **Meeting row** top right (`Kind::AutoStarted`) | 20 s (`auto::CARD_S`) | Canvas M2.2, shipped |
| A meeting records | **Recording pill** top centre (`meeting/indicator.rs`) | The whole recording | Shipped; glass under a dark veil since Robin 20.11.: "man sieht gar nichts" with Liquid Glass |
| Live transcript while recording | In the window's reader, newest line at the bottom, follows like a chat | While recording | Robin 27.11., "1 · Nebeneinander" (MEETINGS.md, Own notes) |
| A meeting held no speech and was dropped | Footer status "Keine Sprache, nichts gespeichert." | 20 s (`NO_SPEECH_SHOWN_MS`) | Shipped 0.2.45 (`736d1221`); open: D5 |
| The note is ready, notes were mailed, a chat post failed | macOS banner under Sokki's name (`meeting/notify_macos.rs`) | macOS decides | Shipped; Apple's notification centre so people can turn it off per app |
| Start or stop failed | Error notice: toast in the window, tray, footer (`notices::raise`) | Toast times out; the notice stays until cleared or dismissed | AGENTS.md "Error notices" |

Rule of thumb: a **question** that only makes sense now (record this call?
keep recording?) gets a Sokki surface top right with buttons. A **result**
that can wait (note ready, mail sent) gets a macOS banner, which people can
silence per app (Apple HIG Notifications: "Provide concise, informative
notifications"). A **failure** goes through `notices::raise`, never a new
popup (AGENTS.md).

## Position, size and window type (decided)

- **Top right, 16 px from the screen's right edge, 40 px from the top**
  (just under the menu bar), on the screen with the mouse pointer. That's
  where macOS puts its own banners, so the eye already looks there.
  Source: `prompt.rs` and `reminder.rs` `position()`.
- **The recording pill alone sits top centre**: it stays the whole meeting
  and must not cover the top right, where questions come.
- **Window:** no frame, transparent, always on top, on every Space, not in
  the Dock or ⌘-Tab, `focused(false)`, `accept_first_mouse(true)`: a click
  works at once even though Sokki isn't the active app. Never steals focus;
  the person keeps typing in Zoom or Mail. Source: `prompt.rs` `show()`.
- **Several at once** stack downwards with 8 px between rows
  (`reminder.rs`, `ROW_GAP`).
- **Test mode** builds the window hidden (`SOKKI_TEST_MIC`); no test puts a
  window on Robin's screen (CLAUDE.md).

## Anatomy (converging; D1 and D2 are open)

The calendar row (1N) and the Auto-Start row (M2.2) already share one form.
It's the recommended form for every question top right:

1. **The Sokki mark** on the left (`SokkiMark`, 18 px), never an invented
   icon (Robin 27.11.: the real logo only).
2. **A title line**, at most two short lines: what happened, in the
   person's words. "Call in Zoom", "10:00 – 10:30 · Wochenplanung".
3. **One primary button** (filled, `#3567CC`, 30 px high, radius 8,
   at least 104 px wide) that does the likely thing. Its key in a `Kbd`
   chip once the key works there (`shortcuts.md`; D4).
4. **A gear** (24 px, ghost) to the switch that turns this kind of event
   off, in Settings (reminder since 0.2.51). The person stops an annoyance
   where it shows up.
5. **An X on hover** over the top left corner, 20 px, like a macOS
   banner. Closing is "no" and records nothing.

Row: 400 × 56 (reminder) or 345 × 52 (Auto-Start), radius 14, background
`rgba(58,59,64,.96)` with a 14 % white hairline. The call card (360 × 148,
two buttons, sender line with the app icon and "Sokki · jetzt") is the
older form; whether it joins the row is D1.

## Timing (partly decided; D3 is open)

- **Appears at once** when the event happens; the window is built off the
  main thread, so nothing waits for it (CLAUDE.md "Every action feels instant").
- **A question that has a default answers itself**: no answer to "Call in
  Zoom" is "Nicht jetzt" after 45 s; no answer to "Aufnahme beenden?" is
  "Beenden" after 20 s. A stop is the dangerous default, so it waits
  the longest a person needs to see and reach it (WCAG 2.2.1 asks for at
  least 20 s to extend a time limit).
- **A reminder stays as long as it's true**: until the meeting ends.
- **Hover keeps it** (open, D3): no surface does this yet. WCAG 2.2.1:
  "Let users turn off, adjust, or extend time limits."

## Staying out of the way (decided)

- Never takes focus, never comes in front of the window the person types in
  (`focused(false)`).
- No sound, no bounce in the Dock.
- One surface per event; a newer one replaces the older of the same kind
  (`prompt.rs` bumps `round`, so a late click can't answer the next
  question).
- While Sokki records, no reminder for another meeting (`reminder.rs`,
  `wanted`): the person is in one.
- Apple HIG Alerts: "Use alerts sparingly … they interrupt the current
  task." Sokki uses no modal alert for meeting events.

## Wording (decided)

Brand voice: every word counts (memory `sokki-brand-voice`).

- Title says what happened, not that Sokki noticed: "Call in Zoom", not
  "Zoom meeting started" or "Sokki hat einen Call erkannt" (canvas
  Prompt-Sokki-1, 0.2.35).
- Buttons say the result in one or two words: "Aufnehmen", "Beenden",
  "Weiter aufnehmen", "Zoom" (the button joins Zoom). No "OK", no app name
  in a button (Apple HIG Notifications: "Don't include your app name … in
  the button label").
- One hint line only when it changes what the person does: "Sag allen, dass
  du aufnimmst."
- Du, present tense, no exclamation marks.
- Same verb for the same act everywhere: "Beenden" (card, footer) and
  "Aufnahme beenden" (the pill's stop tooltip) are shipped; the older
  canvas designs still say "Stoppen" and "Aufnahme stoppen?". New designs
  use "Beenden".

## Open decisions (canvas page "Normen")

Each has four full-screen versions with the real logo and the Sokki window
behind; the recommendation is marked.

| | Where the shipped surfaces differ | Recommended |
|---|---|---|
| D1 | **Form.** Call card 360 × 148, two buttons, no X, no gear vs. reminder and Auto-Start rows 400 × 56, one button, X, gear. Popup-Klein 1–4 (still waiting) are older tries at this. | **A:** every question is a row: call row "Call in Zoom · Aufnehmen", X = Nicht jetzt, screen switch behind the gear's menu. |
| D2 | **Mark.** Call card: app icon picture + "Sokki" + "jetzt" (Robin 27.11. wanted icon and name). Rows: bare `SokkiMark`, no name. | **B:** the mark plus a small "Sokki" before the title on every row. Keeps Robin's 27.11. ask and the 1N form. |
| D3 | **Timing shown or not.** The call card stops after 20 s and doesn't say so; the reminder shows a bar for the meeting's time; nothing pauses on hover. | **D:** a thin bar runs down for every self-answering question, and hover stops it. |
| D4 | **Key on the primary.** No meeting surface shows a key; ⌥M starts a meeting but doesn't answer a card. | **A:** ⌥M answers the top-right question ("Aufnehmen ⌥M", "Zoom ⌥M"); the chip shows only once the code does it. |
| D5 | **Where "nothing saved" shows.** Footer text, seen only with the window open. | **D:** the recording pill says it for 4 s after Stop, where the eye is. |
