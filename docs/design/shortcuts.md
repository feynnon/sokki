# Showing shortcuts (decided 29 Nov 2026)

Robin picked version A, the `Kbd` chip in the button, on 29 Nov 2026 (canvas
"Tasten-Hinweise", card "Neuer Name" A–D). His words that day: "Ich selber
kann mir shortcuts nie merken und finds nice die immer überall zu sehen,
dann denk ich da öfter dran. Aber es soll auch gut aussehen und nicht
nerven." And on the dictionary's "Hinzufügen ↩": "sonst checke ich das
nicht, dass ich enter drücken muss." The research behind this rule:
`docs/research/shortcut-hints-2026-11.md`.

## The rule

1. **Always visible, where the action is.** An action that has a shortcut
   shows it on the action itself, not only in a tooltip. Hints in a
   separate cheat sheet are rarely found (NN/g).
2. **Three places, nowhere else:**
   - in the **primary button** of a card, sheet or bar, after its label
     ("Anlegen ↩", "Meeting starten ⌥M");
   - on the right of a **menu row** ("Datei transkribieren … ⌘O");
   - in the **tooltip** of an icon button ("Kopieren (⌘C)").
   Secondary buttons and plain text get none; a card has at most one hint.
   **Exception:** a floating pill with no menu may show the key on every
   button (rule 7).
3. **One look:** the `Kbd` chip (`src/components/ui/Kbd.tsx`): 18 px high,
   11 px text (`app-tag`), radius 4. Inside a filled button black at 20 %
   with white text (was white at 20 %, 3.6:1; changed 1 Dec 2026 for
   `contrast.md`, 7:1 now); elsewhere a `line-strong` hairline with `ink-2` text. No monospace font
   and no bare grey text (in mono, "⌘O" read as "⌘0").
4. **The platform's spelling:**
   - macOS: the glyphs in Apple's order ⌃ ⌥ ⇧ ⌘, then the key: "⌥M", "⇧⌘K";
     Return as "↩" (text presentation, never the emoji), Escape as "esc".
   - Linux (Omarchy, GNOME): words joined by "+": "Ctrl+K", "Super+M",
     "Enter", "Esc". Super is "Super", never "⊞" (Omarchy's Super+K list,
     GNOME HIG). `keycapLabels` and `useKeyNames` do this.
5. **Only what works right now.** A hint is shown only when its key does
   that action in that place (GitHub Primer).
6. **Few shortcuts.** A new shortcut only for an action people do often
   (Apple HIG); Esc closes, Return confirms, everywhere.
7. **A floating pill with no menu may show the key on every button.** A
   pill (the dictation overlay, the word pill) has no menu bar row and no
   tooltip people can reach while they type in another app, so a key not
   shown on its button can't be found at all. Each button there may carry
   its key; still at most one key per button, and only keys that work while
   the pill shows (rule 5). Source: shipped in 0.2.48, the word pill's
   "Hinzufügen ⌃⌥W" and "Bearbeiten … ⌃⌥E" (`src/overlay/RecordingOverlay.tsx`).

## Shipped UI against the rule (29 Nov 2026, `meetings` fbfa86bf)

| Place | What it shows | Verdict |
|---|---|---|
| Footer, "Meeting starten ⌥M" (`src/components/RecordBar.tsx`) | `Kbd onFill` in the primary button | Follows the rule. Its tooltip repeats "Meeting starten ⌥M"; harmless, but rule 2 keeps tooltips for icon buttons, so it can go. |
| Record menu, "Datei transkribieren … ⌘O" (`RecordBar.tsx`) | `Kbd` on the right of the menu row; ⌘O works anywhere in the window | Follows the rule. |
| Word pill, "Hinzufügen ⌃⌥W", "Bearbeiten … ⌃⌥E" (`RecordingOverlay.tsx`) | Key on the primary and the secondary button | Allowed by rule 7. Breaks rule 3 and 4 in a small way: its own `<kbd class="wkb">` copies the chip's size instead of using `Kbd`, and the glyphs are written in by hand ("⌃⌥W"), so a Linux pill would show Mac glyphs. Today the pill is macOS-only (`learn_words.rs`), so nobody sees it yet. |
| Calendar reminder row, "Zoom ⌥M" / "Aufnehmen ⌥M" (`src/meeting-prompt/main.tsx`) | Chip in the first row's button | Follows the rule since 30 Nov 2026: ⌥M presses that button (`meeting-events.md`, D4). The page has no Tailwind, so the chip is a CSS copy of `Kbd onFill` (`.row-kbd`). |
| Call row, "Aufnehmen ⌥M"; call ended, "Beenden" / "Weiter aufnehmen" (`main.tsx`) | Chip on the call's button; none on "Call beendet" | Follows the rule: ⌥M records the call; on "Call beendet" it presses the secondary "Beenden", which gets no chip (rule 2). |
| Wörterbuch, "Hinzufügen ↩" (`src/components/settings/sokki/VocabularyPage.tsx`) | `Kbd onFill` in the button next to the field; Return adds | Follows the rule. |
| Speaker card, "Anlegen ↩" (`src/components/settings/meetings/SpeakerChips.tsx`) | `Kbd onFill` in the primary button | Follows the rule. |
| Sidebar, "Notizen ⇧⌘N" (`src/components/Sidebar.tsx`, 2 Dec 2026) | `Kbd` on the right of the row, like "Suchen ⌘K"; ⇧⌘N works anywhere in the window and leads back too | Follows the rule (Eingang A, Robin 2 Dec 2026). On Windows and Linux the chip reads "Ctrl+Shift+N" and cut "Notizen" to "N…", so the sidebar is 24 px wider there (216 instead of 192 px, 10 Dec 2026); the Mac keeps 192 px. |
| Notes space, "⌘K" top right, "Neue Notiz ⌘N" when no note is open (`src/components/notes-space/NotesSpace.tsx`) | `Kbd` as the search button; `Kbd onFill` in the primary button; icon buttons carry the key in their tooltip ("Neue Notiz (⌘N)") | Follows the rule. Inside the space ⌘K opens the space's own switcher, not Sokki's search. |
| Onboarding (`Keycaps`), overview (`ShortcutKeys` in `Overview.tsx`) | Large keycaps that teach the dictation key | Not a hint on an action but the thing being taught; outside this rule. Robin hasn't been asked whether they should look like `Kbd`. |

## Not decided yet (ideas from the research)

- Holding ⌘ (Linux: Super) for a second shows every shortcut on the
  screen at once (ExposeHK, CHI 2013: more shortcut use, faster, preferred).
- One key ("?") opens the full list (Linear, Slack, Figma, Omarchy's
  Super+K).
