# Names checked on the web while the summary is written

18 Dec 2026, on Robin's Mac (M1 Pro, 32 GB). Numbers only; Robin's meetings, their names and
the model's answers stay outside the repo (`$SOKKI_EVALS/runs/name-check/`, private).

**Task (Robin, 18 Dec 2026):** "The LLMs do usually have web access and can do search. Would be
cool if the LLM could, for the summary, do a web search to find the referenced named entities in
the transcript. The goal: Correct bad names. Then: 1. Correct the transcript entities / names if
this applies 2. Correct the summary (let it show what names were corrected, underneath, easily
undoable) 3. Store in sokki how to autocorrect these names in the future, and watch out for the
confusions that have been corrected. Ideally, this takes only a little longer than the usual
summary. Of course this only applies for certain models, and the local model isn't one of them."

## Short version

- **One call, a little longer.** The names check goes into the summary's own request: one more
  rule in the prompt and a `name_fixes` list in the answer's schema. On 8 real meetings
  (11–80 min) with Claude Sonnet 5.5 through Claude Code (Robin's setting): median 21.7 s
  without, 23.0 s with the check (median difference +3.2 s; 165 s and 182 s for all 8).
- **The model rarely needs the web.** With web search allowed and the rule "search only when
  your own knowledge isn't enough", Sonnet searched 0 times in those 8 meetings and still found
  20 misheard names (16 sure, 4 unsure). It knew even rare software and company names of a
  made-up test transcript (8 of 8, no search). One search, when it happens, adds 5–8 s
  (measured with a forced search: 10 s for the whole answer).
- **Where the web is needed:** a small company the model doesn't know. In two real meetings
  about the same startup the model wrote it two different ways, both marked unsure. With the
  rule "every name you don't know for certain must be looked up" (built): 4 searches in 8
  meetings, the model's time 19.8 → 27.4 s (median +8.5 s). Details in "Search when unsure".
- **Which CLIs can search, and how narrowly** (docs read 18 Dec, sources below):

| CLI | Search only, everything else off | Who gets the query | Time |
|---|---|---|---|
| Claude Code 2.1.336 | `--tools WebSearch --allowedTools WebSearch` (with `--strict-mcp-config`, no WebFetch) | Anthropic's web search; engine not named | +3 s median (no search), +5–8 s per search |
| Codex 0.172.0 | `-c web_search="live"` (Sokki today: `"disabled"`); shell stays in the read-only sandbox | OpenAI's Responses `web_search` | 12 s → 26–28 s on a made-up transcript (2 runs each) |
| OpenCode 2.4.1 | `websearch` tool, needs a search provider of its own (Exa, Tavily, … with their API key) | that provider | not measured |
| Copilot CLI 1.0.128 | `--available-tools web_fetch web_search`; search engine and limits not documented | not documented | not measured |
| Antigravity `agy` | `search_web`, no documented way to allow only that | not documented | not measured |

  First version: Claude Code and Codex. The others get no web search (no way to allow only
  search, or the provider is unknown).

## Setup

- `run_real.py` (with the run): the newest 8 done meetings over 10 minutes; each transcript as
  numbered lines, Sokki's real summary prompt (`sokki prompt get summary --full`) with speakers,
  recorder and the 345-word dictionary filled in like `summary.rs`, the cited JSON schema.
  Twice per meeting: as today (`--tools ""`), and with the names rule plus `name_fixes` in the
  schema and `--tools WebSearch --allowedTools WebSearch`. Every other flag as `cli_llm.rs`
  (`--strict-mcp-config --setting-sources "" --settings {"disableAllHooks":true}
  --disable-slash-commands --no-session-persistence`), under `taskpolicy -b`, model `sonnet`.
- Made-up transcripts (scratch): one with well-known names misheard (a hoster, a payments
  company, an accounting tool), one with rarer ones (a German hoster, open-source tools, an HR
  tool, a process-mining company, a small town, a politician). Opus and Sonnet; Codex default
  model.

### Per meeting (Sonnet, v1 rule)

| Meeting | Min | Lines | Without | With check | Searches | Names fixed |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 27 | 86 | 18.1 s | 11.3 s | 0 | 2 |
| 2 | 26 | 68 | 20.3 s | 20.2 s | 0 | 5 |
| 3 | 32 | 136 | 23.4 s | 25.8 s | 0 | 0 |
| 4 | 11 | 55 | 13.2 s | 19.0 s | 0 | 5 |
| 5 | 80 | 375 | 25.5 s | 34.2 s | 0 | 2 |
| 6 | 29 | 79 | 23.1 s | 27.1 s | 0 | 2 |
| 7 | 41 | 99 | 29.6 s | 25.8 s | 0 | 0 |
| 8 | 13 | 44 | 11.7 s | 18.9 s | 0 | 4 |

Single runs; a CLI call varies by several seconds from run to run (meeting 1: 18.1 s without,
11.3 s with), so the +3.2 s median is the honest number, not any one row.

### What the model returned that Sokki must not use as it is

- **Names that were already right** (`heard` = `name`): 5 of 25 entries. Sokki drops them.
- **Real words as the heard form**: "Cloud" for an AI product, "Motion" for a company. Right in
  that meeting, wrong as a rule for every future meeting. Sokki learns such a pair only as a
  hint in the summary prompt, never as an exact replacement (the same guard as
  `vocabulary-auto-fix-2026-12.md`, "Two-tier gating").
- **Unsure names** (4): not changed in the transcript, not learned.
- **Speakers' own names:** none were searched or returned; the rule names them and forbids it.
- **A case-only fix** ("Whatsapp" → "WhatsApp"): kept; harmless.

## Search when unsure

The model's own time (`duration_ms` of Claude Code's result; wall time adds a varying start-up
and queue time under `taskpolicy -b`, up to 90 s on a busy Mac that afternoon), 8 meetings:

