"""Sokki: the maintainer's labelled words (typo -> meant, or a real word), from every eval set that
has them. Private data: callers print counts only.

Sets (docs/evals.md): maintainer-typing (robin-real-typos-labels.json, phone/journal-labels.json),
llm-word-judge (items.jsonl truth), and the app's own word_judge.jsonl verdicts (Claude's, a proxy).
SPDX-License-Identifier: GPL-3.0-only
"""
import json
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "mobile", "keyboard", "tools"))
import evals  # noqa: E402

APP = os.path.expanduser("~/Library/Application Support/org.sokki.app")


def labels(with_judge=True):
    """word (as typed) -> ("typo", meant) | ("word", None), and the source of each."""
    out, src = {}, {}

    def put(w, lab, meant, s):
        if w and w not in out:
            out[w] = (lab, meant)
            src[w] = s

    mt = evals.path("maintainer-typing")
    for it in json.load(open(os.path.join(mt, "robin-real-typos-labels.json"))):
        if it.get("label") == "typo" and it.get("meant"):
            put(it["word"], "typo", it["meant"], "robin-labels")
        elif it.get("label") == "intended":
            put(it["word"], "word", None, "robin-labels")
    pl = os.path.join(mt, "phone", "journal-labels.json")
    if os.path.exists(pl):
        d = json.load(open(pl))
        pairs = d.items() if isinstance(d, dict) else ((it.get("word"), it) for it in d)
        for w, it in pairs:
            if it.get("label") == "typo" and it.get("meant"):
                put(w, "typo", it["meant"], "phone-labels")
            elif it.get("label") == "intended":
                put(w, "word", None, "phone-labels")
    for line in open(evals.path("llm-word-judge", "items.jsonl")):
        it = json.loads(line)
        if it.get("truth") == "typo" and it.get("fix"):
            put(it["word"], "typo", it["fix"], "judge-set")
        elif it.get("truth") == "word":
            put(it["word"], "word", None, "judge-set")
    if with_judge:
        p = os.path.join(APP, "word_judge.jsonl")
        if os.path.exists(p):
            for line in open(p):
                it = json.loads(line)
                if it.get("undone"):
                    continue
                if it.get("verdict") in ("typo", "misspelling") and it.get("correct"):
                    put(it["word"], "typo", it["correct"], "app-judge")
                elif it.get("verdict") == "new_word":
                    put(it["word"], "word", None, "app-judge")
    return out, src
