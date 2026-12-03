"""Sokki: tries candidate autocorrect rules on the typing-truth set, before any is built: for each
rule, how many slips it would fix right (against truth), and how many right words it would change.
Word knowledge comes from the Mac model (`sokki-typos known`: dictionaries plus built words).
Prints counts; examples go to $SOKKI_EVALS/runs/typing-truth/<date>-probe.tsv (private).

    python3 scripts/typing-truth/rules_probe.py <sokki-typos binary>
SPDX-License-Identifier: GPL-3.0-only
"""
import collections
import difflib
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(__file__))
import analyse as A  # noqa: E402

REPO = A.REPO


def ask(binary, mode, words):
    words = sorted(set(w for w in words if w))
    r = subprocess.run([binary, os.path.join(REPO, "mobile/keyboard/src/main/assets/sokki"),
                        os.path.join(REPO, "crates/sokki-typos/data"), mode],
                       input="\n".join(words) + "\n", capture_output=True, text=True, check=True)
    vals = r.stdout.split()
    return dict(zip(words, (x == "1" for x in vals) if mode == "known" else (float(x) for x in vals)))


LET = "abcdefghijklmnopqrstuvwxyzäöüß"


def slips(w):
    w = w.lower()
    out = set()
    for i in range(len(w) + 1):
        for c in LET:
            out.add(w[:i] + c + w[i:])
    for i in range(len(w)):
        out.add(w[:i] + w[i + 1:])
        for c in LET:
            out.add(w[:i] + c + w[i + 1:])
        if i + 1 < len(w):
            out.add(w[:i] + w[i + 1] + w[i] + w[i + 2:])
    out.discard(w)
    return out


IRGEND = ("was", "wie", "wo", "wann", "wer", "wen", "wem", "welche", "welcher", "welches", "welchen",
          "welchem", "wohin", "woher", "jemand", "eine", "einen", "einer", "einem", "ein", "wieso")


