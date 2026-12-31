"""Sokki: the yardstick for llm_pass.py. Which changes are right, which do harm?

    python3 scripts/typing-truth/llm_judge.py judge <label> [...]   # has every new change judged once
    python3 scripts/typing-truth/llm_judge.py score <label> [...]
    python3 scripts/typing-truth/llm_judge.py words <label>         # the harmful changes (private)

The truth (truth.py) knows one spelling per word, so a change to another good one ("ahja" to "ah ja")
counted as damage. Here every change that the truth, autocorrect or a run makes goes into one pool;
a strong model judges each once, without knowing who made it (llm_judge_prompt.md, the maintainer's
rules of 30 Dec 2026):
    slip, right    a slip put right          -> TP
    slip, wrong    still not what was meant  -> FN, like a slip left alone
    no slip, right a good spelling as well   -> no error, counted apart ("other spelling")
    no slip, wrong a right word spoiled      -> FP, in letters or only in case
An English word that only got a capital is counted apart (`settled`).
Verdicts are kept (verdicts.jsonl), so every run is measured against the same ones. A slip nobody in
the pool saw is not counted for anyone.
Data and outputs are private ($SOKKI_EVALS/runs/llm-pass/); `judge` and `score` print counts only.
SPDX-License-Identifier: GPL-3.0-only
"""
import collections
import json
import os
import statistics
import sys
import threading
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(__file__))
import analyse as A  # noqa: E402
import llm_pass as L  # noqa: E402

PROMPT = open(os.path.join(os.path.dirname(__file__), "llm_judge_prompt.md")).read()
SCHEMA = {"type": "object", "required": ["places"], "properties": {"places": {"type": "array", "items": {
    "type": "object", "required": ["place", "slip", "right"], "properties": {
        "place": {"type": "string"}, "slip": {"type": "boolean"},
        "right": {"type": "array", "items": {"type": "integer"}}}}}}}


def distance(a, b):
    a, b = a.lower(), b.lower()
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        old, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            old, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, old + (x != y))
    return row[-1]


def changes(a, b):
    """[(i1, i2, new)]: the words i1:i2 of `a` that became `new` in `b`, as small as they go: one word
    for one, two for one, one for two, or a word dropped or added (added: held against the word
    before it)."""
    a, b = [w[0] for w in a], [w[0] for w in b]
    if a == b:
        return []
    top, tail = 0, 0
    while top < min(len(a), len(b)) and a[top] == b[top]:
        top += 1
    while tail < min(len(a), len(b)) - top and a[-1 - tail] == b[-1 - tail]:
        tail += 1
    x, y = a[top:len(a) - tail], b[top:len(b) - tail]
    best = {(0, 0): (0, None)}

    def offer(at, cost, frm):
        if at not in best or cost < best[at][0]:
            best[at] = (cost, frm)

    for i in range(len(x) + 1):
        for j in range(len(y) + 1):
            c = best[i, j][0]
            for n, m in ((1, 1), (2, 1), (1, 2), (1, 0), (0, 1)):
                if i + n > len(x) or j + m > len(y):
                    continue
                p, q = x[i:i + n], y[j:j + m]
                if p == q:
                    step = 0
                elif not p or not q:
                    step = 1
                else:
                    step = (n + m - 2) * .15 + .01 + distance("".join(p), "".join(q)) / max(map(len, ("".join(p), "".join(q))))
                offer((i + n, j + m), c + step, (i, j))
    out, at = [], (len(x), len(y))
    while best[at][1]:
        (i, j), (k, m) = best[at][1], at
        if x[i:k] != y[j:m]:
            out.append([i, k, " ".join(y[j:m])])
        at = (i, j)
    done = []
    for i, k, new in reversed(out):
        if i == k:  # a word added
            if done and done[-1][1] == i:
                done[-1][2] = (done[-1][2] + " " + new).strip()
                continue
            at = i + top
            if not a:
                continue
            i, k, new = (i - 1, i, a[at - 1] + " " + new) if at else (0, 1, new + " " + a[0])
        done.append([i, k, new])
    return [(i + top, k + top, new) for i, k, new in done]


