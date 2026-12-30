"""Sokki: a language model as a second pass behind autocorrect. How many of the slips autocorrect
leaves does it fix, how many right words does it change, and how long does one paragraph take?

    python3 scripts/typing-truth/llm_pass.py sample <sokki-typos binary> [N]   # draws the sample
    python3 scripts/typing-truth/llm_pass.py run claude:haiku|claude:sonnet|local:<base url> <label> [--from <label>]
    python3 scripts/typing-truth/llm_pass.py score <label> [...]

The input is each paragraph as the keys gave it, with the typo model's fixes applied (what
autocorrect would deliver at its best). `--from` runs a further pass over another run's output.
The model names only its fixes ("wrong => right", or OK): few tokens, so it is fast, and it can't
rewrite the text. With REWRITE=1 it writes the whole paragraph and only near words are taken over
(easier for a small model). Claude runs in a process started ahead (no start-up time in the numbers), one
paragraph per process, as a live check would. No temperature is set. SET=fresh: a second sample
(600 other paragraphs) that the prompts and the guard were not made on. "+guard" rows: the same
answers with only the word changes `allowed` lets through.
Data and outputs are private ($SOKKI_EVALS/runs/llm-pass/); prints counts only.
SPDX-License-Identifier: GPL-3.0-only
"""
import bisect
import collections
import difflib
import json
import os
import random
import re
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(__file__))
import analyse as A  # noqa: E402

REWRITE = bool(os.environ.get("REWRITE"))  # the whole paragraph back instead of the list of fixes
PROMPT = open(os.path.join(os.path.dirname(__file__),
                           "llm_pass_rewrite_prompt.md" if REWRITE else "llm_pass_prompt.md")).read()
SINCE = "2026-12-10"
FIX = re.compile(r"^\s*[-*]?\s*(.+?)\s*=>\s*(.*?)\s*$")


SET = os.environ.get("SET", "sample")  # sample: guards were made on it; fresh: 600 other paragraphs


def path(name):
    return A.evals.runs("llm-pass", name if SET == "sample" else SET + "-" + name)


def corrected(binary, texts):
    """Each text with the typo model's fixes in it, cut exactly where the model says: its words are
    not analyse.py's (it ends one at ’)."""
    joined, starts = "", []
    for t in texts:
        starts.append(len(joined))
        joined += t + "\n\n"
    r = subprocess.run([binary, os.path.join(A.REPO, "mobile/keyboard/src/main/assets/sokki"),
                        os.path.join(A.REPO, "crates/sokki-typos/data"), "fixes"],
                       input=joined, capture_output=True, text=True, check=True)
    spans, end = [], 0
    for line in r.stdout.splitlines():
        at, typed, fix = line.split("\t")
        at = int(at)
        if at < end:
            continue  # two slips across a space can share a word: the first one counts
        end = at + len(typed)
        if joined[at:end] != typed:
            raise ValueError("a fix's place doesn't hold its typed word")
        spans.append((at, end, fix))
    out = list(texts)
    for at, end, fix in reversed(spans):  # from the end, so the places before stay right
        i = bisect.bisect_right(starts, at) - 1
        out[i] = out[i][:at - starts[i]] + fix + out[i][end - starts[i]:]
    return out


def sample(binary, n):
    segs = [json.loads(line) for line in open(A.evals.path("typing-truth", "segments.jsonl"))]
    segs = [s for s in segs if "truth" in s and s["source"] == "mac-journal" and s["date"] >= SINCE
            and len(s["raw"].split()) >= 4]
    random.Random(2912).shuffle(segs)
    segs = segs[n:2 * n] if SET == "fresh" else segs[:n]
    inputs = corrected(binary, [s["raw"] for s in segs])
    with open(path("sample.jsonl"), "w") as f:
        for s, text in zip(segs, inputs):
            f.write(json.dumps({"id": s["id"], "date": s["date"], "raw": s["raw"], "typed": s.get("typed"),
                                "input": text, "truth": s["truth"]}, ensure_ascii=False) + "\n")
    print(f"{len(segs)} paragraphs, {sum(len(s['raw'].split()) for s in segs)} words")


