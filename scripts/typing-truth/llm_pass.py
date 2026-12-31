"""Sokki: a language model as a second pass behind autocorrect. How many of the slips autocorrect
leaves does it fix, how many right words does it change, and how long does one paragraph take?

    python3 scripts/typing-truth/llm_pass.py sample <sokki-typos binary> [N]   # draws the sample
    python3 scripts/typing-truth/llm_pass.py run claude:haiku|claude:sonnet|local:<base url> <label> [--from <label>]
    python3 scripts/typing-truth/llm_judge.py judge|score <label> [...]

The input is each paragraph as the keys gave it, with the typo model's fixes applied (what
autocorrect would deliver at its best). `--from` runs a further pass over another run's output.
The model names only its fixes ("wrong => right", or OK): few tokens, so it is fast, and it can't
rewrite the text. With REWRITE=1 it writes the whole paragraph and only near words are taken over
(easier for a small model). INPUT=raw: the text as typed, so the model has the last word also over
autocorrect. PROMPT=<file>: another prompt; {words} in it becomes the Wörterbuch. Claude runs in a
process started ahead (no start-up time in the numbers), one paragraph per process, as a live check
would. No temperature is set. SET=fresh: a second sample
(600 other paragraphs), SET=final: a third, seen by nobody before the prompts and the guard were fixed
(30 Dec 2026). A label with "+guard" is scored with only the word changes `allowed` lets through.
Data and outputs are private ($SOKKI_EVALS/runs/llm-pass/); prints counts only.
SPDX-License-Identifier: GPL-3.0-only
"""
import bisect
import difflib
import json
import os
import random
import re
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
PROMPT = open(os.environ.get("PROMPT") or os.path.join(
    os.path.dirname(__file__), "llm_pass_rewrite_prompt.md" if REWRITE else "llm_pass_prompt.md")).read()
# Haiku thinks before it answers whatever the budget says; "low" took a third of those tokens off.
EFFORT = ["--effort", os.environ["EFFORT"]] if os.environ.get("EFFORT") else []
SINCE = "2026-12-10"
FIX = re.compile(r"^\s*[-*]?\s*(.+?)\s*=>\s*(.*?)\s*$")


SET = os.environ.get("SET", "sample")  # sample, fresh or final


def path(name):
    return A.evals.runs("llm-pass", name if SET == "sample" else SET + "-" + name)


def dictionary():
    """The maintainer's Wörterbuch, as the app hands it to its prompts (AppSettings::all_vocabulary)."""
    p = os.path.expanduser("~/Library/Application Support/org.sokki.app/settings_store.json")
    d = json.load(open(p))
    d = d.get("settings", d)
    out = {}
    for w in [*d["custom_words"], *d["meetings"]["glossary"], *d["vocabulary_learned"]]:
        if w.strip():
            out.setdefault(w.strip().lower(), w.strip())
    return list(out.values())


def structured(system, message, schema, model):
    """One `claude -p` answer by schema, or None."""
    env = {k: v for k, v in os.environ.items() if not (k == "CLAUDECODE" or k.startswith("CLAUDE_CODE_"))}
    with tempfile.TemporaryDirectory() as cwd:
        p = subprocess.run(
            ["claude", "-p", "--output-format", "json", "--tools", "", "--strict-mcp-config",
             "--setting-sources", "", "--settings", '{"disableAllHooks":true}', "--no-session-persistence",
             "--disable-slash-commands", "--system-prompt", system, "--model", model,
             "--json-schema", json.dumps(schema)],
            input=message, capture_output=True, text=True, cwd=cwd, env=env, timeout=600)
    try:
        return json.loads(p.stdout).get("structured_output")
    except ValueError:
        return None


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
    at = {"sample": 0, "fresh": 600, "final": 1200}[SET]
    segs = segs[at:at + n]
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


def allowed(old, new, de, en, own):
    """The guard on a model's word change: near words only; one of the person's own words changes only
    to its spelling in the Wörterbuch; no capital is taken away, and none given to a word German has in
    lower case, or English has and German not as a noun (review, but text to Text)."""
    if not near(old, new):
        return False
    if old.lower() in own:
        return new == own[old.lower()]
    if old.lower() == new.lower():
        low = old.lower()
        if old == low:
            return new == low[:1].upper() + low[1:] and low not in de and (low not in en or new in de)
        # Shift held too long (UNterlagen); never Ich to ich or LLMs to llms.
        return any(c.isupper() for c in old[1:]) and not old.isupper() and bool({new, low} & (de | en))
    return True


def guarded(before, after):
    """`after` with only the allowed word changes against `before`."""
    global GUARD
    if "GUARD" not in globals():
        GUARD = lexicon("de"), lexicon("en"), {w.lower(): w for w in dictionary()}
    return rewritten(before, after, lambda a, b: allowed(a, b, *GUARD))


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
             "--disable-slash-commands", "--system-prompt", PROMPT, "--model", self.model, *EFFORT],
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
        # Below a line "===" a prompt holds examples, "typed" and "meant" by turns, divided by "---":
        # they go in as earlier turns of the chat.
        system, _, shots = PROMPT.partition("\n===\n")
        turns = [x.strip("\n") for x in shots.split("\n---\n")] if shots else []
        body = {"messages": [{"role": "system", "content": system},
                             *({"role": "assistant" if n % 2 else "user", "content": x} for n, x in enumerate(turns)),
                             {"role": "user", "content": text}],
                "max_tokens": 700, "cache_prompt": True}
        req = urllib.request.Request(self.base + "/v1/chat/completions", json.dumps(body).encode(),
                                     {"Content-Type": "application/json"})
        t = time.time()
        d = json.load(urllib.request.urlopen(req, timeout=120))
        return d["choices"][0]["message"]["content"], time.time() - t, 0, d["usage"]["completion_tokens"]


def run(which, label, source):
    global PROMPT
    PROMPT = PROMPT.replace("{words}", ", ".join(dictionary()))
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
        text = before.get(s["id"], s["raw" if os.environ.get("INPUT") == "raw" else "input"])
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


if __name__ == "__main__":
    if sys.argv[1] == "sample":
        sample(sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 600)
    elif sys.argv[1] == "run":
        run(sys.argv[2], sys.argv[3], sys.argv[sys.argv.index("--from") + 1] if "--from" in sys.argv else None)
    else:
        sys.exit("sample or run; scores: llm_judge.py")
