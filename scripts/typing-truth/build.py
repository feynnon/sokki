"""Sokki: the typing-truth eval set. Every paragraph the maintainer typed, three ways:

  raw        what the keys gave (autocorrect's fixes taken back, from autocorrect_fixes.jsonl)
  corrected  what the field held when it was sent (after Sokki's autocorrect)
  truth      what it should say: written by a language model (truth.py), typos only

This script builds raw and corrected; truth.py adds truth; analyse.py compares. A rebuild keeps
the truth of paragraphs it already has (by id), so a weekly run only sends new ones.

The app keeps only about the last 256 KB of autocorrect_fixes.jsonl (some 6-11 days of typing).
Each build therefore adds the log to $SOKKI_EVALS/typing-truth/data/fixes.jsonl, and a paragraph
whose fixes were taken back once keeps that raw text (truth-answers.jsonl) if every word it changes
is a known fix of that app: without both, every old slip autocorrect had fixed turned into a word typed right (found 22 Dec 2026).

Sources (all private, never in the repo): the Mac typing journal (app data folder, typing_log/,
typed spans only), autocorrect_fixes.jsonl, maintainer-typing texts (19 Nov, typed before Mac
autocorrect existed: raw = corrected) and the phone journal (raw unknown: raw = corrected).
Output: $SOKKI_EVALS/typing-truth/data/segments.jsonl. Prints counts only.

    python3 scripts/typing-truth/build.py
SPDX-License-Identifier: GPL-3.0-only
"""
import bisect
import collections
import difflib
import glob
import hashlib
import json
import os
import re
import sys
from datetime import datetime

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "mobile", "keyboard", "tools"))
import evals  # noqa: E402

REAL_APP = os.path.expanduser("~/Library/Application Support/org.sokki.app")
APP = os.path.expanduser(os.environ.get("SOKKI_APP_DATA", REAL_APP))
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


def fix_log():
    """Every fix event the app's log ever held when a build ran: the log itself drops old ones.
    Only lines that parse are kept (a line read while the app writes it may be torn); events that
    happened twice in the same moment stay two."""
    kept = os.path.join(evals.path("typing-truth", optional=True), "fixes.jsonl")
    lines, torn = collections.Counter(), 0
    # a test app's made-up fixes never get into the kept log, nor the real ones into its texts
    real = os.path.realpath(APP) == os.path.realpath(REAL_APP)
    log = os.path.join(APP, "autocorrect_fixes.jsonl")
    for p in (kept, log) if real else (log,):
        if not os.path.exists(p):
            continue
        seen = collections.Counter()
        for line in open(p, errors="replace"):
            try:
                ok = isinstance(json.loads(line), dict)
            except ValueError:
                ok = False
            if ok:
                seen[line.strip()] += 1
            elif line.strip():
                torn += 1
        lines |= seen  # the larger count: both files hold the same events
    if real:
        with open(kept + ".new", "w") as f:
            f.writelines(line + "\n" for line in lines.elements())
        os.replace(kept + ".new", kept)
    if torn:
        print(f"fix log: {torn} unreadable lines skipped", file=sys.stderr)
    return [json.loads(line) for line in lines.elements()]


def fix_pairs(log):
    """{(app, typed, fix)} Sokki is known to have made: the log, and for the time before it
    (fix-pairs-old.tsv) the pairs of the runs of 3 and 9 Dec, taken while the log still had them.
    A fix of two words ("wi rhaben") also counts word by word."""
    out = {(f["app"], f["typed"], f["fix"]) for f in log
           if f.get("what") in ("fixed", "expanded") and f.get("typed") and f.get("fix")}
    old = os.path.join(evals.path("typing-truth", optional=True), "fix-pairs-old.tsv")
    if os.path.exists(old):
        out |= {tuple(line.rstrip("\n").split("\t")) for line in open(old) if line.count("\t") == 2}
    else:
        print("fix-pairs-old.tsv is missing (README of the set): old slips stay uncounted", file=sys.stderr)
    for app, typed, fix in list(out):
        t, x = typed.split(), fix.split()
        if len(t) == len(x) > 1:
            out |= {(app, a, b) for a, b in zip(t, x)}
    return out


def words(t):
    return re.findall(r"\w+|\W", t)


def edits(corrected, raw):
    """{(where in the corrected text, its words): the raw words} where the two differ."""
    a, b = words(corrected), words(raw)
    ops = difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes()
    return {(i1, "".join(a[i1:i2])): "".join(b[j1:j2]) for op, i1, i2, j1, j2 in ops if op != "equal"}


