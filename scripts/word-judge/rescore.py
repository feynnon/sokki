#!/usr/bin/env python3
"""Step 0 of the word-judge distillation (docs/research/word-judge-distill-2026-12.md): keep the
Mac typo model's candidates (`sokki-typos cands`), but pick among them with a small pretrained
language model that reads the whole sentence, instead of the word-pair table. No training.

    rescore.py prep  <sokki-typos binary>      # light: candidates for every word of every set
    rescore.py score <model> [--live]          # heavy (build-slot): log-probs of each candidate
    rescore.py eval  <model> [--live]          # light: tune on the dev half, report the test half

Sets (the same as docs/research/autocorrect-baseline-2026-12.md, plus the 47k-word set of
crates/sokki-typos): typing37k, 136m (public, English; 5,000 typos + 5,000 right words, seed
1210, QWERTY), typing-truth (private), maintainer (private: robin-texts + its labels).

How a candidate is scored: log P(candidate, then the end of the word | the text before it) from
the language model (natural log), plus `lam` x the slip model's log P(typed | candidate). With
--live only the text before the word counts (as at the space bar); without, the rest of the
sentence too (as the background judge sees it). The best candidate replaces the typed word when
it beats the typed word by `delta`. A word the typo model doesn't rescore (a known word) or one
it fixed by another rule (umlauts, ß, compounds, the last letter) keeps the model's answer.

Split: each word's dev/test half comes from a hash of its set and position, so a rerun splits
the same way. Outputs (private) in $SOKKI_EVALS/runs/word-judge-distill/. Counts only.
`score` resumes: it skips a word whose id and candidates it has scored. After changing the
scoring itself or the texts, move the old lm-*.jsonl away first.
SPDX-License-Identifier: GPL-3.0-only
"""

import bisect
import collections
import difflib
import hashlib
import json
import math
import os
import random
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.join(HERE, "..", "..")
sys.path.insert(0, os.path.join(REPO, "mobile", "keyboard", "tools"))
sys.path.insert(0, os.path.join(REPO, "scripts", "typing-truth"))
import evals  # noqa: E402

TABLES = os.path.join(REPO, "mobile/keyboard/src/main/assets/sokki")
LEX = os.path.join(REPO, "crates/sokki-typos/data")
CAP = 5000
MAX_CANDS = 10
SETS = ["typing37k", "136m", "typing-truth", "maintainer"]
# a word as `Typos::fixes` reads one: letters, and ASCII apostrophes after the first letter;
# a word with an apostrophe (geht's, don't) is left out of the sentence's words and not scored
WORD = re.compile(r"[^\W\d_](?:[^\W\d_]|')*")
ENDS = ".!?\n:;"


def out(*p):
    return evals.runs("word-judge-distill", *p)


def split(key):
    return "test" if int(hashlib.sha1(key.encode()).hexdigest(), 16) % 2 else "dev"


def run(binary, mode, text, keyboard=None):
    env = dict(os.environ)
    if keyboard:
        env["SOKKI_TYPOS_KEYBOARD"] = keyboard
    r = subprocess.run([binary, TABLES, LEX, mode], input=text, capture_output=True, text=True,
                       check=True, env=env)
    return r.stdout


def parse_cands(line):
    """The fix, the candidates and the main loop's pick (`sokki-typos cands`)."""
    parts = line.split("\t")
    cands, pick = [], ""
    for p in parts[1:]:
        if p.startswith("@"):
            pick = p[1:]
            continue
        w, slip, pair = p.rsplit(" ", 2)
        cands.append([w, float(slip), float(pair)])
    if len(cands) > MAX_CANDS + 1:  # the typed word and the best by the old model's own score
        cands = cands[:1] + sorted(cands[1:], key=lambda c: -(c[1] + c[2]))[:MAX_CANDS]
    return parts[0], cands, pick


def split_fix(fix):
    """The fix and the fix of the last-letter rule ("=fix": made after the main loop was unsure,
    so not the candidates' choice), else ""."""
    return (fix[1:], fix[1:]) if fix.startswith("=") else (fix, "")


