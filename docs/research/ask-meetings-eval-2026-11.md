# Asking about one's own meetings: eval and first iterations

30 Nov 2026, on Robin's Mac (M1 Pro, 32 GB). Numbers only; the questions, transcripts and answers are
private and stay in `$SOKKI_EVALS` (set `meeting-ask-private`, `docs/evals.md`).

**Task (Robin, 30 Nov 2026):** "Erstell dir bitte erstmal eine gute eval, mit sinnvollen Fragen basierend
auf meinen bisherigen meetings … Dann iteriere selber und finde Lösungen. Wenn wir LLMs verwenden, bitte auch
immer die Latenz prüfen. Und Qualität. Aber erstmal nur unser summarisation model prüfen." Later the same
day (via the release manager, Robin's Mac was slow): development evals run on the Claude Code CLI; the
shipped model stays on-device until Robin decides.

## Short version

- **The search is the bottleneck, not the model.** For about a third of the answerable questions the
  line that answers it is not among the passages the model gets; then every model says "found nothing" or
  answers from the wrong place. When the line is there, Gemma gets 38 % fully and 49 % partly right.
- **Gemma 4 E4B (on-device) and Claude Sonnet answer about equally often right** on the same passages
  (19–20 % fully right, 58–59 % right or partly right). Sonnet is wrong far less often (6 % vs 15 %) and
  always says "not discussed" when it wasn't (100 % vs 83–92 %); Gemma invents more when it also gets the
  meetings' summaries (8–11 %).
- **Latency on-device:** keywords → search → Gemma answer, 15 passages clipped to ~280 characters,
  ~1,400 prompt tokens: median 5.4 s, p90 8.1 s. Adding Gemma's query rewrite costs ~1.7–2.3 s and adds
  little recall; adding the meetings' summaries (~2,400 tokens) costs ~2.4 s.
- **Search fixes found by the eval, shipped in 6ad8b8de:** single letters no longer match every word
  ("L-Bank"), turns with more of the words rank first, the speaker counts as a word. Recall@10 on the
  same 100 questions with keyword queries 54 % → 65 %; search stays at 42 ms median on 60,000 turns.

## The set

136 questions over 45 meetings (17–30 Nov 2026, 3,431 turns; German and English), written by Claude
agents that read the transcripts, each with 1–6 gold transcript lines, a reference answer and key facts.
124 answerable, 12 about things never discussed. Categories (n): said_about 8, outcome 11, who 8, when 6,
number 11, task 8, person_topic 8, reason 11, paraphrase 11, cross_lang 13, vague 9, abstain 12, and
across meetings outcome_multi 5, change 4, timeline 7, aggregate 4.

The agents also flagged data problems that make questions hard: names misheard in many spellings (a
product name in 6 spellings, a competitor in 7), wrong speaker labels in at least 3 meetings, one turn
holding 10 minutes of three speakers, an echo track diarized as its own speaker, summaries that credit the
wrong person or invent decisions in 1–2-minute scraps (see KNOWN_ISSUES).

## Retrieval (no model): is a gold line among the top k passages?

Scoring: a passage counts when it is in the gold meeting within 45 s of a gold line.

| Run | Questions | R@5 | R@10 | R@20 | Gold meeting in top 10 | Search ms (median) |
|---|---|---|---|---|---|---|
| Question as typed, before the fixes | 100 | 40 % | 47 % | 55 % | 72 % | 8 |
| Keywords (stop words dropped), before | 100 | 47 % | 54 % | 68 % | 80 % | 3 |
| Keywords, re-ranked by words found | 100 | 53 % | 61 % | 66 % | 81 % | 7 |
| Keywords, + speaker counts | 100 | 53 % | 65 % | 69 % | — | 8 |
| Keywords, + speaker counts | 124 | 52 % | 65 % | 70 % | 83 % | 8 |
| Keywords + Gemma's rewrites (2:1) | 124 | 57 % | 67 % | 74 % | 85 % | 23 + 1.7 s rewrite |
| + Gemma's guessed answer (HyDE) | 124 | 58 % | 64 % | 74 % | 82 % | 30 + 2.3 s rewrite |

The question as typed gets worse with the re-ranking (stop words count as words): the app's "ask" path
must strip them first. Weak categories with keywords: paraphrase (27 %), cross_lang (46 %), when (33 %);
Gemma's rewrites help these (cross_lang 54 %, when 67 %) and hurt others.

## Answers: blind judges (Claude agents, reference answer + cited passages)

All answer runs: 15 passages, each clipped to ~280 characters around its first match, sorted by date.
"Overview": the summaries and decisions of the 3 meetings with the most passages, as orientation only.

| Model, setup | Correct | Partial | Wrong | "Found nothing" though discussed | Invented | Not discussed → says so | Median s | p90 s | Prompt tok |
|---|---|---|---|---|---|---|---|---|---|
| Gemma 4 E4B, keywords | 16 % | 33 % | 23 % | 28 % | 2 % | 83 % | 5.4 | 8.1 | 1,400 |
| Gemma 4 E4B, keywords + overview | 19 % | 39 % | 15 % | 27 % | 8 % | 92 % | 7.8 | 11.4 | 2,430 |
| Gemma 4 E4B, rewrites + overview | 20 % | 43 % | 15 % | 23 % | 11 % | 92 % | 8.8* | 10.6* | 2,330 |
| Claude Sonnet (CLI), keywords, prompt v3 | 21 % | 38 % | 6 % | 35 % | 2 % | 100 % | 6.0** | 9.3** | 3,970 |
| Round 1, Gemma, keywords, 10 unclipped passages with context | 24 % | 34 % | 12 % | 30 % | 10 % | 92 % | 9.9 | 15.9 | 3,640 |

\* rewrite time from round 1 (1.7 s) added. \*\* CLI wall time per call incl. its start, 2 in parallel;
not comparable to on-device and not a product number. Round 1 was judged in a separate batch (other
judges); its answers had longer passages with the turn before and after.

Gemma serving: Sokki's bundled llama-server, built-in Gemma 4 E4B Q4_K_M + MTP draft, Sokki's flags
(16k context, model card sampling, temperature never set), peak 5.4 GB.

## What failed, and what to try next

- Not found although discussed (23–35 %): in 31 of 37 cases (round 1) the gold line was not in the
  context. Typical reasons: the answer uses none of the question's words ("Warum will X inhousen?" →
  "Ziel ist es …"), the person is the speaker, not a word (fixed), a 2,000–5,000-character turn.