def near(a, b):
    """At most two slips apart, one in a word of up to four letters (a swap counts as one)."""
    a, b = a.lower(), b.lower()
    if a == b:
        return True
    rows = [list(range(len(b) + 1))]
    for i, x in enumerate(a, 1):
        row = [i]
        for j, y in enumerate(b, 1):
            d = min(rows[-1][j] + 1, row[-1] + 1, rows[-1][j - 1] + (x != y))
            if i > 1 and j > 1 and x == b[j - 2] and a[i - 2] == y:
                d = min(d, rows[-2][j - 2] + 1)
            row.append(d)
        rows.append(row)
    return rows[-1][-1] <= (1 if min(len(a), len(b)) <= 4 else 2)


def lexicon(lang):
    with open(os.path.join(A.REPO, "crates/sokki-typos/data", f"lexicon-{lang}.txt")) as f:
        return set(f.read().split("\n"))


def allowed(old, new, de, en):
    """The guard on a model's word change: near words only. Only case: a word
    gets a capital unless English has it or German has it in lower case; no capital is taken away.
    No apostrophe added (gehts), no stretched word shortened (coool)."""
    if not near(old, new):
        return False
    if old.lower() == new.lower():
        low = old.lower()
        return old == low and new == low[:1].upper() + low[1:] and low not in de and low not in en
    if re.sub(r"['’]", "", new) == re.sub(r"['’]", "", old):
        return False
    return not re.search(r"(.)\1\1", old.lower())


def guarded(before, after):
    """`after` with only the allowed word changes against `before`."""
    global DE, EN
    if "DE" not in globals():
        DE, EN = lexicon("de"), lexicon("en")
    return rewritten(before, after, lambda a, b: allowed(a, b, DE, EN))


def rewritten(text, answer, ok=None):
    """The answer's word changes in the text: only a word (or two) for a near one, nothing added,
    dropped or reworded."""
    a, b = A.tokens(text), A.tokens(answer)
    ops = difflib.SequenceMatcher(None, [w[0] for w in a], [w[0] for w in b], autojunk=False).get_opcodes()
    for op, i1, i2, j1, j2 in reversed(ops):
        if op != "replace":
            continue
        pairs = [(i, i + 1, j1 + i - i1, j1 + i - i1 + 1) for i in range(i1, i2)] if i2 - i1 == j2 - j1 \
            else [(i1, i2, j1, j2)]
        for x1, x2, y1, y2 in reversed(pairs):
            old, new = " ".join(w[0] for w in a[x1:x2]), " ".join(w[0] for w in b[y1:y2])
            if x2 - x1 > 2 or y2 - y1 > 2 or not (ok or near)(old, new):
                continue
            end = a[x2 - 1][1] + len(a[x2 - 1][0])
            if x2 - x1 == 2 and text[a[x1][1] + len(a[x1][0]):a[x2 - 1][1]] != " ":
                continue  # a mark between the two words: not one slip
            text = text[:a[x1][1]] + new + text[end:]
    return text


def apply(text, answer):
    """The answer's fixes in the text, each at one place: the first one after the fix before it (the
    model lists them in order), else the first left. A fix whose words aren't there, or that is
    none, is dropped."""
    done, last = [], 0  # (start, end, new) in the text as given
    for line in answer.splitlines():
        m = FIX.match(line)
        if not m or not m.group(2):
            continue
        a, b = (x.strip("\"'`„“”") for x in m.groups())
        # no fix: "THE => OK", or a remark behind the fix ("x => y Not a slip, skip")
        if b == "OK" or len(b.split()) > len(a.split()) + 1 or len(b) > 2 * len(a) + 3:
            continue
        if not a or a == b:
            continue
        spots = [(x.start(), x.end()) for x in re.finditer(r"(?<!\w)" + re.escape(a) + r"(?!\w)", text)]
        spots = [x for x in spots if all(x[1] <= d[0] or x[0] >= d[1] for d in done)]
        if not spots:
            continue
        spot = next((x for x in spots if x[0] >= last), spots[0])
        done.append((*spot, b))
        last = spot[1]
    for start, end, new in sorted(done, reverse=True):
        text = text[:start] + new + text[end:]
    return text