def words_in(text):
    """(word, start, end, the sentence's words before it) for every word, as `fixes` splits."""
    res, sent = [], []
    pos = 0
    for m in WORD.finditer(text):
        if any(ch in ENDS for ch in text[pos:m.start()]):
            sent = []
        pos = m.end()
        if "'" in m.group():
            continue
        res.append((m.group(), m.start(), m.end(), list(sent)))
        sent.append(m.group())
    return res


def sentence_end(text, i):
    j = i
    while j < len(text) and text[j] not in ENDS:
        j += 1
    return text[i:j]


def prep_pairs(binary, name, file):
    rows = [json.loads(line) for line in open(evals.path(name, file))]
    rnd = random.Random(1210)
    typos = [r for r in rows if r["typed"] != r["meant"] and r["typed"].isalpha() and r["meant"].isalpha()]
    right = [r for r in rows if r["typed"] == r["meant"] and r["typed"].isalpha()]
    sample = rnd.sample(typos, min(CAP, len(typos))) + rnd.sample(right, min(CAP, len(right)))
    lines = []
    for r in sample:
        prevs = ["<s>"] + r["prev"]
        lines.append(" ".join(prevs[-3:]) + "\t" + r["typed"])
    res = run(binary, "cands", "\n".join(lines) + "\n", keyboard="qwerty").split("\n")
    items = []
    for k, (r, line) in enumerate(zip(sample, res)):
        fix, cands, pick = parse_cands(line)
        fix, rule = split_fix(fix)
        items.append({"id": f"{name}:{k}", "typed": r["typed"], "meant": r["meant"], "base": fix or r["typed"],
                      "rule": rule, "pick": pick,
                      "left": " ".join(r["prev"][-8:]), "sep": " " if r["prev"] else "",
                      "right": " " + r["next"] if r.get("next") else "", "cands": cands})
    return items


def prep_text_words(binary, name, docs):
    """docs: [(text, [(start, typed, meant or None)])]. The model's baseline is `fixes` over each
    text (with the slip across a space), the candidates come from `cands`."""
    text, offs = "", []
    for d, _ in docs:
        offs.append(len(text))
        text += d + "\n\n"
    fixes, across = {}, set()
    for line in run(binary, "fixes", text).splitlines():
        at, typed, fix = line.split("\t")
        i = bisect.bisect_right(offs, int(at)) - 1
        if " " in typed:  # a letter moved across the space: neither word is rescored or counted
            a, b = typed.split(" ", 1)
            across |= {(i, int(at) - offs[i]), (i, int(at) - offs[i] + len(a) + 1)}
        else:
            fixes[i, int(at) - offs[i]] = fix
    want, lines = [], []
    for di, (d, ws) in enumerate(docs):
        tokens = {s: (w, p) for w, s, _, p in words_in(d)}
        for start, typed, meant in ws:
            # only words `fixes` sees as the same word at the same place
            if (di, start) in across or tokens.get(start, ("",))[0] != typed:
                continue
            prevs = ["<s>"] + tokens[start][1]
            want.append((di, start, typed, meant))
            lines.append(" ".join(prevs[-3:]) + "\t" + typed)
    res = run(binary, "cands", "\n".join(lines) + "\n").split("\n")
    items = []
    for k, ((di, start, typed, meant), line) in enumerate(zip(want, res)):
        fix, cands, pick = parse_cands(line)
        _, rule = split_fix(fix)
        d = docs[di][0]
        left = d[:start]
        sep = " " if left.endswith(" ") else ""
        left = left.rstrip(" ")[-400:]
        items.append({"id": f"{name}:{di}:{start}", "typed": typed, "meant": meant,
                      "base": fixes.get((di, start), typed), "rule": rule, "pick": pick, "left": left, "sep": sep,
                      "right": sentence_end(d, start + len(typed)), "cands": cands})
    return items


