# Local embedding models and hybrid (FTS5 + dense) retrieval for German/English meeting transcripts on a Mac

Research date: 2026-11-30. Scope: on-device dense/sparse retrieval for Sokki's meeting search, to sit next to the existing SQLite FTS5 index. Most model scores below are vendor-reported (model cards or the vendor's own paper); this is marked where it matters.

## 1. Which small multilingual embedding models are best for German+English retrieval (2025/2026)?

### Takeaway
On the shared MMTEB (MTEB Multilingual v2) table, Qwen3-Embedding-0.6B (Apache-2.0, 1024d, MRL, 32k context) is the strongest small open model on retrieval (64.6), then EmbeddingGemma-300M (62.5, 768d, MRL, 2k context, Gemma licence), then mE5-large-instruct (57.1), gte-multilingual-base (56.5), jina-v3 (55.8) and bge-m3 (54.6). EmbeddingGemma is the best quality per parameter and has by far the best published cross-lingual score among small models (XTREME-UP 47.7 vs bge-m3 26.9). bge-m3 is the only one that also gives a learned sparse vector and ColBERT vectors, and leads MIRACL among the older ones. jina-v3 (CC-BY-NC) and jina-v4 (Qwen Research Licence, 3.8B) are ruled out by licence/size for a shipped app.

