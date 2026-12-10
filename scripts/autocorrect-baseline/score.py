"""Sokki: how many real typos the Mac typo model fixes out of the box, and how many right words
it changes. Counts only; examples (private sets) go to $SOKKI_EVALS/runs/autocorrect-baseline/.

    python3 scripts/autocorrect-baseline/score.py <sokki-typos binary> [label]

Sets (docs/evals.md):
- typing37k, 136m (public, English): typed/meant pairs with the words before them. A fixed
  sample per set: CAP typos and CAP right words, seed 1210. Keyboard QWERTY, as typed there.
- typing-truth (private, mostly German): the maintainer's raw paragraphs against the truth; the
  model runs over each raw paragraph ("fixes"), as the app sees words in their sentence. Only
  words typed key by key; one word for one word.
Env: SOKKI_TYPOS_RULES as for the binary (variants). CAP (default 5000).
Counts: typos caught (changed at all), fixed right (letters right; "exact" also the case),
fixed wrong; right words changed in letters (false corrections, the costly ones) or only in case.
SPDX-License-Identifier: GPL-3.0-only
"""
import bisect
import collections
import difflib
import json
import os
import random
import subprocess
import sys

HERE = os.path.dirname(__file__)
sys.path.insert(0, os.path.join(HERE, "..", "..", "mobile", "keyboard", "tools"))
sys.path.insert(0, os.path.join(HERE, "..", "typing-truth"))
import evals  # noqa: E402
import analyse as A  # noqa: E402

REPO = os.path.join(HERE, "..", "..")
TABLES = os.path.join(REPO, "mobile/keyboard/src/main/assets/sokki")
LEX = os.path.join(REPO, "crates/sokki-typos/data")
CAP = int(os.environ.get("CAP", 5000))


def run(binary, mode, text, keyboard=None):
    env = dict(os.environ)
    if keyboard:
        env["SOKKI_TYPOS_KEYBOARD"] = keyboard
    r = subprocess.run([binary, TABLES, LEX, mode], input=text, capture_output=True,
                       text=True, check=True, env=env)
    return r.stdout


def tally(c, typed, meant, got):
    """got: the model's word ('' = left as typed)."""
    got = got or typed
    if typed == meant:
        c["right words"] += 1
        if got != typed:
            c["right words changed: letters" if got.lower() != typed.lower() else "right words changed: case only"] += 1
        return None
    c["typos"] += 1
    if got == typed:
        return None
    c["caught"] += 1
    if got.lower() == meant.lower():
        c["fixed right"] += 1
        c["fixed right, exact case"] += got == meant
        return "right"
    c["fixed wrong"] += 1
    return "wrong"


def pairs_set(binary, name, file):
    rows = [json.loads(line) for line in open(evals.path(name, file))]
    rnd = random.Random(1210)
    typos = [r for r in rows if r["typed"] != r["meant"] and r["typed"].isalpha() and r["meant"].isalpha()]
    right = [r for r in rows if r["typed"] == r["meant"] and r["typed"].isalpha()]
    sample = rnd.sample(typos, min(CAP, len(typos))) + rnd.sample(right, min(CAP, len(right)))
    text = "".join(" ".join(r["prev"][-8:]) + "\t" + r["typed"] + "\n" for r in sample)
    out = run(binary, "words", text, keyboard="qwerty").split("\n")
    c = collections.Counter()
    ex = []
    for r, got in zip(sample, out):
        k = tally(c, r["typed"], r["meant"], got)
        if k:
            ex.append((k, r["typed"], r["meant"], got))
        elif r["typed"] != r["meant"]:
            ex.append(("left", r["typed"], r["meant"], ""))
    return c, ex


def truth_set(binary):
    segs = [json.loads(line) for line in open(evals.path("typing-truth", "segments.jsonl"))]
    segs = [s for s in segs if "truth" in s]
    text, offs = "", []
    for s in segs:
        offs.append(len(text))
        text += s["raw"] + "\n\n"
    fixes = {}
    for line in run(binary, "fixes", text).splitlines():
        at, _, fix = line.split("\t")
        i = bisect.bisect_right(offs, int(at)) - 1
        fixes[i, int(at) - offs[i]] = fix
    c = collections.Counter()
    ex = []
    for si, s in enumerate(segs):
        rt = A.tokens(s["raw"], s.get("typed"))
        tt = A.tokens(s["truth"])
        sm = difflib.SequenceMatcher(None, [w[0] for w in rt], [w[0] for w in tt], autojunk=False)
        for op, i1, i2, j1, j2 in sm.get_opcodes():
            if op == "equal":
                for k in range(i1, i2):
                    if rt[k][2]:
                        w = rt[k][0]
                        tally(c, w, w, fixes.get((si, rt[k][1]), ""))
                        got = fixes.get((si, rt[k][1]))
                        if got and got.lower() != w.lower():
                            ex.append(("broke", w, w, got))
            elif op == "replace" and i2 - i1 == 1 and j2 - j1 == 1 and rt[i1][2]:
                typed, meant = rt[i1][0], tt[j1][0]
                k = tally(c, typed, meant, fixes.get((si, rt[i1][1]), ""))
                if k:
                    ex.append((k, typed, meant, fixes[si, rt[i1][1]]))
                elif typed != meant:
                    ex.append(("left", typed, meant, ""))
    return c, ex


def main():
    binary = sys.argv[1]
    label = sys.argv[2] if len(sys.argv) > 2 else "run"
    results = {}
    for name, fn in [("typing37k", lambda: pairs_set(binary, "typing37k", "typing37k-ctx.jsonl")),
                     ("136m", lambda: pairs_set(binary, "136m", "136m-ctx.jsonl")),
                     ("typing-truth", lambda: truth_set(binary))]:
        c, ex = fn()
        results[name] = dict(c)
        t, r = c["typos"], c["right words"]
        print(f"{name}: typos {t}: caught {c['caught']} ({100 * c['caught'] / max(t, 1):.1f} %), "
              f"fixed right {c['fixed right']} ({100 * c['fixed right'] / max(t, 1):.1f} %, exact case "
              f"{c['fixed right, exact case']}), fixed wrong {c['fixed wrong']}; right words {r}: changed "
              f"letters {c['right words changed: letters']} ({100 * c['right words changed: letters'] / max(r, 1):.2f} %), "
              f"case only {c['right words changed: case only']}")
        with open(evals.runs("autocorrect-baseline", f"{label}-{name}-examples.tsv"), "w") as f:
            for e in ex:
                f.write("\t".join(e) + "\n")
    with open(evals.runs("autocorrect-baseline", f"{label}.json"), "w") as f:
        json.dump(results, f, indent=1)


if __name__ == "__main__":
    main()
