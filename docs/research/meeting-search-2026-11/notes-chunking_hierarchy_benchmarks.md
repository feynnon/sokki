# Chunking, hierarchical indexing and benchmarks for meeting-transcript QA

Researched 2026-11-30. Task: concrete, sourced guidance on the retrieval unit for meeting transcripts, adding context to chunks, meetings-first vs. passages, and what meeting / long-conversation QA benchmarks show. Target: local, offline app, small on-device LLM (Gemma 4 E4B, 16k context), German/English ASR transcripts, 45 meetings now, thousands later.

## Q1. Chunking of dialogue / transcripts: turns vs. windows vs. topic segments; splitting long turns, merging short ones

### Takeaway
No unit wins everywhere. Single short turns retrieve "content-free" fragments, whole sessions dilute. Topic segments (SeCom) beat both turn- and session-level memory on two conversational benchmarks at the same token budget. Recall tends to be higher for larger units, but reading works better with smaller units, especially for small readers. Cheap fix with measured benefit: retrieve small, then expand to the neighbouring turns at read time.

### Cited Findings
- **SeCom (ICLR 2025), same token budget (4k tokens on LoCoMo ≈ 5 sessions / 10 segments / 55 turns; 1k on Long-MT-Bench+), GPT4Score:**
  - LoCoMo: turn-level 65.58 (BM25) / 57.99 (MPNet); session-level 63.16 (BM25) / 51.18 (MPNet); full history (13,330 tokens) 54.15; topic-segment level 71.57 (BM25, GPT-4 segmenter) / 69.33 (MPNet, GPT-4 segmenter) / 66.37 (MPNet, Mistral-7B segmenter) / 61.84 (MPNet, RoBERTa segmenter).
  - Long-MT-Bench+: turn 82.85 / 84.91, session 81.27 / 73.38, full history (19,287 tokens) 63.85, SeCom 86.67 (BM25) / 88.81 (MPNet). — [SeCom, arXiv 2502.05589v3](https://arxiv.org/html/2502.05589v3)
- In SeCom, segment quality depends on the segmenter: a 7B LLM segmenter loses about 3 points versus GPT-4, and a RoBERTa segmenter loses about 7.5 (LoCoMo, MPNet). BM25 beat MPNet at turn and session level on LoCoMo by 7–12 points. — [SeCom](https://arxiv.org/html/2502.05589v3)
- SeCom's "denoising" (LLMLingua-2 compression at 75% before indexing) mattered: removing it cost 9.46 GPT4Score points on LoCoMo (69.33 → 59.87) and 1.3 on Long-MT-Bench+. — [SeCom](https://arxiv.org/html/2502.05589v3)
- **LongMemEval, rounds (one user+assistant exchange) vs. sessions:** at equal top-5, session-level values have higher recall (Recall@5 0.706 vs 0.582). Decomposing sessions into rounds "significantly enhances reading performance" with GPT-4o, and gives similar results with Llama 3.1 8B. Llama 3.1 8B "drops sharply beyond 3k retrieved tokens", while GPT-4o keeps improving past 20k. — [LongMemEval, arXiv 2410.10813v2](https://arxiv.org/html/2410.10813v2)
- **LoCoMo original paper (GPT-3.5-turbo-16k reader), overall QA F1:** dialog-turn retrieval scores 31.7 (top-5) / 34.6 (10) / 35.8 (25) / 34.8 (50). Retrieval over "observations" (short LLM-written assertions about each speaker, per session) scores 41.4 at top-5 and falls with more k (38.8 at 10, 37.8 at 50). Session summaries score 29.9–32.5. No retrieval: 22.4. Dialog retrieval has the highest recall (R@50 84.8) but lower F1, which the paper reads as relevant context "buried in noise". Benchmark: 50 conversations, ~300 turns, ~9.2k tokens, ~19 sessions each, 7,512 questions. — [LoCoMo, arXiv 2402.17753](https://arxiv.org/html/2402.17753v1)
- Other studies disagree on the best granularity. MemX reports session→round +2.4 pp Hit@5, and round→fact +24.6 pp (Hit@5 51.6%). An MGAS paper finds temporal questions favour session-level and knowledge-update questions favour turn-level, and supports multi-granularity. A reflective-memory paper (RMM) finds session-level beats turn-level and that per-instance adaptive granularity is best. These are single-paper results with different retrievers. — [MemX 2603.16171](https://arxiv.org/html/2603.16171); [MGAS 2505.19549](https://arxiv.org/pdf/2505.19549); [RMM 2503.08026](https://arxiv.org/pdf/2503.08026) (via search snippets, not fully read)
- **Short-turn failure mode in a real transcript-RAG product (OpenTranscribe issue #523):** average chunk about 17 words. A speaker question returned only "Y" and "Which ones were yours?" as citations. Short turns were merged only into same-speaker chunks, which rarely happens in multi-party meetings. Dropping short turns was rejected because "Yes" can be the answer. The fix shipped as default was **read-time context expansion** (widen each hit to its surrounding exchange, no reindex): citation resolution and validity stayed at 1.0, and 49 of 82 citations were expanded. The author flagged one risk: longer citations are harder to verify. Exchange-level (Q+A across speakers) chunking was kept as a fallback. — [OpenTranscribe #523](https://github.com/attevon-llc/OpenTranscribe/issues/523)
- **GETALP @ AutoMin 2025 (ELITR meetings):** sentence-level retrieval (all-MiniLM-L6-v2 + Doc2Query, FAISS), each hit expanded by ±1 sentence ("in some cases, the answer … was actually contained in the sentence closest to the most similar one"), passages re-ordered by transcript position. Reader: Llama-3.1-8B. Human score 5.65/10 on English test (LLM judge 4.09). ELITR transcripts average 7,000 words, 5.9 speakers and 727 speaker turns. — [GETALP, arXiv 2508.00476](https://arxiv.org/abs/2508.00476)
- **Fixed-size vs. semantic chunking (documents, not dialogue):** "the computational costs associated with semantic chunking are not justified by consistent performance gains" across document retrieval, evidence retrieval and answer generation. — [Qu et al., arXiv 2410.13070 (NAACL 2025 Findings)](https://arxiv.org/abs/2410.13070)
- Topic segmentation of meetings is argued to help indexing because keyword search is weak on ASR output, but that paper measures segmentation accuracy, not QA. — [Solbiati et al., arXiv 2106.12978](https://arxiv.org/html/2106.12978v1)
- MemTab (preprint, self-reported) segments memory streams into semantic chunks with retrieval cues, leaves the source text unmodified, and reports 73.83% on LoCoMo and 84.20% on LongMemEval-S, beating fixed-window baselines. — [MemTab, arXiv 2611.37442](https://arxiv.org/pdf/2611.37442) (search snippet only)

### Inferences
- For a small reader (Gemma E4B, about like Llama 3.1 8B), keep the retrieved context small (≈3k tokens per LongMemEval) and in fine units. Retrieve on turn/window units, then expand each hit to its neighbours (±1–2 turns) and sort by time for reading. This is the pattern that shipped in both GETALP and OpenTranscribe.
- Merge short turns into an exchange window (e.g. turns until ≥ N words, across speakers), not just same-speaker merges. Split very long turns (2–5k chars) at sentence boundaries so each piece fits the embedder and stays specific. I found no study that measures the split threshold itself.
- Topic segmentation gives the biggest measured gain (SeCom, +6 to +18 points over turn/session), but it needs a good segmenter. With a local 7B-class segmenter it was still +8 (vs. turn MPNet) on LoCoMo. A cheap first step is to segment at summary-section boundaries, if the app already writes sectioned summaries.
- BM25 is competitive or better than a small dense model on conversational data (SeCom LoCoMo). Keep lexical search as a first-class signal, which matters for names and ASR-specific terms.

### Gaps
- No paper found that directly measures turn vs. N-turn window vs. topic segment on **meeting** transcripts (QMSum/AMI/ICSI/ELITR) for QA. All granularity numbers come from chat-memory benchmarks (LoCoMo, LongMemEval, Long-MT-Bench+).
- No measurement found for an optimal window size (N turns) or a long-turn split threshold on transcripts.
- No German or ASR-noise-specific chunking study found.

## Q2. Contextual chunk enrichment (Contextual Retrieval, late chunking, metadata, doc2query, facts)

### Takeaway
Prepending 50–100 tokens of LLM-written context per chunk cut retrieval failures by 35% (embeddings), 49% (+contextual BM25) and 67% (+rerank). Late chunking gets close to LLM context without an LLM, at +1.5–1.9 nDCG@10. On conversations, **adding extracted facts to the key (keeping the raw text)** helps, while summaries or keyphrases **instead of** raw text hurt.

### Cited Findings
- **Anthropic Contextual Retrieval (2024):** failure rate = 1 − recall@20, baseline 5.7%. Contextual Embeddings: 3.7% (−35%). + Contextual BM25: 2.9% (−49%). + reranking (top-150 → top-20, Cohere): 1.9% (−67%). Context is usually 50–100 tokens, written by Claude 3 Haiku from the whole document plus the chunk, and prepended before both embedding and BM25 indexing. One-time cost $1.02 per million document tokens with prompt caching (800-token chunks, 8k docs). Passing 20 chunks beat 5 or 10. Domains: code, fiction, arXiv and science papers, not dialogue. — [Anthropic Engineering](https://www.anthropic.com/engineering/contextual-retrieval)
- **Late chunking (Jina, 2024):** embed the whole document with a long-context embedder, then pool per chunk. Averaged nDCG@10 over 3 embedders × 4 BeIR sets: fixed 256-token chunks 52.2 → 54.0 (+1.8); 5-sentence chunks 52.4 → 54.3 (+1.9); semantic 52.4 → 53.8 (+1.5). Largest single gain: NFCorpus 23.5 → 30.0. Late chunking helps most at small chunk sizes. "Long late chunking" handles documents over 8,192 tokens. In one small one-document test, late chunking (0.8516) ≈ LLM contextual embedding (0.8590) vs. naive (0.6343). — [Günther et al., arXiv 2409.04701](https://arxiv.org/html/2409.04701)
- **LongMemEval key expansion (LongMemEval_M, ~500 sessions / 1.5M tokens, Recall@5):**
  - Round values: K=V 0.582; K=V+fact 0.644 (QA GPT-4o 0.615 → 0.657; Llama-3.1-8B 0.518 → 0.566); K=fact only 0.530; K=keyphrase only 0.282; K=V+keyphrase 0.478.
  - Session values: K=V 0.706; K=V+fact 0.732; K=V+summary 0.689; K=summary only 0.572; K=V+keyphrase 0.710.
  - "Using these condensed forms alone does not enhance the memory recall performance." Facts added to the value improve recall by 9.4% and accuracy by 5.4% on average. — [LongMemEval](https://arxiv.org/html/2410.10813v2)
- **Doc2Query on meetings:** GETALP indexes each transcript sentence both by its embedding and by synthetic queries (doc2query-T5 trained on MS MARCO) and takes the union. They report no ablation isolating doc2query. — [GETALP](https://arxiv.org/abs/2508.00476)
- **Metadata on chunks:** a Microsoft Foundry meeting-RAG tutorial attaches meeting title, date, speaker label and timecode to every diarized-turn chunk and retrieves neighbouring turns around a hit. It is a tutorial with no measurement. — [DEV Community / Foundry](https://dev.to/jubinsoni/building-meeting-audio-rag-on-microsoft-foundry-with-fast-transcription-and-foundry-iq-23li)
- EMem indexes short "event" units (self-contained statements with normalized entities, a timestamp and source-turn attribution). For long turns it indexes a short summary of the chunk but shows the full chunk to the QA model. LongMemEval_S: 76.0% (gpt-4o-mini) vs. 55.0% full context. — [EMem, arXiv 2511.17208](https://arxiv.org/html/2511.17208v1)

### Inferences
- Best-evidenced recipe for conversation keys: **raw transcript text + an added short context line** (meeting title/date/speakers plus a one-sentence "what this part is about", or extracted facts/decisions). Never replace the raw text with a summary in the key.
- For an offline app, the context line can be written by the local LLM once per chunk at ingest (background, after the meeting). Late chunking is an LLM-free alternative if the local embedder supports long input, but it is less proven on dialogue and on German.
- The same context line must go into the BM25 index too (Anthropic's −49% needs both).

### Gaps
- No numbers found for Contextual Retrieval or late chunking on dialogue/meeting data, German, or ASR noise.
- No measurement found isolating "speaker + date prefix" alone.

## Q3. Hierarchical retrieval: RAPTOR, summary trees, meetings-first, parent-child / small-to-big

### Takeaway
Summary trees help long single-document QA modestly (RAPTOR +1.8 to +2.7 F1 vs. DPR on QASPER). On conversations, **retrieving summaries as the evidence** is worse than retrieving raw turns (LoCoMo, SeCom, LongMemEval). The pattern that survives is "small-to-big": search small units, possibly with a summary-level key, and give the reader the bigger raw span.

### Cited Findings
- **RAPTOR (ICLR 2024):** 100-token leaf chunks, SBERT, UMAP+GMM clustering, gpt-3.5 summaries (about 72% compression, ~4% of summaries had hallucinations that did not propagate). Best mode: "collapsed tree" (search all levels together) with a 2,000-token budget. QASPER F1 with GPT-4: RAPTOR 55.7 vs. DPR 53.0 vs. BM25 50.2. QuALITY with GPT-3: 62.4 vs. 60.4 vs. 57.3. With UnifiedQA-3B: 56.6 vs. 53.9 vs. 49.9. Non-leaf nodes made up 18.5–57% of retrieved nodes. — [RAPTOR, arXiv 2401.18059](https://arxiv.org/html/2401.18059v1)
- **Summaries as memory on conversations:** LoCoMo session summaries reach 29.9–32.5 F1 vs. observations at 41.4 and dialog turns at 34.6–35.8 ([LoCoMo](https://arxiv.org/html/2402.17753v1)). SeCom: SumMem 53.87, RecurSum 56.25 vs. turn-level BM25 65.58 on LoCoMo ([SeCom](https://arxiv.org/html/2502.05589v3)). LongMemEval: summary-only keys 0.572 vs. raw 0.706 Recall@5 ([LongMemEval](https://arxiv.org/html/2410.10813v2)).
- LoCoMo summaries do the opposite on **recall**: summary R@10 = 90.7 vs. dialog R@10 = 67.5, but QA F1 is lower because summaries lose detail. — [LoCoMo](https://arxiv.org/html/2402.17753v1)
- **Small-to-big in practice:** EMem retrieves on a summary of a long chunk and feeds the full chunk ([EMem](https://arxiv.org/html/2511.17208v1)). GETALP expands each retrieved sentence by ±1 ([GETALP](https://arxiv.org/abs/2508.00476)). OpenTranscribe's read-time expansion became its default ([#523](https://github.com/attevon-llc/OpenTranscribe/issues/523)).
- **Locate-then-answer on meetings:** QMSum (1,808 query–summary pairs over 232 meetings) uses a Locator that finds relevant utterance spans, then a Summarizer on those spans. The authors found existing models struggle with the task. — [QMSum, arXiv 2104.05938](https://arxiv.org/abs/2104.05938)
- **Speaker summaries as a routing tier did not help** in OpenTranscribe: the route fired on 9 of 14 speaker questions but changed almost nothing, and it stays off by default. — [#523](https://github.com/attevon-llc/OpenTranscribe/issues/523)
- A 2026 SemEval system (H-RAG) uses hierarchical parent-child retrieval for multi-turn RAG conversations. Only the title was seen, no numbers. — [arXiv 2605.00631](https://arxiv.org/pdf/2605.00631)

### Inferences
- Use per-meeting summaries and decision lists as **keys or a routing index** (meeting-first filter, or extra key text), never as the cited evidence. The evidence says summaries raise recall (LoCoMo R@10 90.7) but lower answer quality when read in place of the raw text. This fits "cite only transcript lines".
- Two-stage for thousands of meetings: (1) rank meetings by summary/decision-list match + best passage score + date; (2) rank passages inside the top meetings; (3) expand to neighbouring turns. The two-stage step itself is not measured on a benchmark; it is an inference from RAPTOR's collapsed tree and LoCoMo's summary recall.
- RAPTOR's collapsed tree (search summaries and leaves together, one budget) is the simplest hierarchical variant and the measured one.

### Gaps
- No benchmark numbers found for a "meetings first, then lines" two-stage retriever on meeting data.
- LlamaIndex/LangChain small-to-big / parent-document docs were not fetched; I found no vendor measurements for them.

## Q4. Meeting and long-conversation QA benchmarks: what wins, key numbers, small LLMs

### Takeaway
Retrieval over a fine unit beats stuffing the full history into a model on every conversational memory benchmark checked (LongMemEval, LoCoMo, Long-MT-Bench+). Small models suffer more from long context and from too much retrieved text. On single meetings that fit the window (ELITR, ~12k tokens), long-context Llama-3.1-8B scores high without retrieval.

### Cited Findings
- **LongMemEval (ICLR 2025):** 500 questions, 5 abilities (information extraction, multi-session reasoning, temporal reasoning, knowledge updates, abstention). LongMemEval_S ≈ 115k tokens (~50 sessions); _M ≈ 500 sessions (~1.5M tokens).
  - Full history vs. oracle evidence: GPT-4o 0.606 vs. 0.870 (−30%); Llama-3.1-8B 0.454 vs. 0.710 (−36%). With Chain-of-Note, Llama-8B falls to 0.420.
  - Commercial assistants: ChatGPT −37% and Coze −64% vs. offline reading.
  - Reading format (JSON + Chain-of-Note) is worth up to 10 points for GPT-4o. — [LongMemEval](https://arxiv.org/html/2410.10813v2)
- **LoCoMo:** best RAG was observations at top-5 (41.4 F1), compared with no-retrieval 22.4 and dialog turns 31.7–35.8. More k hurt the adversarial (unanswerable) category: dialog 31.9 at top-5 → 17.0 at top-50. — [LoCoMo](https://arxiv.org/html/2402.17753v1)
- **SeCom:** retrieval at a 4k budget beats full history (LoCoMo 54.15; Long-MT-Bench+ 63.85) by 10–25 points. — [SeCom](https://arxiv.org/html/2502.05589v3)
- **EMem (event units + LLM relevance filter):** LoCoMo 0.780 (gpt-4o-mini) vs. full context 0.723, Mem0 0.613, Zep 0.585. LongMemEval_S 76.0% vs. full context 55.0%. — [EMem](https://arxiv.org/html/2511.17208v1)
- **Zep (temporal knowledge graph) on LongMemEval_S, gpt-4o-mini:** 55.4% → 63.8%; gpt-4o: 60.2% → 71.2%. Context drops from ~115k to ~1.6k tokens and latency from ~31 s to ~3 s. — [Zep, arXiv 2501.13956](https://arxiv.org/html/2501.13956v1)
- **ELITR-Bench (COLING 2025), meetings:** 18 English ELITR meetings (test 8), 271 questions (who/what/when/how many), transcripts ~11–13k tokens. No RAG tested; full transcript in context, GPT-4 judge 1–10.
  - Test QA: GPT-4o 8.44, GPT-4 8.39, Llama-3.1-8B 7.83, GPT-3.5 7.44, Phi-3-small 7.34.
  - ASR noise (effective WER 21–71%): the gap between the open models and GPT-4o widened as noise grew, though exact values are only in a figure.
  - No strong lost-in-the-middle effect. — [ELITR-Bench, arXiv 2403.20262v3](https://arxiv.org/html/2403.20262v3)
- **GETALP RAG on the same ELITR test set** (sentence retrieval, Llama-3.1-8B): human 5.65/10, LLM judge 4.09. The judge differs from ELITR-Bench's GPT-4 scale, so the scores cannot be compared directly, but RAG was clearly not better than long context for single ~12k meetings. — [GETALP](https://arxiv.org/abs/2508.00476)
- **QMSum:** 232 meetings (AMI, ICSI, parliamentary committees), 1,808 query-based summaries; locate-then-summarize baseline. — [QMSum](https://arxiv.org/abs/2104.05938)

### Inferences
- For one meeting that fits in 16k, giving Gemma the whole transcript may beat a poor retriever (ELITR vs. GETALP). For questions across 45 → thousands of meetings, retrieval with a tight budget (~3k tokens for an 8B-class reader) is necessary and measured to beat full context.
- Cap the passage count. More k hurt both F1 and abstention in LoCoMo and the 8B reader in LongMemEval.

### Gaps
- MeetingBank, MediaSum, AMI/ICSI QA and MSC were not covered in this pass: no retrieval-setup numbers collected.
- No benchmark numbers for Gemma (any version) on these tasks were found.
- ELITR-Bench noisy-transcript scores exist only in a figure.

## Q5. Temporal questions ("what did we decide last", "how did X evolve")

### Takeaway
Time-agnostic retrieval does poorly on temporal questions. What helps: a timestamp on every unit, time-aware query expansion (the LLM turns the question into a date range, which filters candidates) and validity intervals for facts that change. Gains are moderate (+3 to +7 pts recall), and smaller with an 8B model as the expander.

### Cited Findings
- **LongMemEval time-aware query expansion** (temporal subset, Recall@5): session K=V+fact 0.684 → 0.722 with GPT-4o-generated time ranges; round K=V+fact 0.489 → 0.526. Average recall gains of 11.3% (rounds) and 6.8% (sessions). Llama-3.1-8B is the weakest at generating time ranges (round K=V+fact 0.481, below the 0.489 baseline). The authors report that naive time-agnostic designs perform poorly on temporal reasoning. — [LongMemEval](https://arxiv.org/html/2410.10813v2)
- **Zep bi-temporal edges:** each fact stores t_valid/t_invalid (world time) and created/expired (ingest time). Relative expressions are resolved against the message timestamp. A contradicting new fact sets the old fact's t_invalid. LongMemEval temporal-reasoning: 36.5% → 54.1% (gpt-4o-mini), 45.1% → 62.4% (gpt-4o). Knowledge-update: 76.9 → 74.4 (mini), 78.2 → 83.3 (4o). — [Zep](https://arxiv.org/html/2501.13956v1)
- Multi-granularity: temporal questions do best with session-level units, knowledge-update questions with turn-level units. — [MGAS 2505.19549](https://arxiv.org/pdf/2505.19549) (search snippet)
- A bitemporal memory store reports 80% R@10 on knowledge-update with its time-travel path, but temporal-reasoning recall fell from 50% to 37.5% from post-filter dilution. — [arXiv 2607.26520](https://arxiv.org/html/2607.26520v1) (search snippet)
- EMem gives every unit a timestamp from the session date and puts session dates in the QA context (no ablation). LoCoMo temporal: 0.771 vs. Nemori 0.710. — [EMem](https://arxiv.org/html/2511.17208v1)
- In LoCoMo, observation retrieval nearly doubled temporal F1 compared with dialog turns (41.9 vs. 21.3–26.2). — [LoCoMo](https://arxiv.org/html/2402.17753v1)

### Inferences
- Cheap and robust for Sokki: put the meeting date (and speaker) on every chunk and passage shown to the reader, and sort the passages shown to Gemma by date. For "latest decision", rank or filter by recency within the matched set. Resolve "last week" etc. with a deterministic date parser rather than asking the 8B-class model to produce ranges (LongMemEval shows the 8B expander adds nothing).
- For "how did X evolve", retrieve per meeting (top passage per meeting across many meetings) and present them in chronological order, instead of the global top-k, which may cluster in one meeting.
- A per-meeting decision list with dates is the natural "knowledge update" index: newest decision wins, older ones are marked as superseded. The answer still cites transcript lines.

### Gaps
- No meeting-specific temporal QA benchmark found.
- No ablation found of "sort by date" alone vs. relevance order for the reader.