def prep_truth(binary):
    import analyse as A
    segs = [json.loads(line) for line in open(evals.path("typing-truth", "segments.jsonl"))]
    segs = [s for s in segs if "truth" in s]
    docs = []
    for s in segs:
        rt = A.tokens(s["raw"], s.get("typed"))
        tt = A.tokens(s["truth"])
        sm = difflib.SequenceMatcher(None, [w[0] for w in rt], [w[0] for w in tt], autojunk=False)
        ws = []
        for op, i1, i2, j1, j2 in sm.get_opcodes():
            if op == "equal":
                ws += [(rt[k][1], rt[k][0], rt[k][0]) for k in range(i1, i2) if rt[k][2]]
            elif op == "replace" and i2 - i1 == 1 and j2 - j1 == 1 and rt[i1][2]:
                ws.append((rt[i1][1], rt[i1][0], tt[j1][0]))
        docs.append((s["raw"], ws))
    return prep_text_words(binary, "typing-truth", docs)


def prep_maintainer(binary):
    d = evals.path("maintainer-typing")
    texts = sorted(f for f in os.listdir(d) if f.endswith(".txt") and "texts-" in f)
    text = "\n".join(open(os.path.join(d, f), encoding="utf-8").read() for f in texts)
    labels = {e["word"]: e for e in json.load(open(evals.path("maintainer-typing", "robin-real-typos-labels.json")))}
    docs = []
    for line in text.split("\n"):
        ws = []
        for w, s, _, _ in words_in(line):
            if "'" in w or "’" in w:
                continue
            lab = labels.get(w)
            if lab and (lab["label"] == "unsure" or lab.get("kind") == "space"):
                continue
            meant = lab.get("meant") if lab and lab["label"] == "typo" else w
            if meant:
                ws.append((s, w, meant))
        if ws:
            docs.append((line, ws))
    return prep_text_words(binary, "maintainer", docs)


def prep(binary):
    for name, fn in [("typing37k", lambda: prep_pairs(binary, "typing37k", "typing37k-ctx.jsonl")),
                     ("136m", lambda: prep_pairs(binary, "136m", "136m-ctx.jsonl")),
                     ("typing-truth", lambda: prep_truth(binary)),
                     ("maintainer", lambda: prep_maintainer(binary))]:
        items = fn()
        with open(out(f"items-{name}.jsonl"), "w") as f:
            for it in items:
                f.write(json.dumps(it, ensure_ascii=False) + "\n")
        n = sum(len(it["cands"]) > 1 for it in items)
        print(f"{name}: {len(items)} words, {n} with candidates to rescore", flush=True)


# ---------------------------------------------------------------- scoring with the language model

def end_tokens(tok, vocab):
    """The tokens that start a new word: a space or a mark first. The raw token, not its decode,
    tells: SentencePiece writes the space as "▁" and drops it when one token is decoded alone;
    byte-level BPE (Qwen) writes "Ġ" (space) and "Ċ" (new line)."""
    raw = tok.convert_ids_to_tokens(list(range(vocab)))
    special = set(getattr(tok, "all_special_ids", []) or [])
    ends = []
    for i, r in enumerate(raw):
        # not text (</s>, <pad>), or a piece of a letter's bytes (decodes to U+FFFD): no word end
        if not r or i in special or (r.startswith("<0x") and r.endswith(">")):
            continue
        if r[0] in "▁ĠĊ\u2581":
            ends.append(i)
            continue
        s = tok.decode([i])
        if "\ufffd" in s:
            continue
        if s and (s[0].isspace() or (not s[0].isalnum() and s[0] not in "'’-")):
            ends.append(i)
    return ends


