"""Sokki: the typo rules of 3.12.2026 replayed on everything the maintainer typed, against every
label we have (labels.py). Prints counts only; the words themselves go to
$SOKKI_EVALS/runs/typo-rules/<variant>-changes.tsv (private, never into the repo).

    python3 scripts/typo-rules/replay.py <sokki-typos binary> [variant ...]

A variant is the SOKKI_TYPOS_RULES value ("none" = the model before the rules). Each variant runs
the Mac model (crates/sokki-typos, `fixes`) over: the maintainer-typing texts (19 Nov), the Mac
typing journal (typed spans only) and the phone journal. One process at a time, ~100 MB.
SPDX-License-Identifier: GPL-3.0-only
"""
import collections
import glob
import json
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "mobile", "keyboard", "tools"))
import evals  # noqa: E402
import labels as lab  # noqa: E402

REPO = os.path.join(os.path.dirname(__file__), "..", "..")
TABLES = os.path.join(REPO, "mobile/keyboard/src/main/assets/sokki")
LEX = os.path.join(REPO, "crates/sokki-typos/data")
WORD = re.compile(r"[^\W\d_]+(?:'[^\W\d_]+)?")


def corpora():
    """(name, [(text, typed spans or None)])"""
    mt = evals.path("maintainer-typing")
    out = [("texts", [(open(os.path.join(mt, "robin-texts-2026-11-19.txt")).read(), None)])]
    mac = []
    for f in sorted(glob.glob(os.path.join(lab.APP, "typing_log", "journal-*.jsonl"))):
        for line in open(f):
            e = json.loads(line)
            if e.get("t") == "entry" and e.get("text") and e.get("typed"):
                mac.append((e["text"], e["typed"]))
    out.append(("mac-journal", mac))
    ph = []
    for f in sorted(glob.glob(os.path.join(mt, "phone", "journal-*.jsonl"))):
        for line in open(f):
            e = json.loads(line)
            t = e.get("text") or e.get("sent")
            if t:
                ph.append((t, None))
    out.append(("phone-journal", ph))
    return out


def run(binary, variant, text):
    env = dict(os.environ, SOKKI_TYPOS_RULES=variant)
    r = subprocess.run([binary, TABLES, LEX, "fixes"], input=text, capture_output=True, text=True, env=env, check=True)
    fixes = {}
    for line in r.stdout.splitlines():
        start, typed, fix = line.split("\t")
        fixes[int(start)] = (typed, fix)
    return fixes


def fold(w):
    return w.lower().replace("ß", "ss")


def score(binary, variant, labels):
    c = collections.Counter()
    changes = []
    for name, entries in corpora():
        # one text per corpus: entries apart by a blank line (a sentence break for the model)
        text, spans = "", []
        for t, typed in entries:
            off = len(text)
            text += t + "\n\n"
            spans.append((off, len(t), typed))
        fixes = run(binary, variant, text)
        for off, n, typed in spans:
            body = text[off:off + n]
            for m in WORD.finditer(body):
                a, b = m.start(), m.end()
                if typed is not None and not any(s <= a and b <= e for s, e in typed):
                    continue
                w = m.group()
                fx = fixes.get(off + a)
                c[name, "words"] += 1
                lb = labels.get(w)
                if lb and lb[0] == "typo":
                    c["typos"] += 1
                    if fx is None:
                        c["typo left"] += 1
                    elif fold(fx[1]) == fold(lb[1]):
                        c["typo fixed right"] += 1
                    else:
                        c["typo fixed wrong"] += 1
                        changes.append(("typo-wrong", w, fx[1], lb[1]))
                elif lb and lb[0] == "word":
                    c["real words"] += 1
                    if fx and fold(fx[1]) != fold(w):
                        c["real word changed"] += 1
                        changes.append(("word-changed", w, fx[1], ""))
                elif fx:
                    if fold(fx[1]) == fold(w):
                        c["capital only (unlabelled)"] += 1
                        changes.append(("capital", w, fx[1], ""))
                    else:
                        c["changed (unlabelled)"] += 1
                        changes.append(("unlabelled", w, fx[1], ""))
    return c, changes


def main():
    binary = sys.argv[1]
    variants = sys.argv[2:] or ["none", "shift", "denglish", "shift,denglish"]
    labels, _ = lab.labels()
    out = os.path.join(os.environ.get("SOKKI_EVALS", os.path.expanduser("~/sokki-evals")), "runs", "typo-rules")
    os.makedirs(out, exist_ok=True)
    rows = {}
    base = None
    for v in variants:
        c, ch = score(binary, v, labels)
        rows[v] = c
        with open(os.path.join(out, f"{v.replace(',', '+')}-changes.tsv"), "w") as f:
            for r in ch:
                f.write("\t".join(r) + "\n")
        if base is None:
            base = set(ch)
        else:
            with open(os.path.join(out, f"{v.replace(',', '+')}-new-vs-{variants[0]}.tsv"), "w") as f:
                for r in sorted(set(ch) - base):
                    f.write("\t".join(r) + "\n")
    keys = sorted({k for c in rows.values() for k in c}, key=str)
    print("\t".join(["measure"] + variants))
    for k in keys:
        print("\t".join([" ".join(k) if isinstance(k, tuple) else k] + [str(rows[v][k]) for v in variants]))


if __name__ == "__main__":
    main()
