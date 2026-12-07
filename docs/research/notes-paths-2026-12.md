# Better notes in one click: paths, styles, short version (notes-paths-styles)

3 Dec 2026. Task (Robin via the CEO and the release manager, 3 Dec): a new
user with a Claude or ChatGPT account gets notes of ≥ 4.5/5 after one click
in setup; every summary starts with a one- or two-sentence short version;
styles to choose; the summary prompt visible and editable like the coach's.
The quality numbers come from the R16 session (`summary-mixups-2026-12.md`):
Claude Code 4.9/5, Gemma 2.8/5. This note covers the user path; it measures
nothing the R16 session measures.

## Which accounts can write the notes (researched 3 Dec 2026)

| Account | Works? | Source |
|---|---|---|
| ChatGPT Free, Go | Yes: Codex (CLI, IDE) is in every ChatGPT plan, Codex Cloud not in Free/Go. No published numbers for the Free limits; community reports conflict (monthly vs weekly, one report hit it after one question). | https://help.openai.com/en/articles/11369540-using-codex-with-chatgpt · https://learn.chatgpt.com/docs/pricing · https://community.openai.com/t/is-a-codex-free-vs-plus-limits-comparison-possible/1382408 |
| ChatGPT Plus | Yes, roughly 6–50 messages per 5 h on the largest model, more on small ones. | https://learn.chatgpt.com/docs/pricing |
| Claude Free | **No.** "The free claude.ai plan does not include Claude Code access." | https://code.claude.com/docs/en/setup · https://claude.com/pricing |
| Claude Pro, Max, Team | Yes; 5-hour window plus a weekly cap, shared with the chat app. | https://support.claude.com/en/articles/11145838-using-claude-code-with-your-pro-or-max-plan |

So the free path is ChatGPT. A person with only a free Claude account gets
ChatGPT offered (or Gemma).

