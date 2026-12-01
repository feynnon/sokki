#!/usr/bin/env python3
"""Runs a language model as the word judge over the eval set built by build.py: one call per
section, with the words flagged in it, as Sokki would send them.

    judge.py claude:haiku          # the user's Claude Code, no tools, no settings, no MCP
    judge.py claude:opus
    judge.py gemma                 # the built-in Gemma 4 E4B through llama-server (heavy job:
                                   # run it through ~/.local/bin/build-slot)
    judge.py ollama:<model>

Answers go to $SOKKI_EVALS/runs/llm-word-judge/<model>.jsonl (one line per section, with
latency and cost); a rerun skips sections already judged. At most 3 Claude calls run at once,
Gemma one at a time. No temperature is set (each model's default). Prints counts only.

SPDX-License-Identifier: GPL-3.0-only
"""

import json
import os
import random
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "mobile", "keyboard", "tools"))
import evals  # noqa: E402

DATA = os.path.join(evals.ROOT, "llm-word-judge", "data")
PROMPT = open(os.path.join(HERE, "..", "..", "src-tauri", "src", "word_judge_prompt.md"), encoding="utf-8").read()

SCHEMA = {
    "type": "object",
    "properties": {
        "words": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "word": {"type": "string"},
                    "verdict": {"type": "string", "enum": ["typo", "misspelling", "new_word", "unsure"]},
                    "correct": {"type": "string"},
                },
                "required": ["word", "verdict", "correct"],
            },
        }
    },
    "required": ["words"],
}


def user_message(sec):
    text = "\n---\n".join(dict.fromkeys(sec["contexts"]))
    return f"Text:\n<<<\n{text}\n>>>\n\nWords: " + json.dumps(sec["words"], ensure_ascii=False)


def claude(model, sec):
    env = {k: v for k, v in os.environ.items() if not (k == "CLAUDECODE" or k.startswith("CLAUDE_CODE_"))}
    with tempfile.TemporaryDirectory() as cwd:
        t = time.time()
        p = subprocess.run(
            ["claude", "-p", "--output-format", "json", "--tools", "", "--strict-mcp-config",
             "--setting-sources", "", "--settings", '{"disableAllHooks":true}',
             "--no-session-persistence", "--disable-slash-commands",
             "--system-prompt", PROMPT, "--model", model, "--json-schema", json.dumps(SCHEMA)],
            input=user_message(sec), capture_output=True, text=True, cwd=cwd, env=env, timeout=180)
        ms = int((time.time() - t) * 1000)
    try:
        out = json.loads(p.stdout)
    except ValueError:
        return {"error": (p.stderr or p.stdout)[-300:], "ms": ms}
    ans = out.get("structured_output")
    if ans is None:
        try:
            ans = json.loads(out.get("result", ""))
        except ValueError:
            ans = None
    usage = out.get("usage", {})
    return {"answer": ans, "ms": ms, "api_ms": out.get("duration_api_ms"), "cost_usd": out.get("total_cost_usd"),
            "in_tokens": usage.get("input_tokens", 0) + usage.get("cache_read_input_tokens", 0) + usage.get("cache_creation_input_tokens", 0),
            "out_tokens": usage.get("output_tokens"), "model": list((out.get("modelUsage") or {}).keys()),
            "error": out.get("result") if out.get("is_error") else None}


def openai_chat(url, model, sec, key=None):
    body = {"model": model, "messages": [{"role": "system", "content": PROMPT},
                                         {"role": "user", "content": user_message(sec)}],
            "response_format": {"type": "json_schema", "json_schema": {"name": "verdicts", "schema": SCHEMA}}}
    req = urllib.request.Request(url, json.dumps(body).encode(), {"Content-Type": "application/json",
                                                                  **({"Authorization": f"Bearer {key}"} if key else {})})
    t = time.time()
    try:
        r = json.loads(urllib.request.urlopen(req, timeout=300).read())
    except Exception as e:  # noqa: BLE001
        return {"error": str(e)[:300], "ms": int((time.time() - t) * 1000)}
    ms = int((time.time() - t) * 1000)
    txt = r["choices"][0]["message"]["content"]
    try:
        ans = json.loads(txt)
    except ValueError:
        ans = None
    u = r.get("usage", {})
    return {"answer": ans, "ms": ms, "in_tokens": u.get("prompt_tokens"), "out_tokens": u.get("completion_tokens"),
            "cost_usd": 0.0, "model": [model], "error": None if ans else "unparsed"}


def main():
    which = sys.argv[1]
    limit = int(sys.argv[2]) if len(sys.argv) > 2 else None
    secs = [json.loads(l) for l in open(os.path.join(DATA, "sections.jsonl"), encoding="utf-8")]
    random.Random(7).shuffle(secs)  # the fixed order: a partial run is a random sample
    if limit:
        secs = secs[:limit]
    out_path = evals.runs("llm-word-judge", which.replace(":", "-").replace("/", "_") + ".jsonl")
    done = set()
    if os.path.exists(out_path):
        for l in open(out_path, encoding="utf-8"):
            d = json.loads(l)
            if not d.get("error") and d.get("answer"):
                done.add(d["section"])
    todo = [s for s in secs if s["section"] not in done]
    print(f"{which}: {len(todo)} sections to judge ({len(done)} done)", flush=True)

    if which.startswith("claude:"):
        fn, workers = (lambda s: claude(which.split(":", 1)[1], s)), 3
    elif which == "gemma":
        url = os.environ.get("GEMMA_URL", "http://127.0.0.1:8765/v1/chat/completions")
        fn, workers = (lambda s: openai_chat(url, "gemma", s, os.environ.get("GEMMA_KEY"))), 1
    elif which.startswith("ollama:"):
        fn, workers = (lambda s: openai_chat("http://127.0.0.1:11434/v1/chat/completions", which.split(":", 1)[1], s)), 1
    else:
        sys.exit("unknown judge " + which)

    lock = threading.Lock()
    n = [0, 0]

    def run(sec):
        r = fn(sec)
        r["section"] = sec["section"]
        r["words"] = sec["words"]
        with lock:
            with open(out_path, "a", encoding="utf-8") as f:
                f.write(json.dumps(r, ensure_ascii=False) + "\n")
            n[0] += 1
            n[1] += bool(r.get("error"))
            if n[0] % 25 == 0:
                print(f"  {n[0]}/{len(todo)} judged, {n[1]} errors", flush=True)

    with ThreadPoolExecutor(workers) as ex:
        list(ex.map(run, todo))
    print(f"{which}: done, {n[0]} judged, {n[1]} errors", flush=True)


if __name__ == "__main__":
    main()
