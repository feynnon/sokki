"""Sokki: writes the truth of each typing-truth paragraph (build.py) with a language model: the
paragraph as the writer meant to type it, typos only (truth_prompt.md). Resumable: paragraphs
with a truth are skipped. Answers are merged into $SOKKI_EVALS/typing-truth/data/segments.jsonl.

    python3 scripts/typing-truth/truth.py [claude:opus] [LIMIT]

The maintainer's text goes to Claude (his Claude Code, `claude -p`, no tools) with his OK (Robin,
30 Nov 2026, for this development work). Three calls at a time (WORKERS); no temperature set. Prints counts.
SPDX-License-Identifier: GPL-3.0-only
"""
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "mobile", "keyboard", "tools"))
import evals  # noqa: E402

PROMPT = open(os.path.join(os.path.dirname(__file__), "truth_prompt.md")).read()
SCHEMA = {
    "type": "object",
    "properties": {"items": {"type": "array", "items": {
        "type": "object",
        "properties": {"id": {"type": "string"}, "text": {"type": "string"}},
        "required": ["id", "text"]}}},
    "required": ["items"],
}
BATCH_CHARS = 4000


def claude(model, batch):
    env = {k: v for k, v in os.environ.items() if not (k == "CLAUDECODE" or k.startswith("CLAUDE_CODE_"))}
    msg = "\n\n".join(f"<p id=\"{s['id']}\">\n{s['raw']}\n</p>" for s in batch)
    with tempfile.TemporaryDirectory() as cwd:
        t = time.time()
        p = subprocess.run(
            ["claude", "-p", "--output-format", "json", "--tools", "", "--strict-mcp-config",
             "--setting-sources", "", "--settings", '{"disableAllHooks":true}',
             "--no-session-persistence", "--disable-slash-commands",
             "--system-prompt", PROMPT, "--model", model, "--json-schema", json.dumps(SCHEMA)],
            input=msg, capture_output=True, text=True, cwd=cwd, env=env, timeout=600)
    try:
        out = json.loads(p.stdout)
        ans = out.get("structured_output")
        if ans is None:
            ans = json.loads(out.get("result", ""))
        return {s["id"]: s["text"] for s in ans["items"]}, out.get("total_cost_usd"), time.time() - t
    except Exception as e:  # noqa: BLE001
        return None, f"{type(e).__name__}: {(p.stderr or p.stdout)[-200:]}", time.time() - t


def main():
    which = sys.argv[1] if len(sys.argv) > 1 else "claude:opus"
    limit = int(sys.argv[2]) if len(sys.argv) > 2 else None
    model = which.split(":", 1)[1]
    path = evals.path("typing-truth", "segments.jsonl")
    answers = os.path.join(os.path.dirname(path), "truth-answers.jsonl")
    merge(path, answers)  # a stopped run's answers count
    segs = [json.loads(line) for line in open(path)]
    todo = [s for s in segs if "truth" not in s][:limit]
    batches, cur, n = [], [], 0
    for s in todo:
        if cur and n + len(s["raw"]) > BATCH_CHARS:
            batches.append(cur)
            cur, n = [], 0
        cur.append(s)
        n += len(s["raw"])
    if cur:
        batches.append(cur)
    print(f"{which}: {len(todo)} paragraphs in {len(batches)} calls", flush=True)
    lock = threading.Lock()
    done = [0, 0]

    def run(batch):
        got, cost, secs = claude(model, batch)
        with lock:
            done[0] += 1
            if got is None:
                done[1] += 1
                print(f"  call failed: {cost}", flush=True)
                return
            at = time.strftime("%Y-%m-%d")
            with open(answers, "a") as f:
                for s in batch:
                    f.write(json.dumps({"id": s["id"], "truth": got.get(s["id"], s["raw"]), "truth_model": which,
                                        "truth_at": at, "raw": s["raw"]}, ensure_ascii=False) + "\n")
            if done[0] % 10 == 0:
                print(f"  {done[0]}/{len(batches)} calls, {done[1]} failed", flush=True)

    with ThreadPoolExecutor(int(os.environ.get("WORKERS", "3"))) as ex:
        list(ex.map(run, batches))
    merge(path, answers)
    print(f"{which}: done, {done[0]} calls, {done[1]} failed", flush=True)


def merge(path, answers):
    """Truth from the answers file into segments.jsonl (only where the raw text still matches)."""
    if not os.path.exists(answers):
        return
    got = {}
    for line in open(answers):
        try:
            a = json.loads(line)
        except ValueError:
            continue  # torn: a run was stopped while writing
        got[a["id"], a["raw"]] = a
    segs = [json.loads(line) for line in open(path)]
    with open(path, "w") as f:
        for s in segs:
            a = got.get((s["id"], s["raw"]))
            if a and "truth" not in s:
                s["truth"], s["truth_model"], s["truth_at"] = a["truth"], a["truth_model"], a["truth_at"]
            f.write(json.dumps(s, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
