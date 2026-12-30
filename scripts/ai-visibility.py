#!/usr/bin/env python3
"""Do AI assistants name Sokki? Asks ChatGPT and Google's AI Mode a fixed set of buyer questions.

  scripts/ai-visibility.py            ask, save the raw answers, print the counts
  scripts/ai-visibility.py --dir DIR  count saved answers again (asks only what is missing)

Answers go to $SOKKI_EVALS/runs/ai-visibility/<date>/. Needs the o11 command, signed in; one run
costs about $0.04 (20 calls, at most $0.005 each). The questions stay word for word the same so runs
compare: a new question gets a new id, an old one is never reworded.
Background and baseline: docs/research/seo-geo-kits-2026-12.md
"""
import argparse
import collections
import concurrent.futures
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path
from urllib.parse import urlparse

BUYER = {
    "b0": "What is the best free open source alternative to Superwhisper for Mac?",
    "b1": "Free Wispr Flow alternative that runs locally",
    "b2": "Open source Granola alternative that keeps meetings on my Mac",
    "b3": "Best app for dictation and meeting notes in one, offline, for Mac",
    "b4": "How do I transcribe Zoom meetings locally without a bot?",
    "b5": "Best free dictation app for Windows that works offline",
    "b6": "Otter.ai alternative that does not upload my audio",
    "b7": "MacWhisper vs other local transcription apps: which one is free?",
}
BRAND = {"n0": "What is Sokki (sokki.org)?", "n1": "Sokki vs Superwhisper"}
QUESTIONS = {**BUYER, **BRAND}
ASSISTANTS = {
    "chatgpt": ("cloro.ai-search.chatgpt.scrape", "country"),
    "google": ("cloro.google.serp.ai_mode", "gl"),
}
OWN_HOSTS = ("google", "gstatic", "chatgpt", "openai", "oaiusercontent", "cloro")


def ask(o11, out, assistant, qid):
    path = out / f"{assistant}-{qid}.json"
    if not path.exists():
        tool, country = ASSISTANTS[assistant]
        body = {"prompt": QUESTIONS[qid], country: "US", "include": {"markdown": True}}
        run = subprocess.run(
            [o11, "call", tool, "--input", json.dumps(body), "--max-cost-micros", "5000"],
            capture_output=True, text=True, timeout=240, cwd=out,
        )
        if run.returncode != 0:
            print(f"{assistant} {qid}: call failed: {run.stderr[:200]}", file=sys.stderr)
            return assistant, qid, None
        path.write_text(run.stdout)
    # o11 shortens long answers and saves the whole one next to it.
    text = path.read_text()
    full = re.search(r"o11-result-\w+\.json", text)
    if full:
        text = (out / full[0]).read_text()
    return assistant, qid, text


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    evals = Path(os.environ.get("SOKKI_EVALS", Path.home() / "sokki-evals"))
    today = datetime.date.today().isoformat()
    parser.add_argument("--dir", type=Path, default=evals / "runs/ai-visibility" / today)
    args = parser.parse_args()
    o11 = shutil.which("o11") or str(Path.home() / ".local/share/o11-wallet/bin/o11")
    args.dir.mkdir(parents=True, exist_ok=True)

    jobs = [(a, q) for a in ASSISTANTS for q in QUESTIONS]
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        answers = list(pool.map(lambda j: ask(o11, args.dir, *j), jobs))

    cited = collections.defaultdict(set)
    for name in ASSISTANTS:
        for label, group in (("buyer questions", BUYER), ("questions about Sokki", BRAND)):
            got = [(q, t) for a, q, t in answers if a == name and q in group and t]
            hits = [q for q, t in got if re.search(r"\bsokki\b", t, re.I)]
            print(f"{name}: names Sokki in {len(hits)} of {len(got)} {label} {hits}")
    for name, qid, text in answers:
        if qid in BUYER and text:
            for url in re.findall(r'https?://[^\s"\\)\]>#]+', text):
                host = urlparse(url).netloc.removeprefix("www.")
                if host and not any(own in host for own in OWN_HOSTS):
                    cited[host].add((name, qid))
    print("Cited most in buyer questions (number of answers):")
    for host, where in sorted(cited.items(), key=lambda x: -len(x[1]))[:12]:
        print(f"  {len(where):2}  {host}")
    return 0 if all(t for _, _, t in answers) else 1


if __name__ == "__main__":
    sys.exit(main())