def load(labels):
    """The paragraphs, and per run (and the truth) its changes against the typed text. Only words
    typed key by key count."""
    items = [json.loads(line) for line in open(L.path("sample.jsonl"))]
    texts = {"truth": {s["id"]: s["truth"] for s in items}, "autocorrect": {s["id"]: s["input"] for s in items}}
    rows = {}
    for lb in labels:
        name, guard = lb.removesuffix("+guard"), lb.endswith("+guard")
        rows[lb] = {r["id"]: r for r in map(json.loads, open(L.path(name + ".jsonl")))}
        texts[lb] = {i: L.guarded(texts["autocorrect"][i], r["output"]) if guard else r["output"]
                     for i, r in rows[lb].items()}
    out = {}
    for lb, t in texts.items():
        out[lb] = {}
        for s in items:
            if s["id"] not in t:
                continue
            words = A.tokens(s["raw"], s["typed"])
            out[lb][s["id"]] = [c for c in changes(words, A.tokens(t[s["id"]]))
                                if all(w[2] for w in words[c[0]:c[1]]) and c[1] > c[0]]
    return items, out, rows


def verdicts():
    """{(paragraph, i1, i2, new): (slip, right)}; the last verdict on a change counts."""
    p = L.path("verdicts.jsonl")
    if not os.path.exists(p):
        return {}
    return {(d["id"], d["i"], d["k"], d["new"]): (d["slip"], d["right"]) for d in map(json.loads, open(p))}


def settled(items, have):
    """The verdicts, but an English word that only got a capital (user to User) is ENGLISH: German writes
    many of them either way, and no judge is steady there. It is neither slip nor error, but counted
    apart, because the maintainer wants them lower case. A noun the German word list has (Version)
    stays what the judge said. The Wörterbuch's own capitals (sokki to Sokki) are never an error."""
    de, en, own = L.lexicon("de"), L.lexicon("en"), set(L.dictionary())
    raw = {s["id"]: A.tokens(s["raw"]) for s in items}
    out = {}
    for (pid, i, k, new), v in have.items():
        if pid in raw and k == i + 1:
            old = raw[pid][i][0]
            if new == old[:1].upper() + old[1:] != old and old in en and not (new in de and v[0]):
                v = ENGLISH if not v[0] or v[1] else v
            if new in own and new.lower() == old.lower() and v == (False, False):
                v = (False, True)
        out[pid, i, k, new] = v
    return out


ENGLISH = "english"


def judge(labels):
    items, runs, _ = load(labels)
    have = verdicts()
    slips = collections.defaultdict(dict)  # paragraph -> word -> was it a slip, once judged
    for (pid, i, k, _), (slip, _) in have.items():
        for w in range(i, k):
            slips[pid][w] = slips[pid].get(w, False) or slip
    todo = []
    for s in items:
        new = sorted({c for r in runs.values() for c in r.get(s["id"], [])
                      if (s["id"], *c) not in have})
        places = []
        for c in new:
            if places and c[0] < max(x[1] for x in places[-1]):
                places[-1].append(c)
            else:
                places.append([c])
        if places:
            todo.append((s, places))
    batches, cur, size = [], [], 0
    for t in todo:
        n = len(t[0]["raw"]) + 60 * sum(map(len, t[1]))
        if cur and size + n > 5000:
            batches.append(cur)
            cur, size = [], 0
        cur.append(t)
        size += n
    if cur:
        batches.append(cur)
    print(f"{sum(len(p) for _, ps in todo for p in ps)} new changes in {len(todo)} paragraphs, {len(batches)} calls", flush=True)
    system = PROMPT.replace("{words}", ", ".join(L.dictionary()))
    lock, failed = threading.Lock(), [0]

    def one(batch):
        msg, keys = [], {}
        for s, places in batch:
            words = A.tokens(s["raw"])
            msg.append(f"<message>\n{s['raw']}\n</message>")
            for p in places:
                i, k = min(c[0] for c in p), max(c[1] for c in p)
                name = f"p{len(keys) + 1}"
                keys[name] = (s["id"], p)
                end = words[k - 1][1] + len(words[k - 1][0])
                around = s["raw"][max(0, words[i][1] - 30):words[i][1]] + "[[" + s["raw"][words[i][1]:end] + "]]" + s["raw"][end:end + 30]
                known = [slips[s["id"]][w] for w in range(i, k) if w in slips[s["id"]]]
                msg.append(f"{name}: {json.dumps(around, ensure_ascii=False)}"
                           + (f" (already decided: slip is {str(any(known)).lower()})" if known else ""))
                for n, c in enumerate(p, 1):
                    old = " ".join(w[0] for w in words[c[0]:c[1]])
                    msg.append(f"  {n}. {json.dumps(old, ensure_ascii=False)} -> {json.dumps(c[2], ensure_ascii=False)}")
        got = L.structured(system, "\n".join(msg), SCHEMA, os.environ.get("JUDGE", "opus"))
        with lock:
            if got is None:
                failed[0] += 1
                return
            with open(L.path("verdicts.jsonl"), "a") as f:
                for d in got["places"]:
                    if d["place"] not in keys:
                        continue
                    pid, p = keys[d["place"]]
                    for n, c in enumerate(p, 1):
                        f.write(json.dumps({"id": pid, "i": c[0], "k": c[1], "new": c[2], "slip": d["slip"],
                                            "right": n in d["right"]}, ensure_ascii=False) + "\n")

    with ThreadPoolExecutor(int(os.environ.get("WORKERS", "4"))) as ex:
        list(ex.map(one, batches))
    print(f"judged, {failed[0]} calls failed")


