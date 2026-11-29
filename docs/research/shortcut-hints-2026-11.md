# Shortcut hints: how other tools show them (29 Nov 2026)

**Task given:** Robin asked how Sokki should show keyboard shortcuts on
buttons ("button hints"), with research into how other tools do it, also
to work well under Omarchy (Linux). Desk research, no measurements. The rule
that came out of it: `docs/design/shortcuts.md`.

## Sokki today (fake app, 29 Nov)

Four styles, no written rule: "⌥M" as grey 12 px monospace text next to
"Meeting starten"; "⌘O" the same in the record menu (reads as "⌘0");
raised purple keycaps in onboarding (`Keycaps`); grey key boxes on the
overview (`ShortcutKeys`). On Linux, Super showed as "⊞".

## Tools

| Tool | Where hints show | Source |
|---|---|---|
| Raycast | primary action "↵" and "Actions ⌘K" always in the bottom bar; shortcut on the right of every action | manual.raycast.com/action-panel |
| Superhuman | hover on icons, right side of the command menu; the menu "teaches you the keyboard shortcut" | help.superhuman.com (via search excerpt), blog.superhuman.com |
| Linear | tooltips (held modifiers light up), "?" opens the full list | linear.app/changelog/2021-03-25-keyboard-shortcuts-help |
| Figma | hover; ⌃⇧? panel marks shortcuts you have used | help.figma.com/hc/en-us/articles/360040328653 |
| Slack | ⌘/ list; Ctrl+1… under the sidebar icons | slack.com/help/articles/201374536 |
| GitHub | ⌘K palette, "?" help | docs.github.com/en/get-started/accessibility/github-command-palette |
| Omarchy | Super+K lists every binding as "SUPER + Q → action", words with "+" | learn.omacom.io/2/the-omarchy-manual/53/hotkeys, github.com/basecamp/omarchy bin/omarchy-menu-keybindings |

## Platform guidance

- Apple HIG: modifier order ⌃⌥⇧⌘; shortcuts only for frequent commands;
  Esc cancels. developer.apple.com/design/human-interface-guidelines/keyboards
- GNOME HIG: text with "+" ("Shift+Ctrl+Z"), Super reserved for the system.
  developer.gnome.org/hig/guidelines/keyboard.html
- Microsoft Fluent: shortcut in the tooltip ("Copy (Ctrl+C)") or menu
  text. learn.microsoft.com/en-us/windows/apps/design/input/keyboard-accelerators

## Design systems

- GitHub Primer `KeybindingHint`: only for shortcuts that work in context;
  trailing visual in a Button, `onPrimary` variant inside primary buttons;
  ⌘ on Mac, Ctrl elsewhere. primer.style/product/components/keybinding-hint
- shadcn/ui `Kbd`: inside Button, Tooltip, input. ui.shadcn.com/docs/components/kbd
- Adobe Spectrum: keyboard slot at the end of menu items.

## Evidence

- Grossman et al., CHI 2007: shortcuts shown in menus are "commonly
  ignored"; hotkey use 28.9 % (control) vs 66.6 % (audio feedback) vs
  72.8 % (menu disabled). www.dgp.toronto.edu/~ravin/papers/chi2007_learninghotkeys.pdf
- ExposeHK, Malacria et al., CHI 2013: holding a modifier overlays the
  shortcuts on the controls; more use, faster, preferred (abstract only).
  hal.archives-ouvertes.fr/hal-01894253
- NN/g: common shortcuts visible but styled so novices can ignore them;
  cheat sheets are "not very discoverable". www.nngroup.com/articles/ui-accelerators/

## Not verified

Apple's Return glyph from text (images only; ↩ is the usual convention),
Linear's hover delay, whether Superhuman's hints fade, tooltip shortcuts in
Notion, Arc, VS Code.

## Designs not picked (removed from the canvas, 29 Nov 2026)

Robin picked A (key as a chip inside the button), 29 Nov 2026; the rule is `docs/design/shortcuts.md`.

Not picked: B (key quietly beside the button), C (action bar at the bottom, Raycast-style), D (form with a sentence, key only in the tooltip).