### Cited Findings
**MTEB(Multilingual, v2) — Mean(Task) / Mean(Type) / Retrieval** (table from EmbeddingGemma paper, Google; Qwen numbers also on the Qwen card):
- Qwen3-Embedding-0.6B: 64.34 / 56.01 / 64.65 — [EmbeddingGemma paper, Table 5](https://arxiv.org/html/2509.20354v3); same numbers (64.33 / 64.64) on [Qwen3-Embedding-0.6B card](https://huggingface.co/Qwen/Qwen3-Embedding-0.6B)
- Qwen3-Embedding-4B: 69.45 mean, 69.60 retrieval; 8B: 70.58 / 70.88 — [Qwen3-Embedding-0.6B card](https://huggingface.co/Qwen/Qwen3-Embedding-0.6B) (vendor-reported)
- EmbeddingGemma-300M (768d): 61.15 / 54.31 / 62.49 — [EmbeddingGemma paper](https://arxiv.org/html/2509.20354v3)
- multilingual-e5-large-instruct: 63.22 / 55.08 / 57.12 — [EmbeddingGemma paper](https://arxiv.org/html/2509.20354v3)
- gte-multilingual-base: 58.24 / 51.44 / 56.50 — same
- bge-m3: 59.56 / 52.18 / 54.60 — same
- jina-embeddings-v3: 58.37 / 50.66 / 55.76 — same
- Gemini Embedding (cloud, reference): 68.37 / 59.59 / 67.71; OpenAI text-embedding-3-large: 58.93 / 51.41 / 59.27 — same
- Sub-500M table: multilingual-e5-base 57.0 / 49.8 / 52.7; multilingual-e5-small 55.8 / 49.0 / 49.3; snowflake-arctic-embed-m-v2.0 53.7 / 46.9 / 54.8; granite-embedding-278m-multilingual 53.7 / 47.2 / 52.2 — [EmbeddingGemma paper, Table 6](https://arxiv.org/html/2509.20354v3)

**Cross-lingual retrieval** (most relevant for DE question → EN passage):
- XTREME-UP MRR@10: EmbeddingGemma 47.72, bge-m3 26.91, gte-multilingual-base 19.05, mE5-large-instruct 18.68, Gemini Embedding 64.33 — [EmbeddingGemma paper, Table 5](https://arxiv.org/html/2509.20354v3)
- XOR-Retrieve Recall@5kt: EmbeddingGemma 84.14, Gemini Embedding 90.42, Cohere multilingual v3 68.76 — same
- MKQA Recall@100 (avg / de): BM25 39.9 / 35.4; mE5-large 70.9 / 76.9; OpenAI-3 69.5 / 73.6; bge-m3 dense 75.1 / 76.2; bge-m3 all 75.5 / 76.3 — [BGE-M3 paper, Table 3](https://arxiv.org/html/2402.03216v3)

**MIRACL (monolingual multilingual retrieval, nDCG@10)**:
- BGE-M3 paper (avg / de): BM25 31.9 / 12.0; mE5-large 65.4 / 56.4; E5-mistral-7b 62.2 / 54.0; OpenAI-3 54.9 / –; M3 dense 67.8 / 56.8; M3 sparse 53.9 / 32.2; M3 multi-vec 69.0 / 57.9; M3 dense+sparse 68.9 / 57.6; M3 all 70.0 / 59.8 — [BGE-M3 paper, Table 2](https://arxiv.org/html/2402.03216v3)
- Nomic card (MIRACL avg): nomic-embed-text-v2-moe 65.8; mE5-base 62.3; mGTE-base 63.4; arctic-embed-v2-base 59.9; bge-m3 69.2; arctic-embed-v2-large 66.0; mE5-large 66.5 — [nomic-embed-text-v2-moe card](https://huggingface.co/nomic-ai/nomic-embed-text-v2-moe) (vendor-reported)
- Snowflake card (MIRACL(4) / CLEF focused / CLEF full, nDCG@10; CLEF includes German): arctic-embed-l-v2.0 55.8 / 52.9 / 54.3; bge-m3 56.8 / 40.8 / 41.3; mE5 (large-size row) 54.0 / 43.0 / 34.6; gte 52.3 / 47.7 / 53.1 — [snowflake-arctic-embed-l-v2.0 card](https://huggingface.co/Snowflake/snowflake-arctic-embed-l-v2.0) (vendor-reported)
- granite-embedding-278m-multilingual: MIRACL(18) 58.3, MTEB German (4 tasks) 71.2, MTEB English 48.2 — [granite card](https://huggingface.co/ibm-granite/granite-embedding-278m-multilingual) (vendor-reported)

**Specs**
| Model | Params | Dims (MRL) | Context | Licence | Source |
|---|---|---|---|---|---|
| EmbeddingGemma-300M | 300M | 768 (512/256/128) | 2048 | Gemma terms | [card](https://huggingface.co/google/embeddinggemma-300m) |
| Qwen3-Embedding-0.6B / 4B / 8B | 0.6B / 4B / 8B | up to 1024 (32–1024) for 0.6B | 32k | Apache-2.0 | [card](https://huggingface.co/Qwen/Qwen3-Embedding-0.6B) |
| multilingual-e5-small / base / large | 118M / 278M / 560M (per Snowflake/Nomic tables) | 384 / 768 / 1024, no MRL | 512 | MIT | [card](https://huggingface.co/intfloat/multilingual-e5-small) |
| multilingual-e5-large-instruct | 560M | 1024 | 512 | MIT | [card](https://huggingface.co/intfloat/multilingual-e5-large-instruct) |
| bge-m3 | 568M | 1024 dense + sparse + ColBERT | 8192 | MIT (model card; not verified here) | [paper](https://arxiv.org/html/2402.03216v3) |
| snowflake-arctic-embed-l-v2.0 | 568M (303M non-emb) | 1024, MRL to 256 | 8192 | Apache-2.0 | [card](https://huggingface.co/Snowflake/snowflake-arctic-embed-l-v2.0) |
| nomic-embed-text-v2-moe | 475M total, 305M active | 768 → 256 MRL | 512 | Apache-2.0 | [card](https://huggingface.co/nomic-ai/nomic-embed-text-v2-moe) |
| granite-embedding-278m-multilingual | 278M | 768 | 512 | Apache-2.0; 12 langs incl. German | [card](https://huggingface.co/ibm-granite/granite-embedding-278m-multilingual) |
| jina-embeddings-v3 | ~570M | 1024 (32–1024 MRL) | 8192 | CC-BY-NC-4.0 | [card](https://huggingface.co/jinaai/jina-embeddings-v3) |
| jina-embeddings-v4 | ~3.8B (Qwen2.5-VL-3B base) | 2048 (128–2048 MRL) | – | Qwen Research Licence | [card](https://huggingface.co/jinaai/jina-embeddings-v4) |

**Prompting**
- EmbeddingGemma uses prompts: query `task: search result | query: {text}`, document `title: {title|none} | text: {text}`; activations do not support float16 (use fp32/bf16) — [card](https://huggingface.co/google/embeddinggemma-300m)
- Qwen3-Embedding: put a one-sentence task instruction on queries only; leaving it out costs about 1–5%; write instructions in English even for multilingual use — [card](https://huggingface.co/Qwen/Qwen3-Embedding-0.6B)
- mE5 needs `query: ` / `passage: ` prefixes; mE5-instruct uses `Instruct: …\nQuery: …` — [mE5 card](https://huggingface.co/intfloat/multilingual-e5-small), [mE5-instruct card](https://huggingface.co/intfloat/multilingual-e5-large-instruct)

### Inferences
- For a Mac app shipping German+English: the realistic shortlist is **EmbeddingGemma-300M** (smallest, best cross-lingual among small models, QAT-quantised GGUF exists) and **Qwen3-Embedding-0.6B** (+2 retrieval points on MMTEB, Apache-2.0, long context, 2x params). bge-m3 is the choice only if its sparse/ColBERT outputs are wanted, but sparse adds little where FTS5 already exists (see Q4).
- Context: EmbeddingGemma's 2048-token limit is enough for turn- or paragraph-sized transcript chunks; 512-token models (mE5, nomic, granite) force smaller chunks.
- Benchmarks are clean written text; none tests ASR-noisy spoken German. A small in-house eval on real meetings (Sokki already has an ask eval harness) should decide between the two finalists.

### Gaps
- No MTEB(deu)-specific retrieval numbers found for EmbeddingGemma or Qwen3-0.6B; only granite reports "MTEB German (4)".
- No MMTEB row found for snowflake-arctic-embed-l-v2.0, nomic-v2-moe or granite-r2 in the same table; the cross-model MIRACL tables come from different vendors with different subsets, so they are not directly comparable.
- granite-embedding multilingual r2 card could not be fetched (repo path not found); not assessed.
- Licence of bge-m3 taken from general knowledge (MIT), not re-verified in this session.

## 2. Running on a Mac: runtimes, throughput, RAM, quantisation

### Takeaway
All finalists run via llama.cpp GGUF (what qmd uses through node-llama-cpp) or MLX. Published Apple-Silicon embedding throughput numbers are scarce and weak; the only one found is a vendor blog on an M5 Max (bge-m3 ~3,200 passages/s llama.cpp, ~4,800 MLX; MLX ~1.4–1.5x faster). Quantisation barely hurts EmbeddingGemma (int8 −0.2, int4 −0.5 MMTEB points). Memory is small: ~0.3 GB (EmbeddingGemma Q8) to ~0.7 GB (bge-m3 / Qwen3-0.6B Q8), fine next to a 5 GB LLM. Throughput must be measured on our own machine (M1 Pro, 32 GB here).

### Cited Findings
- EmbeddingGemma quantisation (MMTEB v2 mean task): bf16 61.15, int8 per-block 60.93, mixed 60.69, int4 per-block 60.62 (QAT checkpoints) — [EmbeddingGemma paper, Table 1](https://arxiv.org/html/2509.20354v3); [card](https://huggingface.co/google/embeddinggemma-300m)
- EmbeddingGemma MRL truncation (MMTEB v2 mean task): 768d 61.15, 512d 60.71, 256d 59.68, 128d 58.23 — [card](https://huggingface.co/google/embeddinggemma-300m)
- Snowflake arctic-l-v2.0: truncating 1024→256 dims costs 2.7% on MIRACL, 1.5–1.8% on CLEF — [card](https://huggingface.co/Snowflake/snowflake-arctic-embed-l-v2.0)
- M5 Max 128 GB, MLX 0.21 vs llama.cpp b4900, 512-token passages: nomic-v2 MLX b64 14,200 / b128 19,800 / llama.cpp b64 9,400 passages/s; bge-m3 MLX b64 4,800 / b128 6,100 / llama.cpp 3,200; Qwen3-Embedding-8B MLX b32 580 / llama.cpp 410. RAM single instance: nomic Q8 0.2 GB, bge-m3 fp16 1.4 GB / Q8 0.7 GB, Qwen3-8B Q8 9 GB. Cold start: nomic 1.2 s, bge-m3 2.8 s, Qwen3-8B 14.4 s. Claims Q8 costs 0.2–0.5 nDCG, Q4 1–2 — [Contra Collective blog, June 2026](https://contracollective.com/blog/local-embeddings-apple-silicon-nomic-bge-qwen3-m5-max-2026). Caution: consulting vendor, thin methodology, internal arithmetic inconsistencies (reported means 1.3–1.5 points above the per-task averages, storage-size errors). Treat as indicative only.
- qmd runs `embeddinggemma-300M-Q8_0` (~300 MB) via node-llama-cpp; Qwen3-Embedding-0.6B as an option for multilingual; contexts are disposed after 5 min idle — [qmd README](https://github.com/tobi/qmd)
- An 8-bit MLX conversion of EmbeddingGemma exists (no throughput published) — [AX-EmbeddingGemma-300M-MLX-8bit](https://huggingface.co/AutomatosX/AX-EmbeddingGemma-300M-MLX-8bit)
- Snowflake arctic-l-v2.0 ships ONNX and Transformers.js weights — [card](https://huggingface.co/Snowflake/snowflake-arctic-embed-l-v2.0)

### Inferences
- Rough sizing (inference, not measured): if bge-m3 (568M) does ~3,000 passages/s on an M5 Max, a 300M model on an M1 Pro is plausibly in the hundreds of 512-token passages/s; a year of meetings (~10^4–10^5 chunks) would embed in minutes, and per-query embedding of one short question should be tens of ms. This needs a real measurement before relying on it.
- Since Sokki already links llama.cpp-style runtimes for its LLM, the GGUF path (llama.cpp embedding mode) keeps one runtime; MLX is faster but adds a second stack.
- Prefer Q8_0: near-lossless, half of fp16 memory.

### Gaps
- No credible published M1/M2/M3 embedding throughput for EmbeddingGemma or Qwen3-Embedding-0.6B. No llama.cpp binaries were installed on this Mac to measure in this session (M1 Pro, 32 GB). Next step: `llama-embedding`/`llama-bench` with ggml-org's EmbeddingGemma GGUF and Qwen3-Embedding-0.6B Q8_0 on 256/512-token chunks.
- No CoreML/candle embedding benchmarks found.

## 3. Storage and search: sqlite-vec, usearch, FAISS, LanceDB; quantised vectors

### Takeaway
At meeting-archive scale (10k–100k chunks) brute-force search in sqlite-vec is fast enough (100k × ≤1024d float < 75 ms on an M1 mini; bit vectors ~11 ms even at 3072d) and keeps everything in the same SQLite file as FTS5. sqlite-vec's ANN indexes (rescore, DiskANN; IVF disabled) only exist in v0.1.10 alpha pre-releases (2026); v0.1.9 is the latest stable. Int8 keeps ~97–99% of quality, binary ~92–96% (with rescoring), so for ≤100k chunks float32 or int8 is fine and quantisation is unnecessary.

### Cited Findings
- sqlite-vec stable (v0.1.x) is brute force only; benchmarks on a Mac M1 mini 8 GB: 100k vectors float — 3072d ~214 ms, 1536d ~105 ms, 1024/768/384/192d all < 75 ms; 100k bit 3072d ~11 ms; 1M float 3072d ~8.5 s, 192d ~192 ms; 1M bit ~124 ms. sift1m (1M×128, k=20): vec0 ~33 ms, Faiss ~10 ms. GIST1M (500k×960): vec0 ~87–89 ms, Faiss ~50 ms. Supports Matryoshka truncation via `vec_slice` + `vec_normalize` and bit vectors (32x smaller, 5–10% quality loss, ~10x faster) — [sqlite-vec v0.1.0 blog, Alex Garcia](https://alexgarcia.xyz/blog/2024/sqlite-vec-stable-release/index.html)
- Releases: v0.1.7 "sqlite-vec is back!" (17 Mar), v0.1.9 latest stable (31 Mar), v0.1.10-alpha.1 (31 Mar) "Initial alpha release of sqlite-vec with new ANN indexes: rescore, ivf (experimental, not enabled), and DiskANN"; alpha.2 notes DELETEs become "quite expensive"; latest v0.1.10-alpha.4 (18 May). Years inferred as 2026 from asset timestamps — [sqlite-vec releases](https://github.com/asg017/sqlite-vec/releases)
- SQLite project also has a separate ANN extension "vec1", whose own doc says "Testing is insufficient" — [sqlite.org vec1](https://sqlite.org/vec1/doc/trunk/doc/vec1.md)
- Embedding quantisation (MTEB retrieval, 15 tasks): int8 keeps ~97% (mxbai-1024d), ~99.3% with rescoring; binary 92.5% → 96.5% with rescoring for mxbai, but only 74.8% for e5-base-v2 and 87.7% for nomic-v1.5. Speedups vs float32: int8 ~3.7x mean, binary ~24.8x mean. Storage: int8 4x, binary 32x smaller — [Hugging Face blog, embedding quantization](https://huggingface.co/blog/embedding-quantization)
- qmd stores vectors with sqlite-vec next to an FTS5 index in one SQLite file — [qmd README](https://github.com/tobi/qmd)
- Reor uses LanceDB for local vectors — [Reor repo](https://github.com/reorproject/reor)

### Inferences
- Storage per chunk: 768d float32 = 3 KB, int8 = 768 B, bit = 96 B. 100k chunks × 768d float = ~300 MB; int8 ~77 MB. Disk is not a constraint.
- For Sokki (likely ≤100k chunks for years): sqlite-vec stable, brute force, float32 or int8, 768d (EmbeddingGemma) or 1024d (Qwen3-0.6B) — tens of ms per query. No ANN needed; avoid the alpha ANN builds. usearch/FAISS/LanceDB only become relevant past ~1M chunks.
- Binary quantisation quality varies a lot by model (75–96% retained), so do not binarise without measuring the chosen model.

### Gaps
- No usearch or LanceDB on-Mac latency numbers gathered in this session.
- Whether sqlite-vec supports int8 `vec0` columns natively was not confirmed from the release page (its docs list int8 vector types from memory; verify in the vec0 docs).

## 4. Hybrid BM25 + dense fusion: methods and published gains; when dense hurts

### Takeaway
Hybrid lexical+dense is consistently at least as good as either alone and is the standard choice. RRF (k=60) needs no tuning and is robust; a tuned convex (weighted) combination beats RRF in- and out-of-domain but needs ~40 labelled queries and its best weight shifts per dataset. Dense retrieval is weak exactly where meeting search hurts most: names, rare terms, numbers and ASR errors in entity mentions, so FTS5 must stay in the loop. bge-m3's sparse output is much weaker than its dense one on MIRACL and only beats BM25 on long documents; it is not worth it on top of FTS5.

### Cited Findings
- Anthropic contextual retrieval (recall@20 failure rate): embeddings alone 5.7%; contextual embeddings 3.7% (−35%); + contextual BM25 2.9% (−49%); + reranking 1.9% (−67%) — [Anthropic, Contextual Retrieval](https://www.anthropic.com/news/contextual-retrieval)
- Elastic: RRF hybrid raises average nDCG@10 by 1.4% over ELSER alone and 18% over BM25 alone on BEIR, and is better or similar to BM25 on every dataset; a tuned weighted sum beats RRF but is less consistent, the optimal weight varies across datasets; ~40 annotated queries suffice to beat RRF; picking the best method per dataset would give +3% / +20%. Hybrid works best when both retrievers have similar accuracy — [Elastic Search Labs, hybrid retrieval](https://www.elastic.co/search-labs/blog/improving-information-retrieval-elastic-stack-hybrid) (vendor)
- Bruch et al.: convex combination outperforms RRF in-domain and out-of-domain, is largely agnostic to score normalisation, and is sample-efficient; RRF is sensitive to its parameters — [Bruch, Gai, Ingber, "An Analysis of Fusion Functions for Hybrid Retrieval"](https://arxiv.org/abs/2210.11934)
- BGE-M3: on MIRACL, sparse (53.9) is far below dense (67.8) but far above BM25 (31.9); dense+sparse (68.9) adds +1.1 over dense; on German MIRACL BM25 scores only 12.0 vs dense 56.8. On long documents (MLDR) BM25 (53.6) beats dense (52.5) and sparse wins (62.2); dense+sparse 64.8 — [BGE-M3 paper, Tables 2 and 4](https://arxiv.org/html/2402.03216v3)
- Dense retrievers fail on entity-centric questions: DPR 49.7% vs BM25 72.0% average on EntityQuestions; much worse on rare entities — [Sciavolino et al., Simple Entity-Centric Questions Challenge Dense Retrievers](https://arxiv.org/pdf/2109.08535)
- ASR noise: BERT-based retrieval on ASR transcripts loses 10–14% MRR vs manual transcripts (How2); N-best fusion halves the gap (14.3% → 6.6%) — [Moriya & Jones 2023](https://arxiv.org/pdf/2301.06056). Neither lexical nor dense models are robust to ASR-noisy questions — [Sidiropoulos et al. 2022](https://arxiv.org/pdf/2209.12944). ASR errors on entity mentions hurt retrieval most — [AVATAR](https://arxiv.org/pdf/2309.01395)
- qmd's production fusion: RRF with k=60, original query weighted 2x, +0.05 bonus for rank 1 in any list and +0.02 for ranks 2–3; top 30 go to a Qwen3-Reranker-0.6B; final score blends RRF/reranker by position (75/25 for ranks 1–3, 60/40 for 4–10, 40/60 beyond) — [qmd README](https://github.com/tobi/qmd)

### Inferences
- Start with RRF (k=60) over FTS5 + dense top-k; it is parameter-free and safe. Once the ask eval has ~40+ labelled questions, test a convex combination with min-max-normalised scores.
- The German MIRACL BM25 score (12.0) is a warning that plain BM25 on German misses inflections/compounds; FTS5 with a German-aware tokenizer or trigram helps lexical recall, dense covers paraphrase. On transcripts, misrecognised names hurt both; fuzzy/trigram lexical matching is the mitigation for names.
- A small reranker (Qwen3-Reranker-0.6B, as in qmd) gave the largest single gain in Anthropic's numbers; worth evaluating after hybrid, with its latency budget measured.

### Gaps
- No published hybrid-vs-single numbers specifically on conversational/meeting transcripts or German-English code-switched text.
- Did not retrieve the Bruch et al. full tables (effect sizes, RRF k sensitivity).

## 5. Cross-lingual retrieval (German question ↔ English passage)

### Takeaway
Modern multilingual embedders handle DE↔EN well; this is a main reason to add dense search, since FTS5 cannot match across languages at all. EmbeddingGemma has the best published small-model cross-lingual score (XTREME-UP 47.7 vs bge-m3 26.9 and mE5-large-instruct 18.7); on MKQA (query in many languages → English Wikipedia) bge-m3 and mE5-large reach ~76–77 Recall@100 for German vs BM25 35.4.

### Cited Findings
- XTREME-UP MRR@10: EmbeddingGemma 47.72, bge-m3 26.91, gte-multilingual-base 19.05, mE5-large-instruct 18.68, Gemini Embedding 64.33 — [EmbeddingGemma paper](https://arxiv.org/html/2509.20354v3)
- XOR-Retrieve Recall@5kt: EmbeddingGemma 84.14 — same
- MKQA German Recall@100: BM25 35.4, mE5-large 76.9, OpenAI-3 73.6, bge-m3 dense 76.2 — [BGE-M3 paper](https://arxiv.org/html/2402.03216v3)
- Qwen3-Embedding recommends English instructions even for multilingual queries — [card](https://huggingface.co/Qwen/Qwen3-Embedding-0.6B)
- Vendor blog reports cross-lingual BEIR-style nDCG@10: nomic-v2 39.6, bge-m3 48.2, Qwen3-8B 53.4 (German: 42.1 / 49.6 / 54.8) — [Contra Collective](https://contracollective.com/blog/local-embeddings-apple-silicon-nomic-bge-qwen3-m5-max-2026) (low credibility, see Q2)

### Inferences
- For mixed DE/EN meetings, the dense leg is what makes a German question find an English passage; RRF keeps FTS5's exact-term wins for same-language names.
- XTREME-UP is mostly low-resource languages → English; DE↔EN is an easy pair, so the gap between models is probably smaller there than XTREME-UP suggests.

### Gaps
- No published Qwen3-Embedding-0.6B cross-lingual (XTREME-UP/MKQA) numbers found; no DE↔EN-specific numbers for EmbeddingGemma.

## 6. Prior art: local "second brain" / meeting apps

### Takeaway
The closest prior art is **qmd** (Tobi Lütke): exactly SQLite FTS5 + sqlite-vec + EmbeddingGemma-300M Q8 via llama.cpp, RRF fusion, Qwen3-Reranker-0.6B, optional query expansion LLM — a near-template for Sokki. Other tools mostly do dense-only (Smart Connections with a Transformers.js model; Reor with LanceDB) or default to cloud embeddings (Khoj: OpenAI text-embedding-3-small, nomic-embed-text via Ollama for local). Obsidian plugins that do hybrid offline use bge-m3 (Sonar) or multilingual-e5-small (Obsidian Hybrid Search).

### Cited Findings
- qmd: embeddinggemma-300M-Q8_0 default (Qwen3-Embedding-0.6B for multilingual via `QMD_EMBED_MODEL`), qwen3-reranker-0.6b-q8_0 (~640 MB), fine-tuned 1.7B query-expansion model (~1.1 GB); SQLite FTS5 + sqlite-vec; ~900-token chunks with 15% overlap; RRF k=60 — [qmd](https://github.com/tobi/qmd)
- Smart Connections: bundled local embedding via Transformers.js, no hybrid search — [Starlog review](https://starlog.pages.dev/articles/data-knowledge/brianpetro-obsidian-smart-connections) (third-party)
- Khoj: defaults to OpenAI text-embedding-3-small; nomic-embed-text via Ollama for fully local — [DEV review 2026](https://dev.to/jovan_chan_9500711396d4e6/khoj-review-2026-your-self-hosted-ai-second-brain-28mi) (third-party)
- Reor: Ollama, Transformers.js and LanceDB for local LLM and embeddings — [Reor](https://github.com/reorproject/reor)
- Sonar (Obsidian): offline, llama.cpp, BM25 + BGE-M3 embeddings + optional cross-encoder rerank — [Obsidian forum](https://forum.obsidian.md/t/ann-sonar-offline-semantic-search-and-agentic-ai-chat-for-obsidian-powered-by-llama-cpp/110765)
- Obsidian Hybrid Search: offline BM25 + semantic with bundled multilingual-e5-small (~117 MB) — [Obsidian forum](https://forum.obsidian.md/t/hybrid-search-hybrid-search-mcp-server-cli-for-ai-assistants-bm25-semantic-obsidian-native/112491)

### Inferences
- Concrete setup consistent with all of the above: FTS5 (existing) + sqlite-vec (stable, brute force) in the same DB; EmbeddingGemma-300M Q8_0 GGUF (or Qwen3-Embedding-0.6B Q8_0 if the in-house eval shows it wins on our German meetings), 768d float32/int8; turn/paragraph chunks ≤ ~512 tokens; RRF k=60; optional Qwen3-Reranker-0.6B on the top ~30. Memory ~0.3–0.7 GB extra, unloaded when idle.

### Gaps
- Screenpipe's embedding/search method and Granola's (cloud product) were not found in the sources checked; Granola is not local anyway.