def units(have):
    """{paragraph: [(i1, i2)]}: the slips, from every change that puts one right."""
    spans = collections.defaultdict(list)
    for (pid, i, k, _), v in have.items():
        if v == (True, True):
            spans[pid].append((i, k))
    out = {}
    for pid, s in spans.items():
        merged = []
        for i, k in sorted(s):
            if merged and i < merged[-1][1]:
                merged[-1][1] = max(k, merged[-1][1])
            else:
                merged.append([i, k])
        out[pid] = merged
    return out


def tally(items, run, have, slips):
    """Counts of one run, and its harmful changes."""
    c, harm = collections.Counter(), []
    for s in items:
        pid, words, mine = s["id"], A.tokens(s["raw"], s["typed"]), run[s["id"]]
        got = {x: have.get((pid, *x)) for x in mine}
        c["unjudged"] += sum(v is None for v in got.values())
        in_slip = set()
        for i, k in slips.get(pid, []):
            if not all(w[2] for w in words[i:k]):
                continue
            in_slip.update(range(i, k))
            over = [x for x in mine if x[0] < k and x[1] > i]
            covered = {w for x in over for w in range(x[0], x[1])}
            hit = over and all(got[x] == (True, True) for x in over) and covered >= set(range(i, k))
            c["TP" if hit else "FN"] += 1
        spoiled = set()
        for x, v in got.items():
            if v == ENGLISH:
                c["english"] += 1
                continue
            if not v or v[0]:
                continue
            old = " ".join(w[0] for w in words[x[0]:x[1]])
            if v[1]:
                c["other"] += 1
                continue
            c["FP case" if old.lower() == x[2].lower() else "FP letters"] += 1
            spoiled.update(range(x[0], x[1]))
            harm.append((old, x[2]))
        c["TN"] += sum(w[2] and n not in in_slip and n not in spoiled for n, w in enumerate(words))
    return c, harm


def score(labels, show=False):
    items, runs, rows = load(labels)
    have = settled(items, verdicts())
    slips = units(have)
    shared = set.intersection(*(set(r) for r in runs.values()))
    if len(shared) < len(items):
        print(f"{len(items) - len(shared)} paragraphs left out: a run has no answer for them")
    items = [s for s in items if s["id"] in shared]
    print("run\tTP\tFN\tFP letters\tFP case\tTN\tother spelling\tEnglish capital\tTP rate\tFP rate\tprecision\tsecs median\tp90\ttokens\tcost\tunjudged")
    for lb in ["truth", "autocorrect", *labels]:
        c, harm = tally(items, runs[lb], have, slips)
        fp = c["FP letters"] + c["FP case"]
        r = [rows[lb][s["id"]] for s in items] if lb in rows else []
        secs = sorted(x["secs"] for x in r) or [0]
        print(f"{lb}\t{c['TP']}\t{c['FN']}\t{c['FP letters']}\t{c['FP case']}\t{c['TN']}\t{c['other']}\t{c['english']}"
              f"\t{c['TP'] / max(1, c['TP'] + c['FN']):.1%}\t{fp / max(1, fp + c['TN']):.2%}\t{c['TP'] / max(1, c['TP'] + fp):.1%}"
              f"\t{statistics.median(secs):.2f}\t{secs[int(.9 * len(secs))]:.2f}"
              f"\t{statistics.mean([x['tokens'] or 0 for x in r] or [0]):.0f}\t{statistics.mean([x['cost'] or 0 for x in r] or [0]):.5f}"
              f"\t{c['unjudged']}")
        if show and lb in labels:
            for old, new in sorted(harm):
                print(f"   {old} -> {new}")


if __name__ == "__main__":
    {"judge": judge, "score": score, "words": lambda x: score(x, True)}[sys.argv[1]](sys.argv[2:])
