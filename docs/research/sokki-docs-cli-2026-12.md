# `sokki docs`: Sokki's documentation for agents, 11 Dec 2026

## Task

Robin, 10.12.2026: "Ein LLM sollte alle diese Infos aus der Sokki CLI
gewinnen können … quasi docs in sokki CLI unterbringen, damit LLMs da bestens
informiert sind." A business user had an LLM draft data-protection questions
about Sokki (what leaves the Mac, what is stored where, for how long). An
agent with the `sokki` command, the MCP server or the skill should answer
them itself, correctly and for this user's setup.

## Choice: compile the sources in, add only the live part

Three ways were weighed:

| Way | Drift | Cost |
| --- | --- | --- |
| A third text in the CLI | drifts from the privacy page and CONFIG.md at the next change | none now, wrong answers later |
| Generate a docs file from the website and check it in the merge gate | a check that fails at merge time, after the fact | one more generated file and gate step |
| **Compile `website/privacy/index.html`, CONFIG.md, CLI.md and HOOKS.md into the binary** (`include_str!`), turn the HTML into Markdown at run time | none: a changed page is in the next build | about 150 lines of HTML→Markdown |

Picked the third. The only new text is Part 1, "this computer now", read
from the person's settings: each data flow on or off, where it goes and the
setting that changes it; what is kept where, how long, and the
`sokki config` command that changes it. Its defaults come from CONFIG.md's
tables, not from a second list. Unit tests fail when a setting Part 1 reads
has no row with a default in CONFIG.md, or a privacy-page section it points
to is no longer a heading on the page (`crates/sokki/src/docs.rs`).

Part 1 names what the privacy page doesn't cover (the meeting-chat notice,
the person's own hooks, writing mode with Claude), so the gap is visible.

## Test (11 Dec 2026)

Made-up settings in a scratch folder (Claude Code writes notes, Google
Calendar connected for a made-up address, error reports on, everything else
default). `claude -p` with only `Bash(sokki docs …)` allowed, no MCP servers,
no file tools, five questions in German:

1. Which data leave my Mac, and where to?
2. Where are my recordings?
3. How long are they kept?
4. How do I delete them?
5. Does audio ever leave the Mac?

Result: 5 of 5 correct for that setup. It listed transcripts to Anthropic
(notes, coach, learn words), notes mail with the transcript, Calendar
requests, error reports, updates, messages and model downloads, and all
shared data off; the folders; audio deleted after the note with 48 h speaker
samples, clips 30 days, video 90 days, the newest 5 dictations; deletion in
the app, `sokki meeting delete`, `sokki config meetings.meeting_clips none`
and `meetings.only_my_voice true`; and "no audio leaves" with the two
sharing switches as the exceptions, both off. It ran `sokki docs privacy`
once and needed nothing else.

## Found on the way

- The privacy page says Slack's token stays in the Keychain; the app keeps
  it in `slack_auth.json` (mode 0600) in its data folder
  (`src-tauri/src/meeting/slack.rs`). Part 1 gives the file; the page needs
  Robin's OK to change (KNOWN_ISSUES X29).
- CONFIG.md had two rows spliced into the "Most useful keys" table by a
  merge (`meetings.speaker_sample_hours`, `dictation_cleanup_cli*`), so they
  were missing from the reference tables. Moved back; the new test would
  have caught it.
