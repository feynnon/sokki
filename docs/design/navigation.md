# Navigation

Decided 07.12.2026 (Robin: "Wann immer ein klick von A nach B navigiert:
Breadcrumbs um zurück zu kommen zur vorpage").

- A click that takes the person from one page to another puts breadcrumbs on
  top of the new page. Each step before the current one is a link back.
- The crumbs name the way the person came: from a meeting's notes to the
  summary prompt it reads "‹meeting title› › Meeting-Zusammenfassung".

Where the shipped UI stands (08.12.2026): Einstellungen's own pages have
breadcrumbs: the prompts (`src/components/settings/prompts/PromptPage.tsx`,
"Einstellungen › Prompts › …"), Personen, Wörterbuch and the list of
prompts (`SettingsCrumbs` in `src/components/settings/sokki/settingsPages.tsx`).
Personen opened from a person's card reads "‹meeting title› › Personen".
Other pages reached by a click don't yet; a change to one adds them.

Einstellungen's own sidebar (Leiste 1, Robin 08.12.2026, "ok passt"): every
entry looks the same, an icon and a word, whether it scrolls the long page
or opens a page of its own (Robin: "the visual difference between Personen
and the other items: Why? All the same, no?"). The icons are lucide's, the
same as in Sokki's sidebar where they mean the same thing.
