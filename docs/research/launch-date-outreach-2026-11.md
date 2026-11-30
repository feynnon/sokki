# Launch date and creator outreach (2026-11-30)

**Task** (Robin, 30.11. 13:50): "ich glaube der markt ist heiß für alternativen. Wir sollten echt ASAP releasen." Find the earliest realistic launch date, list what still blocks it, and build an outreach list of creators who post about Wispr Flow, Handy, Superwhisper or Granola alternatives. The trigger was a German LinkedIn post that rated Handy 10/10 as a free Wispr Flow alternative.

The contact list with names and DM drafts is private. It is in the vault (`Sokki/Launch-Outreach.md`), not here.

## What blocks a launch (state on meetings 0ad9a8b7, 0.2.65 released)

| Item | State | Effort | Blocks 8.12.? |
|---|---|---|---|
| Phone-link security fixes (review 26.11.: 1 HIGH, 4 MEDIUM) | Nothing merged yet. Phone link is off by default and the Android app isn't public, so this only touches people who turn it on. Still, a Show HN reader can read `crates/sokki-link/src/lib.rs` (`MAX_BODY` = 1 GB before the pairing check) and the 0644 `phone_link.json` | one agent, 1–2 days with tests | yes: fix HIGH and MEDIUM 2, 3 and 5 before the launch |
| Demo video (30–45 s) | README still shows the hero image placeholder | one agent, ½–1 day (test call with made-up people) | it's a hard condition in the launch checklist; HN works without it, PH doesn't |
| Positioning ("Everything you say and type, on your Mac." / "Local, free, open source.") | Not yet in README (still "Dictation and meeting notes, on your Mac.") or website (still "Every word. Yours.") | ½ day plus Robin's OK | yes, cheap |
| Tester round | Text ready (`reports/Launch/06 Communities.md`), planned Tue 1.12., fixes by Mon 7.12. | Robin posts it (5 min); a week of use | sets the date: 8.12. is the earliest that has a week of testers |
| First impression (KNOWN_ISSUES) | R16 summaries mix up topics and owners on 20-minute calls (open). The notes-to-all mail waits on Google's verification (3–5 workdays, up to 8 weeks), so launch texts drop the [MAIL] parts | – | no, but name R16 honestly if asked |
| Payments | `SPONSORS_LIVE = false`; sokki.org/sponsor says "opens soon". Ko-fi and GitHub Sponsors wait on Robin's accounts, bank details and tax form | Robin, 30 min; the GitHub review takes a few days | no; texts drop [SPONSOR], or Ko-fi goes live first |
| Public repo | Public, homepage sokki.org, notarized releases, Homebrew cask, Handy credit in the README header. 2 stars | – | no |

Also found: `CONFIG.md` says `dictation_cleanup_enabled` is off by default, but `settings.rs` has it on since schema 10 (26.11.). Regenerate it with `scripts/gen_config_docs.py`.

## Recommendation: keep Tue 8.12.

- Every blocker fits into 1–4 Dec if the security agent, the video and the positioning start today. Everything after that is buffer.
- An earlier date (Thu 3.12.) would skip the tester week, and a first HN impression can't be repeated. Robin wants the app to "schnurren" first.
- HN: Tuesday to Thursday mornings US time are the usual best slots. Tue 8.12. 15:00 CET is 9:00 New York, already in the plan. PH Thu 10.12. 9:01 CET is 0:01 San Francisco, the start of the PH day.
- If the conditions aren't met on Thu 3.12., the fallback stays 15./17.12. Avoid the two weeks around Christmas.

## Outreach: what the research showed

- Free, local Wispr Flow alternatives are a recurring LinkedIn genre: "Wispr Flow has to be the most cloned SaaS" (one post counts 20+ open alternatives). Posts recommending Handy come from German, English, French and Italian creators.
- Large accounts post "free open-source alternative to X" lists: one with 620k followers posted Yogurt (Granola) on 29.11., one with 190k posted OpenWhispr.
- Pain points in the comments under the trigger post (70 comments in 3 h): dictated emails come out without formatting, slow transcription, comparisons with Blitztext, Aqua Voice and hex, and "Google's Android dictation is as good". Sokki's formatted dictation (cleanup on by default) answers the first.
- German posts raise privacy every time: people don't dictate client or applicant data into Wispr Flow. That makes "local" the hook for the German list.
- Timing: DMs on 8.12. after the press mails, so creator posts land between HN and PH. No vote asks. Handy's author gets a heads-up on 3.12.

## Sources

- Launch plan and checklist: `reports/Launch/04 Checkliste.md`, Sokki Board card `launch-day`.
- Security review: release-manager handover, section 26 (26.11.).
- LinkedIn posts read without login on 30.11.2026. Search: Firecrawl with `site:linkedin.com/posts` and "Wispr Flow Alternative", "Handy cjpais", "Superwhisper Alternative", "Granola Alternative", "Diktieren Tool", "Parakeet dictation".
- HN posts that did well with "Free, open-source alternative to …" titles: `reports/Launch/Launch-Playbook.html` (24.11.).
