"""Sokki: what the maintainer's typos are, by kind, and what autocorrect did with each.

Reads $SOKKI_EVALS/typing-truth/data/segments.jsonl (build.py + truth.py). Aligns raw -> truth
word by word, keeps only words typed key by key, and sorts every difference into a kind
(classify). For each kind: how many, how many autocorrect fixed right, changed wrong or left.
Prints counts; the pairs (private) go to --pairs, by default
$SOKKI_EVALS/runs/typing-truth/<date>-pairs.tsv; weekly.sh puts them in its weekly-<date>/ folder.

    python3 scripts/typing-truth/analyse.py [--since YYYY-MM-DD] [--model <sokki-typos binary>] [--pairs FILE]

With --model, the Mac model also runs over every raw paragraph (as if each word were typed with
its sentence before it): what the model would do, apart from what reached the app (KNOWN_ISSUES
M10). SOKKI_TYPOS_RULES picks its rules as in scripts/typo-rules/replay.py.
SPDX-License-Identifier: GPL-3.0-only
"""
import collections
import difflib
import json
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "mobile", "keyboard", "tools"))
import evals  # noqa: E402

TOK = re.compile(r"[^\W\d_]+(?:['’][^\W\d_]+)*")
ROWS = ["qwertzuiopü", "asdfghjklöä", "yxcvbnm"]
POS = {c: (r, i) for r, row in enumerate(ROWS) for i, c in enumerate(row)}
UML = str.maketrans({"ä": "a", "ö": "o", "ü": "u", "Ä": "A", "Ö": "O", "Ü": "U", "ß": "s"})


def near(a, b):
    a, b = a.lower(), b.lower()
    if a not in POS or b not in POS:
        return False
    (r1, i1), (r2, i2) = POS[a], POS[b]
    return abs(r1 - r2) <= 1 and abs(i1 - i2) <= 1 and (a != b)


def case_kind(t, m):
    """Both the same letters: what the Shift key did."""
    if t.lower() == m.lower() and t.islower() and m[:1].isupper() and m[1:].islower():
        return "case: noun or name typed lower case"
    if t.isupper() and len(t) > 2:
        return "case: Caps Lock"
    if len(t) > 2 and t[0].isupper() and t[1].isupper() and not t.isupper():
        return "case: Shift held too long (UNterlagen)"
    if len(t) > 1 and t[0].islower() and t[1].isupper():
        return "case: Shift one letter late (lEute)"
    if t[:1].isupper() and not m[:1].isupper() and t[1:] == m[1:]:
        return "case: capital where none belongs"
    if any(c.isupper() for c in t[1:]):
        return "case: capital inside the word"
    return "case: other"


def edit_kind(t, m):
    """One typed word against the meant word (same case), by the slip that turns one into the other."""
    tl, ml = t.lower(), m.lower()
    if tl.translate(UML) == ml.translate(UML) and tl != ml:
        return "umlaut or ß left out" if len(tl) <= len(ml) else "umlaut typed as ae/oe/ue"
    if tl.replace("ae", "a").replace("oe", "o").replace("ue", "u") == ml.translate(UML):
        return "umlaut typed as ae/oe/ue"
    n, k = len(tl), len(ml)
    if n == k:
        d = [i for i in range(n) if tl[i] != ml[i]]
        if len(d) == 2 and d[1] == d[0] + 1 and tl[d[0]] == ml[d[1]] and tl[d[1]] == ml[d[0]]:
            return "two letters swapped" + (" (at the end)" if d[1] == n - 1 else "")
        if len(d) == 1:
            i = d[0]
            return "wrong letter: " + ("neighbour key" if near(tl[i], ml[i]) else "far key")
    if n == k - 1:
        for i in range(k):
            if ml[:i] + ml[i + 1:] == tl:
                if i == k - 1:
                    return "letter missing: last"
                if i > 0 and ml[i] == ml[i - 1] or (i + 1 < k and ml[i] == ml[i + 1]):
                    return "letter missing: one of a double"
                return "letter missing: inside" if i > 0 else "letter missing: first"
    if n == k + 1:
        for i in range(n):
            if tl[:i] + tl[i + 1:] == ml:
                if (i > 0 and tl[i] == tl[i - 1]) or (i + 1 < n and tl[i] == tl[i + 1]):
                    return "letter extra: doubled"
                if (i > 0 and near(tl[i], tl[i - 1])) or (i + 1 < n and near(tl[i], tl[i + 1])):
                    return "letter extra: neighbour key"
                return "letter extra: last" if i == n - 1 else "letter extra: other"
    # several slips
    sm = difflib.SequenceMatcher(None, tl, ml)
    ops = [o for o in sm.get_opcodes() if o[0] != "equal"]
    return "several slips" if len(ops) <= 2 else "misspelt (sound or form)"


def classify(typed, meant):
    """typed and meant: lists of words (a slip may join or split words)."""
    t, m = " ".join(typed), " ".join(meant)
    if len(typed) == 1 and len(meant) > 1 and t.lower() == "".join(meant).lower():
        return "space: missing between words"
    if len(typed) > 1 and len(meant) == 1 and "".join(typed).lower() == m.lower():
        return "space: inside a word"
    if len(typed) == len(meant) > 1 and "".join(typed).lower() == "".join(meant).lower():
        return "space: letter slipped across (wi rhaben)"
    if len(typed) == len(meant) > 1:
        return "several words"
    if len(typed) != len(meant):
        if "".join(typed).lower().replace(" ", "") != "".join(meant).lower():
            return "space + letters"
        return "space: other"
    a, b = typed[0], meant[0]
    if a.lower() == b.lower():
        return case_kind(a, b)
    k = edit_kind(a, b)
    if a[:1].isupper() != b[:1].isupper() or (any(c.isupper() for c in a[1:]) and not any(c.isupper() for c in b[1:])):
        k += " + case"
    return k