def main():
    binary = sys.argv[1]
    segs = [json.loads(line) for line in open(A.evals.path("typing-truth", "segments.jsonl"))]
    segs = [s for s in segs if "truth" in s]
    data = []  # per segment: raw tokens (word, start, typed), truth words aligned per raw token
    allw = []
    for s in segs:
        rt = A.tokens(s["raw"], s.get("typed"))
        tt = A.tokens(s["truth"])
        sm = difflib.SequenceMatcher(None, [w[0] for w in rt], [w[0] for w in tt], autojunk=False)
        gold = {}
        for op, i1, i2, j1, j2 in sm.get_opcodes():
            if op == "equal":
                for k in range(i2 - i1):
                    gold[i1 + k] = (i1 + k, i1 + k + 1, [tt[j1 + k][0]])
            elif op == "replace":
                for k in range(i1, i2):
                    gold[k] = (i1, i2, [w[0] for w in tt[j1:j2]])
        data.append((s, rt, gold))
        for w in rt:
            allw.append(w[0])
            for cut in range(1, len(w[0])):
                pass
    # every form a rule may ask about
    asks = set(allw)
    for s, rt, gold in data:
        for i, (w, _, _) in enumerate(rt):
            for c in range(2, len(w) - 1):
                asks.add(w[:c]); asks.add(w[c:])
            if i + 1 < len(rt):
                b = rt[i + 1][0]
                asks.update({w + b, w[:-1], w[-1] + b, w + b[:1], b[1:]})
            if w[:1] == "i":
                asks.add(w[1:])
    known = ask(binary, "known", asks)
    zipf = ask(binary, "zipf", asks)
    typed_count = collections.Counter(w[0] for s, rt, g in data for w in rt if w[2])
    # own words: typed 3+ times, no dictionary has them, and no common word one slip away
    rep = [w for w, n in typed_count.items() if n >= 3 and not known.get(w)]
    near = ask(binary, "zipf", {x for w in rep for x in slips(w)})
    own = {w for w in rep if not any(near.get(x, 0) >= 4.0 for x in slips(w))}
    z = lambda w: zipf.get(w, 0.0)  # noqa: E731
    acr = lambda w: sum(c.isupper() for c in w) >= 2  # noqa: E731
    res = collections.Counter()
    ex = []

    def judge(rule, seg, i1, i2, rt, gold, fix):
        """fix: list of words replacing raw tokens i1..i2"""
        g = gold.get(i1)
        truth_words = g[2] if g and g[0] == i1 and g[1] == i2 else None
        if truth_words is None and all(gold.get(k, (0, 0, None))[2] == [rt[k][0]] for k in range(i1, i2)):
            truth_words = [rt[k][0] for k in range(i1, i2)]
        typed_words = [rt[k][0] for k in range(i1, i2)]
        if truth_words == typed_words:
            res[rule, "changed a right word"] += 1
            ex.append((rule, "broke", " ".join(typed_words), " ".join(fix)))
        elif truth_words == fix:
            res[rule, "fixed right"] += 1
            ex.append((rule, "right", " ".join(typed_words), " ".join(fix)))
        else:
            res[rule, "other"] += 1
            ex.append((rule, "other", " ".join(typed_words), " ".join(fix) + " | " + " ".join(truth_words or [])))

    for s, rt, gold in data:
        for i, (w, _, typed) in enumerate(rt):
            if not typed:
                continue
            k = known.get(w, False)
            nxt = i + 1 < len(rt) and rt[i + 1][2] and s["raw"][rt[i][1] + len(w):rt[i + 1][1]] == " "
            b = rt[i + 1][0] if nxt else ""
            # 1. a letter slipped across a space ("wi rhaben", "th emac"): both new words common,
            # the typed pair not both words, no acronym, no own word
            if nxt and not (k and known.get(b)) and not acr(w) and not acr(b) and w not in own and b not in own:
                for a2, b2 in ((w[:-1], w[-1] + b), (w + b[:1], b[1:])):
                    if len(a2) >= 2 and len(b2) >= 2 and z(a2) >= 4.0 and z(b2) >= 4.0 \
                            and z(a2) + z(b2) > z(w) + z(b) + 2:
                        judge("letter slipped across a space", s, i, i + 2, rt, gold, [a2, b2])
                        break
            # 2. a missing space ("wielange"): an unknown word that is two common ones
            if not k and z(w) == 0 and len(w) >= 6 and not acr(w) and w not in own:
                for c in range(2, len(w) - 1):
                    a2, b2 = w[:c], w[c:]
                    if len(a2) >= 2 and len(b2) >= 3 and z(a2) >= 4.5 and z(b2) >= 4.5:
                        judge("missing space", s, i, i + 1, rt, gold, [a2, b2])
                        break
            # 3. any odd capital: Shift too long (UNterlagen), late (lEute), inside (tAns)
            if any(c.isupper() for c in w[1:]) and not w.isupper() and len(w) >= 4:
                low = w[0] + w[1:].lower()
                if z(low) >= 3.0 and typed_count[w] < 2:
                    judge("odd capitals (all shapes)", s, i, i + 1, rt, gold, [low])
                if w[0].isupper() and w[1].isupper():
                    if z(low) >= 3.0 or known.get(low):
                        judge("odd capitals (Shift held too long only)", s, i, i + 1, rt, gold, [low])
            # 4. Caps Lock left on
            if w.isupper() and len(w) >= 5 and z(w) < 2.0 and z(w.lower()) >= 3.5:
                judge("Caps Lock word", s, i, i + 1, rt, gold, [w.capitalize()])
            # 5. irgend- short forms (iwas, iwie): words, never changed
            if w.lower().startswith("i") and w[1:].lower() in IRGEND:
                g = gold.get(i)
                res["i-form (iwas) is a word", "kept right" if g and g[2] == [w] else "was a typo"] += 1
            # 6. own words (typed 3+ times, no common word one slip away): never changed
            if w in own:
                g = gold.get(i)
                if g and g[2] == [w]:
                    res["own word (3+ times, nothing common near)", "right word kept"] += 1
                elif g:
                    res["own word (3+ times, nothing common near)", "typo kept (wrong)"] += 1
                    ex.append(("own word", "typo kept", w, " ".join(g[2])))
    print("rule\tresult\tcount")
    for (rule, r), n in sorted(res.items()):
        print(f"{rule}\t{r}\t{n}")
    out = A.evals.runs("typing-truth", time.strftime("%Y-%m-%d") + "-probe.tsv")
    with open(out, "w") as f:
        for e in ex:
            f.write("\t".join(e) + "\n")


if __name__ == "__main__":
    main()
