#!/usr/bin/env python3
"""Step 1 of docs/research/word-judge-distill-2026-12.md: teach a small open model to judge
flagged words the way Claude Opus does (distillation), with LoRA on this Mac (mlx-lm).

One command does everything (a heavy job: run it through build-slot):

    ~/.local/bin/build-slot submit --priority low --name "word judge: LoRA" -- \\
        scripts/word-judge/distill.py all mlx-community/Qwen3.5-0.8B-MLX-bf16

Steps (each also on its own):
    distill.py data                      # the examples, split into two halves A and B
    distill.py train <model> <fold>      # LoRA on one half's examples (fold A or B)
    distill.py judge <model> <fold>      # the trained model scores the OTHER half
    distill.py finish <run>              # thresholds from the validation tenth, verdicts for score.py
    distill.py base  <model>             # the same model without training, for comparison
    then: scripts/word-judge/score.py <run name>   (the run name is printed)

Why two halves: a model may only be graded on words it never saw in training. The flagged
paragraphs are split in two by a hash of their id; the model trained on half A judges half B
and the one trained on B judges A. So every labelled word gets a verdict from a model that
never saw it or its paragraph, and all 542 of Robin's labelled words count.

The teacher: Claude Opus's verdicts of 30 Nov 2026 (runs/llm-word-judge/claude-opus.jsonl,
every one of the 1,564 flagged words). The model learns Opus's answers, not Robin's labels;
the grade is against Robin's labels (score.py), as for Claude.

Data (private) stays in $SOKKI_EVALS: examples and adapters (the trained LoRA weights) under
runs/word-judge-distill/, the verdicts in runs/llm-word-judge/<run>.jsonl. Prints counts only.
Env: ITERS (default 600), RANK (16), LAYERS (16), LR (1e-4), BATCH (4).
SPDX-License-Identifier: GPL-3.0-only
"""

import hashlib
import json
import os
import random
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "mobile", "keyboard", "tools"))
import evals  # noqa: E402

DATA = os.path.join(evals.ROOT, "llm-word-judge", "data")
TEACHER = os.path.join(evals.ROOT, "runs", "llm-word-judge", "claude-opus.jsonl")
PY = sys.executable


def out(*p):
    return evals.runs("word-judge-distill", *p)


def half(section):
    return "A" if int(hashlib.sha1(section.encode()).hexdigest(), 16) % 2 == 0 else "B"


def tag(model):
    return model.split("/")[-1].lower()


def prompt(item):
    """What the small model reads: the paragraph with the word marked, and the Mac spell
    checker's suggestions (a small model fixes better with them: Gemma, 3 Dec 2026)."""
    ctx, w = item["context"], item["word"]
    # the last place the word stands on its own (not inside another word)
    at = [m.start() for m in re.finditer(r"(?<!\w)" + re.escape(w) + r"(?!\w)", ctx)]
    # next to a digit or _ (3x) no whole-word match: the last place it occurs at all
    i = at[-1] if at else ctx.rfind(w)
    if i < 0:
        return None  # the word isn't in its paragraph (another normalisation): left out
    marked = ctx[:i] + "«" + w + "»" + ctx[i + len(w):]
    sug = ", ".join(item.get("guesses", [])[:5]) or "none"
    return ("Someone typed this text. Is the word in «» a typo, a misspelling, or a real word "
            "(a name, a new or rare word, slang, a word from another language, a chat form)?\n\n"
            f"Text: {marked}\n\nSpell checker suggestions: {sug}\n\n"
            "Answer with one line: \"typo: <the word they meant>\", \"misspelling: <the right "
            "spelling>\", \"new word: <the word as it should be written>\" or \"unsure\".")


def answer(v):
    verdict, correct = v.get("verdict"), (v.get("correct") or "").strip()
    if verdict in ("typo", "misspelling"):
        return f"{verdict}: {correct}"
    if verdict == "new_word":
        return f"new word: {correct}"
    return "unsure"


def load_items():
    items = [json.loads(line) for line in open(os.path.join(DATA, "items.jsonl"), encoding="utf-8")]
    ok = [it for it in items if prompt(it) is not None]
    if len(ok) < len(items):
        print(f"{len(items) - len(ok)} words left out: not found in their paragraph", flush=True)
    return ok


def teacher():
    got = {}
    for line in open(TEACHER, encoding="utf-8"):
        d = json.loads(line)
        for v in (d.get("answer") or {}).get("words", []):
            if isinstance(v, dict) and v.get("word") in d["words"]:
                got[d["section"], v["word"]] = v
    return got


def key(it):
    return it["section"], it["word"]


