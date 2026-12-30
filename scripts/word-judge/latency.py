#!/usr/bin/env python3
"""Part 2 of docs/research/word-judge-distill-2026-12.md: how fast can a small language model
pick the right word at the space bar? Scoring, not generating: the text before the word is
already in the model's cache (it was read while the user typed), so at the space only the
2-10 candidates run, side by side in one batch, a few tokens each.

    latency.py <model> [N]     # heavy (build-slot): N real words with candidates (default 300)

Measures per word, on this Mac:
  step      the time a key adds to the cache while typing (2-3 tokens, one sequence)
  score     at the space: the cached text copied for every candidate, the candidates' tokens
            through the model, the word-end probability: the time a fix would wait for
  prefill   reading the text before the word (up to 400 characters, its last 3 tokens left to
            "step") from nothing: when the field changes, once
Words come from runs/word-judge-distill/items-*.jsonl (rescore.py prep), the private sets; only
times are printed. SPDX-License-Identifier: GPL-3.0-only
"""

import json
import os
import random
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import rescore as R  # noqa: E402


def main():
    import mlx.core as mx
    from mlx_lm.models.cache import make_prompt_cache

    model_id = sys.argv[1]
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 300
    sc = R.Scorer(model_id)
    m, tok = sc.model, sc.tok
    items = []
    for name in ("maintainer", "typing-truth"):
        items += [it for it in map(json.loads, open(R.out(f"items-{name}.jsonl"))) if len(it["cands"]) > 1]
    random.Random(1225).shuffle(items)
    items = items[:n]
    res = {"step": [], "score": [], "prefill": [], "k": []}

    def rep(s, k):
        if s is None or isinstance(s, (int, float)):
            return s
        if isinstance(s, (list, tuple)):
            return type(s)(rep(x, k) for x in s)
        return mx.repeat(s, k, axis=0)

    def batched(cache, k):
        for c in cache:
            c.state = rep(c.state, k)
        return cache

    for i, it in enumerate(items):
        ctx = sc.context(it["left"])  # the text before the word, as rescore.py reads it
        cands = [c[0] for c in it["cands"]]
        # prefill: the text before the word from nothing, but its last 3 tokens (timed as "step")
        cache = make_prompt_cache(m)
        t = time.perf_counter()
        y = m(mx.array([ctx[:-3] or ctx]), cache=cache)
        mx.eval(y)
        res["prefill"].append(time.perf_counter() - t)
        # step: the last 3 tokens added to the cache, as keys come in
        if len(ctx) > 3:
            t = time.perf_counter()
            y = m(mx.array([ctx[-3:]]), cache=cache)
            mx.eval(y)
            res["step"].append(time.perf_counter() - t)
        # score: every candidate on a copy of the cached text, one batch
        t = time.perf_counter()
        seqs = [tok.encode(it["sep"] + c, add_special_tokens=False) for c in cands]
        L = max(len(s) for s in seqs)
        x = mx.array([s + [0] * (L - len(s)) for s in seqs])
        bc = batched(cache, len(seqs))
        logits = m(x, cache=bc).astype(mx.float32)
        lp = logits - mx.logsumexp(logits, axis=-1, keepdims=True)
        first = (y[0, -1].astype(mx.float32) - mx.logsumexp(y[0, -1].astype(mx.float32)))
        tot = []
        for b, s in enumerate(seqs):
            v = first[s[0]] + (lp[b, mx.arange(0, len(s) - 1), mx.array(s[1:])].sum() if len(s) > 1 else 0)
            tot.append(v + mx.logsumexp(lp[b, len(s) - 1, sc.ends]))
        mx.eval(tot)
        res["score"].append(time.perf_counter() - t)
        res["k"].append(len(seqs))
        mx.clear_cache()
    out = {}
    for k in ("prefill", "step", "score"):
        v = sorted(res[k][5:] if len(res[k]) > 10 else res[k])  # the first few warm the model up
        if not v:
            continue
        out[k] = {"median_ms": round(1000 * v[len(v) // 2], 1), "p90_ms": round(1000 * v[int(0.9 * len(v))], 1),
                  "max_ms": round(1000 * v[-1], 1)}
    if res["k"]:
        out["candidates per word (median)"] = sorted(res["k"])[len(res["k"]) // 2]
    out["peak memory GB"] = round(mx.get_peak_memory() / 1e9, 2)
    out["model"] = model_id
    out["words"] = len(items)
    print(json.dumps(out, indent=1))
    with open(R.out(f"latency-{model_id.split('/')[-1]}.json"), "w") as f:
        json.dump(out, f, indent=1)


if __name__ == "__main__":
    main()
