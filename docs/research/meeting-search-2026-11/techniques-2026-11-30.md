# Suchtechniken für Sokkis Meeting-Suche: was es gibt, was es bringt, was es kostet

30. Nov 2026. Literaturrecherche (Web, Primärquellen), kein Code geändert, keine eigene Messung.

**Aufgabe:** eine breite, belegte Übersicht über Retrieval-Techniken, die Sokkis On-Device-Suche über die
eigenen Meeting-Transkripte verbessern könnten, bewertet nach Qualitätsgewinn und Suchlatenz. Das Budget
liegt bei unter 100 ms pro Frage auf einem M1 Pro, höchstens 200 ms. Index-Arbeit darf langsamer sein, sie
läuft nach dem Meeting im Hintergrund.

**Ausgangslage:** Gemessen ist das in [ask-meetings-eval-2026-11.md](../ask-meetings-eval-2026-11.md)
(„Search lab“, „Search lab, round 2“). Die frühere Literaturrecherche steht in [README.md](README.md) und
`notes-*.md`. Was dort schon belegt ist, wiederholt dieses Dokument nicht, sondern verlinkt es nur. Zum Beispiel
Kamps et al. zu deutschem Stemming, Kölner Phonetik, BGE-M3-Sparse +1,1, die Reranker-Tabellen von Jina und
Qwen und Anthropics Contextual Retrieval. Der aktuelle Stand:

- Fenster von etwa 600 Zeichen mit Kontextzeile, EmbeddingGemma-300M (answer@5: 83–92 % gegenüber 53 % für
  die heutige Wortsuche).
- Plus ein LLM-Kontextsatz pro Fenster: 92–96 %.
- Wörter zusätzlich zu den Vektoren: kein Gewinn.
- Reranker: wegen ~0,8 s gestrichen.

Zahlen ohne Link sind Schätzungen und als **Schätzung** markiert. Keine der Quellen misst auf deutschen
Meeting-Transkripten aus der Spracherkennung. Sokkis eigene Eval bleibt die einzige direkte Evidenz.

## TLDR

