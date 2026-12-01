# Query side of RAG for a small local LLM (Gemma 4 E4B, offline Mac): rewriting, filters, reranking, prompt building, citations

Researched 2026-11-30. Task: sourced recommendation for the pipeline from user question to cited answer, for a 4B answering model with 16k context, ~500 prompt tok/s on M1 Pro, German + English.
Source note: items marked "(abstract, not re-fetched)" are from well-known paper abstracts I did not re-open in this session; the rest were fetched or seen in search results on 2026-11-30.

## Query transformation (keywords, multi-query, expansion, HyDE, step-back, decomposition)

### Takeaway
LLM query expansion/rewriting helps weak first-stage retrievers (BM25, small dense models) and often hurts strong ones; gains are dataset-dependent, depend on LLM scale, and gating does not reliably beat "never rewrite". For a meeting search with hybrid BM25+dense plus a reranker, a cheap, deterministic path (original query always kept, LLM rewrite only as an *additional* query fused by RRF) is the safe default; decomposition/step-back only for clearly multi-hop or "how did X evolve" questions.

### Cited Findings
- Across 11 expansion techniques, 12 datasets and 24 retrievers, expansion gains are strongly negatively correlated with retriever strength: expansion "improves scores for weaker models, but generally harms stronger models"; failures come from added noise causing false positives in the top ranks. Recommendation: use only for weak retrievers or strong domain shift — [Weller et al., "When do Generative Query and Document Expansions Fail?" arXiv 2309.08541](https://arxiv.org/abs/2309.08541)
- Prompt-only single-step rewriting (dense retrieval, nDCG@10): FiQA −9.0%, TREC-COVID +5.1%, SciFact no significant effect; lexical substitution occurs in 95% of rewrites; drops coincide with lower lexical overlap with relevant docs (rewrite replaces domain terms); feature-based gating reduces worst cases but "does not reliably outperform never rewriting", even oracle selection gives modest gains — [Kotte, arXiv 2603.13301 (Mar 2026)](https://arxiv.org/abs/2603.13301)
- A 2025 ACL Findings paper notes that LLM-based query expansion performance "heavily depends on the scale of the LLM employed" — [ACL Findings 2025.findings-acl.8](https://preview.aclanthology.org/landing_page/2025.findings-acl.8.pdf) (seen via search snippet)
- HyDE works well with dense retrievers (Contriever) but reportedly poorly with lexical retrievers; Query2doc helps both sparse and dense, but strong rankers benefit less — [Exploring the Best Practices of Query Expansion with LLMs, arXiv 2401.06311](https://arxiv.org/html/2401.06311v3) (search snippet)
- HyDE: zero-shot hypothetical document, encoded with unsupervised Contriever, outperforms unsupervised Contriever substantially and is competitive with fine-tuned retrievers across web search, QA, fact verification and non-English languages (abstract, not re-fetched) — [Gao et al., arXiv 2212.10496](https://arxiv.org/abs/2212.10496)
- Query2doc: few-shot LLM pseudo-document appended to the query boosts BM25 by 3%–15% on MS MARCO / TREC DL "without fine-tuning" (abstract, not re-fetched) — [Wang et al., arXiv 2303.07678](https://arxiv.org/abs/2303.07678)
- Step-back prompting (ask a more abstract question first) improved PaLM-2L by up to 27% on TimeQA and 7% on MuSiQue (abstract, not re-fetched) — [Zheng et al., arXiv 2310.06117](https://arxiv.org/abs/2310.06117)
- Multilingual / cross-lingual: different expansion approaches win for different model/query-type combinations; shorter queries benefit from less elaborate prompting; the largest gains are in languages with the weakest baselines; LLM expansion's main limitation is introducing irrelevant info — [Macmillan-Scott et al., arXiv 2511.19325 (Nov 2025)](https://arxiv.org/html/2511.19325v1). A survey notes multilingual query expansion research "remains limited" — [arXiv 2510.00908](https://arxiv.org/pdf/2510.00908)
- Comparisons across expansion methods are hard because studies use different LLMs/retrievers/protocols; Sadeghi & Lin compare 13 methods × 22 LLM configs × 25 collections — [Sadeghi & Lin, SIGIR-AP 2026](https://cs.uwaterloo.ca/%7Ejimmylin/publications/Sadeghi_Lin_SIGIR-AP2026b.pdf) (search snippet; headline numbers not read)

### Inferences
- Meeting transcripts are an out-of-domain corpus (spoken, ASR errors, German/English mix), so lexical alignment matters: rewrites that replace the user's own words (names, project terms) risk exactly the FiQA-style regression. Keep the original query as one leg of the fusion and add the rewrite as a second leg, never replace.
- Cost on the target hardware: one rewrite call = prompt (~300–600 tokens incl. instructions) ≈ 0.6–1.2 s prefill at 500 tok/s plus ~30–60 output tokens of decode — on the order of 1–2 s before retrieval can start. HyDE (100–200 generated tokens) is several seconds of decode; not worth it on the critical path for a 4B model. Multi-query multiplies retrieval but not LLM cost if all variants come from one call.
- Cross-lingual expansion (DE↔EN) is the one LLM-expansion case with a plausible large win here (mixed-language meetings; weakest-baseline languages gain most per 2511.19325), but a multilingual embedding model may already cover it — measure on the Sokki ask eval before adding.
- Decomposition / step-back makes sense only behind a cheap classifier ("evolve", "over time", "compared to", "since when") — it triggers multiple retrievals and a longer final prompt.

### Gaps
- No German-specific numbers for HyDE/Query2doc/multi-query on MIRACL-de or similar were found.
- No measured quality of a ~4B model (Gemma/Qwen3-4B) as query rewriter vs. a large LLM on a standard benchmark found in this session.

## Self-querying / filter extraction ("last week", "with Anna", "in the Zoom call")

### Takeaway
LLM filter extraction is reliable for explicit categorical facets but fragile for dates: even ChatGPT missed most temporal filters in one study, and wrong hard filters can make results worse than no filter. Resolve relative dates in code where possible, use soft (boost) rather than hard filters, show the interpreted filter in the UI.

### Cited Findings
- Multi-Meta-RAG used ChatGPT few-shot to extract metadata filters: source filters reliable, but a date filter was extracted for only ~16% of queries while ~23% of queries were temporal, and it sometimes chose wrong comparison operators — [Multi-Meta-RAG, arXiv 2406.13213](https://arxiv.org/pdf/2406.13213)
- In a temporal-sensitive RAG QA dataset, a temporal filter often scored below plain RAG, suggesting wrong date extraction hurts — [arXiv 2508.12282](https://arxiv.org/pdf/2508.12282) (search snippet)
- Practitioner guidance: give the LLM the metadata schema + examples, validate against the schema, prefer "soft" filtering (boost matches rather than discarding the rest); regex rules break on the variety of natural time expressions; fold date-range parsing into an existing intent-classifier call; on vague expressions use a default window with reduced weight and show the interpreted range so users can correct it — [dev.to self-querying](https://dev.to/rushanksavant/self-querying-retrieval-4njo); [osisdie blog 2026](https://osisdie.github.io/blog/2026/multi-task-intent-llm/)

### Inferences
- For Sokki the filter vocabulary is small and closed (participants from meeting metadata, apps like Zoom/Teams/Meet, dates). A grammar/JSON-schema-constrained output (llama.cpp GBNF / JSON schema) with an enum of known participant names and apps makes the small model's job classification, not generation; the code then resolves "letzte Woche"/"last week" against today's date. Constrained decoding guarantees parseable output, not correct output.
- Cheaper still: string-match known participant names and app names in code (no LLM), and only send the date phrase to the LLM (or a rule table for the ~20 common DE/EN relative expressions) — consistent with the project rule "as few rules as possible": add the LLM path only if real questions show the need.
- Apply filters as boosts or as a first pass with fallback to unfiltered when the filtered set is empty/weak.

### Gaps
- No published accuracy for 4B-class models on DE/EN relative-date extraction found; needs an own eval.

## Local rerankers (cross-encoders, LLM rerankers, late interaction)

### Takeaway
A 0.3–0.6B cross-encoder reranker over the top 50–100 hybrid candidates is the best-evidenced quality lever; vendor benchmarks disagree on which 0.6B model leads, and for multilingual (MIRACL) bge-reranker-v2-m3 and jina-reranker-v3 score highest among small models, while Qwen3-Reranker-0.6B leads on Qwen's own MMTEB-R. Expect ~0.1–0.5 s per 100 short passages on Apple Silicon (only an M5 Max number found; M1 Pro will be slower), so rerank must be measured in-app.

### Cited Findings
- Jina's table (top-100 from jina-embeddings-v3; BEIR / MIRACL / MKQA nDCG@10): jina-reranker-v3 0.6B 61.94 / 66.83 / 67.92; jina-reranker-v2 0.3B 57.06 / 63.65 / 67.90; bge-reranker-v2-m3 0.6B 56.51 / **69.32** / 67.88; mxbai-rerank-base-v2 0.5B 58.40 / 55.32 / 64.24; mxbai-rerank-large-v2 1.5B 61.44 / 57.94 / 67.06; Qwen3-Reranker-0.6B 56.28 / 57.70 / 65.34; Qwen3-Reranker-4B 61.16 / 67.52 / 67.52. jina-reranker-v3 is listwise (up to 64 docs per window, 131k context) and stable across input orderings. No latency or German breakdown given — [Jina AI, jina-reranker-v3](https://jina.ai/news/jina-reranker-v3-0-6b-listwise-reranker-for-sota-multilingual-retrieval/)
- Qwen's table (top-100 from Qwen3-Embedding-0.6B; MTEB-R / MMTEB-R / MLDR): Qwen3-Reranker-0.6B 65.80 / 66.36 / 67.28; bge-reranker-v2-m3 57.03 / 58.36 / 59.51; jina-multilingual-reranker-v2-base 58.22 / 63.73 / 39.66; gte-multilingual-reranker-base 59.51 / 59.44 / 66.33. Qwen3-Reranker-0.6B: Apache-2.0, 32k context, 100+ languages, scores = P("yes") vs "no"; task instructions add 1–5%, write instructions in English — [Qwen3-Reranker-0.6B model card](https://huggingface.co/Qwen/Qwen3-Reranker-0.6B); [Qwen3 Embedding paper arXiv 2506.05176](https://arxiv.org/abs/2506.05176)
- These two vendor tables contradict each other on Qwen3-Reranker-0.6B vs bge-reranker-v2-m3 (Qwen: Qwen ahead by 8 points on MMTEB-R; Jina: bge ahead by 11.6 on MIRACL). A 2026 third-party paper reports jina-reranker-v3 generally highest and Qwen3-0.6B usually lowest among the three — [Querit-Reranker arXiv 2606.19037](https://arxiv.org/pdf/2606.19037) (search snippet; benchmark not verified)
- Latency (only Apple Silicon numbers found, M5 Max 40-core GPU, MLX, Q4, top-100 candidates, doc length/batch not stated): BGE Reranker v2 (568M) median 84 ms / p99 142 ms / 1.2 GB; Qwen3-Reranker-4B median 312 ms / p99 478 ms / 6.8 GB; NDCG@10 0.612 vs 0.671 on a BEIR subset. Vendor-blog quality; treat as indicative — [Contra Collective, June 2026](https://contracollective.com/blog/bge-reranker-v2-vs-cohere-rerank-3-vs-qwen3-reranker-m5-max-mlx-2026)
- A Core ML port of bge-reranker-base targets the Apple Neural Engine (no latency given) — [HF tcashel/bge-reranker-base-coreml](https://huggingface.co/tcashel/bge-reranker-base-coreml)
- RankGPT: LLMs as listwise (permutation) rerankers with a sliding window; GPT-4 beat strong supervised rerankers on TREC/BEIR, and a 440M model distilled from ChatGPT permutations outperformed a 3B monoT5 on BEIR (abstract, not re-fetched) — [Sun et al., arXiv 2304.09542](https://arxiv.org/abs/2304.09542)

### Inferences
- LLM-as-reranker with the 4B answering model is a poor trade here: listwise ranking of 50–100 passages = several thousand prompt tokens (≈ 6–20 s at 500 tok/s) before answering, vs. ~0.1–0.5 s for a dedicated 0.6B cross-encoder; RankGPT's strong results came from GPT-4-class models.
- Memory: a 0.6B reranker at Q8/F16 is ~0.6–1.2 GB, compatible with a ~5 GB LLM on 16 GB+ Macs; Qwen3-Reranker-4B (6.8 GB Q4 measured) is not.
- For meeting turns (short, ~50–150 tokens) cross-encoder cost scales with candidates × length; cap at 50 candidates and ~256 tokens each to keep M1 Pro latency sub-second (to be measured).
- Choose between bge-reranker-v2-m3, jina-reranker-v3 and Qwen3-Reranker-0.6B on Sokki's own DE/EN ask eval — public benchmarks conflict. Check licences: bge-reranker-v2-m3 and Qwen3-Reranker are Apache-2.0 (Qwen card confirmed); jina-reranker-v3 licence not verified (Jina models have often been CC-BY-NC — must check before shipping).
- ColBERT/late interaction: no measured multilingual Apple Silicon numbers found in this session; likely not worth a second index type for a personal corpus that fits in RAM.

### Gaps
- No M1/M1 Pro reranker latency measurement found; no German-only reranker numbers; no llama.cpp rerank (`/rerank`, GGUF) Apple numbers.
- ColBERT (Jina-ColBERT-v2, answerai-colbert) multilingual quality vs cross-encoders not researched in depth.

## Context construction, citations and abstention for a 4B model

### Takeaway
The dominant risk for sub-8B models is not retrieval but *using* the context: even with an oracle passage they often ignore it, and adding context can destroy answers they had right. So: few, high-precision passages (reranked, deduplicated, ~5–10), clearly numbered, relevant ones at the start/end, and citations verified by code after generation rather than trusted.

### Cited Findings
- Small-model utilization bottleneck: across 360M–8B models (SmolLM2, Qwen2.5, Llama 3.1), even with oracle retrieval models fail to extract the correct answer on 85–100% of questions they could not answer alone; adding retrieved context destroys 42–100% of answers previously correct without it; dominant failure in 2,588 oracle failures = "irrelevant generation" (ignoring the context); authors conclude that below 7B, utilization, not retrieval, is the main limit and RAG can be net negative under standard conditions — [Pandey et al., "Can Small Language Models Use What They Retrieve?", arXiv 2603.11513 (Mar 2026)](https://arxiv.org/abs/2603.11513)
- Lost in the middle: performance degrades when relevant info is in the middle of long contexts; in retriever-reader tests, accuracy saturates long before recall (20→50 docs ≈ +1.5% for GPT-3.5-Turbo) — [Liu et al., TACL 2024, arXiv 2307.03172](https://arxiv.org/abs/2307.03172)
- With top-5/top-10 and Qwen2.5-7B: random passages don't hurt, *distracting* (similar but non-answering) passages do; both relevant and distracting passages show U-shaped positional bias; reordering strategies did not beat random shuffling — [Cuconasu et al., EMNLP 2025, arXiv 2505.15561](https://arxiv.org/html/2505.15561v2)
- More retrieved passages does not consistently improve long-context LLM RAG because of hard negatives; reordering by lost-in-the-middle pattern proposed as mitigation — [ICLR 2025 paper (Long-context LLMs meet RAG)](https://proceedings.iclr.cc/paper_files/paper/2025/file/5df5b1f121c915d8bdd00db6aac20827-Paper-Conference.pdf) (search snippet)
- Different LLMs show distinct positional bias patterns — [Hutter et al.](https://pure.uva.nl/ws/files/246521941/978-3-031-88708-6_16.pdf) (search snippet)
- Citations: ALCE benchmark measures fluency, correctness and citation recall/precision (NLI-based, cannot detect partial support); systems had "considerable room for improvement" — [Gao et al., arXiv 2305.14627](https://arxiv.org/pdf/2305.14627)
- Smaller models struggle even with simple 1-to-1 citation relations; all models under-generate citations and struggle with multi-document reasoning — [arXiv 2510.20303](https://arxiv.org/pdf/2510.20303v2) (search snippet)
- Sentence-level citation constraints degrade attribution quality by 16–276% vs the best granularity across 8B–120B models — [arXiv 2604.01432](https://arxiv.org/html/2604.01432v2) (search snippet)
- Post-hoc citation correction (CiteFix: re-match generated cites against retrieved docs) gave a 15.46% relative improvement in overall RAG accuracy; cites ~74% citation accuracy for popular generative search engines — [CiteFix, arXiv 2504.15629](https://arxiv.org/pdf/2504.15629)
- Generation-time vs post-hoc citation compared holistically — [arXiv 2509.21557](https://arxiv.org/html/2509.21557v2) (not read in detail)

### Inferences
- Budget at 500 tok/s: 10 passages × ~150 tokens + instructions ≈ 2k tokens ≈ 4 s prefill on M1 Pro; 30 passages ≈ 10 s. Given saturation and distraction results, 6–10 reranked passages is the sweet spot; use a reranker score cutoff to drop weak ones (fewer distractors beats more recall for a 4B reader).
- Passage = one turn plus ±1 neighbour turn (speaker-labelled), merged when adjacent, deduplicated; group by meeting with a one-line header (title, date, participants) — short meeting summaries as orientation only, not as citable evidence (consistent with Robin's "cited passages, always" rule).
- Order: best passages first (and optionally the second-best last); grouping chronologically within a meeting helps "how did X evolve" questions. Evidence that clever reordering helps is weak (Cuconasu), so keep it simple.
- Citations: number passages [1]..[n]; ask for an answer where each sentence ends with [k]; then verify by code: drop cites to non-existent ids, and check lexical/embedding overlap between the sentence and the cited passage (CiteFix-style), re-pointing or removing unsupported cites. JSON schema output ({answer_sentences:[{text, cites:[int]}], found:bool}) makes parsing reliable with llama.cpp grammars, but grammar-constrained decoding can reduce answer quality for small models — test both.
- "Quote-then-answer" (extract verbatim quotes first, then answer) suits the "show passages" UX and allows exact verification by string match, at the cost of extra decode tokens (~10–20 tok/s decode class → seconds).
- Abstention: given the 85–100% oracle-failure rate, gate on retrieval (if top reranker score < threshold → say "nicht gefunden" and show the closest passages) rather than relying on the 4B model's self-calibration.

### Gaps
- No ALCE-style citation scores found for Gemma-class 4B models; no direct evidence on whether 2603.11513's failure rates hold for instruction-tuned 2025–2026 4B models like Gemma 4 E4B / Qwen3-4B (paper used SmolLM2, Qwen2.5, Llama 3.1).
- No published comparison of JSON-schema-constrained vs free-text citation formats for small models.

## Agentic / iterative retrieval vs single-shot for small models

### Takeaway
Agentic multi-round search shows large recall gains with frontier models, but small models (<4B) as search agents mainly fail by guessing from parametric memory and lag teachers substantially; at 500 tok/s each extra round costs several seconds. Single-shot (with fused multi-query and reranking) is the right default; allow at most one code-driven follow-up retrieval.

### Cited Findings
- One-shot vs iterative retrieval: 48% of traditional RAG failures were due to not finding the golden chunk in top-k; iterative agent proposed — [Fishing for Answers, arXiv 2509.04820](https://arxiv.org/html/2509.04820v1) (model sizes not verified)
- Small (<4B) search agents: main failure mode is parametric hallucination ("guessing" instead of searching); a distilled Qwen3-1.7B still lagged its teacher 47.9% vs 60.3% — [Search, Do not Guess, arXiv 2604.04651](https://arxiv.org/html/2604.04651)
- Compact 350M–1.2B models can be trained for adaptive multi-round retrieval with substantial gains (requires training) — [Think Before You Retrieve, arXiv 2511.07581](https://arxiv.org/html/2511.07581v1)
- Enterprise agentic RAG shows large recall gains over single-shot, but with GPT-5-mini / Claude Sonnet 4.5 — [AgenticRAG, arXiv 2605.05538](https://arxiv.org/pdf/2605.05538)

### Inferences
- Without fine-tuning, an off-the-shelf 4B model as a search-loop controller adds latency (each round ≈ 1–3 s of prefill+decode) and a hallucination risk; a deterministic second pass (e.g., expand to the neighbouring turns / same-meeting turns of top hits, or a decomposition only for detected multi-hop questions) captures part of the benefit at no LLM cost.

### Gaps
- No direct single-shot vs agentic comparison on a 4B instruction model found.

## Streaming and perceived latency

### Takeaway
No rigorous source found in this session; standard practice (inferred, not cited) is to show ranked passages immediately after retrieval+rerank (sub-second) and stream the answer as tokens arrive.

### Cited Findings
- None found with measurements in this session.

### Inferences
- Pipeline timing estimate on M1 Pro: hybrid retrieval tens of ms → rerank 50 short passages ~0.2–0.5 s (to measure) → passages shown → prefill ~2k tokens ≈ 4 s → streamed answer. The 4 s prefill dominates; caching the static instruction prefix (llama.cpp prompt/KV cache) removes its share from every question. Putting the instructions first and passages last maximises prefix reuse.
- Any LLM-based query rewriting before retrieval delays the passage list by 1–2 s; run it in parallel with retrieval of the original query and merge when ready, or skip it.

### Gaps
- No user-study data on perceived latency for "passages first, answer streamed" RAG UIs located; Anthropic/Cohere/Vespa engineering posts were not retrieved within the tool budget.
