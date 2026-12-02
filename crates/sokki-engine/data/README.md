# Common-word lists (vocab.rs)

`common-de.txt.gz` and `common-en.txt.gz`: every word form with a Zipf
frequency of at least 3 (about once per 10 million words) in
[wordfreq](https://github.com/rspeer/wordfreq) 3.1.1, `best` wordlist,
letters only (with `'` or `-` inside). German 39,497 forms, English 28,856.
`sokki_engine::vocab` counts a content word that is not in its language's
list as rare (docs/research/coach-2026-11.md, "Vocabulary").

Rebuild: `python3 -I scripts/gen_common_words.py crates/sokki-engine/data`
(needs `pip install wordfreq==3.1.1`).

Licence: the wordfreq data is CC BY-SA 4.0 (Robyn Speer and contributors,
built from Wikipedia, OpenSubtitles, SUBTLEX and other sources; see
wordfreq's README). These two files are a derived list under the same
licence; the rest of Sokki stays MIT. See THIRD_PARTY_NOTICES.md.
