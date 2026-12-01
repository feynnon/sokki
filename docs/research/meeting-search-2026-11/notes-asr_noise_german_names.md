# Search over noisy ASR meeting transcripts: recognition errors, German morphology, names in many spellings

Research date: 2026-11-30. Scope: lexical (SQLite FTS5) and hybrid search over German+English speech-recognised transcripts, offline on a Mac. Classic results are dated where given.

## 1. Spoken document retrieval: how much does WER hurt, and what helps?

### Takeaway
For long documents with repeated key words (TREC SDR broadcast news, 1997–2000), retrieval on ASR text was nearly as good as on human transcripts, and MAP fell only gently and roughly linearly with WER. The damage is much larger for short units (passages, queries, single mentions) and for named entities. That is the case meeting search is in: a name said once in one turn. N-best/lattice information and document expansion recover part of the gap.

### Cited Findings
- TREC SDR ran TREC-6 to TREC-9 (1997–2000) on broadcast news. NIST called it "a success story": it gave "objective, demonstrable proof" that ASR + IR works on realistic audio collections — [Garofolo, Auzanne, Voorhees 2000, TREC SDR overview](https://trec.nist.gov/pubs/trec8/papers/trec8-sdr-overview.pdf)
- TREC-7 cross-recogniser runs showed "a gentle, but fairly linear drop-off in MAP" as mean story WER rose. Correlation of story WER with MAP was .87 — [Garofolo et al. 2000](https://trec.nist.gov/pubs/trec8/papers/trec8-sdr-overview.pdf)
- **Named-entity WER predicts retrieval better than plain WER.** The correlation was .91, "nearly linear", and higher than plain WER for all systems: "an ASR system which recognizes named entities most accurately will provide the best input for retrieval." Stop-word-filtered and stemmed WER were "only slightly more correlated" than raw WER — [Garofolo et al. 2000](https://trec.nist.gov/pubs/trec8/papers/trec8-sdr-overview.pdf)
- TREC-8 slope of MAP versus WER was about −0.0016 MAP per WER point (TREC-7: −0.0014). Per system the slope ranged from −0.0005 (CU-HTK) to −0.0033 (LIMSI). Most TREC-8 recognisers had under 30% WER. Best MAP: reference transcripts .5598, ASR baseline .5539 (AT&T). With unknown story boundaries the best MAP fell to about .43 (Sheffield) — [Garofolo et al. 2000](https://trec.nist.gov/pubs/trec8/papers/trec8-sdr-overview.pdf)
- NIST's explanation is "the redundancy of key words in the spoken documents", which lets relevant documents be found "even when a substantial number of words are mis-recognized" — [Garofolo et al. 2000](https://trec.nist.gov/pubs/trec8/papers/trec8-sdr-overview.pdf)
- Allan (2002) gave the mechanism. Relevant documents repeat the query words, which gives the recogniser several chances to get them right. Documents with a single mention tend to be missed, but those were also less often relevant. Allan also found the inverse WER–effectiveness relation linear. All of this is as summarised by — [Sanderson & Shou, ECIR 2007](https://eprints.whiterose.ac.uk/id/eprint/4588/1/ECIR2007b.pdf)
- Top-ranked documents in TREC SDR runs had lower WER than documents further down, so badly recognised documents are pushed down the ranking — [Sanderson & Shou, ECIR 2007](https://eprints.whiterose.ac.uk/id/eprint/4588/1/ECIR2007b.pdf)
- **Document expansion:** in TREC-7, AT&T's best ASR run beat its own run on human transcripts. AT&T credited document expansion with contemporaneous newswire text (Singhal et al. 1998, Singhal & Pereira SIGIR '99) — [Garofolo et al. 2000](https://trec.nist.gov/pubs/trec8/papers/trec8-sdr-overview.pdf)
- Larson & Jones report that WER above about 30% can significantly hurt search reliability (as cited by Moriya & Jones) — [Moriya & Jones 2023, arXiv:2301.06056](https://arxiv.org/pdf/2301.06056)
- **Modern known-item search** (How2 instructional videos; mismatched ASR at 31.1% WER, semi-supervised ASR at 11.18% WER). MRR on manual / lattice-oracle / semi-supervised ASR / standard ASR transcripts:
  - BM25: 40.27 / 36.02 / 30.85 / 29.37
  - BERT re-rank: 57.32 / 52.46 / 48.69 / 46.37
  - BERT dense retrieval (DR): 50.61 / 45.96 / 40.38 / 34.81
  - DR-ANCE: 66.73 / 63.88 / 56.22 / 52.41

  ASR transcripts cost about 11% MRR for BM25 and re-ranking, and about 15% for dense retrieval. N-best early fusion improved DR by 3–4% MRR. Combined with semi-supervised ASR, it cut the manual-vs-ASR gap from 14.32% to 6.58% — [Moriya & Jones 2023](https://arxiv.org/pdf/2301.06056)
- **Short texts are much more fragile.** With synthetic ASR noise in questions (WER 20.7% on NQ, 34.3% on MS MARCO):
  - BM25 MRR@10 on MS MARCO fell from 18.67 to 6.97 (−62.7%).
  - Dense retrieval fell from 28.69 to 12.13 (−57.7%).
  - Typo-robust training helped only partly (CharBERT+ST 16.35).
  - Training the dense retriever with ASR-noise augmentation helped most (18.43 MRR@10; NQ AR@5 rose from 41.91 to 54.84).
  - Natural human-voiced noise degraded retrieval further than synthetic noise.

  — [Sidiropoulos, Vakulenko, Kanoulas, CIKM 2022, arXiv:2209.12944](https://arxiv.org/pdf/2209.12944)
- **Lattices and phone indexes:** lattice-based indexing works on word and phone lattices, and phone lattices matter most for queries with out-of-vocabulary (OOV) words — [Saraclar & Sproat, NAACL 2004](https://preview.aclanthology.org/fix_video/N04-1017.pdf). Subword/phone indexes represent OOV terms well, but many unweighted pronunciation variants degrade performance — [Can et al., ICASSP 2009](https://www.cs.columbia.edu/~julia/papers/canetal09a.pdf). Lattice and subword methods raise recall but make ranking harder because they also match irrelevant segments — [Can, PhD thesis, Boğaziçi](https://digitalarchive.library.bogazici.edu.tr/bitstreams/73cc6d0e-3b45-44ba-abea-3176fec75710/download)

### Inferences
- The TREC SDR "robust to WER" result depends on long stories with repeated topic words. Meeting search often looks for a name or product said once or twice in a short turn. That is exactly the single-mention case Allan says is lost, and closer to the short-passage results (−58 to −63% in Sidiropoulos et al.). Do not assume SDR-level robustness for name lookups.
- Named-entity accuracy matters most (r = .91). So the biggest lever is getting names right: ASR biasing (section 3) plus canonicalising at index time. General WER improvements matter less.
- Whisper and Parakeet return no lattices in a typical local pipeline. The cheap substitutes are:
  - indexing alternative spellings, phonetic codes or n-grams next to the 1-best words (the "soft" version of a lattice index);
  - document expansion, i.e. adding canonical aliases or terms from the meeting's context (calendar title, attendees) to each meeting or turn.
- Searching whole meetings or windows of turns, rather than single turns, brings back some of the SDR redundancy effect.

### Gaps
- I found no measured study of retrieval over German meeting transcripts from modern ASR (Whisper or Parakeet era) with a WER-vs-retrieval curve. The quantitative SDR evidence is English broadcast news (1997–2000) and English How2/MS MARCO.
- I didn't extract the exact gains of Saraclar & Sproat's lattice indexing; only the qualitative claims are confirmed.
- No source measured n-best indexing with Whisper or Parakeet output specifically.

## 2. Phonetic and fuzzy matching for names

### Takeaway
Phonetic codes (Kölner Phonetik for German, Double Metaphone for English) trade precision for recall. Kölner Phonetik finds almost all orthographic variants but gives many false positives. Character trigram similarity is a different tool: it misses some sound-alikes that share no trigrams (Klein/Cleyn). Edit distance over the index vocabulary (spellfix1 style) is the usual way to correct a query. I found no rigorous published false-positive rates for German names that I could verify.

### Cited Findings
- Kölner Phonetik (Postel, 1969, *IBM-Nachrichten*) maps letters to digits 0–8 using at most one neighbouring letter as context. It then collapses repeated digits and drops 0s except at the start, so vowels effectively vanish. The code length is unlimited (unlike Soundex), and it is "better suited to German" than Russell Soundex. Umlauts and ß must be mapped by hand. Word boundaries matter: "Heinz Classen" is coded `068 4586` as two words but `068586` as one. Meier/Maier/Mayer/Mayr fall together — [Wikipedia (de): Kölner Phonetik](https://de.wikipedia.org/wiki/K%C3%B6lner_Phonetik)
- Kölner Phonetik "is able to find almost all orthographic variations in names, but also produces many false positives." Implementations differ on 36 of a 279-name test corpus — [Text::Phonetic::Koeln (CPAN)](https://metacpan.org/pod/Text::Phonetic::Koeln)
- Trigram similarity "is not a substitute" for phonetic encoders: "Klein" and "Cleyn" share no trigrams, yet both encoders match them — [DuckDB rphonetic extension](https://duckdb.org/community_extensions/extensions/duckdb_rphonetic)
- In a multilingual spoken-name matching study, Double Metaphone had the highest average recall (0.221) among the phonetic methods tested. Precision was similar across methods. Kölner Phonetik was not tested — [SpokenName2Vec, arXiv:2005.11838](https://arxiv.org/pdf/2005.11838)
- A German-surname comparison tested German Soundex variants, Metaphone and Double Metaphone among other string-similarity measures. I couldn't extract its numbers — [Schnell et al., Allgemeines Statistisches Archiv](https://www.stat.tugraz.at/AJS/ausg041+2/041+2Schnell.pdf)
- SQLite's `spellfix1` virtual table searches "a large vocabulary for close matches". Each term gets an ASCII key (k1) and a phonetic key (k2), and edit distance runs against every vocabulary term whose k2 starts with the query's truncated key (scope, default and cap 4). `editdist3` is a configurable alternative with a cost table. It is designed to sit next to FTS: the vocabulary comes from fts4aux, with document counts as ranks. It is "not included in the SQLite amalgamation", so it must be compiled and loaded as an extension — [SQLite spellfix1 docs](https://sqlite.org/spellfix1.html)
- FTS5's `fts5vocab` virtual table exposes the index vocabulary (row, col and instance tables). It is the FTS5 equivalent of a vocabulary source for such a fuzzy lookup — [SQLite FTS5 docs](https://sqlite.org/fts5.html)

### Inferences
- **A practical pattern for FTS5, query-time fuzzy expansion:** take the query word, find close vocabulary terms in `fts5vocab` (Kölner code equal, or Double Metaphone for English-looking tokens, or a small edit distance or trigram overlap), and OR them into the MATCH query. Ranking then favours exact hits. Precision stays controllable because candidates come only from words that actually occur in the transcripts.
- **Index-time variant:** emit the phonetic code as a colocated token (`FTS5_TOKEN_COLOCATED`, section 4) in a separate column or a prefixed form (e.g. `#k:3412`). Phonetic queries then hit the index directly. Expect many false positives, so give phonetic hits a lower weight than exact hits (e.g. a separate column with lower bm25 weight).
- Kölner Phonetik's known blind spots for ASR errors:
  - It ignores vowels, so it can't separate vowel-only differences.
  - It is sensitive to word boundaries. ASR often splits or joins names ("Sokki" vs "So Ki"), and those get different codes.

  Joining adjacent tokens before coding, or matching across n-token windows, would be needed.
- Mixed German/English: the same name is coded differently by Kölner Phonetik and Double Metaphone. Computing both codes per token and matching either is the cheap hedge.

### Gaps
- I found no verified precision/recall or false-positive numbers for Kölner Phonetik vs Double Metaphone vs trigram on German names, and none for ASR-misheard names in particular. This would need a local eval on a made-up name list with ASR errors.
- I didn't fetch the Schnell et al. results.

## 3. Entity normalisation and ASR contextual biasing

### Takeaway
Preventing the error is the most effective step. Decode-time phrase boosting on NVIDIA FastConformer models (CTC, RNN-T, AED) roughly doubles key-phrase F-score with 2–5% slowdown, even with thousands of phrases. Putting a word list into plain Whisper's prompt helps rare words but **raises overall WER, a lot for German** (MLS-de 6.3 → 15.2). Fine-tuning or KWS-guided prompting is needed for it to work reliably. A calendar/people/product alias list does double duty: as a biasing list and as an index-time canonicalisation dictionary.

### Cited Findings
- **NeMo GPU-PB** (GPU phrase boosting): decode-time only, no retraining, for CTC, RNN-T/TDT and AED (Canary) models. Docs show a Parakeet RNN-T example (`nvidia/parakeet-rnnt-1.1b`). Strength is set with `context_score` (recommended 1.0) and `boosting_tree_alpha`, with per-phrase alpha in newer versions. NeMo ships `compute_key_words_fscore.py` to score key-phrase F-score — [NVIDIA NeMo docs: Word Boosting](https://docs.nvidia.com/nemo/speech/latest/asr/asr_customization/word_boosting.html)
- **TurboBias / GPU-PB results** on FastConformer models; the paper does not evaluate Parakeet by name. Key-phrase F-score, baseline → boosted:
  - CSTalks (200 phrases): RNN-T beam 44.2 → 82.9 (WER 12.8 → 9.6); CTC beam 35.0 → 83.2; AED beam 53.7 → 82.4.
  - Earnings21 (893 phrases): RNN-T beam 55.8 → 74.0.
  - MultiMed (991 phrases): 62.5 → 75.8.
  - Slowdown is 2–5% in real-time factor.
  - With 20K phrases, F-score is still 78.4 (WER 11.42 vs a 12.83 baseline), with the boosting weight lowered to 0.7 to limit false accepts.
  - Precision drops slightly while recall rises sharply, e.g. CTC beam precision 97 → 90, recall 21 → 77.

  — [TurboBias, arXiv:2508.07014](https://arxiv.org/html/2508.07014v2)
- **Plain Whisper prompting with a word list** (Whisper Large, 70-word bias list, average of 11 English sets):
  - Rare-word WER 23.7 → 18.0; OOV-WER 60.0 → 37.1.
  - Overall WER 10.3 → 12.1, and WER on unbiased words 9.1 → 11.6.
  - MLS German WER **6.3 → 15.2** with the prompt; it rose in all four languages tested.
  - The authors blame a mismatch: Whisper's prompt was trained to carry the previous transcript, not a word list.
  - A Whisper fine-tuned for biasing (B-Whisper+P) reached WER 8.9, rare-word WER 11.2 and OOV-WER 16.0. On MLS-de it reached WER 5.5 and OOV-WER 4.2, vs 27.7 for plain prompting.

  — [Improving Rare-Word Recognition of Whisper in Zero-Shot Settings, arXiv:2502.11572](https://arxiv.org/html/2502.11572v2)
- **CB-Whisper / KWS-Whisper:** open-vocabulary keyword spotting on Whisper encoder states, with the spotted entities fed to the decoder as a prompt. A plain comma-separated list prompt "may induce hallucination", so they use a spoken-form sentence prompt. On frozen Whisper, mixed error rate (MER) fell by 2.4 / 1.4 / 1.8 points absolute for small / medium / large on internal data. They report up to 80% improvement on Aishell hot-word subsets and up to 10% on internal code-switching sets — [Li et al., arXiv:2309.09552 / LREC-COLING 2024](https://arxiv.org/abs/2309.09552)
- TREC SDR: named-entity WER is the best predictor of retrieval quality (r = .91). Correct names matter more for search than overall WER does — [Garofolo et al. 2000](https://trec.nist.gov/pubs/trec8/papers/trec8-sdr-overview.pdf)

### Inferences
- **Alias list → three uses:**
  1. ASR biasing, where the model supports it: Parakeet/NeMo boosting is safe and measured. For Whisper, a list prompt is risky for German and should only be used with a check on held-out WER.
  2. Index-time canonicalisation: for each transcript token or n-gram that phonetically or fuzzily matches an alias variant, add the canonical form as a colocated token. The original text stays untouched for display.
  3. Query-time expansion: a query for "Sokki" also searches its known misrecognitions. The variants can be learned from user corrections in transcripts.
- Calendar attendees and the meeting title give a per-meeting list, which is short and therefore high-precision. TurboBias shows false accepts grow with list size (20K phrases needed a lower weight), so per-meeting lists are better than one global list.
- The large Whisper prompt penalty on German (+8.9 WER points on MLS-de) means a global custom-words prompt for German meetings needs its own eval before shipping.

### Gaps
- No published measurement of Parakeet-TDT-v3 (the multilingual model) boosting on German meetings. TurboBias numbers are English.
- I found no study that measures index-time alias canonicalisation's effect on retrieval for ASR text. The benefit is inferred from the NE-WER correlation.
- I didn't verify whisper.cpp or transcribe-cpp support for any biasing beyond the initial prompt.

## 4. German: stemming, decompounding, n-grams, FTS5 tokenizers

### Takeaway
On CLEF German, every morphological step helps a lot, and the best single representation was character 4-grams: +32% MAP over words, vs +19% for Snowball stemming and +28% for decompounding+stemming. Fusing the decompounded+stemmed run with the 4-gram run was best (+34.5%). For English, stemming and n-grams *hurt* in the same study. FTS5 has no German stemmer or decompounder built in. Its `trigram` tokenizer is a substring index (a different thing from 4-gram word tokens), and German stemming or splitting requires a custom tokenizer or pre-processing.

### Cited Findings
- **CLEF 2003, same engine and weighting for every run** (MAP, German / English):
  - Word baseline: .3785 / .4483
  - Snowball stemming: .4504 (+19.0%, significant) / .4273 (−4.7%)
  - Compound splitting + stemming: .4840 (+27.9%, significant) / not applicable
  - Character 4-grams, not crossing word boundaries, original words kept: .5005 (+32.2%, significant) / .4119 (−8.1%, significant)
  - Linear fusion of decompounded+stemmed run with the 4-gram run: .5091 (+34.5%) / .4575 (+2.1%)

  — [Kamps, Monz, de Rijke, Sigurbjörnsson, "Monolingual Document Retrieval: English versus other European Languages", DIR 2003](https://e.humanities.uva.nl/publications/2003/kamp_mono03.pdf)
- Savoy (SAC 2006), CLEF German, Okapi MAP:
  - no stemming .3552; light UniNE stemmer .3931; Porter-family German stemmer .4058.
  - Averaged over nine IR models: UniNE +8.4%, Porter +12.4%, both statistically better than no stemming.
  - Porter beat UniNE by 3.7% on average, not significant.
  - The German runs also used decompounding.

  — [Savoy, "Light Stemming Approaches for the French, Portuguese, German and Hungarian Languages", SAC 2006](https://libra.unine.ch/bitstreams/1cc2576e-f30d-4b5b-9fb7-27125bd95246/download)
- Braschler & Ripplinger (Information Retrieval journal, 2004), large part of the CLEF German collection: stemming helps even when simple, and carefully designed decompounding "noticeably boosts" performance. These are abstract-level claims; I couldn't fetch the full text — [Braschler & Ripplinger 2004 (unpaywall)](https://unpaywall.org/10.1023%2FB%3AINRT.0000011208.60754.a1)
- Leveling (LWA 2009), CLEF German domain-specific collection: every sub-word indexing method except overlapping character n-grams beat the stemming baseline. The methods were consonant-vowel sequences, dictionary decompounding and hyphenation-based syllables. In English none did — [Leveling 2009, researchr](https://researchr.org/publication/Leveling09). This conflicts with Kamps et al., where 4-grams were the best single German run. The collections differ (newspaper vs domain-specific) and so does the n-gram setup.
- **CISTEM** (Weißweiler & Fraser, GSCL 2017) evaluated five German stemmers against CELEX2-derived gold standards (cluster-based precision/recall/F). They built CISTEM, which is "simpler and more aggressive" and performed better. It is available in NLTK — [CISTEM paper](https://www.cis.lmu.de/~fraser/pubs/weissweiler_gscl2017.pdf); [NLTK cistem](https://www.nltk.org/api/nltk.stem.cistem.html). It was evaluated on morphology gold standards, not retrieval MAP.
- **CharSplit:** an n-gram-probability German compound splitter trained on 1M Wikipedia nouns. About 95% head-detection accuracy on the GermaNet compound test set. MIT licence, Python — [CharSplit on GitHub](https://github.com/dtuggener/CharSplit)
- **FTS5 built-in tokenizers:**
  - `unicode61` (default; `remove_diacritics` 0/1/2, default 1; also `tokenchars` and `separators`).
  - `ascii`.
  - `porter`, a Porter wrapper "designed for English".
  - `trigram`, a substring matcher with `case_sensitive` and `remove_diacritics`. Substrings under 3 characters match nothing; LIKE/GLOB can use the index. With `detail=none` or `column`, queries can't hold tokens longer than 3 characters.

  — [SQLite FTS5 docs](https://sqlite.org/fts5.html)
- **FTS5 custom tokenizers** use `fts5_tokenizer_v2` (xCreate, xDelete, xTokenize). They are told whether input is DOCUMENT, QUERY, QUERY|PREFIX or AUX, and v2 receives a locale argument. Synonyms come in three forms:
  1. map to one token: compact, but weak for prefix queries;
  2. expand at query time: no index growth, more CPU;
  3. index all variants as `FTS5_TOKEN_COLOCATED`: prefix queries work, at the cost of a larger index.

  Synonyms should be supplied on one side only.

  — [SQLite FTS5 docs](https://sqlite.org/fts5.html)

### Inferences
- **For SQLite**, the closest equivalent to the CLEF winner (fused decompound+stem run plus 4-gram run):
  - FTS5 table A: words, with a custom tokenizer that emits the original token plus colocated CISTEM or Snowball stem and compound parts from CharSplit or a dictionary.
  - FTS5 table B: `trigram`, for substring and partial-name matches.
  - Fuse the two rankings with RRF or normalised linear fusion, as Kamps did.

  The language-neutral cheap step, trigram alone, already catches compounds and inflections as substrings ("Projektplanung" ⊃ "planung"). It won't handle umlaut/ß variants unless `remove_diacritics` is set, and that disables LIKE index use.
- English harms (−4.7% stemming, −8.1% 4-grams) mean mixed German/English text shouldn't apply German stemming blindly. Use language detection per turn, or keep the original tokens next to the stems so exact matches still score — Kamps' 4-gram run kept the original words.
- The FTS5 `trigram` tokenizer is not the same as Kamps' word-internal 4-gram tokens; it indexes overlapping trigrams of the whole text. Measured CLEF numbers for SQLite trigram specifically don't exist; expect higher recall and lower precision than word 4-grams.

### Gaps
- I couldn't get full-text numbers for Braschler & Ripplinger, Leveling, or SECOS (Riedl & Biemann). The SECOS search returned only unrelated results.
- No published German IR evaluation of SQLite FTS5 tokenizers. No measurements on German *spoken* text, where ASR splits and joins compounds unpredictably ("Projekt Planung" vs "Projektplanung").
- I didn't verify whether an ICU tokenizer exists for FTS5. The docs I read list only unicode61, ascii, porter and trigram as built-ins.

## 5. Do multilingual embeddings already absorb ASR noise and morphology?

### Takeaway
Only partly. On short ASR-noised text, dense retrievers lose about as much as BM25 (−58% vs −63% MRR@10). On long ASR transcripts, dense retrieval is *more* hurt than BM25 (about 15% vs 11% MRR loss). Embeddings handle word- and sentence-level edits well but degrade on character-level typos, which is how misheard names look. Training on noise helps, but that isn't available off the shelf for a local model. Hybrid (lexical + fuzzy + dense) is the safer design.

### Cited Findings
- Dense retrieval on short ASR-noised questions: MS MARCO MRR@10 28.69 → 12.13 (−57.7%), against BM25 18.67 → 6.97 (−62.7%). ASR-noise-augmented training was the most effective fix (18.43). Natural human-voiced noise hurt more than synthetic noise — [Sidiropoulos et al., CIKM 2022](https://arxiv.org/pdf/2209.12944)
- Long transcripts (How2, 31% WER): BERT dense retrieval lost about 15% MRR going from manual to ASR transcripts, against about 11% for BM25 and BERT re-ranking. N-best fusion plus semi-supervised ASR roughly halved the gap — [Moriya & Jones 2023](https://arxiv.org/pdf/2301.06056)
- RETSim / W4NT3D (about 400k near-duplicate pairs, 41 languages): semantic embeddings handle word- and sentence-level edits well but degrade noticeably on character-level typos — [RETSim, arXiv:2311.17264](https://arxiv.org/pdf/2311.17264)
- Off-the-shelf multilingual embedding models lose robustness under OCR-style character noise. A cheap character-noise adaptation improved them on German and French tasks — [Findings of ACL 2025, paper 609](https://preview.aclanthology.org/display_plenaries/2025.findings-acl.609.pdf)
- Multilingual models drop on noisy test sets across five languages, and contrastive pretraining with multilingual noise augmentation helps — [RCP, arXiv:2210.04782](https://arxiv.org/pdf/2210.04782.pdf)
- Even large retrieval models "struggle under extreme noise" for spoken queries; "robustness remains a critical bottleneck" — [SQuTR benchmark, arXiv:2602.12783](https://arxiv.org/html/2602.12783v1)

### Inferences
- Embeddings likely absorb inflection and paraphrase: "Planung" ≈ "geplant", and different wording for the same topic. They are unlikely to fix misheard proper names, because a garbled name is mostly an unknown token string. That is the character-level noise where RETSim shows degradation.
- So: lexical with German morphology for content words, phonetic/fuzzy plus an alias dictionary for names, and dense for paraphrase, fused with RRF.

### Gaps
- I found no direct evaluation of current multilingual embedding models (e.g. multilingual-e5, bge-m3, EmbeddingGemma) on German ASR transcripts or German compound/inflection retrieval robustness. This would need a local eval.
- The ACL 2025 Findings paper and SQuTR numbers weren't extracted in detail; only the claims from their abstracts are cited.