class Failed(Exception):
    """A call without an answer; its message holds codes only."""


class Claude:
    """`claude -p` started ahead: one spare process per worker thread."""

    def __init__(self, model):
        self.model, self.cwd, self.spare = model, tempfile.mkdtemp(), threading.local()
        self.up, self.lock = set(), threading.Lock()  # every process still running

    def start(self):
        env = {k: v for k, v in os.environ.items() if not (k == "CLAUDECODE" or k.startswith("CLAUDE_CODE_"))}
        env["MAX_THINKING_TOKENS"] = "0"
        p = subprocess.Popen(
            ["claude", "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
             "--tools", "", "--strict-mcp-config", "--setting-sources", "",
             "--settings", '{"disableAllHooks":true}', "--no-session-persistence",
             "--disable-slash-commands", "--system-prompt", PROMPT, "--model", self.model],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
            cwd=self.cwd, env=env)
        with self.lock:
            self.up.add(p)
        return p, time.time()

    def stop(self, p):
        p.kill()
        p.wait()
        with self.lock:
            self.up.discard(p)

    def close(self):
        for p in list(self.up):
            self.stop(p)

    def ask(self, text):
        p, t0 = getattr(self.spare, "p", None) or self.start()
        self.spare.p = self.start()
        time.sleep(max(0, 3.0 - (time.time() - t0)))  # up and waiting, as in the app
        out = None
        try:
            t = time.time()
            p.stdin.write(json.dumps({"type": "user", "message": {"role": "user", "content": text}}) + "\n")
            p.stdin.flush()
            for line in p.stdout:
                if not line.startswith("{"):
                    continue  # a warning, no message
                d = json.loads(line)
                if d.get("type") == "result":
                    out = d
                    break
            secs = time.time() - t
        finally:
            self.stop(p)
        if not out or out.get("is_error"):
            raise Failed(f"{(out or {}).get('subtype')}, status {(out or {}).get('api_error_status')}")
        return out["result"], secs, out.get("total_cost_usd"), out.get("usage", {}).get("output_tokens")


class Local:
    """A llama-server started by hand (its default sampling)."""

    def __init__(self, base):
        self.base = base

    def ask(self, text):
        body = {"messages": [{"role": "system", "content": PROMPT}, {"role": "user", "content": text}],
                "max_tokens": 700, "cache_prompt": True}
        req = urllib.request.Request(self.base + "/v1/chat/completions", json.dumps(body).encode(),
                                     {"Content-Type": "application/json"})
        t = time.time()
        d = json.load(urllib.request.urlopen(req, timeout=120))
        return d["choices"][0]["message"]["content"], time.time() - t, 0, d["usage"]["completion_tokens"]


def run(which, label, source):
    kind, name = which.split(":", 1)
    model = Claude(name) if kind == "claude" else Local(name)
    items = [json.loads(line) for line in open(path("sample.jsonl"))]
    before = {}
    if source:
        before = {d["id"]: d["output"] for d in map(json.loads, open(path(source + ".jsonl")))}
        items = [s for s in items if s["id"] in before]  # never a first pass in a second-pass row
    out = path(label + ".jsonl")
    done = {json.loads(line)["id"] for line in open(out)} if os.path.exists(out) else set()
    lock, failed = threading.Lock(), [0]

    def one(s):
        text = before.get(s["id"], s["input"])
        try:
            ans, secs, cost, toks = model.ask(text)
        except Exception as e:  # noqa: BLE001
            with lock:
                failed[0] += 1
                if failed[0] <= 3:
                    # never another error's message: it may hold the text, which is private
                    print("  failed:", type(e).__name__, e if isinstance(e, Failed) else "", flush=True)
            return
        with lock, open(out, "a") as f:
            f.write(json.dumps({"id": s["id"], "answer": ans, "output": (rewritten if REWRITE else apply)(text, ans), "secs": secs,
                                "cost": cost, "tokens": toks}, ensure_ascii=False) + "\n")

    try:
        with ThreadPoolExecutor(int(os.environ.get("WORKERS", "4")) if kind == "claude" else 1) as ex:
            list(ex.map(one, [s for s in items if s["id"] not in done]))
    finally:
        if kind == "claude":
            model.close()
    print(f"{label}: {failed[0]} failed")


