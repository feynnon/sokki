# People tags & domain-based internal/external indexing

- **Date:** 2026-12-02
- **Task:** Research how meeting notetakers and lightweight CRMs handle people grouping/tagging and automatic internal/external classification, and design native people tags for Sokki (`VoiceProfile`, hooks, Markdown frontmatter, SQLite index, CLI, and UI).

## How other tools do it

| Tool | Internal / external detection | People grouping / tagging | Automation & routing | Sources |
|---|---|---|---|---|
| **Circleback** | Distinguishes workspace invitees (internal) vs. external invitees automatically. | Free tags + participant/domain filters. | Automations trigger on tags, participants, invitee emails, or invitee email domains (AND/OR). | [meetingnotesguide.com](https://meetingnotesguide.com/share-ai-meeting-summaries-with-your-team), [meetingnotesreview.com](https://meetingnotesreview.com/granola-vs-fathom) |
| **Attio** | Auto-derives internal domains from connected mailboxes & workspace members. **Explicitly excludes public/freemail domains** (`gmail.com`, `outlook.com`, etc.) so personal addresses never mark everyone as internal. Admins can add extra internal domains. | Custom multi-select attributes & lists on People/Companies; companies auto-linked by domain. | Syncs email/calendar automatically; filters & views by attribute/domain. | [attio.com/help (privacy & domains)](https://attio.com/help/reference/how-to-guides/manage-email-and-calendar-privacy-across-your-workspace), [attio.com/help (standard objects)](https://attio.com/help/reference/managing-your-data/objects/manage-standard-objects) |
| **Fathom / Otter** | Compares attendee email domains against the user's company domain to split internal-only calls from external calls. | Relies on external CRM records (HubSpot/Salesforce) matched by primary email. | Internal-only calls are skipped by CRM sync; calls with ≥1 external guest sync. | [whichnotetaker.com](https://whichnotetaker.com/ai-note-taker-hubspot-salesforce) |
| **Granola** | Workspace-scoped sharing ("only my company" vs. external link); requires Google Workspace / M365 for domain-based CRM matching. | Folders/Spaces on notes rather than person-level tags. | Folder-level auto-sync to HubSpot/Attio/Zapier matched by attendee email. | [granola.ai/blog](https://www.granola.ai/blog/meeting-notes-action-items-to-crm) |
| **Mesh (formerly Clay)** | Auto-builds contact profiles from connected mail/calendar. | Static **Groups** (for batch actions/lists) + inline **#Tags**; roadmap converges both into one lightweight tag/group primitive. | Search & reconnect cadences by group/tag. | [library.clay.earth](https://library.clay.earth/hc/en-us/articles/11002591831963-Organizing-Clay-with-Groups-and-Tags), [betterpal.app](https://betterpal.app/learn/clay-alternative) |

## Key takeaways for Sokki

1. **One flat primitive (`tags`) beats separate Groups + Tags:** Mesh/Clay noted that splitting static Groups and free Tags causes confusion and is converging them. A flat `tags: Vec<String>` on `VoiceProfile` covers both groups (`customer`, `partner`, `team`) and qualifiers (`vip`, `investor`).
2. **Freemail safeguard is mandatory for auto `internal`:** Following Attio's rule, auto-deriving internal domains from connected accounts (`gmail_address`, `google_calendars`, user's own profile emails) must ignore public/freemail providers (`gmail.com`, `outlook.com`, `icloud.com`, `gmx.de`, `web.de`, `proton.me`, etc.). Extra domains can always be added explicitly via `meetings.internal_domains`.
3. **Manual override beats auto-derivation:** If a user explicitly tags a person `internal` (e.g. a contractor using a personal address) or `external`, the manual tag takes precedence over domain inference.
4. **First-class hook & index support:**
   - `VoiceProfile.tags: Vec<String>` (normalized lowercase, preserved on profile merge).
   - Hook payload (`v: 1`, additive): `meta.tags: Vec<String>` (union of participant effective tags) and `meta.people: Vec<PersonMeta>` (`{name, emails, tags}`), plus `match = { tag = "customer" }` in `hooks.toml`.
   - Markdown frontmatter: `tags: [meeting, ...]` includes meeting-level participant tags so Obsidian and downstream tools see `#customer` / `#external` immediately.
   - SQLite index (`SCHEMA = 5`): `person_tags(person_id, tag, source)` table + `meeting_tags` view, queryable via `sokki sql` and `--tag` on `sokki people|meetings|search|tasks|decisions`, plus `sokki tag` / `sokki untag`.

## Domain-wide tags (Robin, 2026-12-02)

Request: tagging one person (a free tag, or "internal" by hand) should offer
to apply it to the whole email domain, with a Yes / No question.

- Today: only "internal" works per domain (own accounts' domains plus
  `meetings.internal_domains`). A hand-set tag stays on that one person.
- Design (canvas, page "Offen", boards `Tags-A`–`Tags-D`, frame 3): after
  the first tag on a person, Sokki asks once per domain and tag "for all
  @domain?" and shows who it would affect. Yes: the tag holds for the
  domain, new people included; for "internal" the domain joins the own
  domains. No: Sokki doesn't ask again for that domain and tag. Freemail
  domains (`FREEMAIL_DOMAINS`) never ask.
- Backend still to build with the chosen UI: domain tags in settings
  (`domain -> tags`), merged in `effective_tags`, and a remembered "no".

## Built: design B (Robin, 2026-12-02)

Robin picked B ("Tag-Zeile, Domain-Tag gestrichelt, Filter oben") plus the
domain question, and asked that meetings inherit their participants' tags
("hilft beim Indexing").

- Dropped: A (one text field, the card only shows tags: tagging after a
  call means switching pages), C (list grouped by tag with one-click pills:
  a person with several tags sits in one group only), D (separate
  Auto/Intern/Extern switch and a domain bar: two controls for one idea).
- Built: `TagRules` in `meeting_core::tags` (own domains + `domain_tags`,
  `person_tags` with source `auto`/`manual`/`domain`, `domain_to_ask`,
  `meeting_tags`). Settings `meetings.domain_tags` and
  `meetings.domain_tags_declined`. The index stores each person's tags with
  their source; `meeting_tags` and `--tag` give a meeting every
  participant's tags. Hooks get `meta.tags`/`meta.people`; the note's
  frontmatter gets the same tags before `meeting.note_ready` /
  `meeting.speakers_named`, and all notes are re-tagged in the background
  after a tag change.
- The question is asked once per domain and tag, never for freemail, never
  for `external`, and for an own domain only about `internal` (a colleague's
  tag isn't for the whole company).
- Tests: `meeting-core` tags tests, `sokki-index`
  `meetings_inherit_their_participants_tags`, Playwright
  `tests/people-tags.spec.ts` (fake app, invented people).
