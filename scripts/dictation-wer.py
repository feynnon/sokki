#!/usr/bin/env python3
"""Word error rate of transcripts against a reference text.

    python3 -I scripts/dictation-wer.py REFERENCE.txt RUN_DIR/*.txt

Lower-cased, punctuation removed, numbers as written; prints one line per
file: errors, reference words, WER. Used with scripts/bench-dictation-speed.sh
and the made-up `dictation-2s` set (docs/evals.md).
"""
import re
import sys


def words(text: str) -> list[str]:
    return re.findall(r"[\wäöüß]+", text.lower())


def edits(ref: list[str], hyp: list[str]) -> int:
    prev = list(range(len(hyp) + 1))
    for i, r in enumerate(ref, 1):
        cur = [i] + [0] * len(hyp)
        for j, h in enumerate(hyp, 1):
            cur[j] = min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (r != h))
        prev = cur
    return prev[-1]


def main() -> None:
    ref = words(open(sys.argv[1], encoding="utf-8").read())
    for path in sys.argv[2:]:
        hyp = words(open(path, encoding="utf-8").read())
        e = edits(ref, hyp)
        print(f"{path}\t{e}\t{len(ref)}\t{e / len(ref):.4f}")


if __name__ == "__main__":
    main()