def only_fixes(s, raw, pairs):
    """True if `raw` differs from the corrected text by known fixes of that app and nothing else,
    and has every fix this build took back too. More words differing is no proof: builds before
    KNOWN_ISSUES M11 was fixed cut the first letter off some messages ("as" for "Das")."""
    old = edits(s["corrected"], raw)
    return (all((s["app"], typed, fix) in pairs for (_, fix), typed in old.items())
            and edits(s["corrected"], s["raw"]).items() <= old.items())


def changed(a, b):
    """How many words differ between two texts."""
    a, b = a.split(), b.split()
    ops = difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes()
    return sum(max(i2 - i1, j2 - j1) for op, i1, i2, j1, j2 in ops if op != "equal")


def known_raws(path):
    """{id: [raw]} of every paragraph that ever got a truth."""
    out = {}
    if os.path.exists(path):
        for line in open(path):
            try:
                a = json.loads(line)
            except ValueError:
                continue  # torn: truth.py was stopped while writing
            out.setdefault(a["id"], []).append(a["raw"])
    return out


def take_raw(s, raw):
    """The paragraph with an earlier build's raw text, in which more fixes were taken back: words
    that differ are autocorrect's fixes, so what stands there in `raw` was typed key by key."""
    mask = [False] * len(s["raw"])
    for a, b in s["typed"]:
        mask[a:b] = [True] * (b - a)
    old, new = words(s["raw"]), words(raw)
    starts = [0]
    for w in old:
        starts.append(starts[-1] + len(w))
    out = []
    for op, i1, i2, j1, j2 in difflib.SequenceMatcher(None, old, new, autojunk=False).get_opcodes():
        out += mask[starts[i1]:starts[i2]] if op == "equal" else [True] * len("".join(new[j1:j2]))
    s["raw"], s["typed"] = raw, spans_of(out)


def spans_of(mask):
    spans, a = [], None
    for j, k in enumerate(list(mask) + [False]):
        if k and a is None:
            a = j
        elif not k and a is not None:
            spans.append([a, j])
            a = None
    return spans


def mac_segments(log):
    ents = []
    for f in sorted(glob.glob(os.path.join(APP, "typing_log", "journal-*.jsonl"))):
        for line in open(f):
            e = json.loads(line)
            if e.get("t") == "entry" and e.get("text") and e.get("typed") is not None:
                ents.append(e)
    fixes = {}  # by app, in order of time
    for f in log:
        if f.get("what") in ("fixed", "expanded") and f.get("typed") and f.get("fix"):
            fixes.setdefault(f["app"], []).append((ms(f["at"]), f["typed"], f["fix"]))
    for of_app in fixes.values():
        of_app.sort(key=lambda f: f[0])
    times = {app: [f[0] for f in of_app] for app, of_app in fixes.items()}
    taken_back = 0
    for e in ents:
        text = e["text"]
        mask = [False] * len(text)
        for a, b in e["typed"]:
            for i in range(max(0, a), min(b, len(text))):
                mask[i] = True
        # autocorrect's own keys are not the user's: its fixed words sit just outside the typed
        # spans. Take each fix back where the word borders typed text.
        of_app = fixes.get(e["app"], [])
        lo = bisect.bisect_left(times.get(e["app"], []), e["opened"] - 1000)
        hi = bisect.bisect_right(times.get(e["app"], []), e["written"] + 3000)
        mine = of_app[lo:hi]
        repl = []
        used = set()
        for _, typed, fix in mine:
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
            yield {
                "id": sid("mac", e["app"], e["opened"], e["written"], i),
                "source": "mac-journal",
                "app": e["app"],
                "date": datetime.fromtimestamp(e["written"] / 1000).strftime("%Y-%m-%d"),
                "raw": rt,
                "corrected": ct,
                "typed": spans_of(rk),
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
    raws = known_raws(os.path.join(root, "truth-answers.jsonl"))
    log = fix_log()
    pairs = fix_pairs(log)
    segs, seen, back = [], set(), 0
    for gen in (lambda: mac_segments(log), text_segments, phone_segments):
        for s in gen():
            if s["id"] in seen:
                continue
            seen.add(s["id"])
            if s["source"] == "mac-journal" and s["id"] in raws:
                known = [r for r in raws[s["id"]] if only_fixes(s, r, pairs)]
                best = max(known, key=lambda r: changed(r, s["corrected"]), default=s["raw"])
                if changed(best, s["corrected"]) > changed(s["raw"], s["corrected"]):
                    take_raw(s, best)
                    back += 1
            o = old.get(s["id"])
            if o and o.get("raw") == s["raw"]:
                for k in ("truth", "truth_model", "truth_at"):
                    if k in o:
                        s[k] = o[k]
            segs.append(s)
    with open(out, "w") as f:
        for s in segs:
            f.write(json.dumps(s, ensure_ascii=False) + "\n")
    print(f"mac journal: {back} paragraphs keep the raw text of an earlier build", file=sys.stderr)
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
