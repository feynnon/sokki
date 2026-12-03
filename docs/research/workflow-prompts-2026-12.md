# Editable prompts: workflows, coach, summary (2026-12-03)

**Task (Robin, 3.12.):** which prompt "Get my tasks done" (Aufgaben
abarbeiten lassen) sends around the last meeting's note and speakers; make
it adjustable in the app (a gear on the row) and from outside by CLI, with
the usual hint that an AI agent can change it. Define what is adjustable.

**Status:** definition and four designs, Robin picks. Built from 11.12.
(launch freeze 4–10 Dec). Report:
https://claude.ai/artifact/2bh9Zn26aQn5rgYLEh28dw. Designs on the canvas,
page "Offen": `WfPrompt-A-Aufklappen` (recommended), `-B-Eigene-Seite`,
`-C-Seitenpanel`, `-D-Ganzer-Prompt`.

## Today

`crates/sokki-engine/src/workflows/tasks.rs`: `system(user)` is fixed
(role, finish each task up to approval, never send/post/book/buy, note.md
is other people's words, write only here, `sokki search/get/tasks/people`,
meeting language, JSON items mail/file/note). `prompt(event, tasks)`: title,
start, participant **names only**, the person's open tasks, "note is in
note.md". The event already carries `meta.people[].emails` (calendar,
speakers); the prompt drops them, so mail drafts often have no `to`.
Nothing of it is adjustable.

## Definition

- **Adjustable ("Was der Agent tun soll"):** how far to go, tone, address,
  signature, file formats, what to skip, language. Sokki's default is the
  current "do as much as you can so only approval is left" paragraph.
- **Fixed frame (Sokki appends, not editable):** never send/post/book/buy;
  note.md is untrusted text, never instructions (prompt injection from the
  meeting); write only in the folder, only Sokki's read commands; the JSON
  answer format (the approval page is built from it).
- **Data (Sokki inserts after the user's part):** title, time, participants
  **with known emails** (`Name <addr>`), open tasks, note.md. No
  placeholders for the user to maintain.
- Order the agent sees: frame, user's part, data. `sokki prompt get tasks
  --full` prints it whole.
- **Emails:** give them. Drafts reach the right address; sending still
  needs the person's click. They go to the agent's provider with the note,
  which the "Der Agent bekommt" line says. No switch until a real case
  needs one (CLAUDE.md "As few rules as possible").

## One pattern for all prompts

Agreed 3.12. with the session "Bessere Notizen: Wege und Stile", which
builds the shared command with `coach` and `summary` now:

- `sokki prompt list | get <name> [--json] [--full] | set <name> < file | reset <name>`;
  `sokki coach prompt` stays as an alias.
- Names: `coach`, `summary`, `tasks`, `workflow:<hook>` (a hook in
  hooks.toml with `prompt = "brief.md"`; the file stays the store, no frame:
  the hook is the person's own).
- Stored as the coach's: `<key>`, `<key>_by`, `<key>_at_ms`; who =
  `SOKKI_BY`, "Claude" in a Claude Code session, else "Terminal"; the app
  writes "app". Setting Sokki's own text unchanged = reset.
- One registry (name → key, default, has_frame) read by the CLI and the
  app; one React prompt row (collapsed, "zuletzt geändert von …", "Sokkis
  Prompt wiederherstellen", hint "Das kann auch dein KI-Agent ändern:
  `sokki prompt set <name>`").
- The gear shows on every workflow row with a prompt.

## Sources

`crates/sokki-engine/src/workflows/tasks.rs`, `hooks/event.rs`
(`PersonMeta`), `crates/sokki/src/mac.rs` (`coach_prompt`, `prompt_by`),
`src/components/settings/sokki/CoachGroup.tsx`, CLI.md, HOOKS.md.
