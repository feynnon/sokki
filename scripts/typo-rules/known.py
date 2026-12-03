"""Sokki: which labelled words the Mac model takes as words (`sokki-typos known`): a real word it
knows needs no judge and no learning; a typo it "knows" is never fixed or judged. Counts only;
the words go to $SOKKI_EVALS/runs/typo-rules/known-<variant>.tsv (private).

    python3 scripts/typo-rules/known.py <sokki-typos binary> [variant ...]
SPDX-License-Identifier: GPL-3.0-only
"""
import collections
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
import labels as lab  # noqa: E402
from replay import LEX, TABLES  # noqa: E402


def known(binary, variant, words):
    env = dict(os.environ, SOKKI_TYPOS_RULES=variant)
    r = subprocess.run([binary, TABLES, LEX, "known"], input="\n".join(words) + "\n", capture_output=True,
                       text=True, env=env, check=True)
    return [x == "1" for x in r.stdout.split()]


def main():
    binary = sys.argv[1]
    variants = sys.argv[2:] or ["none", "shift,denglish"]
    labels, src = lab.labels()
    words = sorted(labels)
    out = os.path.join(os.environ.get("SOKKI_EVALS", os.path.expanduser("~/sokki-evals")), "runs", "typo-rules")
    os.makedirs(out, exist_ok=True)
    res = {v: dict(zip(words, known(binary, v, words))) for v in variants}
    print("variant\treal words known\treal words\ttypos taken as words\ttypos")
    for v in variants:
        k = res[v]
        rw = [w for w in words if labels[w][0] == "word"]
        ty = [w for w in words if labels[w][0] == "typo"]
        print(f"{v}\t{sum(k[w] for w in rw)}\t{len(rw)}\t{sum(k[w] for w in ty)}\t{len(ty)}")
        with open(os.path.join(out, f"known-{v.replace(',', '+')}.tsv"), "w") as f:
            for w in words:
                f.write(f"{w}\t{labels[w][0]}\t{labels[w][1] or ''}\t{int(k[w])}\t{src[w]}\n")


if __name__ == "__main__":
    main()
