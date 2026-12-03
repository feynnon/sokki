# Launch watch: comments and crashes on launch days (Dec 2026)

**Task (3 Dec 2026, from the CEO session, card `launch-watch`):** no comment
and no bug from the launch days (Show HN 8 Dec, Product Hunt 10 Dec) is left
behind. Every comment gets a reply draft within 2 h; every crash is fixed or
named the same day. Robin posts every reply himself; the watch never posts.

## How it works

- `scripts/launch-watch.py poll` collects what's new since the last run:
  Hacker News comments of the Show HN thread (Algolia items API; thread id
  from `--hn`, else the newest Show HN mentioning Sokki), new GitHub issues
  and issue comments on feynnon/sokki (`gh`, not the owner's), and PostHog
  crashes of the last 24 h grouped by `place` (personal key in
  `~/.config/posthog/personal.key`). State (seen ids, first-seen time, known
  crash places) lives in `~/.local/state/sokki-launch-watch/state.json`,
  outside the repo, since comments are other people's words.
- Product Hunt comes from the Product Hunt connector (`list_my_launches`,
  `list_comments`), read by the scheduled task itself.
- A scheduled T3 task runs hourly from 8 Dec 06:00 to 11 Dec 23:00 (Berlin):
  drafts a reply per new comment, sends bugs and new crash places to the
  release manager at once, and writes everything to the approval page, a
  Claude artifact with a database (collection `items`, doc `meta/status`).
  Page source: `docs/launch-watch-page.html`. Robin approves with one click
  ("Freigeben" copies the text), or asks for a change; the next run rewrites.
- GitHub Discussions are off on the repo (3 Dec), so only issues are read.

## Limits

- Crash events reach PostHog with the next daily usage report, so a crash
  can show up to a day late, and only from installs with "Help improve" on.
- The crash `place` can point at a line that can't panic in the tagged
  source (3 Dec: `settings.rs` lines from one install across 0.2.60–0.2.107);
  test builds report the release's version. Check the place against the
  build before chasing it.

## Dry run (3 Dec 2026)

On an older Show HN of a similar local meeting-notes app (11 Nov 2026, 52
top-level comments): 16 substantive comments drafted as if posted under
Sokki's thread, all within the run (16/16 under 2 h). Claims came only from
sokki.org/facts, README.md and `summary-mixups-2026-12.md`. Found on the way:
one comparison question names a competitor called "Muesli", the same name as
Sokki's dictation cleanup; the meeting-chat recording notice
(`chat_notice_enabled`) is off by default, which two consent questions touch.

Sources: https://hn.algolia.com/api (items, search_by_date),
PostHog HogQL query API (`/api/projects/367071/query/`).