- Next: (1) pick meetings first (titles, summaries, speakers), then give the model more lines from those
  meetings; (2) split long turns into sentences for search; (3) vectors behind this eval
  (`memory-layer-2026-11.md`) — not tried yet, the task allowed only the summary model so far.
- Latency budget for the app: search results at once (as today), the answer ~5 s later; no rewrite step.

## Sources

`scripts/ask-eval/` (ask_eval.py, judge.py, serve.sh); `crates/sokki-index/examples/ask_eval_search.rs`.
Runs: `$SOKKI_EVALS/runs/ask-eval/` (base-*, rr-*, r1-*, r2-gemma2, sp-*, judge-r1, judge-r3).

## Search lab (30 Nov 2026, evening): windows, vectors, reranker

**Task (Robin):** "optimiere jetzt bitte die Suche … erstmal darauf Evals erheben, wie gut die Suche
funktioniert, und den Algorithmus tunen … Dann sollte der LLM-Teil hinten raus trivial sein." Design from
`meeting-search-2026-11/README.md` (deep research), tried offline in `scripts/ask-eval/search_lab.py`.

**Setup.** Same 124 answerable questions, split by hash into dev (77) and a held-out test (47); choices
were made on dev only. A hit counts only when the unit **contains** a gold line (stricter than the 45 s
window above). "4k" = the gold line is within the first 4,000 characters of results (about what the
answering model reads), so bigger units don't win by size alone. Units: `turn` (one turn), `winN`
(long turns cut at sentences into pieces ≤ N characters, short neighbours merged). `ctx` = a line with
meeting title, date and speakers before each unit (in the words index and the vector). Models run in
Sokki's bundled llama-server: EmbeddingGemma-300M Q8_0 and Qwen3-Embedding-0.6B Q8_0 (`--embedding`),
bge-reranker-v2-m3 Q8_0 and Qwen3-Reranker-0.6B Q8_0 (`--reranking`).

