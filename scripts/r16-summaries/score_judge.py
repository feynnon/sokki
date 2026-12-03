"""Numbers from the judges' verdicts: score and error counts per variant (numbers only, no text).
R16 errors = detail_moved + done_as_open + wrong_owner + unclear_as_fact (the four kinds KNOWN_ISSUES R16 names).
usage: score_judge.py [SUFFIX]   (reads $R/judge/*.verdict<SUFFIX>.json and key.json)"""
import collections, glob, json, os, statistics, sys

R = os.path.join(os.environ.get('SOKKI_EVALS', os.path.expanduser('~/sokki-evals')), 'runs', 'r16-summaries')
R16 = ('detail_moved', 'done_as_open', 'wrong_owner', 'unclear_as_fact')
suffix = sys.argv[1] if len(sys.argv) > 1 else ''
J = f'{R}/' + os.environ.get('JUDGE_DIR', 'judge')
key = json.load(open(f'{J}/key.json'))
score = collections.defaultdict(list)
errs = collections.defaultdict(collections.Counter)
miss = collections.defaultdict(int)
per = collections.defaultdict(dict)
for p in sorted(glob.glob(f'{J}/*.verdict{suffix}.json')):
    pk = os.path.basename(p).split('.verdict')[0]
    v = json.load(open(p))
    for letter, res in v.items():
        var = key[pk][letter]
        score[var].append(res['score'])
        per[pk][var] = res['score']
        miss[var] += res.get('missing', 0)
        for e in res.get('errors', []):
            errs[var][e.get('type', 'other_wrong')] += 1
order = sorted(score, key=lambda v: -statistics.mean(score[v]))
print(f'{"variant":12} n  score  R16  moved done owner unclear invented other missing')
for v in order:
    e = errs[v]
    print(f'{v:12} {len(score[v])} {statistics.mean(score[v]):5.2f} {sum(e[k] for k in R16):4} '
          f'{e["detail_moved"]:5} {e["done_as_open"]:4} {e["wrong_owner"]:5} {e["unclear_as_fact"]:7} '
          f'{e["invented"]:8} {e["other_wrong"]:5} {miss[v]:7}')
print()
for pk in sorted(per):
    print(pk, ' '.join(f'{v}={s}' for v, s in sorted(per[pk].items())))