- **Der größte verbleibende Hebel ist der Kontextsatz, nicht die Suche.** Kleine Modelle können ihn
  schreiben. Qwen-2.5-7B hob auf ConTEB nDCG@10 von 52,0 auf 72,4, braucht dafür aber ~1,9 s pro Dokument
  statt 18 ms ([Conti et al.](https://arxiv.org/pdf/2505.24782v2), Tab. 2). Gemma-4-26B-A4B brachte +8 % bzw.
  +16 % relativ ([Kuehlkamp et al.](https://arxiv.org/pdf/2610.10170)). Ob Gemma 4 E4B nahe an Sonnets +9
  Punkte herankommt, ist die wichtigste offene Messung.
- **Mehr Indextypen lohnen nicht.** SPLADE, ColBERT und doc2query bringen auf einem starken mehrsprachigen
  Dense-Modell höchstens etwa +1 Punkt. Auf deutschem MIRACL kommt BGE-M3 dense auf 56,7, mit Sparse auf
  57,7, mit Multi-Vector auf 58,0 ([BGE-M3](https://arxiv.org/html/2402.03216)). Dazu fehlen deutsche
  Modelle, oder die Lizenzen sind nicht kommerziell.
- **RRF ist der falsche Mischer, wenn Vektoren viel stärker sind als Wörter.** Dann liegt RRF unter Dense
  allein. Eine gewichtete Summe normierter Scores mit α≈0,8 auf Dense schlägt beide
  ([Bruch et al.](https://arxiv.org/html/2210.11934)). Das erklärt unser „Wörter bringen nichts“.
- **Ein Reranker passt doch ins Budget, wenn er klein ist und nur die Top 10 sieht.** Deutsche MiniLM-
  Cross-Encoder mit 22–120 M Parametern brauchen geschätzt 20–50 ms für 10 Fenster auf dem M1 Pro. Auf
  GermanDPR heben sie MRR@10 von 35,9 auf 46,8–49,9
  ([Modellkarte](https://huggingface.co/cross-encoder/msmarco-MiniLM-L6-en-de-v1)). Risiko: Ein schwacher
  Reranker kann eine starke Dense-Liste verschlechtern. Tieferes Reranking senkte Recall@10 in 44–53 % der
  Experimente ([Drowning in Documents](https://arxiv.org/html/2411.11767)).
- **Billige Kleinigkeiten mit Belegen:** Nachbarfenster beim Lesen (Recall 0,83 → 0,97,
  [SCAR](https://arxiv.org/html/2606.16661v1)), MMR gegen Duplikate (+2–5 Punkte F1,
  [arXiv 2601.17212](https://arxiv.org/html/2601.17212v1)), unscharfe Namenssuche über das Index-Vokabular
  (+60 % F1 bei Namensfragen auf ASR-Text, [Raghavan & Allan](https://aclanthology.org/H05-1057.pdf)). Jede
  kostet unter 5 ms.
- **Latenz bei 100.000 Fenstern:** Frage einbetten ~11 ms (gemessen) und Brute-Force über 100k × 768 float
  unter 75 ms ([sqlite-vec](https://alexgarcia.xyz/blog/2024/sqlite-vec-stable-release/index.html)) passen.
  int8 oder binär mit Rescoring schafft Luft (binär behält 96,5 % der Qualität,
  [HF](https://huggingface.co/blog/embedding-quantization)).

## Alle Techniken auf einen Blick

„Latenz Suche“ und „Indexkosten“ gelten für ~100k Fenster à ~150 Token auf dem M1 Pro, wenn nicht anders
angegeben.

| Technik | was | erwarteter Gewinn (Quelle) | Latenz Suche | Indexkosten | passt für Sokki? |
|---|---|---|---|---|---|
| **1 Lexikalisch** | | | | | |
| BM25 k1/b tunen | Sättigung und Längennormierung anpassen | MS MARCO Passagen MRR@10 0,184 → 0,190 (+3 %); bei langen Dokumenten +21 % ([Anserini](https://github.com/castorini/anserini/blob/master/docs/experiments-msmarco-bm25-tuning.md)) | 0 | 0 | nein: FTS5 hat k1/b fest ([FTS5](https://sqlite.org/fts5.html)), bei kurzen Fenstern ~3 % |
| BM25F / Spaltengewichte | Kontextzeile und Text getrennt gewichten | keine saubere Ablation gefunden; FTS5 kann `bm25(ft, w1, w2)` ([FTS5](https://sqlite.org/fts5.html)) | 0 | Spalte trennen | vielleicht: billig, nur für die Wortliste |
| BM25+ / BM25L | Untergrenze für den Term-Beitrag langer Dokumente | Robust04: keine signifikante Differenz zwischen 8 Varianten (AP 0,252–0,257) ([Kamphuis et al.](https://cs.uwaterloo.ca/~jimmylin/publications/Kamphuis_etal_ECIR2020_preprint.pdf)) | 0 | 0 | nein |
| Query Likelihood (Dirichlet) | Sprachmodell pro Dokument, geglättet | Robust04 AP 0,2467 gegenüber BM25 0,2531 ([Anserini](https://github.com/castorini/anserini/blob/master/docs/reproduce/from-document-collection/disk45.md)) | 0 | 0 | nein |
| DFR (Divergence from Randomness) | Gewichte aus Abweichung von Zufallsverteilung | deutsches GIRT: −2,5 % gegenüber BM25 ([Savoy](https://libra.unine.ch/bitstreams/1cc2576e-f30d-4b5b-9fb7-27125bd95246/download)) | 0 | 0 | nein |
| TF-IDF Kosinus | klassisches Vektorraummodell | deutsches GIRT: −27 % gegenüber BM25 ([Savoy](https://libra.unine.ch/bitstreams/1cc2576e-f30d-4b5b-9fb7-27125bd95246/download)) | 0 | 0 | nein |
| Nähe-Scoring (BM25TP, SDM) | Bonus, wenn Suchwörter nah beieinander stehen | GOV2 P@10 +13 %, kleine Sammlung ±0 ([Büttcher et al.](https://plg.uwaterloo.ca/~claclark/sigir2006_term_proximity.pdf)); SDM MAP +5–13 % ([Metzler & Croft](https://ciir-publications.cs.umass.edu/getpdf.php?id=531)) | ~1 ms (Schätzung) | 0 | nein: Gewinn wächst mit langen Dokumenten, Fenster sind kurz |
| Deutsches Stemming (Snowball) | Wortendungen abschneiden | GIRT: +12,4 % MAP, leichter Stemmer +8,4 % ([Savoy](https://libra.unine.ch/bitstreams/1cc2576e-f30d-4b5b-9fb7-27125bd95246/download)); kurze Anfragen bis +23 % (Braschler & Ripplinger, zit. in [arXiv 2412.11758](https://arxiv.org/pdf/2412.11758)) | 0 | Tokenizer | vielleicht: nur für die Wortliste, Dense deckt Flexion |
| Zerlegung von Komposita, n-Gramme | Komposita teilen, Zeichen-n-Gramme | schon in [README](README.md) (CLEF +28–32 %); Trigramm-Tabelle existiert | 0 | Tokenizer | schon zum Teil drin |
| Stoppwörter | Füllwörter weglassen | keine aktuelle Messung gefunden; Sokki: Frage mit Stoppwörtern R@10 38 % gegenüber 58 % ([Eval](../ask-meetings-eval-2026-11.md)) | 0 | 0 | ja, schon drin |
| **2 Anfrage-Erweiterung ohne großes LLM** | | | | | |
| RM3 / Rocchio / Bo1 (Text-PRF) | Wörter aus den Top-Treffern zur Anfrage | lange Dokumente: Robust04 AP +15 %; kurze Passagen: MS MARCO MRR@10 −15 % ([Pyserini](https://castorini.github.io/pyserini/2cr/msmarco-v1-passage.html)) | zweite Suche, bei 8,8M Passagen 81 → 140 ms ([Li et al.](https://arxiv.org/pdf/2108.11044)) | 0 | nein: schadet den Top 5 bei kurzen Einheiten |
| Dense-PRF (Vektor-Rocchio) | Frage-Vektor mit Mittel der Top-3–5-Vektoren mischen | vor allem tiefe Metriken (MAP, R@1000); 3–5 Feedback-Passagen am besten, 10 schaden ([Li et al.](https://arxiv.org/abs/2108.11044)) | +1 Vektorsuche, ~5–20 ms (Schätzung) | 0 | vielleicht: billig testbar, kleiner Gewinn in den Top 5 erwartet |
| ANCE-PRF | trainierter Encoder liest Frage + Top-3 | MS MARCO MRR@10 0,330 → 0,344, DL20 nDCG@10 +7,6 % ([Yu et al.](https://arxiv.org/pdf/2108.13454)) | +1 Encoder-Lauf über ~500 Token | Training nötig | nein: braucht eigenes Training |
| Embedding-Term-Expansion | Nachbarwörter aus word2vec zur Anfrage | Robust04 MAP +11,5 %, aber schlechter als RM3 ([Roy et al.](https://arxiv.org/pdf/1606.07608)); globale Embeddings fast ±0 ([Diaz et al.](https://arxiv.org/pdf/1605.07891)) | ~1 ms | Wortvektoren | nein: Dense macht das besser |
| Synonymlisten | feste Gleichsetzungen | keine Messung für den Fall gefunden | 0 | Pflege | nur als Alias-Liste für Namen |
| Namen: Edit-Distanz über das Index-Vokabular | Varianten im eigenen Vokabular finden | Namensfragen auf ASR-Text F1 > +60 %, Ad-hoc-MAP +0,05–6,5 % ([Raghavan & Allan](https://aclanthology.org/H05-1057.pdf)) | Levenshtein-Automat: 7,6 ms bei 10M Termen ([Lucene](https://mail-archive.com/java-dev@lucene.apache.org/msg37221.html)); bei ~100k Termen < 1 ms (Schätzung) | `fts5vocab` | ja |
| Namen: Phonetik (Kölner Phonetik, Double Metaphone) | gleich klingende Schreibweisen | keine Präzisions-Studie für deutsche Namen gefunden; Soundex > 99 % Fehltreffer bei einem Beispiel ([Morse](https://stevemorse.org/phonetics/bmpm2.pdf)) | < 1 ms | eine Spalte | vielleicht: nur mit niedrigem Gewicht, Fehltreffer messen |
| Namen: G2P + mehrere Aussprachen | Name in Laute, Suche in Phon-Gittern | ATWV 0,372 → 0,451 mit 5 Aussprachen ([Can et al.](https://www.cs.columbia.edu/~julia/papers/canetal09a.pdf)) | – | braucht Gitter/Phone aus der ASR | nein: Sokki speichert nur den 1-best-Text |
| **3 Gelernte Sparse-Modelle** | | | | | |
| SPLADE v2 / ++ / v3 | BERT gewichtet Vokabular inkl. Erweiterung | BEIR-13: v3 51,7 gegenüber BM25 44,5 ([SPLADE-v3](https://arxiv.org/pdf/2403.06789)) | 691 ms/Frage auf 1 Kern (v2, 8,8M) ([Lassance](https://arxiv.org/pdf/2207.03834)) | 1 Modelllauf pro Fenster | nein: nur Englisch, CC-BY-NC-SA ([Karte](https://huggingface.co/naver/splade-v3)) |
| Effizientes SPLADE (BERT-tiny-Query) | winziger Query-Encoder | 7–32 ms, BEIR 39–45 (teils unter BM25) ([Lassance](https://arxiv.org/pdf/2207.03834)) | Query-Encoder 0,7 ms | wie oben | nein: Englisch |
| Inferenzfreies Sparse (OpenSearch) | Modell nur beim Indexieren | BEIR-13 50,35 ≈ SPLADE++ ([arXiv 2411.04403](https://arxiv.org/html/2411.04403v2)); multilingual MIRACL 0,629 gegenüber BM25 0,305, **ohne Deutsch** ([Karte](https://huggingface.co/opensearch-project/opensearch-neural-sparse-encoding-multilingual-v1)) | ~1,1× BM25 | 1 Lauf pro Fenster, Index einige 10 MB (Schätzung) | nein: Deutsch unbelegt, Plus über Dense ~+1 |
| BGE-M3 Sparse | Sparse-Kopf von BGE-M3 | MIRACL Deutsch: Sparse 32,5, Dense 56,7, beide 57,7 ([BGE-M3](https://arxiv.org/html/2402.03216)) | wie BM25 | zweites Modell (568M) | nein |
| uniCOIL, DeepImpact | Term-Gewichte pro Dokument, gelernt | MS MARCO MRR@10 31,5–35,2 gegenüber BM25 18,4 ([Lin & Ma](https://arxiv.org/abs/2106.14807)) | wie BM25 | Modell + doc2query | nein: Englisch, Dense ist stärker |
| doc2query / docT5query | generierte Fragen an den Text hängen | MS MARCO +50 %; zero-shot BEIR nur 43,0 → 44,1 ([Lassance](https://arxiv.org/pdf/2207.03834)) | +6 ms | 20–40 Fragen pro Fenster | nein: bei uns gemessen ±0 ([Eval](../ask-meetings-eval-2026-11.md)) |
| doc2query-- | generierte Fragen filtern | MRR@10 0,277 → 0,316, Index −24 % ([Gospodinov et al.](https://arxiv.org/html/2301.03266v3)) | – | wie oben + Filter | nein: nur für BM25 belegt |
| **4 Late Interaction** | | | | | |
| ColBERTv2 + PLAID | ein Vektor pro Token, MaxSim | schlug 2021er Dense-Modelle auf BEIR deutlich ([ColBERTv2](https://arxiv.org/pdf/2112.01488)); PLAID 185 ms auf 1 Thread bei 8,8M ([PLAID](https://arxiv.org/pdf/2205.09707)) | volle Suche ~60–75 ms bei 57k–523k (WARP, [arXiv 2501.17788](https://arxiv.org/html/2501.17788)) | 2-Bit: ~540 MB bei 100k (Schätzung) | nein: knappes Budget, eigener Index |
| Jina-ColBERT-v2 | mehrsprachiges ColBERT, 128/96/64 Dims | MIRACL-de 50,4 (unter BGE-M3 dense 56,7) ([Paper](https://arxiv.org/html/2408.16672)) | wie oben | wie oben | nein: CC-BY-NC, auf Deutsch schwächer als Dense |
| answerai-colbert-small, GTE-ModernColBERT, mxbai-edge | kleine ColBERTs | BEIR 53,8 / 54,7 / 52,1 ([Karte](https://huggingface.co/answerdotai/answerai-colbert-small-v1), [Karte](https://huggingface.co/lightonai/GTE-ModernColBERT-v1)) | Encoder 1–3 ms (Schätzung) | wie oben | nein: nur Englisch |
| LFM2-ColBERT-350M | mehrsprachiges ColBERT inkl. Deutsch | NanoBEIR de→de 0,563, de→en 0,554 ([Karte](https://huggingface.co/LiquidAI/LFM2-ColBERT-350M)) | als Reranker über Dense-Top-50: wenige ms MaxSim + ~15 ms Encoder (Schätzung) | Token-Vektoren 0,3–1,4 GB (Schätzung) | vielleicht, später: Lizenz („LFM Open License“) prüfen |
| ColBERT als Reranker über Dense | Dense-Top-k mit MaxSim neu sortieren | BGE-M3: Deutsch 56,7 → 58,0 (+1,3) ([BGE-M3](https://arxiv.org/html/2402.03216)) | ~20 ms (Schätzung) | Token-Vektoren speichern | vielleicht: +1 Punkt für viel Speicher |
| MUVERA | Token-Vektoren zu einem festen Vektor | −90 % Latenz gegenüber PLAID, +10 % Recall auf BEIR ([MUVERA](https://arxiv.org/html/2405.19504)) | normale Vektorsuche | 1.280 B pro Fenster | nein: lohnt erst ab Millionen |
| **5 Dense-Tricks** | | | | | |
| int8 | 1 Byte pro Dimension | ~97 % ohne, ~99 % mit Rescoring; 3,7× schneller ([HF](https://huggingface.co/blog/embedding-quantization)); bei uns ±0 | < Float | 4× kleiner (~77 MB) | ja |
| Binär + Rescoring | 1 Bit pro Dimension, Top-40 mit float neu bewerten | 96,5 % Qualität, 25× schneller, 32× kleiner ([HF](https://huggingface.co/blog/embedding-quantization)) | 100k Hamming ~3 ms (Schätzung aus [sqlite-vec](https://alexgarcia.xyz/blog/2024/sqlite-vec-stable-release/index.html)) | ~10 MB + float/int8 fürs Rescoring | vielleicht: erst nötig, wenn float/int8 > 50 ms |
| Matryoshka-Dims / Trichtersuche | erst wenige Dims, dann alle | EmbeddingGemma 768 → 256 Dims: MTEB −1,5 ([Karte](https://huggingface.co/google/embeddinggemma-300m)); bei uns −3 R@10 | 3× schneller | 0 | nein: Qualitätsverlust, Zeit reicht ohnehin |
| Mehrere Vektoren pro Fenster (Satz + Fenster) | auch Sätze/Propositionen einbetten | starke Retriever +1,5–2,8 R@5 ([Dense X](https://arxiv.org/html/2312.06648v3)) | 5–10× mehr Vektoren | 5–10× Embedding | nein: wenig Gewinn, viel Index |
| Late Chunking | ganzes Meeting einbetten, Fenster daraus poolen | BEIR +1,8–1,9 nDCG@10 ([Günther et al.](https://arxiv.org/html/2409.04701)); mal −, mal + ([Merola & Singh](https://arxiv.org/html/2504.19754)); trainiert: InSeNT 75,6 gegenüber 72,4 Kontextsatz ([Conti et al.](https://arxiv.org/pdf/2505.24782v2)) | 0 | 1 Lauf pro 2.048 Token | vielleicht: billiger Ersatz, falls Gemma-Sätze zu langsam sind; EmbeddingGemma-Projektion macht es knifflig |
| Instruktions-Prompts | Aufgabe vor die Frage schreiben | ohne Instruktion −4,0 Retrieval ([E5-Mistral](https://arxiv.org/html/2401.00368)); bei uns „search result“ am besten | 0 | 0 | ja, schon drin |
| RRF | Ränge mischen | liegt unter Dense allein, wenn Dense viel stärker ist (FiQA 0,464 gegenüber 0,467) ([Bruch et al.](https://arxiv.org/html/2210.11934)) | < 1 ms | 0 | ersetzen |
| Gewichtete Summe (normiert) | min-max-normierte Scores, α·Dense + (1−α)·Wörter | FiQA 0,496 gegenüber Dense 0,467; α 0,6–0,8 stabil, < 5 % der Daten reichen ([Bruch et al.](https://arxiv.org/html/2210.11934)) | < 1 ms | 0 | ja, testen |
| Verteilungsnormierung (DBSF) | Scores per μ±3σ normieren | keine Qualitätszahlen ([Qdrant](https://qdrant.tech/documentation/concepts/hybrid-queries/)) | < 1 ms | 0 | vielleicht, als Variante |
| **6 Billige Reranker** | | | | | |
| ms-marco-MiniLM-L6/L12 (Englisch) | kleiner Cross-Encoder | DL19 nDCG@10 74,3; L12 = L6 ([sbert](https://www.sbert.net/docs/cross_encoder/pretrained_models.html)) | 10 Fenster ~10–30 ms (Schätzung) | 0 | nein: Englisch |
| msmarco-MiniLM-L6/L12-en-de | Cross-Encoder Deutsch/Englisch | GermanDPR MRR@10 35,9 → 46,8 / 49,9; DE-Frage → EN-Passage 65,5 ([Karte](https://huggingface.co/cross-encoder/msmarco-MiniLM-L6-en-de-v1)) | 10 Fenster ~10–50 ms (Schätzung) | 0 | **ja, testen** (Apache-2.0) |
| mmarco-mMiniLMv2-L12 | multilingualer Cross-Encoder | keine Werte auf der Karte ([Karte](https://huggingface.co/cross-encoder/mmarco-mMiniLMv2-L12-H384-v1)) | ~20–50 ms (Schätzung) | 0 | ja, testen |
| Deutsche Base-Reranker (cross-electra-german, gbert-germandpr) | 110M, nur Deutsch | GermanDPR 53,7 / 53,6 ([Karte](https://huggingface.co/cross-encoder/msmarco-MiniLM-L6-en-de-v1)) | ~100 ms (Schätzung) | 0 | vielleicht: Englisch fehlt |
| bge-reranker-base / jina-v2-multilingual (278M) | mittlere Cross-Encoder | BEIR wie MiniLM-L6 ([Jina-Karte](https://huggingface.co/jinaai/jina-reranker-v1-tiny-en)); jina-v2 ≈ bge-v2-m3 ([Karte](https://huggingface.co/jinaai/jina-reranker-v2-base-multilingual)) | 10 Fenster ~100–150 ms (Schätzung) | 0 | nein: jina NC; bge-base Englisch/Chinesisch |
| FlashRank (TinyBERT 4 MB, MultiBERT) | ONNX-Verpackung kleiner Reranker | keine eigenen Zahlen ([FlashRank](https://github.com/PrithivirajDamodaran/FlashRank)) | sehr klein | 0 | nur als Laufzeit-Idee |
| bge-reranker-v2-m3 nur auf Top 10 | unser getesteter Reranker, flacher | bei uns Top 50 → R@5 71 → 86 %, Top 20 → 84 % ([Eval](../ask-meetings-eval-2026-11.md)) | ~0,4 s (Schätzung aus 0,8 s/20) | 0 | nein für die Liste; vielleicht für „ask“ |
| **7 Gesprächsspezifisch** | | | | | |
| Nachbarfenster (±1) beim Lesen / Score-Glättung | Nachbarn mitgeben oder Score anheben | Top-5-Recall 0,830 → 0,967 mit ±1, adaptiv 0,928 bei 7,8 Chunks ([SCAR](https://arxiv.org/html/2606.16661v1)) | < 1 ms | 0 | ja |
| Sprecher-bewusst indexieren | Sprecher im Index | keine Retrieval-Studie gefunden; bei uns: Sprecherliste ±0 | 0 | 0 | schon über die Kontextzeile |
| Themen-Segmentierung (TextTiling, semantisch) | Schnitte an Themenwechseln | echte Dokumente: feste Fenster gewinnen um 0,4–5,8 F1 ([Qu et al.](https://arxiv.org/html/2410.13070v1)); Chroma: semantisch 83,6–91,3 % gegenüber fest 89,5 % ([Chroma](https://www.trychroma.com/research/evaluating-chunking)) | 0 | Embedding-Lauf | nein |
| Koreferenz beim Indexieren | „er/das“ auflösen | nDCG@1 +0,005–0,012, mit 7B „marginal“ ([Jang et al.](https://arxiv.org/html/2507.07847v1)) | 0 | LLM-Lauf | nein: Kontextsatz deckt das ab |
| Propositionen (Dense X) | kleine Faktensätze statt Passagen | starke Retriever +2,8 R@5, 6,2× mehr Einheiten ([Dense X](https://arxiv.org/html/2312.06648v3)) | 6× Vektoren | LLM-Lauf | nein |
| Kontextsatz pro Fenster, kleines LLM | LLM schreibt, worum es im Fenster geht | Qwen-2.5-7B: ConTEB 52,0 → 72,4 ([Conti et al.](https://arxiv.org/pdf/2505.24782v2)); Gemma-4-26B-A4B: +8 / +16 % relativ ([Kuehlkamp et al.](https://arxiv.org/pdf/2610.10170)); Phi-3.5-mini: klein ([Merola & Singh](https://arxiv.org/html/2504.19754)); Sonnet bei uns +9 Punkte | 0 | 1,9 s pro Dokument (7B, GPU); Gemma E4B ~1–2 min pro Meeting (Schätzung) | **ja, wichtigste Messung** |
| Generierte Fragen pro Fenster | doc2query für Dense | HyQE mit starkem Embedder DL19 +0,3 ([HyQE](https://arxiv.org/html/2410.15262v1)); bei uns ±0 | 0 | LLM-Lauf | nein |
| Entitäten / Alias-Index | Namen kanonisch mitindexieren | Namensfragen +60 % F1 ([Raghavan & Allan](https://aclanthology.org/H05-1057.pdf)) | 0 | Alias-Liste | ja (siehe Namen) |
| GraphRAG / LightRAG | Wissensgraph aus dem Text | NQ: RAG 64,8 gegenüber GraphRAG 63,0; 40–57× Bauzeit ([Han et al.](https://arxiv.org/html/2502.11371v2)); LightRAG ~100k Prompt-Token pro Frage ([GraphRAG-Bench](https://arxiv.org/html/2506.05690v3)) | Sekunden | sehr hoch | nein |
| Zeit-bewusstes Ranking | Zeitausdruck parsen, Datum als Filter/Bonus | TimeQA Antwort-Recall@1 18,8 → 57,6 ([MRAG](https://arxiv.org/html/2412.15540v2)); HeidelTime Deutsch F1 78–88 ([KRAUTS](https://preview.aclanthology.org/fix_video/L18-1085.pdf)) | < 5 ms mit Regeln | 0 | ja, im Code (in [README](README.md) schon geplant) |
| **8 Sonstiges** | | | | | |
| MMR / Diversität | ähnliche Treffer abwerten | HotpotQA F1 51,1 → 53,3, 2Wiki +5,0 ([arXiv 2601.17212](https://arxiv.org/html/2601.17212v1)); NQ +4 Punkte Recall ([arXiv 2502.09017](https://arxiv.org/html/2502.09017v2)) | < 2 ms (Vektoren liegen vor) | 0 | ja, für „ask“ |
| Anfrage-Klassifikation / Routing | Fragetyp wählt die Pipeline | Adaptive-RAG-Klassifikator nur 54,5 % genau ([Adaptive-RAG](https://arxiv.org/html/2403.14403v2)) | ms (Regeln) | 0 | vielleicht: nur Regeln für Zeit/Task (bei uns +2 Fragen) |
| Learning-to-Rank (wenige Merkmale) | kleines Modell mischt Scores | viele flach bewertete Fragen > wenige tief bewertete ([Yilmaz & Robertson](https://arxiv.org/html/2506.23191v1)); keine Mindestzahl gefunden | < 1 ms | Training auf der Eval | nein: 124 Fragen reichen nicht, Überanpassung |
| Meeting-Benchmarks (QMSum, MISeD, MeetingQA) | öffentliche Meeting-QA-Sets | QMSum-Locator finden 21–28 % der Goldstellen ([Vig et al.](https://arxiv.org/pdf/2112.07637)); kein Benchmark vergleicht Retrieval über Meetings | – | – | nur als Kontext |

## 1. Lexikalische Verfahren: ausgereizt

Auf kurzen Einheiten bewegen BM25-Parameter, BM25-Varianten, DFR und Query Likelihood die Ergebnisse um
höchstens ~3 %. Die Pipeline (Stoppwörter, Tokenizer) zählt mehr als die Formel
([Kamphuis et al.](https://cs.uwaterloo.ca/~jimmylin/publications/Kamphuis_etal_ECIR2020_preprint.pdf)).
FTS5 hat k1=1,2 und b=0,75 fest eingebaut, kann aber Spalten gewichten ([FTS5](https://sqlite.org/fts5.html)).
Das ist billig, falls die Wortliste eine Kontextzeilen-Spalte bekommt. Nähe-Scoring hilft vor allem großen
Sammlungen mit langen Dokumenten (GOV2 +13 % P@10, kleine Sammlung ±0,
[Büttcher et al.](https://plg.uwaterloo.ca/~claclark/sigir2006_term_proximity.pdf)). Bei 600-Zeichen-Fenstern
ist jedes Fenster schon „nah“. Deutsches Stemming bringt auf Text +8–12 % MAP
([Savoy](https://libra.unine.ch/bitstreams/1cc2576e-f30d-4b5b-9fb7-27125bd95246/download)). Für „ask“ ist es aber
unerheblich, weil dort die Vektoren ranken. Es bleibt eine Option für die sofortige Wortliste. Keine Studie
vergleicht einen deutschen Lemmatisierer mit einem Stemmer im Retrieval.

## 2. Anfrage-Erweiterung: nur Namen lohnen

Text-PRF (RM3, Rocchio) hilft langen Dokumenten (+15 % AP), kostet bei kurzen Passagen aber 15 % MRR@10
([Pyserini](https://castorini.github.io/pyserini/2cr/msmarco-v1-passage.html)). Sokkis Fenster sind kurz,
die Top 5 zählen. Dense-PRF (Vektor-Rocchio) ist auf Sokki übertragbar und kostet nur eine zweite
Vektorsuche. Belegt ist es aber vor allem für tiefe Metriken (MAP, R@1000), am besten mit 3–5 Feedback-
Passagen und viel Gewicht auf der Frage ([Li et al.](https://arxiv.org/abs/2108.11044)). Für Namen gilt:
Unscharfe Suche über das eigene Index-Vokabular ist das am besten belegte Mittel auf ASR-Text. Bei Namensfragen
brachte sie über +60 % F1, bei normalen Fragen dagegen nur +0,05–6,5 % MAP. Der Gewinn steigt mit der
Fehlerrate, und ~10 % der Personennamen fehlten im Vokabular des Erkenners
([Raghavan & Allan](https://aclanthology.org/H05-1057.pdf)). Für Kölner Phonetik oder Double Metaphone auf
deutschen Namen fand sich keine Präzisionsstudie. Phonetik gehört deshalb mit niedrigem Gewicht in einen
eigenen Zweig, und die Fehltreffer müssen gemessen werden.

## 3. Gelernte Sparse-Modelle: kein deutscher Kandidat, kaum Plus über Dense

SPLADE schlägt BM25 klar (BEIR-13 51,7 gegenüber 44,5, [SPLADE-v3](https://arxiv.org/pdf/2403.06789)). Die naver-
Modelle sind aber nur Englisch und CC-BY-NC-SA. Die schnellen Varianten fallen zero-shot unter BM25
([Lassance & Clinchant](https://arxiv.org/pdf/2207.03834)). Inferenzfreie Modelle (OpenSearch, Apache-2.0)
sind so schnell wie BM25. Das multilinguale Modell wurde aber nicht auf Deutsch evaluiert
([Karte](https://huggingface.co/opensearch-project/opensearch-neural-sparse-encoding-multilingual-v1)). Ein
deutsches SPLADE gibt es auf Hugging Face nicht. Entscheidend ist, dass Sparse auf starkem Dense auch
mehrsprachig nur etwa +1 bringt (MIRACL-de 56,7 → 57,7, [BGE-M3](https://arxiv.org/html/2402.03216)). Das ist
dieselbe Rolle, die FTS5 schon übernimmt. doc2query hilft BM25 auf MS MARCO stark, zero-shot kaum, und bei uns
brachten generierte Fragen ±0.

## 4. Late Interaction: Qualität ja, aber nicht für diesen Preis

ColBERT-Modelle sind stark, wo das Dense-Modell schwach ist. Gegen ein starkes mehrsprachiges Dense-Modell
bleiben auf Deutsch +1,3 Punkte (BGE-M3 Multi-Vector als Reranker über Dense-Top-200,
[BGE-M3](https://arxiv.org/html/2402.03216)). Jina-ColBERT-v2 liegt auf MIRACL-de mit 50,4 sogar unter BGE-M3
dense mit 56,7 ([Paper](https://arxiv.org/html/2408.16672)) und ist nicht kommerziell lizenziert. Die guten kleinen
ColBERTs (answerai, GTE-ModernColBERT, mxbai-edge) sind nur Englisch. LFM2-ColBERT-350M kann Deutsch (NanoBEIR
de→de 0,563, [Karte](https://huggingface.co/LiquidAI/LFM2-ColBERT-350M)), die Lizenz ist aber ungeprüft. Ein
ColBERT-Index für 100k Fenster wäre 0,3–3,8 GB groß, je nach Kompression (Schätzung, aus 20–36 Byte pro Token
in 2-Bit-Kompression, [ColBERTv2](https://arxiv.org/pdf/2112.01488)). Die volle Suche läge bei ~60–75 ms
auf einem Thread ([WARP](https://arxiv.org/html/2501.17788)). Als Reranker über die Dense-Top-50 wäre es zeitlich
machbar, rund 20 ms (Schätzung), bringt aber laut Literatur nur ~1 Punkt.

## 5. Dense-Tricks: Mischen anders, Quantisierung für Luft

- **Mischen:** RRF liegt unter Dense allein, wenn Dense viel stärker ist als BM25 (FiQA, Quora). Eine
  gewichtete Summe min-max-normierter Scores mit α=0,8 schlägt beide (FiQA 0,496 gegenüber 0,467 Dense und
  0,464 RRF). α stabilisiert sich mit < 5 % der Trainingsdaten ([Bruch et al.](https://arxiv.org/html/2210.11934)).
  Das passt genau zu unserem Befund „Wörter bringen nichts“. Ein letzter Versuch mit Wörtern sollte also
  so mischen, nicht per RRF.
- **Quantisierung:** int8 ist bei uns gratis. Binär mit Rescoring behält 96,5 % und ist ~25× schneller
  ([HF](https://huggingface.co/blog/embedding-quantization)). Das ist nur nötig, falls Brute-Force bei 100k über
  ~50 ms liegt. sqlite-vec nennt < 75 ms für 768-d float bei 100k
  ([sqlite-vec](https://alexgarcia.xyz/blog/2024/sqlite-vec-stable-release/index.html)); auf welcher Hardware,
  sagt die Quelle nicht. Das müssen wir auf dem M1 Pro messen.
- **Late Chunking** gibt jedem Fenster den Kontext des ganzen Meetings, ohne LLM (+1,8 nDCG@10 auf BEIR,
  [Günther et al.](https://arxiv.org/html/2409.04701)). Gegen einen LLM-Kontextsatz verliert es untrainiert
  (ConTEB 61,0 gegenüber 72,4) und gewinnt nur trainiert (InSeNT 75,6, [Conti et al.](https://arxiv.org/pdf/2505.24782v2)).
  Für Sokki ist es der Plan B, falls Gemma für die Sätze zu langsam oder zu schlecht ist. EmbeddingGemma hat
  nach dem Pooling noch Projektionsschichten, die man pro Fenster anwenden müsste (eigene Folgerung).
- **Mehr Vektoren pro Fenster** (Sätze, Propositionen) helfen starken Retrievern nur +1,5–2,8 R@5 und
  vervielfachen den Index ([Dense X](https://arxiv.org/html/2312.06648v3)).

## 6. Reranker unter 100 ms: nur klein und flach

Unser bge-reranker-v2-m3 (568M) kostete 0,8 s für 20 Fenster. Ein Cross-Encoder mit 6–12 Schichten MiniLM ist
etwa 10–30× billiger pro Paar. Für 10 Fenster sind 20–50 ms auf dem M1 Pro realistisch. Das ist eine Schätzung
aus unserer Messung und Qdrants M4-Max-Zahlen (MiniLM-L6 p99 36 ms für ~30 Paare,
[Qdrant](https://qdrant.tech/blog/oxidizing-cross-encoders/)). Dort war der CoreML-Provider von ONNX Runtime 7×
langsamer als die CPU. Der beste Kandidat mit Deutsch und Englisch ist msmarco-MiniLM-L12-en-de-v1 (Apache-2.0).
Auf GermanDPR hebt er MRR@10 von 35,9 auf 49,9; die deutschen Base-Modelle schaffen 53,7, der perfekte Reranker
76,3 ([Karte](https://huggingface.co/cross-encoder/msmarco-MiniLM-L6-en-de-v1)). Das Risiko ist belegt:
Rerankt man tiefer, sinkt Recall@10 in 44–53 % der Experimente, und starke Dense-Suche allein kann BM25 plus
Reranker schlagen ([Drowning in Documents](https://arxiv.org/html/2411.11767)). Deshalb: nur die Top 10 neu
sortieren und auf unserer Eval prüfen, ob der kleine Reranker die Dense-Liste nicht verschlechtert. Für die
sofortige Liste bleibt es ohne Reranker.

## 7. Gesprächsspezifisch: Kontextsatz ja, alles Strukturelle nein

- **Kontextsatz mit kleinem LLM:** Unabhängige Studien bestätigen den Effekt mit Modellen von 7B bis 26B. Er
  ist kleiner als bei Anthropic und hängt am Schreiber-Modell: Mit Phi-3.5-mini war er klein und nur mit
  Fusion und Reranker sichtbar ([Merola & Singh](https://arxiv.org/html/2504.19754)). Bei einem knappen
  Antwortbudget von 512 Token schadeten die Kontexte, wenn sie mit an den Leser gingen
  ([Kuehlkamp et al.](https://arxiv.org/pdf/2610.10170)). Den Satz also nur indexieren, nicht an Gemma
  weitergeben.
- **Kosten mit Gemma 4 E4B (Schätzung):** Ein Meeting hat bei uns im Mittel ~42 Fenster (1.884 / 45). Das
  Transkript wird einmal vorgeladen (~6–7k Token bei ~500 Token/s, ~13 s) und per Prefix-Cache
  wiederverwendet. Pro Fenster kommen ~200 Token Prefill und ~40–60 Token Ausgabe dazu, also ~1,5–3 s. Pro
  Meeting sind das etwa 1–2 min im Hintergrund.
- **Themen-Segmentierung** schlägt feste Fenster auf echten Dokumenten nicht
  ([Qu et al.](https://arxiv.org/html/2410.13070v1)). Erst Abschnitte wählen, dann Fenster, schadet
  (−0,033 / −0,015, [Kuehlkamp et al.](https://arxiv.org/pdf/2610.10170)). Das passt zu unserem gescheiterten
  Summary-Routing.
- **Koreferenz, Propositionen, generierte Fragen, GraphRAG:** kleiner oder gar kein Gewinn bei hohem
  Index-Aufwand (Quellen in der Tabelle). Der Kontextsatz übernimmt ihre Aufgabe.
- **Nachbarfenster:** ±1 Nachbar beim Lesen holt auf Dokumenten an Grenzen geteilte Antworten zurück (Top-5-
  Recall 0,830 → 0,967, [SCAR](https://arxiv.org/html/2606.16661v1)). Gemessen auf Fachtexten, nicht auf
  Gesprächen. Für Dialog-Score-Glättung fand sich keine Primärstudie.
- **Sprecher:** Keine Retrieval-Studie misst Sprecher-Tags. Unsere Kontextzeile mit den Sprechern ist das
  übliche Rezept ([arXiv 2608.24048](https://arxiv.org/pdf/2608.24048)).

## 8. Sonstiges

- **Zeit:** Ein Zeit-Constraint, der aus der Frage gelöst und als Score genutzt wird, brachte auf TimeQA den
  größten Einzelgewinn dieser Recherche (Antwort-Recall@1 18,8 → 57,6, [MRAG](https://arxiv.org/html/2412.15540v2)).
  Dort machte das ein LLM. Für Sokki reichen Regeln im Code für ~20 deutsche und englische Ausdrücke, wie in
  [README](README.md) geplant. HeidelTime erreicht auf Deutsch F1 78–88
  ([KRAUTS](https://preview.aclanthology.org/fix_video/L18-1085.pdf)).
- **MMR:** Ähnliche Fenster abwerten, damit die 10 Stellen für Gemma nicht dreimal dasselbe sagen. +2–5
  Punkte F1 bei Multi-Hop, fast nichts bei Single-Hop ([arXiv 2601.17212](https://arxiv.org/html/2601.17212v1)).
  Das passt zu unseren schwachen Kategorien outcome_multi und timeline.
- **Routing per Klassifikator:** Ein gelernter Fragetyp-Klassifikator traf nur 54,5 %
  ([Adaptive-RAG](https://arxiv.org/html/2403.14403v2)). Höchstens Regeln.
- **Learning-to-Rank:** Für 124 Fragen zu viele freie Parameter; ein einziges α (Abschnitt 5) reicht.
- **Meeting-Benchmarks:** Keiner vergleicht Suchverfahren über viele Meetings hinweg. In QMSum finden die
  Locator nur 21–28 % der Goldstellen ([Vig et al.](https://arxiv.org/pdf/2112.07637)). Unsere Eval ist die
  einzige direkte Evidenz.

## Was wir als Nächstes auf unserer Eval testen, in dieser Reihenfolge

Alles mit `scripts/ask-eval/search_lab2.py` auf denselben 124 Fragen, Entscheidung auf dev (77), Bestätigung
auf test (47). Gemessen werden answer@5 und nDCG@10 aus dem Sonnet-Grading. Neue Fenster in einer Top 10
werden nachbewertet (TREC-Pooling), dazu kommt die Latenz pro Frage auf dem M1 Pro.

1. **Kontextsatz von Gemma 4 E4B statt Sonnet.** Gleicher Prompt, Sokkis llama-server, Prefix-Cache pro
   Meeting. Messen: answer@5 gegenüber Sonnet-Sätzen (92 / 96 %) und gegenüber keinem Satz (83 / 92 %), dazu
   Minuten pro Meeting und Spitzen-RAM. Entscheidung: übernehmen, wenn mindestens die Hälfte des Sonnet-Gewinns
   bleibt und ein Meeting unter ~3 min braucht.
2. **Latenz bei 100k Fenstern.** Synthetischer Index aus den echten Vektoren, vervielfacht mit Rauschen,
   in sqlite-vec: float, int8, binär + int8-Rescoring (Top 40). Messen: p50/p90 der ganzen Kette (Frage
   einbetten + Suche) und den Recall-Verlust gegenüber float. Entscheidung: die billigste Form unter 100 ms p90.
3. **Kleiner Reranker nur auf den Top 10.** msmarco-MiniLM-L12-en-de-v1 und mmarco-mMiniLMv2-L12 (ONNX,
   CPU), zum Vergleich bge-reranker-v2-m3 auf den Top 10. Messen: answer@5, ms pro Frage, wie oft er einen
   Treffer aus den Top 5 verdrängt. Entscheidung: nur bei +3 Punkten answer@5 und p90 unter 60 ms.
4. **Wörter per gewichteter Summe statt RRF.** Min-max-normierte Scores, α ∈ {0,7; 0,8; 0,9} auf Dense,
   getrennt ausgewertet für Fragen mit Namen oder Zahlen. Entscheidung: nur übernehmen, wenn es auf test nicht
   verliert und bei Namen gewinnt.
5. **Namenszweig.** Alias-Liste aus Sprechern und Titeln, Edit-Distanz ≤ 2 über `fts5vocab`, optional
   Kölner Phonetik/Double Metaphone mit niedrigem Gewicht, auf einer Teilmenge der Namensfragen (who,
   person_topic, said_about). Messen: Recall und Fehltreffer in den Top 10. Entscheidung: Phonetik nur, wenn
   die Fehltreffer klein bleiben.
6. **Nachbar-Glättung und ±1 beim Lesen.** Score' = s + λ·max(Nachbarn), λ ∈ {0,1; 0,2; 0,3}, und für den
   Leser ±1 Fenster. Messen: answer@5 und, im Judge-Lauf, Gemmas Antworten bei gleichem Token-Budget.
7. **MMR über die Top 20 → 10.** λ ∈ {0,5; 0,7}. Messen: nDCG@10 und answer@10 bei outcome_multi,
   timeline und aggregate, ohne Verlust anderswo.
8. **Vektor-Rocchio.** q' = 0,7·q + 0,3·Mittel(Top-3), zweite Suche. Messen: answer@5 und ms. Wahrscheinlich
   ±0, aber in einer Stunde geprüft.
9. **Zeitausdrücke im Code** („letzte Woche“, „im Oktober“, „vorgestern“ …) als Datums-Bonus mit Rückfall
   ohne Filter. Messen: Kategorien when und timeline. Braucht 10–20 neue Zeitfragen, weil die Eval nur 6 + 7
   hat.
10. **Plan B, falls 1 scheitert: Late Chunking** mit EmbeddingGemma (Token-Ausgaben pro Meeting, Pooling
    pro Fenster, dann Projektion). Messen: answer@5 gegenüber Kontextzeile allein und Indexzeit.

**Nicht testen** (Literatur spricht dagegen oder es gibt keinen deutschen Kandidaten): BM25-Varianten und
-Parameter, DFR/QL, Text-PRF (RM3), SPLADE und andere Sparse-Modelle, doc2query, ein voller ColBERT-Index,
Themen-Segmentierung, Koreferenz, Propositionen, GraphRAG, Learning-to-Rank, Klassifikator-Routing.

## Lücken

- Keine Quelle misst auf deutschen ASR-Meeting-Transkripten. Alle Zahlen stammen von Wikipedia, Web, News
  oder Fachtexten.
- Für keinen kleinen Reranker gibt es eine Latenzmessung auf dem M1 Pro. Die Werte oben sind Schätzungen.
- Es gibt keine Präzisionsstudie zu phonetischen Verfahren bei deutschen Namen und keine Studie zur
  Score-Glättung über Nachbar-Turns in Dialogen.
- Zu Kontextsätzen von ~4B-Modellen fehlen Zahlen. Die kleinsten belegten Schreiber sind Phi-3.5-mini (schwach)
  und Qwen-2.5-7B (stark).
