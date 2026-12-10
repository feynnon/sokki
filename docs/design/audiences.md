# Business users and techies alike

Decided 10 Dec 2026. Robin, on what the Workflows panel shows after
"+ Neuer Workflow" (docs/research/workflow-builder-2026-12.md):

> "Das Wann ist gut für techies und business bros alike. Das Was ist nur für
> techies geeignet. Bitte auch business user enablen. -> gilt generell für
> Sokki, bitte in design guide hinterlegen, als requirement"

Sokki has two kinds of users: people who live in the terminal, and people
who don't (sales, consulting, management). Every surface works for both. The
power stays; the way in is plain.

## Rules

1. **Outcome first, mechanism second.** Say what happens in the person's
   words ("Schickt dir die Liste als Mail", "Montags, 5:00"). The technical
   form (the command, the cron line, the file, the API) comes after it:
   smaller, muted, beside it or behind one click ("Code ansehen").
2. **Every technical term has a plain twin on screen.** No `cron`, `hook`,
   `stdin`, `JSON`, `CLI` on its own; "0 5 * * mon" only next to
   "Montags, 5:00". A word a business user wouldn't say in a meeting is never
   a heading or a button.
3. **Examples from both worlds.** Where a surface gives examples, at least one
   is a business task (a mail to the customers, the note into the CRM, a post
   in Slack), not only `gh` or `curl`.
4. **Never hide the power.** Plain language is the way in, not a limit. The
   code, the prompt and the raw config stay one click away, and the plain line
   says that more is possible ("Technisch geht alles, was im Terminal läuft").
5. **Exact names still count.** This doesn't soften `copy.md`: name the exact
   model and product ("Claude Opus 5.5", "Apple Mail"). Plain means
   everyday words, not vague ones.

## Example

The "WAS" box in "Neuer Workflow" (canvas board
`Workflow-Neu-1-Wann-Was`):

- First, in full size: "Sag es in deinen Worten: eine Mail an die Kunden, die
  Zusammenfassung in Slack, die Notiz ins CRM oder in den Team-Ordner.
  Claude Code baut es."
- Below, muted: "Technisch geht alles, was im Terminal läuft: Skripte,
  API-Aufrufe, CLIs wie gh oder curl, Sprachmodelle. Das Meeting kommt als
  JSON mit."
- In the picture of a finished workflow, each step is a sentence ("Sortiert
  sie nach Dringlichkeit, mit Claude Opus 5.5") with its command small on the
  right (`claude -p`).
