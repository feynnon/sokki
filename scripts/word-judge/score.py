#!/usr/bin/env python3
"""Scores the word judges in $SOKKI_EVALS/runs/llm-word-judge/ against the user's own past
decisions (items.jsonl, from build.py) and a hand-checked sample (manual.json). Prints counts
only, no words.

Words whose only fault is the first letter's case ("interesse") are left out, as Sokki leaves
them to autocorrect (dictionary.rs). Each verdict is turned into what Sokki would do, as
word_judge.rs `action` does: a typo fix only to a word the spell checker (de, en, en_GB) or the
Wörterbuch knows, a new word only with the same letters.

    score.py [model ...]        # default: every run file found

SPDX-License-Identifier: GPL-3.0-only
"""

import collections
import json
import os
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "mobile", "keyboard", "tools"))
import evals  # noqa: E402
from build import spell, APP  # noqa: E402

DATA = os.path.join(evals.ROOT, "llm-word-judge", "data")
RUNS = os.path.join(evals.ROOT, "runs", "llm-word-judge")
FIX = ("typo", "misspelling")


def load_items():
    out = {}
    for l in open(os.path.join(DATA, "items.jsonl"), encoding="utf-8"):
        d = json.loads(l)
        out[d["word"]] = d
    return out


def load_run(name):
    verdicts, calls = {}, []
    for l in open(os.path.join(RUNS, name + ".jsonl"), encoding="utf-8"):
        d = json.loads(l)
        if d.get("error") or not d.get("answer"):
            continue
        calls.append(d)
        ans = [w for w in d["answer"].get("words", []) if isinstance(w, dict)]
        got = {w.get("word"): w for w in ans}
        for i, w in enumerate(d["words"]):
            v = got.get(w)
            if v is None and i < len(ans) and str(ans[i].get("word", "")).lower() == w.lower():
                v = ans[i]
            if v is not None and v.get("verdict") in ("typo", "misspelling", "new_word", "unsure"):
                verdicts[w] = v
    return verdicts, calls


def plain(w):
    return bool(w) and len(w.split(" ")) <= 3 and all(c.isalpha() or c in "-' " for c in w)


def action(word, v, known, guard=False):
    """word_judge.rs `action` (FIX_ONLY_TO_KNOWN off): ("fix", target) | ("add", word) | ("nothing", None)."""
    verdict, correct = v.get("verdict"), (v.get("correct") or "").strip() or word
    if verdict in FIX:
        if correct == word or not plain(correct):
            return ("nothing", None)
        return ("fix", correct) if not guard or all(known(p) for p in correct.split(" ")) else ("nothing", None)
    if verdict == "new_word":
        return ("add", correct) if correct.lower() == word.lower() and plain(correct) else ("nothing", None)
    return ("nothing", None)


def outcome(truth, fix, act, word=""):
    kind, target = act
    if truth == "word":
        if kind == "fix" and target.lower() == word.lower():
            return "word: capital fixed"  # "originalfarben" -> "Originalfarben": harmless
        return {"fix": "word: WRONG FIX", "add": "word: added", "nothing": "word: left"}[kind]
    if truth == "typo":
        if kind == "fix":
            if not fix:
                return "typo: fixed (target unknown)"
            return "typo: fixed right" if target.lower() == fix.lower() else "typo: fixed to a wrong word"
        return {"add": "typo: WRONG ADD", "nothing": "typo: left"}[kind]
    return None


def pct(a, b):
    return f"{100 * a / b:.1f} %" if b else "–"


def summary(oc):
    words = sum(v for k, v in oc.items() if k.startswith("word:"))
    typos = sum(v for k, v in oc.items() if k.startswith("typo:"))
    fixed = oc["typo: fixed right"] + oc["typo: fixed (target unknown)"]
    return {
        "real words": words,
        "real words wrongly fixed (dangerous)": f'{oc["word: WRONG FIX"]} ({pct(oc["word: WRONG FIX"], words)})',
        "real words added to Vocabulary": f'{oc["word: added"]} ({pct(oc["word: added"], words)})',
        "real words only capitalized": oc["word: capital fixed"],
        "typos": typos,
        "typos fixed right": f"{fixed} ({pct(fixed, typos)})",
        "typos fixed to a wrong word": f'{oc["typo: fixed to a wrong word"]} ({pct(oc["typo: fixed to a wrong word"], typos)})',
        "typos added as words": f'{oc["typo: WRONG ADD"]} ({pct(oc["typo: WRONG ADD"], typos)})',
        "typos left": f'{oc["typo: left"]} ({pct(oc["typo: left"], typos)})',
    }


