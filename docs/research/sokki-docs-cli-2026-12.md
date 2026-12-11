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

## 11.12.: the code, too (`sokki docs source`)

Task (Robin, 11.12.): let an agent check in Sokki's code what `sokki docs`
says, since Sokki is open source; either point it to the repository or ship
the code with the download.

Choice: point to the repository, pinned to the version on this computer.

| Option | Verdict |
|---|---|
| Ship the source in the app | No: a shallow clone of v0.2.150 is 44 MB to download (137 MB unpacked) on top of every download and update, for the few who ask. |
| Link the repository's `main` | No: `main` can be newer than the installed Sokki, so an agent may check code that isn't running. |
| Link the tag of this version, list the files per flow | Yes. Every release is tagged `v<version>` on github.com/feynnon/sokki with the release's tree; one `git clone --depth 1 --branch v<version>` (about 5 s) gives an agent the exact code. |

What it does: `sokki docs source` (MCP: `about_sokki` topic `source`) gives
the tag URL, a raw-file URL pattern, the clone line, the licence and, for
every flow and kept thing of `sokki docs privacy`, the files that do it.
`privacy` names the same files on each line ("Code: …") and in `--json`
(`code`). The version is the Mac app's own (Info.plist), else the one the
build was released as (`src-tauri/brands/sokki/tauri.conf.json`, which the
release script sets before tagging). Without a tag (a build between
releases) it says to use `main`. Tests: every listed file exists, every flow
and kept thing has files, and no stale id is listed.

Test: `claude -p` with only `sokki docs`, `git clone`, Read, Grep and Glob,
asked to check two answers in this version's code: does an error report
carry the Mac's serial number or name, and who gets the notes mail and when.
Both answered right with file and line (`src-tauri/src/machine.rs`: never
name or serial; `src-tauri/src/meeting/mail.rs`: named speakers with an
address and huddle members, 15 minutes after the note, from the user's own
mailbox). The installed app had just updated to a version whose tag wasn't
on GitHub yet; the agent fell back to `main` as told and said so.

Found on the way: `crates/meeting-mail/src/recipients.rs` said "everyone
invited to the event" while the app passes only the speakers; the agent
flagged it. Its comment now says what the app hands in.

### Without git or a browser (Robin, 11.12.)

Robin: business users have no git, and an agent shouldn't need browser use;
"something in the CLI so the LLM can pull the whole code if needed". A
Mac without Xcode's command line tools has only git's stub, which opens an
install dialog. So Sokki fetches the code itself:
`sokki docs source --download` gets the tag's tarball from GitHub with
Sokki's own HTTP client (44 MB, about 6 s) and unpacks it with the system's
`tar` into the cache folder. `sokki docs source PATH [--lines A-B]` and
`--find TEXT` read and search it, downloading first if needed; over MCP the
same is `about_sokki` with `file`/`lines`/`find`, 300 lines at a time so a
3,500-line file doesn't fill the agent's context. `sokki docs privacy` lists
the download as a flow ("only when asked", GitHub, nothing sent) and the
copy as kept.

Test: `claude -p` connected only to Sokki's MCP server (fake settings; every
tool but `about_sokki` and every built-in tool, Bash included, disallowed),
as a business user's Claude Desktop would be. Same two questions. It called
`about_sokki` 13 times (overview, privacy, five searches, six file parts),
the first file call downloaded v0.2.152, and both answers were right with
file and line, down to the counter's code. It also again flagged the old
recipients comment, still in v0.2.152.

Simplified the same day (Robin: "wenn das abgelegt ist können wir dem LLM
doch einfach den Pfad sagen"): the CLI only downloads and prints the folder;
an agent with a shell reads and searches it with its own tools. Reading and
searching stay in the MCP tool only, for clients such as Claude Desktop that
can't read this computer's files. Size for comparison: the app is a 50 MB
download (106 MB installed); the code would add 44 MB to every download and
update.
