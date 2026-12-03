#!/usr/bin/env python3
"""Compares a sample meeting's note transcript with the sample's script
(testdata/sample_meeting/script.json), word by word, ignoring case and
punctuation. Prints the word error rate and every difference; exit 1 when
any word differs. Used by scripts/test-first-run.sh.

    scripts/sample-transcript-check.py NOTE.md
    scripts/sample-transcript-check.py --live LIVE.txt   # the live lines, as logged
"""
import json
import re
import sys
from difflib import SequenceMatcher
from pathlib import Path

HERE = Path(__file__).resolve().parent
script = json.loads((HERE.parent / "testdata/sample_meeting/script.json").read_text())
truth = " ".join(text for _, text in script["lines"])

live = sys.argv[1] == "--live"
note = Path(sys.argv[-1]).read_text()
if live:
    # "Test mode: sample live at 25.5s: [0.0] text": the live transcript
    # stops where the call does; its last lines come with the note.
    heard = " ".join(re.sub(r"^.*?\]\s*", "", l) for l in note.splitlines() if l.strip())
else:
    part = note.split("## Transcript", 1)[-1]
    lines = []
    for line in part.splitlines():
        m = re.match(r"^\s*(?:\*\*)?\[?\d{1,2}:\d{2}(?::\d{2})?\]?(?:\*\*)?\s*[^:]{0,60}:\s*(.*)$", line)
        if m:
            lines.append(m.group(1))
    heard = " ".join(lines)

NUMBERS = {"20": "twenty"}


def words(s):
    out = []
    for w in re.findall(r"[a-z0-9']+", s.lower()):
        out.append(NUMBERS.get(w, w))
    return out


t, h = words(truth), words(heard)
if live:
    # Only what was said so far: drop the script's tail the live lines
    # haven't reached (they end before the call does).
    m = SequenceMatcher(a=t, b=h, autojunk=False).get_matching_blocks()
    last = max((b.a + b.size for b in m if b.size), default=0)
    t = t[:last]
sm = SequenceMatcher(a=t, b=h, autojunk=False)
errors = 0
diffs = []
for op, a1, a2, b1, b2 in sm.get_opcodes():
    if op == "equal":
        continue
    errors += max(a2 - a1, b2 - b1)
    diffs.append(f"  {op}: script '{' '.join(t[a1:a2])}' -> heard '{' '.join(h[b1:b2])}'")
print(f"sample {'live ' if live else ''}transcript: {errors} word errors in {len(t)} words (WER {errors / max(1, len(t)):.1%})")
print("\n".join(diffs))
sys.exit(1 if errors else 0)
