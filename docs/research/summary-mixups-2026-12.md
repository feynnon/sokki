# Summaries that mix up topics and owners (R16)

1–2 Dec 2026, on Robin's Mac (M1 Pro, 32 GB). Numbers only. The meetings, transcripts and summaries
are private and are not in this repo.

**Task (Robin, 1 Dec 2026, via the release manager):** summaries of longer calls mix up topics and
owners (`KNOWN_ISSUES.md` R16): a time moves to the wrong customer, a finished task is listed as
open, a task goes to the wrong person, small talk from garbled audio is stated as fact. Testers
judge the summary first; launch 8 Dec. Measure how much the person's own Claude/Codex CLI removes
R16, and what the on-device default (Gemma 4 E4B) can still gain at a reasonable summary time.

## Short version

- **Claude Code removes R16.** Through Sokki's `claude_cli` provider, Sonnet 5.5 (Robin's setting)
  scored 4.93 of 5 with 0 R16 errors in 14 summaries; Opus 5.5 4.86 with 1 in 7. Median 20–22 s
  per summary, faster than Gemma.
- **Gemma today: 2.9 R16 errors per summary** (2.24 of 5). The most common kind, by far, is not a
  moved detail but an idea, example, musing or side remark written up as a decision or task
  ("unclear_as_fact": 35 of 60 R16 errors), then tasks given to the wrong person (17).
- **Shipped: one line per speaker turn.** Consecutive transcript lines of the same speaker are joined
  into one turn, and the prompt says each line is one speaker's turn. R16 errors per summary
  2.86 → 1.43, score 2.24 → 2.76, in three blind rounds over two runs; lower in all 7 meetings;
  the same time (median 43.8 s against 44.3 s). Tasks for the wrong person: 17 → 3. Why it helps
  is not clear (below). **Only for the built-in Gemma:** Claude's notes got worse with it (0 → 6
  R16 errors in 8 summaries), so Claude Code, Codex, the API providers and Ollama get today's
  prompt.
- **Tried and not shipped:**
  - A second pass that checks every item against its cited lines (in the same chat, so the
    transcript is not read again): +14 s, and 2.71 errors per summary; Gemma keeps almost
    everything it wrote. A stricter version that asks for the words: 2.00, +38 s.
  - Facts per person/customer first, then the notes (one request): 1.57, +16 s, more left out.
  - The words where a decision or task was agreed, copied first (on top of speaker turns): 1.14
    R16 errors, but a lower score (2.43), more left out (2.64 important items per summary), and
    it made Claude's notes worse (see below).
- **Still open:** Gemma's notes stay far behind Claude's (2.8 against 4.9) and leave out about 2.4
  important decisions or tasks per summary. The levers left: a larger on-device model, or the
  person checking the tasks.

## Setup

- **Meetings:** 8 real calls from Robin's Sokki (21, 21, 29, 37, 41, 42, 45 and 65 min; German and
  English; 2–6 speakers; 57–211 transcript lines). The first 7 are read in one request (5,900–12,900
  prompt tokens); the 65-minute one in parts (map-reduce), which this change does not touch. Set
  `r16-summaries` (`docs/evals.md`), copies of the notes in the vault's `reports/Sokki eval data/`.
- **Gemma runs:** Sokki's bundled `llama-server` with the built-in Gemma 4 E4B Q4_K_M and its MTP
  draft model, Sokki's exact flags (16k context, `--reasoning off`, the model card's sampling,
  `--cache-ram 0`; temperature is the model's own). Today's request was captured byte for byte from
  `meeting-core` through a proxy, then replayed with each change (`scripts/r16-summaries/bench.py`).
  One build-slot job at low priority, stopped when a meeting started; peak memory 5.5 GB.
- **CLI runs:** Sokki's own summary code with the `claude_cli` backend (`sumbench`), the person's
  Claude Code 2.1, `--model sonnet` / `opus`. Robin's meetings already go this way (his setting is
  `claude_cli`, Sonnet).
- **Rating:** blind LLM judges (Claude agents), one packet per meeting and run: the numbered
  transcript and every variant's notes under shuffled letters. Per notes: a score 1–5 and every
  wrong item with its type: `detail_moved`, `done_as_open`, `wrong_owner`, `unclear_as_fact`
  (garbled speech, small talk, or a plan/idea stated as decided or done), `invented`,
  `other_wrong`; plus the number of important decisions or tasks left out. **R16 errors** are the
  first four (the four kinds R16 names). Three rounds, each with new judges: run 1 with all
  variants; run 1 again with the later variants; run 2.
- **Limits:** the judges are Claude models, and two of the variants are Claude; the scores of one
  meeting move by about 1 point between rounds; 7 meetings. The 65-minute meeting (map-reduce) is
  left out of the Gemma comparison.

## Results (7 meetings read in one pass, three rounds pooled)

