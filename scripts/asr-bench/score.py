# /// script
# requires-python = ">=3.10"
# dependencies = ["num2words"]
# ///
"""Scores the runs of `scripts/asr-bench/run.sh`: word error rate per model and
condition, speed, memory. Prints numbers only (no transcript text).

    uv run scripts/asr-bench/score.py [--json OUT] [MODEL ...]

Groups: FLEURS German and English (human transcripts), `call` (passages of a
real call with a hand reference, private), `dict` (the maintainer's own
dictations, private, no reference: noisy output is compared with the same
model's clean output, so it measures how much noise changes the text).

Normalising: lower case, ß → ss, punctuation dropped, numbers as words
(KNOWN_ISSUES A7), fillers dropped; `*` in a reference matches any one word.
Optional spelling equivalences in `$SOKKI_EVALS/asr-noise/private-equiv.json`.
"""
import json
import os
import re
import sys
from pathlib import Path

from num2words import num2words

EVALS = Path(os.environ.get("SOKKI_EVALS", Path.home() / "sokki-evals"))
SET = EVALS / "asr-noise"
RUNS = EVALS / "runs" / "asr-bench"
CONDS = ["clean", "cafe-10", "cafe-5", "cafe-0", "restaurant-5", "street-5"]

FILLERS = {"um", "uh", "äh", "ähm", "mm", "hmm", "mmhmm", "hm", "erm"}
EQUIV: list[tuple[str, str]] = []
eq = SET / "private-equiv.json"
if eq.exists():
    d = json.loads(eq.read_text())
    EQUIV = [tuple(x) for x in d["equiv"]]
    FILLERS |= set(d["fillers"])


def numbers(t: str, lang: str) -> str:
    def word(m: re.Match) -> str:
        s = m.group(0).replace(",", ".") if lang == "de" else m.group(0).replace(",", "")
        try:
            return " " + num2words(float(s) if "." in s else int(s), lang=lang) + " "
        except Exception:
            return m.group(0)

    t = re.sub(r"(?<=\d)\.(?=\d{3}\b)", "", t) if lang == "de" else t
    return re.sub(r"\d+(?:[.,]\d+)?", word, t)


def norm(t: str, lang: str) -> list[str]:
    t = t.lower().replace("ß", "ss").replace("’", "'")
    t = numbers(t, lang)
    t = re.sub(r"(\w)'s\b", r"\1 es", t) if lang == "de" else t
    t = re.sub(r"[^\w*]+", " ", t)
    t = re.sub(r"\s+", " ", t).strip()
    for a, b in EQUIV:
        t = re.sub(a, b, t)
    return [w for w in t.split() if w not in FILLERS]


def errors(ref: list[str], hyp: list[str]) -> int:
    d = list(range(len(hyp) + 1))
    for i in range(1, len(ref) + 1):
        prev, d[0] = d[0], i
        for j in range(1, len(hyp) + 1):
            cur = d[j]
            sub = 0 if ref[i - 1] in ("*", hyp[j - 1]) else 1
            d[j] = min(d[j] + 1, d[j - 1] + 1, prev + sub)
            prev = cur
    return d[len(hyp)]


def load_run(path: Path):
    rows, summary = {}, None
    for line in path.read_text().splitlines():
        o = json.loads(line)
        if "summary" in o:
            summary = o["summary"]
        else:
            rows[o["id"]] = o
    return rows, summary


def group(cid: str) -> str:
    if cid.startswith("fleurs-de"):
        return "de"
    if cid.startswith("fleurs-en"):
        return "en"
    return "call" if cid.startswith("call") else "dict"


def score_model(mdir: Path, refs: dict) -> dict:
    names = CONDS + sorted(p.stem for p in mdir.glob("*+*.jsonl"))
    runs = {c: load_run(mdir / f"{c}.jsonl") for c in names if (mdir / f"{c}.jsonl").exists()}
    if "clean" not in runs:
        return {}
    clean = runs["clean"][0]
    res: dict = {"conds": {}}
    for c, (rows, summary) in runs.items():
        acc: dict[str, list[int]] = {}
        for cid, r in rows.items():
            if cid not in refs:
                continue
            g = group(cid)
            lang = refs[cid]["lang"]
            ref = refs[cid].get("ref")
            if g == "dict":
                if c == "clean":
                    continue
                # Against the model's own clean, undenoised output.
                ref = clean.get(cid, {}).get("hyp", "")
            e = acc.setdefault(g, [0, 0])
            rw = norm(ref, lang)
            e[0] += errors(rw, norm(r["hyp"], lang))
            e[1] += len(rw)
        res["conds"][c] = {g: round(100 * e / max(n, 1), 1) for g, (e, n) in acc.items()}
        if c == "clean" and summary:
            res["rtfx"] = round(summary["rtfx"], 1)
            res["load_s"] = round(summary["load_s"], 1)
            res["peak_rss_mb"] = round(summary["peak_rss_mb"])
    return res


def fixword(mdir: Path) -> str | None:
    """Share of the made-up names written right in the `fix-word` set (4 per
    file; spelling must match exactly, case aside)."""
    f = mdir / "fixword.jsonl"
    if not f.exists():
        return None
    rows, _ = load_run(f)
    hit = total = 0
    for cid, r in rows.items():
        name = cid.split("-")[1]
        total += 4
        hit += min(4, len(re.findall(rf"\b{name.lower()}\w*", r["hyp"].lower())))
    return f"{100 * hit / max(total, 1):.0f} % ({hit}/{total})"


def main() -> None:
    args = sys.argv[1:]
    out = None
    if "--json" in args:
        i = args.index("--json")
        out = Path(args[i + 1])
        del args[i : i + 2]
    refs = {}
    for line in (SET / "data" / "refs.jsonl").read_text().splitlines():
        o = json.loads(line)
        refs[o["id"]] = o
    models = args or sorted(p.name for p in RUNS.iterdir() if p.is_dir())
    allres = {}
    hdr = f"{'model':42} {'RTFx':>6} " + " ".join(f"{c:>12}" for c in CONDS)
    for g, title in [("de", "FLEURS German WER %"), ("en", "FLEURS English WER %"),
                     ("call", "Real call WER % (hand reference)"),
                     ("dict", "Own dictations: % words changed by noise vs clean")]:
        print(f"\n{title}\n{hdr}")
        for m in models:
            r = allres.setdefault(m, score_model(RUNS / m, refs))
            if not r:
                continue
            cells = " ".join(f"{r['conds'].get(c, {}).get(g, ''):>12}" for c in CONDS)
            print(f"{m:42} {r.get('rtfx', ''):>6} {cells}")
    dn = sorted({c for r in allres.values() for c in r.get("conds", {}) if "+" in c})
    if dn:
        print("\nDenoiser before recognition (de / en / call / dict)")
        for m in models:
            r = allres.get(m) or {}
            for c in dn:
                v = r.get("conds", {}).get(c)
                if v:
                    print(f"{m:34} {c:22} " + "  ".join(f"{g} {v.get(g, '-'):>5}" for g in ("de", "en", "call", "dict")))
    print("\nMade-up names written right (fix-word set)")
    for m in models:
        fw = fixword(RUNS / m)
        if fw:
            allres.setdefault(m, {})["fixword"] = fw
            print(f"{m:42} {fw}")
    if out:
        out.write_text(json.dumps(allres, indent=1))


if __name__ == "__main__":
    main()
