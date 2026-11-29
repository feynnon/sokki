# Showing shortcuts (proposed 29 Nov 2026, waiting for Robin's OK)

Robin, 29 Nov 2026: "Ich selber kann mir shortcuts nie merken und finds nice
die immer überall zu sehen, dann denk ich da öfter dran. Aber es soll auch
gut aussehen und nicht nerven." The research behind this rule:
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
3. **One look:** the `Kbd` chip (`src/components/ui/Kbd.tsx`): 18 px high,
   11 px text (`app-tag`), radius 4. Inside a filled button white at 20 %;
   elsewhere a `line-strong` hairline with `ink-2` text. No monospace font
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

## Not decided yet (ideas from the research)

- Holding ⌘ (Linux: Super) for a second shows every shortcut on the
  screen at once (ExposeHK, CHI 2013: more shortcut use, faster, preferred).
- One key ("?") opens the full list (Linear, Slack, Figma, Omarchy's
  Super+K).