def tokens(text, spans=None):
    out = []
    for mt in TOK.finditer(text):
        a, b = mt.start(), mt.end()
        typed = spans is None or any(s <= a and b <= e for s, e in spans)
        out.append((mt.group(), a, typed))
    return out


REPO = os.path.join(os.path.dirname(__file__), "..", "..")


def model_fixes(binary, segs):
    """{(segment index, char offset): fix} from the Mac model over every raw paragraph."""
    text, offs = "", []
    for s in segs:
        offs.append(len(text))
        text += s["raw"] + "\n\n"
    r = subprocess.run([binary, os.path.join(REPO, "mobile/keyboard/src/main/assets/sokki"),
                        os.path.join(REPO, "crates/sokki-typos/data"), "fixes"],
                       input=text, capture_output=True, text=True, check=True)
    import bisect
    out = {}
    for line in r.stdout.splitlines():
        at, _, fix = line.split("\t")
        at = int(at)
        i = bisect.bisect_right(offs, at) - 1
        out[i, at - offs[i]] = fix
    return out


def main():
    since = sys.argv[sys.argv.index("--since") + 1] if "--since" in sys.argv else ""
    out = (sys.argv[sys.argv.index("--pairs") + 1] if "--pairs" in sys.argv
           else evals.runs("typing-truth", time.strftime("%Y-%m-%d") + "-pairs.tsv"))
    segs = [json.loads(line) for line in open(evals.path("typing-truth", "segments.jsonl"))]
    segs = [s for s in segs if "truth" in s and s["date"] >= since]
    model = model_fixes(sys.argv[sys.argv.index("--model") + 1], segs) if "--model" in sys.argv else None
    mfate = collections.Counter()
    kinds = collections.Counter()
    fate = collections.Counter()
    words = collections.Counter()
    pairs = []
    for si, s in enumerate(segs):
        rt = tokens(s["raw"], s.get("typed"))
        tt = tokens(s["truth"])
        ct = tokens(s["corrected"])
        words[s["source"]] += sum(1 for w in rt if w[2])
        sm = difflib.SequenceMatcher(None, [w[0] for w in rt], [w[0] for w in tt], autojunk=False)
        # what autocorrect left: raw -> corrected, by raw word index
        sc = difflib.SequenceMatcher(None, [w[0] for w in rt], [w[0] for w in ct], autojunk=False)
        cmap = {}
        for op, i1, i2, j1, j2 in sc.get_opcodes():
            if op == "equal":
                for k in range(i2 - i1):
                    cmap[i1 + k] = ct[j1 + k][0]
            else:
                for k in range(i1, i2):
                    cmap[k] = " ".join(w[0] for w in ct[j1:j2]) if i2 - i1 == 1 else None
        for op, i1, i2, j1, j2 in sm.get_opcodes():
            if op == "equal":
                for k in range(i1, i2):
                    if model is not None and rt[k][2] and (si, rt[k][1]) in model:
                        mfate["model changed a right word"] += 1
                        pairs.append(("model-broke", rt[k][0], model[si, rt[k][1]], rt[k][0], s["source"], s["app"]))
                    if rt[k][2] and cmap.get(k) is not None and cmap[k] != rt[k][0]:
                        fate["autocorrect changed a right word"] += 1
                        pairs.append(("broke", rt[k][0], cmap[k], rt[k][0], s["source"], s["app"]))
                continue
            if op == "insert" or op == "delete":
                continue  # a word added or dropped: not a typing slip
            if not all(w[2] for w in rt[i1:i2]):
                continue
            typed = [w[0] for w in rt[i1:i2]]
            meant = [w[0] for w in tt[j1:j2]]
            if len(typed) > 3 or len(meant) > 3:
                continue
            kind = classify(typed, meant)
            kinds[kind] += 1
            got = " ".join(cmap.get(k) or "" for k in range(i1, i2)).strip()
            if s["source"] != "mac-journal":
                res = "n/a (no autocorrect then)"
            elif got == " ".join(meant):
                res = "fixed"
            elif got == " ".join(typed):
                res = "left"
            else:
                res = "changed to something else"
            fate[kind, res] += 1
            if model is not None:
                mg = " ".join(model.get((si, rt[k][1]), rt[k][0]) for k in range(i1, i2))
                mfate[kind, "fixed" if mg == " ".join(meant) else "left" if mg == " ".join(typed) else "other"] += 1
            pairs.append((kind, " ".join(typed), " ".join(meant), got, s["source"], s["app"]))
    total = sum(kinds.values())
    print(f"paragraphs with truth: {len(segs)}; typed words: {dict(words)}; slips: {total}")
    print("kind\tall\tmac: fixed\tmac: left\tmac: other\tmodel: fixed\tmodel: left\tmodel: other")
    for k, n in kinds.most_common():
        print(f"{k}\t{n}\t{fate[k, 'fixed']}\t{fate[k, 'left']}\t{fate[k, 'changed to something else']}"
              f"\t{mfate[k, 'fixed']}\t{mfate[k, 'left']}\t{mfate[k, 'other']}")
    print(f"autocorrect changed a right word\t{fate['autocorrect changed a right word']}")
    if model is not None:
        print(f"model changed a right word\t{mfate['model changed a right word']}")
    with open(out, "w") as f:
        for p in pairs:
            f.write("\t".join(p) + "\n")


if __name__ == "__main__":
    main()