class Scorer:
    """log P(word, then a word end | text before) and, without `live`, of the rest of the sentence."""

    def __init__(self, model_id):
        import mlx.core as mx
        from mlx_lm import load
        self.mx = mx
        mx.set_cache_limit(512 * 1024 * 1024)
        self.model, self.tok = load(model_id)
        vocab = self.tok.vocab_size if hasattr(self.tok, "vocab_size") else len(self.tok.get_vocab())
        self.ends = mx.array(end_tokens(self.tok, vocab))
        bos = getattr(self.tok, "bos_token_id", None)
        self.bos = [bos] if bos is not None else []

    def context(self, left):
        """The tokens of the text before the word (BOS first, if the model has one)."""
        ctx = self.bos + self.tok.encode(left, add_special_tokens=False) if left else self.bos
        return ctx or self.tok.encode("\n", add_special_tokens=False)

    def score(self, left, sep, cands, right, live):
        mx = self.mx
        ctx = self.context(left)
        seqs, spans = [], []
        # the rest of the sentence counts unless live, or unless it is glued to the word (a digit
        # or _ next: its tokens may merge with the word's, so the word alone is scored, as live)
        rest = right if right and not live and not (right[0].isalnum() or right[0] == "_") else ""
        for c in cands:
            tail = self.tok.encode(sep + c + rest, add_special_tokens=False)
            seqs.append(ctx + tail)
            spans.append((len(ctx), len(ctx) + len(tail)))
        L = max(len(s) for s in seqs)
        x = mx.array([s + [0] * (L - len(s)) for s in seqs])
        logits = self.model(x).astype(mx.float32)
        lp = logits - mx.logsumexp(logits, axis=-1, keepdims=True)
        mx.eval(lp)
        res = []
        for b, (s, (a, e)) in enumerate(zip(seqs, spans)):
            idx = mx.array(s[a:e])
            pos = mx.arange(a - 1, e - 1)
            tot = lp[b, pos, idx].sum()
            # the word must end here: a space or a mark comes next (with the rest of the
            # sentence, its first token already says so)
            if not rest:
                tot = tot + mx.logsumexp(lp[b, e - 1, self.ends])
            res.append(tot.item())
        mx.clear_cache()
        return res


def score(model_id, live):
    sc = Scorer(model_id)
    tag = model_id.split("/")[-1] + ("-live" if live else "")
    path = out(f"lm-{tag}.jsonl")
    done = set()
    if os.path.exists(path):
        # a row counts only for the same candidates (a new `prep` may have changed them)
        done = {(d["id"], tuple(d.get("cands", []))) for d in map(json.loads, open(path))}
    t0, n = time.time(), 0
    with open(path, "a") as f:
        for name in SETS:
            for line in open(out(f"items-{name}.jsonl")):
                it = json.loads(line)
                if len(it["cands"]) < 2 or (it["id"], tuple(c[0] for c in it["cands"])) in done:
                    continue
                forms = []
                for c in it["cands"]:
                    w = c[0]
                    forms.append(w)
                    if w.lower() != w and it["typed"][:1].islower():
                        forms.append(w.lower())  # a dictionary capital the sentence may not want
                lps = sc.score(it["left"], it["sep"], forms, it["right"], live)
                best, form = [], []
                k = 0
                for c in it["cands"]:
                    b, fm = lps[k], c[0]
                    k += 1
                    if c[0].lower() != c[0] and it["typed"][:1].islower():
                        if lps[k] > b:
                            b, fm = lps[k], c[0].lower()
                        k += 1
                    best.append(b)
                    form.append(fm)
                f.write(json.dumps({"id": it["id"], "cands": [c[0] for c in it["cands"]], "lp": best, "form": form},
                                   ensure_ascii=False) + "\n")
                n += 1
                if n % 500 == 0:
                    print(f"  {n} words, {(time.time() - t0) / n * 1000:.0f} ms each", flush=True)
    print(f"{tag}: {n} words scored in {time.time() - t0:.0f} s", flush=True)


# ---------------------------------------------------------------- evaluation

def decide(it, lp, lam, delta, mu=0.0, mode="lm", form=None):
    """The word Sokki would write. mode "lm": the language model picks among the candidates;
    "veto": only the typo model's own fixes, and only where the language model agrees (a second
    opinion that can only stop a fix). A word the language model doesn't see keeps the typo
    model's answer. Score: LM + lam x slip + mu x pair (log10 scores turned natural)."""
    base = it["base"]
    cands = it["cands"]
    if lp is None or len(cands) < 2:
        return base
    # a fix that isn't the main loop's pick (best slip + pair score, from `cands`) came from
    # another rule of the model (umlauts, ß, compounds, the last letter): kept
    if base.lower() != it["typed"].lower() and base.lower() != it["pick"].lower():
        return base
    if it.get("rule") and base.lower() == it["rule"].lower():
        return base  # the last-letter rule's fix, made after the main loop: kept
    s = [l + math.log(10) * (lam * c[1] + mu * c[2]) for c, l in zip(cands, lp)]
    best = max(range(len(s)), key=lambda i: s[i])
    sure = best != 0 and s[best] - s[0] >= delta
    if mode == "veto":
        if base.lower() != it["typed"].lower():
            return base if sure and cands[best][0].casefold() == base.casefold() else it["typed"]
        return base
    if sure:
        return form[best] if form else cands[best][0]
    return base if base.lower() == it["typed"].lower() else it["typed"]