**Data:** ChatGPT Free/Plus may train on Codex conversations unless the
person turns it off (Settings › Data controls;
https://help.openai.com/en/articles/5722486-how-your-data-is-used-to-improve-model-performance).
Claude consumer plans train when the person's setting is on, also for Claude
Code (https://code.claude.com/docs/en/data-usage). The text in Sokki says
where the transcript goes.

**Terms:** Anthropic allows "an end user signing in to the unmodified Claude
Code binary with their own Claude subscription" and forbids third-party apps
to offer Claude.ai login in their own UI or intermediate credentials
(https://code.claude.com/docs/en/legal-and-compliance). Sokki runs the
vendor's installer and the CLI's own login; it never reads or keeps a token.

## Installing without a terminal (tested 3 Dec 2026)

Sokki runs each vendor's own installer as its docs give it, with no
terminal, stdin closed and `CODEX_NON_INTERACTIVE=1`
(`crates/sokki-engine/src/cli_install.rs`):

| CLI | Command | Test (empty home folder, `env -i`, no tty) |
|---|---|---|
| Codex | `curl -fsSL https://chatgpt.com/codex/install.sh \| sh` | 30 s, exit 0, `~/.local/bin/codex` 0.173.0, SHA-256 checked by the script, adds a PATH line to `~/.zprofile`; `codex login status`: "Not logged in" |
| Claude Code | `curl -fsSL https://claude.ai/install.sh \| bash` | 46 s, exit 0, `~/.local/bin/claude` 2.1.335, checksum checked; `claude auth status --json`: `loggedIn: false` |

Both land in `~/.local/bin`, where `llm::find_cli` already looks. The Codex
binary is signed by OpenAI (Developer ID, hardened runtime); Claude Code is
signed by Anthropic and notarized.

**Sign-in:** `codex login` and `claude auth login --claudeai` open the
browser themselves and end when the person has signed in. Tested headless
with a stand-in `open` on PATH: Claude printed "Opening browser to sign in…",
the sign-in address, and waited; the address went to `open`. Codex's flow is
the same per its source (`codex-rs/login/src/server.rs`: local server on port
1455, `webbrowser::open`, "Successfully logged in", exit 0). The real login
needs a person; Robin tests it once.

**Tests without a download:** `SOKKI_CLI_INSTALL_SCRIPT=scripts/fake-cli-install`
and `SOKKI_CLI_DIRS=<folder>` (only that folder is searched) put
`scripts/fake-llm-cli` in place, signed out; its `login` prints an address
and signs in. `crates/sokki-engine/tests/cli_install.rs` runs install →
failed install → cancelled sign-in → sign-in → found and signed in, for
Codex and Claude.

## Short version, styles, own rules (built 3 Dec 2026)

- **Short version:** a `"tldr"` field, last in the reply (the model writes it
  from its own points), for a meeting read in one pass and the final merge of
  a long one; the note puts it first under "## Zusammenfassung" as
  "**TL;DR:** …" (first built as "Kurz gesagt:"). Notes from before keep their form.
- **Styles** (built, then dropped the same evening; see below).
- **Own rules** (`meetings.summary_prompt`, `sokki summary prompt`): the six
  content rules (`meeting_core::summary::DEFAULT_RULES`) can be replaced.
  Language, speakers, the dictionary, citations and the reply's shape stay
  Sokki's, so a changed text can't break the note. Unchanged, the prompt is
  the measured one apart from the short version.
- **R16 check:** the R16 session judges standard + short version, short and
  detailed on its set before this ships (requirement: R16 errors don't go up).

## Quality per path (R16 session, 3 Dec 2026)

7 real calls × 2 runs, blind Opus judges (stricter than the first rounds:
about 1.3× the R16 errors on identical notes), all three in the same packets:

| Path | Score (1–5) | R16 errors per note | Left out per note | Time |
|---|---|---|---|---|
| Claude Code, Sonnet | 4.86 | 0 | 0.14 | ~21 s |
| Codex default (gpt-6-luna, also the free ChatGPT model) | 3.71 | 0.79 (5 of 11 wrong owner) | 1.43 | ~19 s |
| Gemma (0.2.105) | 2.36 | 2.5 | 3.5 | – |

So free ChatGPT is clearly better than Gemma but misses the 4.5 goal; a
Claude subscription reaches it. Still measured by the R16 session: Codex
with a stronger model (paid ChatGPT plans) and with more reasoning.

## Open

- Codex with a stronger model / more reasoning (R16 session).
- What Codex Free's limit allows per month; Sokki falls back to Gemma and says
  so (`CliLimitReached`), which needs Gemma on the Mac.

## Design (Robin, 3 Dec 2026)

Four versions on the canvas page "Offen": A every model with its score
(picked), B Gemma plus a "better notes with your account" button, C Gemma
first and the offer under the first note, D setup asks "which AI do you use".
Robin: "A super an sich. Nur ist der Text sehr fluffy … Bitte Modelle beim
Namen benennen. Sonnet oder Opus oder Haiku, nicht nur Claude." Dropped B,
C, D: they hide the quality gap behind a button or a later moment; A shows
it where the choice is made.

Built (A, text v2): setup lists Gemma 4 E4B (preselected: Claude/GPT are an
opt-in, CEO 3 Dec; on 8 GB nothing), Claude Sonnet 5.5 and GPT-6 Luna with
their score; picking one says where the transcript goes and that Sokki
installs the CLI. Models › Language model: Sonnet, Opus, Luna, Gemma by
score, Ollama and API keys folded, then "Notes": length and rules
(`sokki prompt set summary`). A note shows "TL;DR" in a box and which
model wrote it (`MeetingRecord::summary_model`), with "Neu mit Claude Sonnet
5.5 · 4,9" when a signed-in Claude writes better. Gemma still downloads
when a CLI is picked, as the stand-in at the limit.

### Rounds after the first build (3 Dec 2026, evening)

- v3: best first, marks "Lokal", "Kostenlos", "Dein Abo", the plan and its
  price per model. GPT-6.1 Terra doesn't run through Codex with a ChatGPT
  account ("not supported when using Codex with a ChatGPT account", also
  gpt-6.1-sol); only gpt-6-luna and the older gpt-5.6-terra do.
- v3 clean (Robin: "Kill the fluff!"): no subtitle, no method note, no line
  under the list, "Diktieren" / "Meeting-Notizen". Rule: `docs/design/copy.md`.
- Final: no column heads, scores as "4,9/5"; Opus and GPT-5.6 Terra out
  (Opus no better than Sonnet; Terra not measured, Robin won't buy a plan
  for it). Claude's default model is Sonnet. Qwen 3.5 9B stays out: it
  scored below Gemma (2.3 against 3.25, `meeting-summaries-2026-11.md`).
- Later the same evening (Robin): Qwen 3.5 9B (Ollama) listed in Modelle ›
  Sprachmodell "so that people know that qwen is worse": 1,7/5, scaled from
  the 25 Nov round (Qwen 2.3 where Gemma scored 3.25; 2.4 × 2.3 / 3.25),
  not measured on the R16 set. A signed-in subscription is now preselected
  in setup ("if a subscription is active, use that for summaries by
  default"), overriding the CEO's opt-in of the same day; without one Gemma,
  on 8 GB nothing. "Dein Abo" explains on hover that Sokki uses the plan
  through the CLI for summaries, coach and tasks at no extra cost.
- Then (Robin): "Das mit dem kurz, standard, ausführlich kann raus. Lieber
  den ganzen Prompt editierbar machen." Lengths removed; the whole one-pass
  prompt is now a template (`DEFAULT_PROMPT`, fields `{{language}}`,
  `{{speakers}}`, `{{recorder}}`, `{{glossary}}`, `{{cite_rule}}`,
  `{{reply_shape}}`); the default renders byte for byte to the measured
  prompt (test `default_prompt_is_todays_prompt`, 2 languages × 3 speaker
  sets × 2 dictionaries × speaker turns on/off). The R16 session measures
  only today vs today + "Kurz gesagt".

## End-to-end check (3 Dec 2026, Sokki Test, commit 00e0c4433)

A made-up 45-second German call (two `say` voices, four R16 traps: two
customers with their own deadlines, a presentation already sent, an idea
"maybe a podcast some day", a task each), `scripts/test-meeting.sh`:

- **Fake Claude Code** (`scripts/fake-llm-cli`): note starts "**TL;DR:** …",
  `summary_model` = `claude_cli|sonnet` in the meeting record.
- **Real Claude Code, Sonnet 5.5:** summary in 5.9 s. The TL;DR states the
  release date, both customers with the right person and deadline; the sent
  presentation is not a task; the podcast is a point marked as an idea, not
  a task or decision. `summary_model` = `claude_cli|sonnet`.

## Summary prompt next to the notes (design, 7 Dec 2026)

Task: the prompt belongs at the meeting's AI summary, with a prompt to copy
for an LLM and a way to summarize again. Dropped (Robin, 7 Dec): a side
panel, a dialog, and two folding boxes inside the notes; reasons: button far
too big, no modals or side panels, rather a page of its own. Open on the
canvas: four entry points in the notes (1-4) and three prompt pages (A-C).

Robin picked 1 and A the same day ("Top, wie vorgeschlagen bitte! 1 und A").
Dropped: 2, 3, 4 and B, C. Built:

- "Neu" and "Prompt" as small text buttons at the right of the summary
  heading. "Neu" writes only the summary again from the note's transcript (no
  re-transcription, so it also works once the audio is gone); the old one
  stays readable meanwhile and "Vorherige zurück" brings it back. Nothing is
  mailed or posted again and no workflow runs twice.
- Einstellungen has a sidebar of its own: the page's groups (jumps on the one
  long page), then PROMPTS (summary, coach "Wer du bist", coach "Diese
  Woche"), each a page with breadcrumbs. The prompt is no longer under
  Modelle › Sprachmodell: one place only. The workflow prompt `tasks` stays
  on the Workflows page, next to its workflow.
- Before this, `summarize_meeting` only worked for a meeting without a
  summary; rewrite and undo are new (`src-tauri/src/meeting/summary_redo.rs`).

End to end (7 Dec 2026, Sokki Test, a made-up two-voice call,
`scripts/fake-llm-cli` as Claude Code,
`REWRITE=1 scripts/test-meeting.sh`): "Neu" answered in 0.8 ms, the summary
was written again in 106 ms (fake model), the old point was gone, and
"Vorherige zurück" gave back a note byte for byte as before. 593 app tests,
430 UI tests passed.
