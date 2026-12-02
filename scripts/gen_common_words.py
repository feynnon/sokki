#!/usr/bin/env python3
"""Writes crates/sokki-engine/data/common-{de,en}.txt.gz: every word form with
a Zipf frequency >= 3 in wordfreq (pip install wordfreq==3.1.1), letters
only, sorted, gzipped without a timestamp. See that folder's README.md.

    python3 -I scripts/gen_common_words.py crates/sokki-engine/data
"""
import gzip
import os
import re
import sys

import wordfreq

out = sys.argv[1]
for lang in ["de", "en"]:
    words = sorted(
        {
            w
            for w in wordfreq.iter_wordlist(lang, "best")
            if wordfreq.zipf_frequency(w, lang) >= 3.0
            and re.fullmatch(r"[^\W\d_]+(?:['’-][^\W\d_]+)*", w)
        }
    )
    data = ("\n".join(words) + "\n").encode()
    with open(os.path.join(out, f"common-{lang}.txt.gz"), "wb") as f:
        f.write(gzip.compress(data, 9, mtime=0))
    print(lang, len(words))
