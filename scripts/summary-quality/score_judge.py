"""Numbers from the judges' verdicts per variant (numbers only, no text): score, readable, R16 errors per
summary (detail_moved + done_as_open + wrong_owner + unclear_as_fact), all errors, left out.
Variants are pooled over runs (".1", ".2" stripped). usage: score_judge.py [JUDGE_DIR]"""
import collections, glob, json, os, statistics, sys

R = os.path.join(os.environ.get('SOKKI_EVALS', os.path.expanduser('~/sokki-evals')), 'runs', 'summary-quality')
R16 = ('detail_moved', 'done_as_open', 'wrong_owner', 'unclear_as_fact')
J = f'{R}/' + (sys.argv[1] if len(sys.argv) > 1 else 'judge')
key = json.load(open(f'{J}/key.json'))
rows = collections.defaultdict(lambda: {'n': 0, 'score': [], 'read': [], 'err': collections.Counter(), 'miss': 0})
per = collections.defaultdict(lambda: collections.defaultdict(list))
for p in sorted(glob.glob(f'{J}/*.verdict.json')):
    pk = os.path.basename(p).split('.verdict')[0]
    for letter, res in json.load(open(p)).items():
        var = key[pk][letter].rsplit('.', 1)[0]
        r = rows[var]
        r['n'] += 1; r['score'].append(res['score']); r['read'].append(res.get('readable', 0)); r['miss'] += res.get('missing', 0)
        for e in res.get('errors', []):
            r['err'][e.get('type', 'other_wrong')] += 1
        per[pk.split('.')[0]][var].append(sum(1 for e in res.get('errors', []) if e.get('type') in R16))
m = statistics.mean
print(f'{"variant":28} n  score read  R16/s  all/s  miss/s  moved done owner unclear invent other')
for v in sorted(rows, key=lambda v: -m(rows[v]['score'])):
    r = rows[v]; e = r['err']; n = r['n']
    print(f'{v:28} {n:2} {m(r["score"]):5.2f} {m(r["read"]):4.2f} {sum(e[k] for k in R16)/n:6.2f} {sum(e.values())/n:6.2f} {r["miss"]/n:6.2f}  '
          f'{e["detail_moved"]:5} {e["done_as_open"]:4} {e["wrong_owner"]:5} {e["unclear_as_fact"]:7} {e["invented"]:6} {e["other_wrong"]:5}')
print('\nR16 errors per meeting (sum over rated summaries):')
for mid in sorted(per):
    print(mid, ' '.join(f'{v}={sum(x)}/{len(x)}' for v, x in sorted(per[mid].items())))
