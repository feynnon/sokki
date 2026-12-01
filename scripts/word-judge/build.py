#!/usr/bin/env python3
"""Builds the word-judge eval set: every word Sokki's word check would flag in the user's
own typing, with the section it stood in and what the user decided about it before.

Reads (all private, on this Mac only):
  - the Mac typing journal (app data folder, typing_log/), typed spans only
  - maintainer-typing: robin-texts-*.txt with its labels, the phone journal with its labels
  - the app's word logs: dictionary_offers.jsonl, the Wörterbuch and learned words, the
    rejected and declined words, typo fixes, and a saved copy of the kept list

Writes $SOKKI_EVALS/llm-word-judge/data/items.jsonl (one line per distinct word) and
sections.jsonl (one line per section, with the words flagged in it). Prints counts only.

A word is flagged as Sokki's pill does it (src-tauri/src/dictionary.rs, check_typed): letters
(inner - or '), 3+ long, no Shift slip, not in the Wörterbuch, unknown to the Mac's spell
checker in de, en and en_GB. Words of a token with . / @ _ : or digits (addresses, code) are
skipped. Wörterbuch words that occur are kept too, as known new words.

SPDX-License-Identifier: GPL-3.0-only
"""

import collections
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "mobile", "keyboard", "tools"))
import evals  # noqa: E402

APP = os.path.expanduser(os.environ.get(
    "SOKKI_DATA", "~/Library/Application Support/org.sokki.app"))
TYPING = os.path.join(evals.ROOT, "maintainer-typing", "data")
OUT = os.path.join(evals.ROOT, "llm-word-judge", "data")
SPELL = os.path.join(evals.runs("llm-word-judge"), "spell")

WORD = re.compile(r"^[^\W\d_]+(?:['-][^\W\d_]+)*$")
CONTEXT = 360  # characters of the section around the word, at most


def plain(w):
    return len(w) >= 3 and bool(WORD.match(w))


def shift_slip(w):
    return len(w) >= 3 and w[0].isupper() and w[1].isupper() and any(c.islower() for c in w[2:])


def tokens(text, spans=None):
    """(word, start) for each word-like token, skipping addresses and code. With spans, only
    words that lie fully inside a typed span."""
    for m in re.finditer(r"\S+", text):
        tok = m.group(0)
        if re.search(r"[./@_:\\=<>{}\[\]|#*~`]|\d", tok.strip(".,;:!?\"'()»«„“”")):
            continue
        core = tok.strip(".,;:!?\"'()»«„“”‚‘’-–—…")
        if not core:
            continue
        start = m.start() + tok.index(core)
        if spans is not None and not any(a <= start and start + len(core) <= b for a, b in spans):
            continue
        yield core, start


def section(text, start, length):
    """The paragraph around the word, cut to CONTEXT characters at word boundaries."""
    a = text.rfind("\n", 0, start) + 1
    b = text.find("\n", start + length)
    b = len(text) if b < 0 else b
    if b - a > CONTEXT:
        half = (CONTEXT - length) // 2
        a2 = max(a, start - half)
        b2 = min(b, start + length + half)
        if a2 > a:
            a2 = text.find(" ", a2) + 1 or a2
        if b2 < b:
            b2 = text.rfind(" ", a2, b2) if text.rfind(" ", a2, b2) > start + length else b2
        a, b = a2, b2
    return text[a:b].strip()


def build_spell():
    if not os.path.exists(SPELL) or os.path.getmtime(SPELL) < os.path.getmtime(os.path.join(HERE, "spell.swift")):
        subprocess.run(["swiftc", "-O", os.path.join(HERE, "spell.swift"), "-o", SPELL], check=True)


def spell(words):
    build_spell()
    out = subprocess.run([SPELL], input="\n".join(words) + "\n", capture_output=True, text=True, check=True).stdout
    res = {}
    for line in out.splitlines():
        p = line.split("\t")
        if len(p) >= 4:
            res[p[0]] = {"known": p[1] == "1" or p[2] == "1" or p[3] == "1",
                         "guesses": [g for g in (p[4].split("|") if len(p) > 4 and p[4] else [])]}
    return res


def jsonl(p):
    if not os.path.exists(p):
        return []
    out = []
    for line in open(p, encoding="utf-8"):
        try:
            out.append(json.loads(line))
        except ValueError:
            pass
    return out


