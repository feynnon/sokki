"""Sokki: the typing-truth eval set. Every paragraph the maintainer typed, three ways:

  raw        what the keys gave (autocorrect's fixes taken back, from autocorrect_fixes.jsonl)
  corrected  what the field held when it was sent (after Sokki's autocorrect)
  truth      what it should say: written by a language model (truth.py), typos only

This script builds raw and corrected; truth.py adds truth; analyse.py compares. A rebuild keeps
the truth of paragraphs it already has (by id), so a weekly run only sends new ones.

Sources (all private, never in the repo): the Mac typing journal (app data folder, typing_log/,
typed spans only), autocorrect_fixes.jsonl, maintainer-typing texts (19 Nov, typed before Mac
autocorrect existed: raw = corrected) and the phone journal (raw unknown: raw = corrected).
Output: $SOKKI_EVALS/typing-truth/data/segments.jsonl. Prints counts only.

    python3 scripts/typing-truth/build.py
SPDX-License-Identifier: GPL-3.0-only
"""
import glob
import hashlib
import json
import os
import re
import sys
from datetime import datetime

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "mobile", "keyboard", "tools"))
import evals  # noqa: E402

APP = os.path.expanduser(os.environ.get("SOKKI_APP_DATA", "~/Library/Application Support/org.sokki.app"))
MIN_TYPED_LETTERS = 3
MAX_SEGMENT = 1500  # characters; longer paragraphs are split at sentence ends


def ms(iso):
    return int(datetime.fromisoformat(iso.replace("Z", "+00:00")).timestamp() * 1000)


def sid(*parts):
    return hashlib.sha1("\x1f".join(map(str, parts)).encode()).hexdigest()[:16]


def paragraphs(text, mask):
    """(text, mask) per paragraph, long ones split after a sentence end."""
    out, a = [], 0
    for m in re.finditer(r"\n+|$", text):
        b = m.start()
        if b > a:
            out.extend(split_long(text[a:b], mask[a:b]))
        a = m.end()
        if m.end() == len(text):
            break
    return out


def split_long(t, k):
    if len(t) <= MAX_SEGMENT:
        return [(t, k)]
    cut = max(t.rfind(". ", 0, MAX_SEGMENT), t.rfind("? ", 0, MAX_SEGMENT), t.rfind("! ", 0, MAX_SEGMENT))
    cut = cut + 2 if cut > 200 else (t.rfind(" ", 0, MAX_SEGMENT) + 1 or MAX_SEGMENT)
    return [(t[:cut], k[:cut])] + split_long(t[cut:], k[cut:])