| Variant | Rated summaries | Score (1–5) | R16 errors per summary | Other wrong items | Left out | Median time |
|---|---|---|---|---|---|---|
| Claude Code, Sonnet 5.5 | 14 | **4.93** | **0.00** | 0.00 | 0.07 | 20.1 s |
| Claude Code, Opus 5.5 | 7 | 4.86 | 0.14 | 0.00 | 0.00 | 22.2 s |
| Claude Code, Sonnet, speaker turns + evidence words | 7 | 4.14 | 0.29 | 0.29 | 0.43 | 15.4 s |
| **Gemma, speaker turns (shipped)** | 21 | **2.76** | **1.43** | 0.48 | 2.38 | 43.8 s |
| Gemma, speaker turns + check pass with words | 7 | 2.71 | 2.00 | 0.86 | 1.86 | 82.3 s |
| Gemma, facts first | 7 | 2.43 | 1.57 | 0.43 | 3.57 | 60.1 s |
| Gemma, speaker turns + evidence words | 14 | 2.43 | 1.14 | 0.57 | 2.64 | 38.8 s |
| Gemma today | 21 | 2.24 | 2.86 | 0.62 | 2.71 | 44.3 s |
| Gemma today + check pass | 7 | 2.00 | 2.71 | 0.71 | 3.57 | 58.2 s |

Per round (R16 errors over the 7 meetings, today → speaker turns): round 1 25 → 9 (counting the
65-minute meeting for today's), round 2 20 → 10, round 3 20 → 11.

R16 errors by kind, Gemma today against speaker turns (all rounds, 21 summaries each):
unclear_as_fact 35 → 17, wrong_owner 17 → 3, detail_moved 5 → 5, done_as_open 3 → 5.

- **Why speaker turns help is not clear.** Sokki's transcripts already have mostly one line per turn:
  joining removed 0–15 % of the lines (0 % in 3 of the 7 meetings). The other change is one
  sentence in the prompt ("Every transcript line is one speaker's turn …"). Per meeting, the R16
  errors over three rated summaries were lower with the change in all 7 meetings (today → shipped:
  9→7, 7→5, 5→2, 14→3, 9→4, 9→6, 7→3), also in the 3 meetings whose lines did not change. Gemma
  runs at temperature 1.0 and one meeting's summaries differ a lot from run to run, so part of the
  gain may be chance; 7 of 7 meetings in the same direction would happen by chance about 1 time in
  128. It costs nothing, so it ships.
- **Why the check pass fails:** asked to check its own notes, Gemma changed 0–4 of 10–25 items per
  summary and kept almost every item the judges marked wrong. The stricter version, asked to copy
  the words that state each item, copied some words for nearly every item and kept it.
- **Evidence words:** fewer R16 errors for Gemma, but the judges scored its notes lower in both runs
  and Claude's notes dropped from 4.93 to 4.14 with the same rule. Not shipped.
- **Claude with speaker turns** (round 4, new judges, the same 8 meetings, run 1 of today's prompt
  against a new run with speaker turns): today's prompt 4.75 and 0 R16 errors, speaker turns 4.38
  and 6 (3 unclear stated as fact, 2 wrong owners, 1 done as open). Claude's notes with today's
  prompt had 0 R16 errors in all 22 rated summaries; with either change, 9 in 15. So speaker turns
  stay with Gemma.
- **Time:** the shipped change makes no difference to the summary time; its prompt is up to 2 % shorter.
  The 65-minute meeting takes 146 s in parts, unchanged.

## Shipped

`meeting-core/src/summary.rs`: with `LlmConfig::speaker_turns` on, a meeting read in one pass goes to
the model as one numbered line per speaker turn (`speaker_turns`), and the cite rule says so.
`sokki_engine::llm::config` turns it on for the built-in model only. Meetings read in parts keep
their prompts (not measured).
Citations in the app are unaffected: they come from word matching on the points (`cite.rs`), not
from the model's line numbers.

## End-to-end check (3 Dec 2026)

- **Shipped code, real calls:** `sumbench` on this branch's `meeting-core` with the built-in
  model's settings, against Sokki's llama-server and Gemma: meetings 1–4 took 29.7–59.0 s (median
  42.9 s; within the spread of today's code, 27.8–81.9 s).
- **Sokki Test** (own test app, test mode, `LLM_PROVIDER=builtin scripts/test-meeting.sh`): a
  made-up 1-minute German call spoken by `say`, built with the four R16 traps: two customers with
  different appointment times, a presentation already sent, an idea ("maybe a podcast some day"),
  and one task each for the two speakers. The log shows `Summary: 9 transcript lines sent as 9
  speaker turns`; the summary took 9.4 s, the meeting was done 46.8 s after the stop. The note keeps
  both times with the right customer, lists the sent presentation as done, leaves the idea out, and
  gives each task to the right person. (Decisions list the two appointments, which are arranged
  rather than agreed in the call.)

## Sources

- Bench: `scripts/r16-summaries/` (`run.sh`, `bench.py`, `cli_runs.sh`, `sumbench`, `make_judge.py`,
  `score_judge.py`).
- Outputs and verdicts (private): `$SOKKI_EVALS/runs/r16-summaries/` (`out/`, `stats.jsonl`,
  `judge/`, `judge2/`, `judge3/`).
- Data: set `r16-summaries` (`docs/evals.md`).
- llama-server and Gemma from the installed Sokki (0.2.98/0.2.99), Claude Code 2.1.