| Rule | Median | Sum | Median more than without | Searches | Names fixed | Unsure |
|---|---:|---:|---:|---:|---:|---:|
| Without the check | 19.8 s | 142 s | – | – | – | – |
| v1: search only when your knowledge isn't enough | 20.7 s | 165 s | +2.9 s | 0 | 20 | 4 |
| v2: go through every name, search when unsure | – | – | – | 0 in 2 meetings | – | – |
| v3: every name you don't know for certain must be looked up | 27.4 s | 244 s | +8.5 s | 4 | 32 | 9 |
| v4 (built): as v3, a query is the name plus at most one of company, software, app, startup, place | 27.6 s | 207 s | – | 5 | 27 | 4 |

- v1 and v2: Sonnet marked names unsure and still didn't search. It searches when the rule says
  it must (v3), and only for names it doesn't know (4 queries in 8 meetings, at most 2 per
  meeting).
- Unsure stays unsure after a search when the company is too small to be found; those names
  are not changed and not learned (`name_check::usable`).
- **Queries carried meeting words.** v3 asked for "name + one neutral word", and two of four
  queries had the meeting's topic in them (an industry, a task). The rule as built (v4) allows
  the name plus at most one of company, software, app, startup, place, and nothing else: all
  5 of its queries were the name and one such word ("company" 4 times, "startup" once).
- Spread: -1.8 to +45.5 s per meeting for v3; one meeting took 45 s longer without any search
  (six names fixed, long thinking).

## Privacy

A search sends a name from the meeting to the CLI's search provider (Anthropic or OpenAI), in
addition to the transcript that already goes to them for the summary. That is new: the
transcript went to the model provider for one answer; a search query leaves the model and goes
to a search backend. The rule allows only companies, products, software, organisations, places
and public figures, at most two neutral words per query, never a quote, a topic or a person
from the meeting. Speakers, the recorder and attendees are named in the rule as never to be
searched.

## Sources

- Claude Code tools reference, WebSearch: https://code.claude.com/docs/en/tools-reference#websearch-tool-behavior
- Claude Code CLI reference (`--tools`, `--allowedTools`): https://code.claude.com/docs/en/cli-reference
- Claude web search tool (API price $10 per 1,000 searches): https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool
- Codex web search (`disabled`, `cached`, `indexed`, `live`): https://learn.chatgpt.com/docs/web-search
- Codex config reference: https://learn.chatgpt.com/docs/config-file/config-reference
- OpenAI data controls: https://developers.openai.com/api/docs/guides/your-data
- OpenCode web search providers: https://opencode.ai/docs/websearch/
- Copilot CLI command reference: https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-command-reference
- Antigravity CLI permissions: https://antigravity.google/docs/cli/permissions
- Earlier measurements this builds on: `cli-llm-provider-2026-11.md`, `vocabulary-auto-fix-2026-12.md`,
  `summary-mixups-2026-12.md`, `fix-word-in-meeting-2026-11.md`.

## Design decision (18 Dec 2026)

Four versions on the canvas (A bar with chips under the summary, B names marked in the text with
the original on hover, C a card with a "remember" switch per name, D one line with a before/after
view). Robin picked A: "1 ist top. Default ist übrigens, dass die Ersetzungen greifen, weil die
alle gut aussehen. Heißt die Liste unten ist nur dafür da das zurückzurollen." So the fixes apply
by themselves and are learned; the list under the summary is quiet (A2: one muted line, chips
"Name · war …", ↺ on hover, "Alle zurücknehmen"). B, C and D were dropped: B hides the fixes
until you hover, C and D ask for a decision per name that Robin doesn't want to make.
A2's wording ("lantern bleibt · Doch Lanternly") was unclear to Robin, so A3 spells each fix out:
a chip "heard → name  Rückgängig"; an undone chip is struck through with "Wiederherstellen";
the line reads "N Namen automatisch korrigiert, auch im Transkript" with "Alle rückgängig".

A real word that was heard for a name (here "lantern" for Lanternly) is never replaced blindly in
later meetings: it is learned only as a hint in the summary prompt, and the model decides by
context. Only heard forms that are no dictionary word (e.g. "calendarly") become an exact
"heard as" fix. Undo also forgets what was learned.

## End to end in the test app (18 Dec 2026)

Task: a made-up two-person call (macOS `say`, 35 s, "cal end lee", "bright lane",
"super whisper") through Sokki Test with Claude Code (Sonnet), `scripts/test-meeting.sh`,
settings copied from the developer's Mac. Result: summary call 7.8 s for the whole
summary, names check inside it; the speech model plus the existing Wörterbuch already
wrote Calendly and Brightlane right, the model corrected one name ("Super Whisper" → the
Wörterbuch's spelling), without a search. Two real words, so it was learned as a hint
("name_hint"), not as an exact rule. Undo and redo on that note gave back the heard form
in summary and transcript and then the same note byte for byte. Processing 9.8 s after
the stop.