def mac_segments():
    ents = []
    for f in sorted(glob.glob(os.path.join(APP, "typing_log", "journal-*.jsonl"))):
        for line in open(f):
            e = json.loads(line)
            if e.get("t") == "entry" and e.get("text") and e.get("typed") is not None:
                ents.append(e)
    fixes = []
    p = os.path.join(APP, "autocorrect_fixes.jsonl")
    if os.path.exists(p):
        for line in open(p):
            f = json.loads(line)
            if f.get("what") in ("fixed", "expanded") and f.get("typed") and f.get("fix"):
                fixes.append((ms(f["at"]), f["app"], f["typed"], f["fix"]))
    taken_back = 0
    for e in ents:
        text = e["text"]
        mask = [False] * len(text)
        for a, b in e["typed"]:
            for i in range(max(0, a), min(b, len(text))):
                mask[i] = True
        # autocorrect's own keys are not the user's: its fixed words sit just outside the typed
        # spans. Take each fix back where the word borders typed text.
        mine = [f for f in fixes if f[1] == e["app"] and e["opened"] - 1000 <= f[0] <= e["written"] + 3000]
        repl = []
        used = set()
        for _, _, typed, fix in mine:
            for m in re.finditer(r"(?<!\w)" + re.escape(fix) + r"(?!\w)", text):
                a, b = m.start(), m.end()
                if a in used:
                    continue
                near = (a > 0 and mask[a - 1]) or (b < len(text) and mask[b]) or any(mask[a:b])
                if near:
                    used.add(a)
                    repl.append((a, b, typed))
                    break
        raw, rmask, last = [], [], 0
        for a, b, typed in sorted(repl):
            if a < last:
                continue
            raw.append(text[last:a])
            rmask.extend(mask[last:a])
            raw.append(typed)
            rmask.extend([True] * len(typed))
            last = b
        raw.append(text[last:])
        rmask.extend(mask[last:])
        raw = "".join(raw)
        taken_back += len(repl)
        # the same paragraphs in both: fixes never cross a line break
        prefill = e.get("prefill") or ""
        pre = len(prefill) if prefill and text.startswith(prefill) else 0
        if 0 < len(prefill) <= 2 and prefill.isalpha() and raw.startswith(prefill):
            # the journal read the field after the first key: that letter is typed, not prefill
            # (KNOWN_ISSUES M11)
            pre = 0
            for i in range(len(prefill)):
                rmask[i] = True
        rp = paragraphs(raw[pre:], rmask[pre:]) if pre <= len(raw) else []
        cp = paragraphs(text[pre:], mask[pre:])
        if len(rp) != len(cp):
            continue
        for i, ((rt, rk), (ct, _)) in enumerate(zip(rp, cp)):
            typed_letters = sum(1 for ch, k in zip(rt, rk) if k and ch.isalpha())
            if typed_letters < MIN_TYPED_LETTERS:
                continue
            spans, a = [], None
            for j, k in enumerate(rk + [False]):
                if k and a is None:
                    a = j
                elif not k and a is not None:
                    spans.append([a, j])
                    a = None
            yield {
                "id": sid("mac", e["app"], e["opened"], e["written"], i),
                "source": "mac-journal",
                "app": e["app"],
                "date": datetime.fromtimestamp(e["written"] / 1000).strftime("%Y-%m-%d"),
                "raw": rt,
                "corrected": ct,
                "typed": spans,
            }
    print(f"mac journal: {len(ents)} entries, {taken_back} autocorrect fixes taken back", file=sys.stderr)


def text_segments():
    mt = evals.path("maintainer-typing")
    t = open(os.path.join(mt, "robin-texts-2026-11-19.txt")).read()
    for i, (p, _) in enumerate(paragraphs(t, [True] * len(t))):
        if sum(ch.isalpha() for ch in p) >= MIN_TYPED_LETTERS:
            yield {"id": sid("texts", i, p[:40]), "source": "texts-2026-11-19", "app": "", "date": "2026-11-19",
                   "raw": p, "corrected": p, "typed": [[0, len(p)]]}


def phone_segments():
    mt = evals.path("maintainer-typing")
    for f in sorted(glob.glob(os.path.join(mt, "phone", "journal-*.jsonl"))):
        for n, line in enumerate(open(f)):
            e = json.loads(line)
            t = (e.get("text") or "").replace("​", "")
            for i, (p, _) in enumerate(paragraphs(t, [True] * len(t))):
                if sum(ch.isalpha() for ch in p) >= MIN_TYPED_LETTERS:
                    yield {"id": sid("phone", os.path.basename(f), n, i), "source": "phone-journal", "app": e.get("app", ""),
                           "date": os.path.basename(f)[8:18], "raw": p, "corrected": p, "typed": None}


def main():
    root = evals.path("typing-truth", optional=True)
    os.makedirs(root, exist_ok=True)
    out = os.path.join(root, "segments.jsonl")
    old = {}
    if os.path.exists(out):
        for line in open(out):
            s = json.loads(line)
            if "truth" in s:
                old[s["id"]] = s
    segs, seen = [], set()
    for gen in (mac_segments, text_segments, phone_segments):
        for s in gen():
            if s["id"] in seen:
                continue
            seen.add(s["id"])
            o = old.get(s["id"])
            if o and o.get("raw") == s["raw"]:
                for k in ("truth", "truth_model", "truth_at"):
                    if k in o:
                        s[k] = o[k]
            segs.append(s)
    with open(out, "w") as f:
        for s in segs:
            f.write(json.dumps(s, ensure_ascii=False) + "\n")
    by = {}
    for s in segs:
        by.setdefault(s["source"], [0, 0, 0])
        by[s["source"]][0] += 1
        by[s["source"]][1] += len(re.findall(r"\w+", s["raw"]))
        by[s["source"]][2] += "truth" in s
    for k, (n, w, t) in by.items():
        print(f"{k}: {n} paragraphs, {w} words, {t} with truth")


if __name__ == "__main__":
    main()