def data():
    items, opus = load_items(), teacher()
    for fold in "AB":
        d = out(f"data-{fold}")
        os.makedirs(d, exist_ok=True)
        ex = [{"prompt": prompt(it), "completion": answer(opus[key(it)]), "word": it["word"],
               "section": it["section"]}
              for it in items if half(it["section"]) == fold and key(it) in opus]
        random.Random(1225).shuffle(ex)
        nv = min(max(20, len(ex) // 10), len(ex) // 2)  # a tenth to watch the loss on, never trained on
        if len(ex) - nv < 1:
            sys.exit(f"half {fold}: {len(ex)} examples, too few to train on")
        for name, part in (("valid", ex[:nv]), ("train", ex[nv:])):
            with open(os.path.join(d, f"{name}.jsonl"), "w", encoding="utf-8") as f:
                for e in part:
                    f.write(json.dumps(e, ensure_ascii=False) + "\n")
        print(f"half {fold}: {len(ex) - nv} training examples, {nv} to validate", flush=True)


def train(model, fold):
    adapters = out(f"adapters-{tag(model)}-{fold}")
    cfg = {
        "model": model, "train": True, "fine_tune_type": "lora", "data": out(f"data-{fold}"),
        "adapter_path": adapters, "mask_prompt": True, "batch_size": int(os.environ.get("BATCH", 4)),
        "iters": int(os.environ.get("ITERS", 600)), "learning_rate": float(os.environ.get("LR", 1e-4)),
        "num_layers": int(os.environ.get("LAYERS", 16)), "steps_per_report": 50, "steps_per_eval": 100,
        "val_batches": -1, "save_every": 1000, "grad_checkpoint": True, "max_seq_length": 512, "seed": 1225,
        "lora_parameters": {"rank": int(os.environ.get("RANK", 16)), "scale": 20.0, "dropout": 0.05,
                            "keys": ["self_attn.q_proj", "self_attn.k_proj", "self_attn.v_proj",
                                     "self_attn.o_proj", "mlp.gate_proj", "mlp.up_proj", "mlp.down_proj"]},
    }
    path = out(f"lora-{tag(model)}-{fold}.yaml")
    with open(path, "w") as f:
        json.dump(cfg, f, indent=1)  # JSON is YAML
    t = time.time()
    subprocess.run([PY, "-m", "mlx_lm", "lora", "-c", path], check=True)
    print(f"trained {tag(model)} on half {fold} in {time.time() - t:.0f} s", flush=True)


CLASSES = [("typo", "typo:"), ("misspelling", "misspelling:"), ("new_word", "new word:"), ("unsure", "unsure")]


def judge(model, fold, adapters=True):
    """The model's verdicts on the half it did NOT train on (and on its own validation tenth,
    to set the thresholds), as scores, not free text: for each word the log-probability of each
    of the four answers' first words ("typo:", "misspelling:", "new word:", "unsure"), and the
    word it would write after "typo:" and after "new word:" (greedy). Scoring, not sampling,
    because a small model's likeliest first word is nearly always "typo" (its most common
    answer); the scores let a threshold, set on data it never trained on, decide instead."""
    import mlx.core as mx
    from mlx_lm import generate, load

    mx.set_cache_limit(512 * 1024 * 1024)
    ad = out(f"adapters-{tag(model)}-{fold}") if adapters else None
    m, tok = load(model, adapter_path=ad)
    test = "B" if fold == "A" else "A"
    run = f"{tag(model)}-{'lora' if adapters else 'base'}"
    items = load_items()
    valid = {key(json.loads(line)) for line in open(out(f"data-{fold}", "valid.jsonl"), encoding="utf-8")}
    todo = [(it, "test") for it in items if half(it["section"]) == test] + \
           [(it, "valid") for it in items if half(it["section"]) == fold and key(it) in valid]
    kw = {"enable_thinking": False} if "qwen" in model.lower() else {}
    times = []
    with open(out(f"raw-{run}-{fold}.jsonl"), "w", encoding="utf-8") as f:
        for it, part in todo:
            p = tok.apply_chat_template([{"role": "user", "content": prompt(it)}], add_generation_prompt=True, **kw)
            t = time.time()
            seqs = [p + tok.encode(c, add_special_tokens=False) for _, c in CLASSES]
            L = max(len(x) for x in seqs)
            logits = m(mx.array([x + [0] * (L - len(x)) for x in seqs])).astype(mx.float32)
            lp = logits - mx.logsumexp(logits, axis=-1, keepdims=True)
            scores = []
            for b, x in enumerate(seqs):
                scores.append(lp[b, mx.arange(len(p) - 1, len(x) - 1), mx.array(x[len(p):])].sum().item())
            ms_score = (time.time() - t) * 1000
            fix = generate(m, tok, p + tok.encode("typo:", add_special_tokens=False), max_tokens=12)  # greedy, mlx-lm's default
            new = generate(m, tok, p + tok.encode("new word:", add_special_tokens=False), max_tokens=12)
            ms_all = (time.time() - t) * 1000
            times.append((ms_score, ms_all))
            f.write(json.dumps({"word": it["word"], "section": it["section"], "part": part, "scores": scores,
                                "fix": fix.strip().split("\n")[0].strip(), "new": new.strip().split("\n")[0].strip(),
                                "ms_score": round(ms_score, 1), "ms": round(ms_all, 1)}, ensure_ascii=False) + "\n")
            mx.clear_cache()
    s1 = sorted(t[0] for t in times)
    s2 = sorted(t[1] for t in times)
    print(f"{run}: half {test} judged ({len(todo)} words with the validation tenth); per word: scoring median "
          f"{s1[len(s1) // 2]:.0f} ms, with both fixes written {s2[len(s2) // 2]:.0f} ms; peak memory "
          f"{mx.get_peak_memory() / 1e9:.1f} GB", flush=True)
    return run


def decide(r, bias):
    s = [x + b for x, b in zip(r["scores"], bias)]
    k = max(range(4), key=lambda i: s[i])
    verdict = CLASSES[k][0]
    correct = r["fix"] if verdict in ("typo", "misspelling") else r["new"] if verdict == "new_word" else ""
    return {"word": r["word"], "verdict": verdict, "correct": correct}


def finish(run):
    """Thresholds from each fold's validation tenth against Opus's verdicts, then the test half's
    verdicts into runs/llm-word-judge/<run>.jsonl for score.py. A harmful fix (Opus: a word,
    the model: a fix) counts 3 times, as in rescore.py; a typo learnt as a word (Opus: a fix,
    the model: a new word) and a wrong fix once."""
    opus = teacher()
    grid = [(0.0, 0.0, bn, bu) for bn in [x / 2 for x in range(-4, 25)] for bu in [x / 2 for x in range(-4, 13)]]
    fresh(run)
    by_sec = {}
    for fold in "AB":
        rows = [json.loads(line) for line in open(out(f"raw-{run}-{fold}.jsonl"), encoding="utf-8")]
        val = [r for r in rows if r["part"] == "valid" and key(r) in opus]

        def gain(bias):
            g = 0
            for r in val:
                v, o = decide(r, bias), opus[key(r)]
                fix_v, fix_o = v["verdict"] in ("typo", "misspelling"), o["verdict"] in ("typo", "misspelling")
                if fix_v and o["verdict"] == "new_word":
                    g -= 3
                elif fix_v and fix_o:
                    g += (v["correct"].lower() == (o.get("correct") or "").lower()) - (v["correct"].lower() != (o.get("correct") or "").lower())
                elif v["verdict"] == "new_word" and fix_o:
                    g -= 1  # a typo learnt as a word: as bad as a wrong fix
                elif v["verdict"] == o["verdict"]:
                    g += 1
            return g
        # ties go to the smallest biases (the grid starts at the negative ones)
        bias = max(grid, key=lambda b: (gain(b), -abs(b[2]) - abs(b[3])))
        print(f"{run} {fold}: thresholds from {len(val)} validation words: new word +{bias[2]}, unsure +{bias[3]}")
        for r in rows:
            if r["part"] != "test":
                continue
            s = by_sec.setdefault(r["section"], {"section": r["section"], "words": [], "answer": {"words": []},
                                                  "ms": 0, "cost_usd": 0.0, "in_tokens": 0, "out_tokens": 0})
            s["words"].append(r["word"])
            s["answer"]["words"].append(decide(r, bias))
            s["ms"] += int(r.get("ms", r["ms_score"]))  # scoring and both fixes written
    with open(evals.runs("llm-word-judge", run + ".jsonl"), "w", encoding="utf-8") as f:
        for s in by_sec.values():
            f.write(json.dumps(s, ensure_ascii=False) + "\n")


def fresh(run):
    p = evals.runs("llm-word-judge", run + ".jsonl")
    if os.path.exists(p):
        os.remove(p)


def main():
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "data":
        data()
    elif cmd == "train":
        train(sys.argv[2], sys.argv[3])
    elif cmd == "judge":
        judge(sys.argv[2], sys.argv[3])
    elif cmd == "base":
        data()  # the validation tenths set the thresholds
        for fold in "AB":
            run = judge(sys.argv[2], fold, adapters=False)
        finish(run)
    elif cmd == "finish":
        finish(sys.argv[2])
    elif cmd == "all":
        model = sys.argv[2]
        data()
        for fold in "AB":
            train(model, fold)
            run = judge(model, fold)
        finish(run)
        subprocess.run([PY, os.path.join(HERE, "score.py"), run], check=True)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