def aligned(a, b):
    """Word index in `a` -> the words in `b` that stand for its block, with the block."""
    a, b = [w[0] for w in a], [w[0] for w in b]
    out = {}
    for op, i1, i2, j1, j2 in difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes():
        for k in range(i1, i2):
            if op == "equal" or i2 - i1 == j2 - j1:
                out[k] = ((k, k + 1), b[j1 + k - i1])
            else:
                out[k] = ((i1, i2), " ".join(b[j1:j2]))
    return out


def score(labels):
    items = [json.loads(line) for line in open(path("sample.jsonl"))]
    runs = {"autocorrect": {s["id"]: s["input"] for s in items}, "typed": {s["id"]: s["raw"] for s in items}}
    meta = {}
    for lb in labels:
        rows = [json.loads(line) for line in open(path(lb + ".jsonl"))]
        runs[lb], meta[lb] = {r["id"]: r["output"] for r in rows}, rows
        runs[lb + "+guard"] = {i: guarded(runs["autocorrect"][i], t) for i, t in runs[lb].items()}
        meta[lb + "+guard"] = rows
    print("run\tparagraphs\tslips\tright\tright %\tright in letters %\tright words\tchanged\tchanged in letters"
          "\tsecs median\tp90\ttokens\tcost")
    shared = set.intersection(*(set(r) for r in runs.values()))  # every row counts the same paragraphs
    if len(shared) < len(items):
        print(f"{len(items) - len(shared)} paragraphs left out: a run has no answer for them")
    for lb in ["typed", "autocorrect", *(x for lb in labels for x in (lb, lb + "+guard"))]:
        c, ex = collections.Counter(), []
        for s in items:
            if s["id"] not in shared:
                continue
            rt = A.tokens(s["raw"], s["typed"])
            truth, got = aligned(rt, A.tokens(s["truth"])), aligned(rt, A.tokens(runs[lb][s["id"]]))
            for k, (w, _, typed) in enumerate(rt):
                if not typed:
                    continue
                (block, want), (gblock, have) = truth[k], got[k]
                mine = " ".join(x[0] for x in rt[block[0]:block[1]])
                if block[0] != k:
                    continue  # a block counts once
                if gblock != block:  # other cut: compare the whole block's words
                    have = " ".join(dict.fromkeys(got[j][1] for j in range(*block)))
                if want == mine:
                    c["words"] += 1
                    if have != mine:
                        c["changed"] += 1
                        c["changed letters"] += have.lower() != mine.lower()
                        ex.append(("changed", mine, have, want))
                elif want:
                    c["slips"] += 1
                    c["letter slips"] += want.lower() != mine.lower()
                    c["right"] += have == want
                    c["right letters"] += want.lower() != mine.lower() and have.lower() == want.lower()
                    if have != want:
                        ex.append(("left" if have == mine else "other", mine, have, want))
        rows = list({r["id"]: r for r in meta.get(lb, []) if r["id"] in shared}.values())
        secs = sorted(r["secs"] for r in rows) or [0]
        print(f"{lb}\t{len(shared)}\t{c['slips']}\t{c['right']}\t{c['right'] / max(1, c['slips']):.1%}"
              f"\t{c['right letters'] / max(1, c['letter slips']):.1%}\t{c['words']}\t{c['changed']}\t{c['changed letters']}"
              f"\t{statistics.median(secs):.2f}\t{secs[int(.9 * len(secs))]:.2f}"
              f"\t{statistics.mean([r['tokens'] or 0 for r in rows] or [0]):.0f}"
              f"\t{statistics.mean([r['cost'] or 0 for r in rows] or [0]):.5f}")
        with open(path(lb + "-examples.tsv"), "w") as f:
            f.writelines("\t".join(e) + "\n" for e in ex)


if __name__ == "__main__":
    if sys.argv[1] == "sample":
        sample(sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 600)
    elif sys.argv[1] == "run":
        run(sys.argv[2], sys.argv[3], sys.argv[sys.argv.index("--from") + 1] if "--from" in sys.argv else None)
    else:
        score(sys.argv[2:])