| Config (dev unless noted) | R@5 | R@10 | R@20 | 4k | MRR | test R@10 | test 4k |
|---|---|---|---|---|---|---|---|
| Words, turns (today's search) | 47 % | 58 % | 68 % | 33 % | 0.36 | 60 % | 40 % |
| Words, the question as typed | 29 % | 38 % | 43 % | 13 % | 0.22 | 45 % | 19 % |
| Words, win600 | 60 % | 66 % | 73 % | 66 % | 0.46 | 70 % | 68 % |
| Words, win600 + ctx | 60 % | 66 % | 75 % | 68 % | 0.48 | 68 % | 66 % |
| EmbeddingGemma, turns + ctx | 61 % | 75 % | 90 % | 64 % | 0.51 | 89 % | 75 % |
| EmbeddingGemma, win300 + ctx | 66 % | 81 % | 94 % | 86 % | 0.53 | 89 % | 92 % |
| **EmbeddingGemma, win600 + ctx** | 70 % | 84 % | 90 % | 82 % | 0.59 | **98 %** | **96 %** |
| EmbeddingGemma, win900 + ctx | 61 % | 74 % | 87 % | 66 % | 0.52 | 96 % | 87 % |
| Qwen3-Embedding-0.6B, win600 + ctx | 68 % | 82 % | 87 % | 81 % | 0.51 | 79 % | 77 % |
| Words + EmbeddingGemma (RRF 1:1), win600 + ctx | 70 % | 83 % | 87 % | 79 % | 0.57 | 81 % | 81 % |
| Words 0.5 + EmbeddingGemma 1, win600 + ctx | 71 % | 84 % | 92 % | 82 % | 0.57 | 94 % | 92 % |
| … + bge-reranker-v2-m3 on top 50 | **86 %** | **90 %** | 92 % | **90 %** | **0.67** | 98 % | 94 % |
| … + bge-reranker-v2-m3 on top 20 | 84 % | 87 % | 92 % | 87 % | 0.66 | 100 % | 98 % |
| … + Qwen3-Reranker-0.6B on top 50 | 82 % | 91 % | 94 % | 87 % | 0.69 | 94 % | 94 % |

- **Vectors close the gaps words can't:** with EmbeddingGemma (win600 + ctx) cross_lang 13/13 and
  paraphrase 10/11 in the top 10, against 4/13 and 3/11 with words. Still weak: task (4/8),
  outcome_multi (2/5).
- **Windows of ~600 characters with the context line are the best unit** for both words and vectors;
  the context line adds most to vectors (+9 points R@10 on dev, turns).
- **Words add little on top of vectors** here (R@20 +2); kept at half weight for names, numbers and rare
  terms (the literature's weak spot of vectors), to be checked on name-heavy questions.
- **EmbeddingGemma beats Qwen3-Embedding** on this set and is half its size.
- **Cost on this Mac (M1 Pro):** EmbeddingGemma embeds the whole archive (1,888 windows) in 33 s,
  ~11 ms per question, 0.42 GB RSS; Qwen3-Embedding 85 s, ~25 ms, 1.64 GB. bge-reranker-v2-m3: 2.1 s for
  50 windows (~0.8 s for 20, estimated), 0.81 GB; Qwen3-Reranker-0.6B 3.7 s for 50, 2.5 GB. Word search on
  windows 6–9 ms.
- **Caveat:** the questions were written by agents reading the transcripts; test has 47 questions.
  Questions Robin asks from memory would make the numbers more honest.

**Recommended search pipeline:** windows of ~600 characters with a context line (title, date, speakers);
EmbeddingGemma-300M vectors next to the words index; RRF (words 0.5, vectors 1); bge-reranker-v2-m3 on
the top 20 for the answer (not for the instant result list); passages handed on by window.

## Search lab, round 2 (30 Nov 2026, night): ten more techniques, and a fairer score

**Task (Robin):** "Gibt es sonst noch andere Techniken … Embedding auch auf der Summary? Chunking der Transkripte
etc.? … Mir scheint's fast, dass du hier eher wenig ausprobiert hast." Reranker dropped by Robin (latency).
Script: `scripts/ask-eval/search_lab2.py` (same set, dev/test split and EmbeddingGemma-300M as above).

**A fairer score.** The strict score above counts a hit only for the one or two gold lines; other windows that
answer the question count as misses. So every window any tested config put in its top 10 was graded by Claude
Sonnet (CLI, 30 Nov; question + reference answer + window → 2 answers it, 1 same topic, 0 not relevant), TREC
pooling, 124 questions, ~3,500 windows. "Answer@5" = a window graded 2 is in the top 5 (what the answering model
reads); nDCG@10 over the grades. Strict R@5 stays for comparison.

| Config (win600 windows + context line unless noted) | strict R@5 dev | answer@5 dev | answer@5 test | nDCG@10 dev | nDCG@10 test |
|---|---|---|---|---|---|
| Today's app search (words on turns) | 49 % | 53 % | 49 % | 0.31 | 0.30 |
| Words on windows | 60 % | 66 % | 57 % | 0.41 | 0.45 |
| EmbeddingGemma only | 70 % | 83 % | 92 % | 0.65 | 0.67 |
| EmbeddingGemma + words (RRF 1 : 0.5), last round's pick | 71 % | 82 % | 79 % | 0.60 | 0.63 |
| **EmbeddingGemma only, + an LLM-written context sentence per window** | **83 %** | **92 %** | **96 %** | **0.74** | **0.76** |
| … + three LLM-written questions per window as well | 82 % | 91 % | 96 % | 0.74 | 0.76 |
| … context sentence, + words at 0.3 | 82 % | 95 % | 91 % | 0.71 | 0.72 |

Strict scores of everything else tried (dev R@5 / R@10; test R@10; base = EmbeddingGemma + words 0.5, 71 / 84; 94):

| Technique | dev R@5 | dev R@10 | test R@10 | Verdict |
|---|---|---|---|---|
| Summary's tasks and decisions embedded, each pointing to the window at its evidence time (weight 1) | 57 | 79 | 70 | worse: pulls summary hits above better windows |
| … only for task/outcome questions (a regex in code picks them) | 71 | 87 | 94 | task 62 → 88 %, net +2 questions; regex written after seeing the questions |
| Meeting routing by the summary card's vector (meetings first, then their windows) | 47–65 | 68–77 | 77–85 | worse: the context line already routes; a wrong meeting costs every window |
| Summary card score as a boost on window scores | 71–73 | 81–82 | 87–94 | no gain |
| Overlapping windows (600 chars, half stride) | 68 | 82 | 91 | no gain, 1.8× vectors |
| Two sizes at once (300 + 900) | 64 | 75 | 85 | worse: duplicates crowd the top 10 |
| Context line in the text instead of EmbeddingGemma's `title:` slot | 74 | 81 | 94 | same; no context line at all: −6 R@10 |
| Query prompt "question answering" / "fact checking" / none instead of "search result" | 64–71 | 78–81 | 92–94 | "search result" stays |
| 256 dims (Matryoshka) / int8 | 74 / 71 | 81 / 83 | 92 / 94 | int8 free (4× smaller); 256 dims −3 R@10 |
| At most 2–3 windows per meeting in the top 10 | 68 | 74–75 | 66–77 | worse: answers cluster in one meeting |
| Windows where a person named in the question speaks, as an extra list | 70–71 | 84 | 92 | no effect (the context line names speakers) |
| Newest first as a small extra list | 71–73 | 84–86 | 89–94 | noise |

- **The one big lever is an LLM-written context sentence per window** (Anthropic's "contextual retrieval"): which
  meeting part this is, who talks about what, what "das"/"er" refer to. Answer@5 dev 83 → 92 %, test 92 → 96 %;
  strict R@5 dev 70 → 83 %. It costs nothing at search time (the same one vector per window, ~11 ms per question);
  it costs one LLM pass per meeting at index time. Measured here with Claude Sonnet writing the sentences
  (1,884 windows, 45 meetings); **with Gemma 4 E4B, as Sokki would ship it, not yet measured** (quality and time).
- **Words add nothing on top of vectors on this set** and slightly hurt the top 5 (graded). They stay for the
  instant "Stellen" list when someone types an exact word or name; for "ask" the vectors alone rank.
- **The summary helps only as a pointer for task questions**, not as a routing layer or as extra vectors.
- **Reranker:** dropped (Robin, 30 Nov: latency of ~0.8 s; it lifted R@5 but found nothing new).
- Caveats as above: agent-written questions, 47 test questions, one Claude judge (no second judge yet).

**Pipeline now recommended:** windows of ~600 characters with a context line in the `title:` slot; after the
summary, Gemma writes one context sentence per window in the background; EmbeddingGemma-300M vectors (int8) in
sqlite-vec; "ask" ranks by vectors alone, the instant list keeps today's words search merged in; no reranker.
Next measurement: the same with Gemma writing the sentences (quality and minutes per meeting).

## Search lab, round 3 (30 Nov 2026, late evening): classical IR, cheap rerankers, a tuning loop

**Task (Robin):** "Was ist mit Sachen wie Bag of Words und so klassischer Kram? … Mach erstmal noch einen Deep
Research Report … und lass eine Loop laufen (überleg dir gute Abbruchbedingungen), und achte auf Matches in den
Evals + Latency. Wir wollen unter 200 ms bleiben, lieber unter 100 ms." Survey:
[`meeting-search-2026-11/techniques-2026-11-30.md`](meeting-search-2026-11/techniques-2026-11-30.md).

**Loop rules.** Score: judged answer@5 on dev (77 questions), nDCG@10 as tie-break, test (47) only to confirm.
Accept a change only at ≥ +2 dev questions, no nDCG loss and no test loss of ≥ 2 questions, at < 100 ms per query
for 100,000 windows. Stop after three rejected technique families in a row, when the survey's list is done, at
dev ≥ 95 %, when a meeting starts or after 6 hours. It stopped on rule 1 (11 families rejected); the survey list
is done except the Gemma-written context (running) and two items that need new questions (names, time).

| Technique (on EmbeddingGemma win600 + ctx line, dense only: dev 83.1 / test 91.5) | dev answer@5 | test | Δ dev questions | Extra latency |
|---|---|---|---|---|
| Plain BM25 (own implementation, BM25F context field, k1/b) instead of FTS5, words only | 63.6 | 66.0 | −2 vs FTS5 words | — |
| … + German Snowball stemming | 70.1 | 61.7 | +3 vs FTS5 words, test −2 | 0 |
| … + RM3 pseudo-relevance feedback | 61.0 | 53.2 | −2 | +5–10 ms |
| Fused with vectors: RRF 0.5 (stemmed BM25) | 88.3 | 78.7 | +4, test −6 | +20–40 ms |
| Fused with vectors: weighted sum of normalised scores, α 0.8–0.9 on vectors | 84.4 | 87.2–91.5 | +1 | +20–40 ms |
| Vector Rocchio (pseudo-relevance feedback, top 3) | 80.5 | 93.6 | −2 | < 1 ms |
| Neighbour score smoothing (0.2 × best neighbour) | 76.6 | 91.5 | −5 | < 1 ms |
| MMR over the top 20 | 80.5 | 80.9 | −2 | < 1 ms |
| Binary vectors + float rescoring of top 100 | 83.1 | 91.5 | 0 | none needed (see latency) |
| Small cross-encoder, top 10: mmarco-mMiniLMv2-L12 | 84.4 | 95.7 | +1 (+3 vs int8) | 55–93 ms p50 Apple GPU, ~120 ms CPU |
| Small cross-encoder, top 10: msmarco-MiniLM-L6-en-de | 80.5 | 89.4 | −2 | 30 ms p50 Apple GPU, 60 ms CPU |
| On top of Claude-written context (93.5 / 95.7 with int8): PRF, smoothing, BM25 fusion, MMR, both rerankers | 83.1–92.2 | 91.5–95.7 | 0 to −10 | — |

- **Classical lexical search is not where the gain is.** Proper BM25, stemming and RM3 move words-only search by
  a few questions either way; mixed into the vectors they add at most one question on dev, and test falls.
  The survey explains it: RRF drags a strong dense list toward a weak lexical one (Bruch et al.).
- **Rerankers, even 30-ms ones, hurt once the context sentence is in**; without it the best small one adds 1–3
  questions for 55–90 ms. Not worth the latency.
- **Latency at 100,000 windows (a year+), measured on the M1 Pro:** question → vector ~11 ms (llama-server,
  EmbeddingGemma Q8); brute-force float32 search over 100,000 × 768 in 10.8 ms (numpy/Accelerate); int8 storage
  77 MB (float32 307 MB) at no loss on this set (93.5 vs 92.2 % with context). **Search ≈ 22 ms**, far under the
  100 ms budget; adding FTS5 words for the instant list keeps it < 60 ms (42 ms median on 60,000 turns today).
- **Champion:** EmbeddingGemma-300M, 600-character windows with the context line, an LLM-written context sentence
  per window, int8 vectors, dense only for "ask". Dev answer@5 93.5 %, test 95.7 % (Claude-written sentences).
  Gemma-written sentences: first try wrote English for German windows and broke its JSON in 1 of 4 calls
  (22-minute meeting: 34 of 47 windows, 180 s); prompt fixed (German, plain lines), re-run queued.

## Shipped, and the context sentence written by Gemma (1 Dec 2026)

**Shipped in 0.2.87** (6ae4cefe, merged as 3a2c826e): 600-character windows with the context line, EmbeddingGemma-300M
int8 vectors (`crates/sokki-index/src/windows.rs`, `crates/sokki-engine/src/embed.rs`, `src-tauri/src/meaning_index.rs`),
words merged in at 0.3 (RRF). Run through the shipped code on the real meetings (`crates/sokki/examples/meaning_eval.rs`,
question as typed, 45 s window scoring): R@10 42 % (words) → 90 %; per search 47 ms median, 68 ms p90 including the
question's vector, measured while a release build ran. On Robin's Mac after the update: model download 25 s, 1,952
windows embedded in 38.5 s, ~420 MB RSS, stopped after 10 min idle. Test app (test-cli): 18–26 ms per search.

**Gemma 4 E4B writing the context sentence** (on-device, Sokki's flags, plain "[n] sentence" lines, 6 windows per
call with the 3 before as reference; JSON output broke in 1 of 4 calls and the first prompt wrote English for German
windows): 1,887 of 1,888 windows, 1.1 s per window, ~2.6 min per hour of meeting, peak 5.5 GB.

| EmbeddingGemma int8, dense only | answer@5 dev | answer@5 test | nDCG@10 dev | nDCG@10 test |
|---|---|---|---|---|
| no context sentence (shipped, apart from the words list) | 80.5 % | 91.5 % | 0.62 | 0.64 |
| context sentence by Gemma 4 E4B | 89.6 % | 85.1 % | 0.65 | 0.68 |
| context sentence by Claude Sonnet | 93.5 % | 95.7 % | 0.70 | 0.73 |

Gemma's sentences bring about half of Claude's gain on dev (+7 questions) but lose 3 on test; by the loop's rule
(no test loss of ≥ 2 questions) they are not shipped yet. Its sentences are vaguer and sometimes wrong ("inzusparen"
for "in-housen"). To try: a better prompt (one window at a time with the turn before and after), or the sentence only
for windows that name nobody and nothing.

## Context sentence by the person's CLI (1 Dec 2026)

Task (Robin, 1 Dec): write the context sentence with the coding CLI the person already uses as Sokki's language model,
a fast model per CLI, and never with only on-device models. Shipped in `crates/sokki-engine/src/window_context.rs`:
40 windows per call, the shipped prompt and JSON schema, each CLI run headless as for summaries. Same set and
sample as above (45 meetings, 1,888 windows; EmbeddingGemma int8, dense only), all calls one at a time.

| CLI, model | sentences | CLI time per meeting hour | answer@5 dev | answer@5 test | nDCG@10 dev | nDCG@10 test |
|---|---|---|---|---|---|---|
| none (shipped before) | – | – | 80.5 % | 91.5 % | 0.61 | 0.63 |
| Claude Code, `sonnet` | 1,856 | 98 s | 89.6 % | 100.0 % | 0.69 | 0.76 |
| Codex, `gpt-6-luna` | 1,888 | 313 s | 89.6 % | 95.7 % | 0.69 | 0.73 |
| OpenCode, `google/gemini-4-neon` | 1,888 | 433 s | 89.6 % | 97.9 % | 0.70 | 0.75 |

All three gain on dev (+7 questions) and lose nothing on test, so all three ship. Sonnet is the fastest by 3–4×.
A full archive of ~13 meeting hours costs Sonnet ~22 min of CLI time in ~50 calls. The earlier "Claude Sonnet" row
(93.5 % dev) used a per-meeting prompt from the lab; the shipped batch prompt gives 2 dev questions less, 2 test more.
Script: `scripts/ask-eval/search_lab2.py gen-cli <tag> <kind> <model> all`, then `fill`/`eval` with `gen=ctx-<tag>`.