def tally(items, lps, setting=None):
    c = collections.Counter()
    for it in items:
        lp, form = lps.get(it["id"], (None, None))
        got = it["base"] if setting is None else decide(it, lp, *setting, form=form)
        typed, meant = it["typed"], it["meant"]
        if typed == meant:
            c["right words"] += 1
            c["right words changed"] += got.lower() != typed.lower()
            continue
        c["typos"] += 1
        if got.lower() == meant.lower():
            c["fixed right"] += 1
        elif got.lower() != typed.lower():
            c["fixed wrong"] += 1
    return c


def evaluate(model_id, live):
    tag = model_id.split("/")[-1] + ("-live" if live else "")
    lps = {}
    for line in open(out(f"lm-{tag}.jsonl")):
        d = json.loads(line)
        lps[d["id"], tuple(d.get("cands", []))] = (d["lp"], d.get("form"))
    items = {n: [json.loads(line) for line in open(out(f"items-{n}.jsonl"))] for n in SETS}
    # scores count only for the candidates they were made for (the latest such row)
    lps = {it["id"]: lps[k] for v in items.values() for it in v
           if (k := (it["id"], tuple(c[0] for c in it["cands"]))) in lps}
    halves = {n: {h: [it for it in its if split(it["id"]) == h] for h in ("dev", "test")} for n, its in items.items()}
    # pick on the dev halves: the most typos fixed right, minus 3 for every right word changed
    # (a harmful change repeats every time the word is typed) and 1 for every wrong fix
    def gain(c, b):
        return (c["fixed right"] - b["fixed right"]) - 3 * (c["right words changed"] - b["right words changed"]) \
            - (c["fixed wrong"] - b["fixed wrong"])
    report = {"model": model_id, "live": live, "modes": {}}
    for mode in ("lm", "veto"):
        grid = [(lam, delta, mu, mode) for lam in (0.5, 0.75, 1.0, 1.5) for mu in (0.0, 0.5, 1.0)
                for delta in (0.0, 1.0, 2.0, 4.0, 6.0)]
        best, best_g = None, -1e9
        for st in grid:
            g = sum(gain(tally(halves[n]["dev"], lps, st), tally(halves[n]["dev"], lps)) for n in SETS)
            if g > best_g:
                best, best_g = st, g
        rep = {"picked on dev (lam, delta, mu, mode)": best, "sets": {}}
        print(f"mode {mode}: picked on dev lam {best[0]}, delta {best[1]}, mu {best[2]}")
        for n in SETS:
            r = {}
            for h in ("test", "all"):
                its = halves[n]["test"] if h == "test" else items[n]
                r[h] = {"baseline": dict(tally(its, lps)), "rescored": dict(tally(its, lps, best))}
            rep["sets"][n] = r
            b, c = r["test"]["baseline"], r["test"]["rescored"]
            t, w = b.get("typos", 0), b.get("right words", 0)
            print(f"  {n} (test half): typos {t}: fixed right {b.get('fixed right', 0)} -> {c.get('fixed right', 0)} "
                  f"({100 * b.get('fixed right', 0) / max(t, 1):.1f} -> {100 * c.get('fixed right', 0) / max(t, 1):.1f} %), "
                  f"fixed wrong {b.get('fixed wrong', 0)} -> {c.get('fixed wrong', 0)}; right words {w}: changed "
                  f"{b.get('right words changed', 0)} -> {c.get('right words changed', 0)}")
        report["modes"][mode] = rep
    with open(out(f"eval-{tag}.json"), "w") as f:
        json.dump(report, f, indent=1)


if __name__ == "__main__":
    cmd = sys.argv[1]
    live = "--live" in sys.argv
    if cmd == "prep":
        prep(sys.argv[2])
    elif cmd == "score":
        score(sys.argv[2], live)
    elif cmd == "eval":
        evaluate(sys.argv[2], live)
    else:
        sys.exit(__doc__)
