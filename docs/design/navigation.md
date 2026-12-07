# Navigation

Decided 07.12.2026 (Robin: "Wann immer ein klick von A nach B navigiert:
Breadcrumbs um zurück zu kommen zur vorpage").

- A click that takes the person from one page to another puts breadcrumbs on
  top of the new page. Each step before the current one is a link back.
- The crumbs name the way the person came: from a meeting's notes to the
  summary prompt it reads "‹meeting title› › Meeting-Zusammenfassung".

Where the shipped UI stands (07.12.2026): the prompt pages
(`src/components/settings/prompts/PromptPage.tsx`) have breadcrumbs. Other
pages reached by a click don't yet; a change to one adds them.