def main():
    items = load_items()
    names = sys.argv[1:] or sorted(f[:-6] for f in os.listdir(RUNS) if f.endswith(".jsonl"))
    manual = {}
    mp = os.path.join(DATA, "manual.json")
    if os.path.exists(mp):
        manual = json.load(open(mp, encoding="utf-8"))
    runs = {n: load_run(n) for n in names}
    runs = {n: r for n, r in runs.items() if r[1]}

    # what the spell checker and the Wörterbuch know, for the fix targets
    settings = json.load(open(os.path.join(APP, "settings_store.json")))["settings"]
    vocab = {w.lower() for e in settings["meetings"].get("glossary", []) + settings.get("vocabulary_learned", [])
             for w in str(e).split()}
    targets = {p for verdicts, _ in runs.values() for v in verdicts.values()
               for p in (v.get("correct") or "").split(" ") if p}
    sp = spell(sorted(targets))

    def known(w):
        return w.lower() in vocab or sp.get(w, {}).get("known", False)

    report = {}
    for name, (verdicts, calls) in runs.items():
        r = {"sections judged": len(calls), "words judged": len(verdicts)}
        oc, oc_all, oc_raw, oc_man = collections.Counter(), collections.Counter(), collections.Counter(), collections.Counter()
        for w, it in items.items():
            if w not in verdicts:
                continue
            act = action(w, verdicts[w], known)
            o = outcome(it["truth"], it.get("fix"), act, w)
            if o:
                oc_all[o] += 1
                if not it.get("case_only"):
                    oc[o] += 1
                    # with the guard (a fix only to a word the spell checker or Wörterbuch knows)
                    raw = action(w, verdicts[w], known, guard=True)
                    oc_raw[outcome(it["truth"], it.get("fix"), raw, w)] += 1
            m = manual.get(w)
            if m and m["truth"] in ("typo", "word"):
                oc_man[outcome(m["truth"], m.get("fix"), act, w)] += 1
        r["vs Robin's past decisions (case-only left out)"] = summary(oc)
        r["same, with the fix-target guard (off in the app)"] = summary(oc_raw)
        r["vs Robin's past decisions, all words"] = summary(oc_all)
        if oc_man:
            r["vs hand check (80 unlabelled words, case-only left out)"] = summary(oc_man)
        sent = [w for w in verdicts if not items.get(w, {}).get("case_only")]
        r["verdicts (words sent, all)"] = dict(collections.Counter(verdicts[w]["verdict"] for w in sent))
        r["actions (words sent, all)"] = dict(collections.Counter(action(w, verdicts[w], known)[0] for w in sent))
        ms = sorted(c["ms"] for c in calls)
        r["latency per call, ms (median / p90 / max)"] = [ms[len(ms) // 2], ms[int(0.9 * len(ms))], ms[-1]]
        costs = [c.get("cost_usd") or 0 for c in calls]
        r["cost per call, USD (mean)"] = round(sum(costs) / len(costs), 5)
        r["cost per 100 words, USD"] = round(100 * sum(costs) / max(1, sum(len(c["words"]) for c in calls)), 4)
        r["tokens per call (in / out, mean)"] = [int(statistics.mean([c.get("in_tokens") or 0 for c in calls])),
                                                 int(statistics.mean([c.get("out_tokens") or 0 for c in calls]))]
        r["words per call (mean)"] = round(statistics.mean(len(c["words"]) for c in calls), 2)
        report[name] = r

    agree = {}
    ns = list(runs)
    unl = [w for w, it in items.items() if it["truth"] not in ("typo", "word") and not it.get("case_only")]
    for i, a in enumerate(ns):
        for b in ns[i + 1:]:
            both = [w for w in unl if w in runs[a][0] and w in runs[b][0]]
            same_v = sum(1 for w in both if action(w, runs[a][0][w], known)[0] == action(w, runs[b][0][w], known)[0])
            agree[f"{a} ~ {b}"] = f"{same_v} of {len(both)} unlabelled words: same action"
    out = {
        "models": report, "agreement": agree,
        "words": {"flagged": len(items), "case only (left to autocorrect)": sum(1 for i in items.values() if i.get("case_only")),
                  "labelled, sent": sum(1 for i in items.values() if i["truth"] in ("typo", "word") and not i.get("case_only")),
                  "unlabelled, sent": len(unl)},
    }
    print(json.dumps(out, indent=1, ensure_ascii=False))
    with open(os.path.join(RUNS, "scores.json"), "w") as f:
        json.dump(out, f, indent=1, ensure_ascii=False)


if __name__ == "__main__":
    main()
