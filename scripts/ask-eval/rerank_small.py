"""Small cross-encoders on the top k of a search_lab2 dump, with latency (CPU and Apple GPU).

  rerank_small.py DUMP.json NAME MODEL_ID [K]   -> $SOKKI_EVALS/runs/search-lab/rr-NAME.json (scores) + .timing.json
Runs in its own venv (torch + sentence-transformers, Python 3.12): ~/sokki-evals/.venv-rr.
"""
import json, os, sys, time
from sentence_transformers import CrossEncoder

OUT = os.path.join(os.environ.get('SOKKI_EVALS', os.path.expanduser('~/sokki-evals')), 'runs', 'search-lab')
dump, name, mid = sys.argv[1:4]
k = int(sys.argv[4]) if len(sys.argv) > 4 else 10
d = json.load(open(dump))
res, timing = {}, {}
for dev in ('cpu', 'mps'):
    m = CrossEncoder(mid, device=dev, max_length=256)
    m.predict([('warm up', 'warm up')] * k)
    ts = []
    for qid, x in d.items():
        pairs = [(x['q'], t) for _, t in x['c'][:k]]
        t0 = time.perf_counter()
        sc = m.predict(pairs, batch_size=k)
        ts.append((time.perf_counter() - t0) * 1000)
        res[qid] = {str(i): float(s) for (i, _), s in zip(x['c'][:k], sc)}
    ts.sort()
    timing[dev] = {'p50_ms': round(ts[len(ts) // 2], 1), 'p90_ms': round(ts[int(len(ts) * 0.9)], 1), 'k': k}
json.dump(res, open(os.path.join(OUT, f'rr-{name}.json'), 'w'))
json.dump(timing, open(os.path.join(OUT, f'rr-{name}.timing.json'), 'w'))
print(name, timing)