def main():
    settings = json.load(open(os.path.join(APP, "settings_store.json")))["settings"]
    vocab = set()
    for e in settings["meetings"].get("glossary", []) + settings.get("vocabulary_learned", []) + settings.get("custom_words", []):
        for w in str(e).split():
            vocab.add(w.strip(".,;:!?\"'()"))
    vocab |= {a["short"] for a in settings.get("abbreviations", [])}
    vocab_l = {v.lower() for v in vocab}
    rejected = {str(w).lower() for w in settings.get("vocabulary_rejected", [])}

    # --- sections: (source, id, text, spans) -------------------------------------------
    sources = []
    jdir = os.path.join(APP, "typing_log")
    for f in sorted(os.listdir(jdir)):
        for i, e in enumerate(jsonl(os.path.join(jdir, f))):
            if e.get("t") == "entry" and e.get("typed"):
                sources.append(("mac-journal", f"{f}:{i}", e["text"], e["typed"], e.get("app", "")))
    for i, line in enumerate(open(os.path.join(TYPING, "robin-texts-2026-11-19.txt"), encoding="utf-8")):
        if line.strip():
            sources.append(("mac-texts", f"texts:{i}", line.rstrip("\n"), None, ""))
    pdir = os.path.join(TYPING, "phone")
    for f in sorted(os.listdir(pdir)):
        if f.startswith("journal-") and f.endswith(".jsonl"):
            for i, e in enumerate(jsonl(os.path.join(pdir, f))):
                if e.get("text"):
                    sources.append(("phone-journal", f"phone/{f}:{i}", e["text"], None, e.get("app", "")))

    occ = collections.defaultdict(list)  # word -> [(source index, start)]
    total_words = collections.Counter()
    for si, (src, _, text, spans, _) in enumerate(sources):
        for w, start in tokens(text, spans):
            total_words[src] += 1
            if plain(w) and not shift_slip(w):
                occ[w].append((si, start))

    sp = spell(sorted(occ))
    # only the case wrong ("interesse"): autocorrect's capitals decide those, not the judge
    flip = {w: (w[0].upper() + w[1:] if w[0].islower() else w[0].lower() + w[1:]) for w in occ}
    sp_flip = spell(sorted(set(flip.values())))

    # --- truth -----------------------------------------------------------------------------
    truth = {}  # word (exact) or lower -> dict

    def put(key, t):
        truth.setdefault(key, t)

    for x in json.load(open(os.path.join(TYPING, "robin-real-typos-labels.json"))):
        lab = {"typo": "typo", "intended": "word", "unsure": "unsure"}[x["label"]]
        put(x["word"], {"truth": lab, "fix": x.get("meant"), "from": "labels-texts"})
    for w, x in json.load(open(os.path.join(TYPING, "phone", "journal-labels.json"))).items():
        lab = {"typo": "typo", "intended": "word"}.get(x.get("label"), "unsure")
        put(w, {"truth": lab, "fix": x.get("meant"), "from": "labels-phone"})
    kept = os.path.join(OUT, "kept-words-2026-11-30-all-bad.txt")
    if os.path.exists(kept):
        for w in open(kept, encoding="utf-8").read().split():
            put(w.lower(), {"truth": "typo", "fix": None, "from": "kept-all-bad"})
    for t in settings.get("typo_fixes", []):
        put(t["typed"].lower(), {"truth": "typo", "fix": t["fix"], "from": "typo-fix"})
    for e in jsonl(os.path.join(APP, "dictionary_offers.jsonl")):
        w = e.get("word")
        if not w:
            continue
        ev = e.get("event")
        if ev in ("added", "edit"):
            put(w.lower(), {"truth": "word", "fix": None, "from": "offer-" + ev})
        elif ev == "fix":
            put(w.lower(), {"truth": "typo", "fix": e.get("near"), "from": "offer-fix"})
        elif ev == "declined":
            put(w.lower(), {"truth": "declined", "fix": None, "from": "offer-declined"})
    for w in vocab:
        put(w.lower(), {"truth": "word", "fix": w, "from": "woerterbuch"})
    for w in rejected:
        put(w, {"truth": "not-word", "fix": None, "from": "rejected"})
    dec = os.path.join(APP, "dictionary_declined_words.txt")
    if os.path.exists(dec):
        for w in open(dec, encoding="utf-8").read().split():
            put(w.lower(), {"truth": "declined", "fix": None, "from": "declined-file"})
    swap_rule = {}
    for e in jsonl(os.path.join(APP, "dictionary_offers.jsonl")):
        if e.get("event") == "typo" and e.get("word"):
            swap_rule[e["word"].lower()] = e.get("near")

    # --- flagged words -----------------------------------------------------------------------
    items, by_section = [], collections.defaultdict(list)
    for w, places in sorted(occ.items()):
        in_vocab = w.lower() in vocab_l
        s = sp.get(w, {"known": True, "guesses": []})
        if s["known"] and not in_vocab:
            continue
        t = truth.get(w) or truth.get(w.lower()) or {"truth": None, "fix": None, "from": None}
        si, start = places[0]
        src, sid, text, _, app = sources[si]
        ctx = section(text, start, len(w))
        item = {
            "word": w, "count": len(places), "source": src, "section": sid, "app": app,
            "context": ctx, "in_vocab": in_vocab, "guesses": s["guesses"][:6],
            "swap_rule": swap_rule.get(w.lower()),
            "case_only": sp_flip.get(flip[w], {"known": False})["known"], **t,
        }
        items.append(item)
        by_section[sid].append(w)

    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, "items.jsonl"), "w", encoding="utf-8") as f:
        for it in items:
            f.write(json.dumps(it, ensure_ascii=False) + "\n")
    with open(os.path.join(OUT, "sections.jsonl"), "w", encoding="utf-8") as f:
        ctx_of = {}
        for it in items:
            ctx_of.setdefault(it["section"], it["context"])
        for sid, words in by_section.items():
            # the section text: the widest context seen for it
            ctxs = [it["context"] for it in items if it["section"] == sid]
            f.write(json.dumps({"section": sid, "words": words, "contexts": ctxs}, ensure_ascii=False) + "\n")

    print("words typed:", dict(total_words))
    print("distinct flagged words:", len(items), "sections:", len(by_section))
    print("by source:", dict(collections.Counter(i["source"] for i in items)))
    print("truth:", dict(collections.Counter(i["truth"] for i in items)))
    print("truth from:", dict(collections.Counter(i["from"] for i in items)))
    print("in Wörterbuch:", sum(i["in_vocab"] for i in items), " swap rule:", sum(bool(i["swap_rule"]) for i in items),
          " only the case wrong:", sum(i["case_only"] for i in items))
    print("truth, without case-only:", dict(collections.Counter(i["truth"] for i in items if not i["case_only"])))


if __name__ == "__main__":
    main()
