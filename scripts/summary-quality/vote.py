"""Majority vote over several drafts of one meeting's notes (no model): the draft that agrees most with the
others is the base; its decisions and tasks stay only when another draft has them too (by cited lines and
words, and for a task the same owner), and a decision or task that all the other drafts have is added.
Points, title and TL;DR are the base's. Reads $R/drafts/<id>.<var>.<k>.json, writes $R/drafts/<id>.<var>vote.1.json.
usage: vote.py VAR [N]   (e.g. g-today 3)"""
import glob, json, os, re, sys

R = os.path.join(os.environ.get('SOKKI_EVALS', os.path.expanduser('~/sokki-evals')), 'runs', 'summary-quality')
WORD = re.compile(r'\w+', re.U)


def loads(s):
    return json.loads(s[s.find('{'): s.rfind('}') + 1])


def words(t):
    return {w[:5] for w in (x.lower() for x in WORD.findall(t)) if len(w) >= 4 or w.isdigit()}


def owner(o):
    return (o or '').strip().lower().split(' ')[0]


def items(d):
    out = []
    for kind in ('decisions', 'action_items'):
        for p in d.get(kind, []):
            p = p if isinstance(p, dict) else {'text': p}
            out.append({'kind': kind, 'p': p, 'w': words(p.get('text', '')), 'c': set(p.get('cites') or []),
                        'o': owner(p.get('owner')) if kind == 'action_items' else None})
    return out


def same(a, b):
    if a['kind'] == 'action_items' and b['kind'] == 'action_items' and a['o'] and b['o'] and a['o'] != b['o']:
        return False
    j = len(a['w'] & b['w']) / max(1, len(a['w'] | b['w']))
    near = any(abs(x - y) <= 1 for x in a['c'] for y in b['c'])
    return j >= 0.35 or (near and j >= 0.15)


def vote(drafts):
    its = [items(d) for d in drafts]
    sup = [[sum(any(same(i, j) for j in its[o]) for o in range(len(its)) if o != k) for i in its[k]] for k in range(len(its))]
    base = max(range(len(its)), key=lambda k: (sum(sup[k]), -k))
    need = 1 if len(its) <= 3 else len(its) // 2
    keep = [i for i, s in zip(its[base], sup[base]) if s >= need]
    added = []
    for k in range(len(its)):
        if k == base:
            continue
        for i, s in zip(its[k], sup[k]):
            others = [o for o in range(len(its)) if o != k]
            if s == len(others) and not any(same(i, x) for x in keep + added):
                added.append(i)
    d = dict(drafts[base])
    for kind in ('decisions', 'action_items'):
        d[kind] = [i['p'] for i in keep + added if i['kind'] == kind]
    return d, {'base': base + 1, 'dropped': len(its[base]) - len(keep), 'added': len(added)}


def main():
    var, n = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 3
    stats = open(f'{R}/stats.jsonl', 'a')
    for f in sorted(glob.glob(f'{R}/drafts/*.{var}.1.json')):
        mid = os.path.basename(f).split('.')[0]
        fs = [f'{R}/drafts/{mid}.{var}.{k}.json' for k in range(1, n + 1)]
        if not all(os.path.exists(x) for x in fs):
            print('missing drafts', mid); continue
        ds = [json.load(open(x)) for x in fs]
        d, info = vote([loads(x['reply']) for x in ds])
        secs = ds[0]['stats']['secs'] + sum(x['stats']['secs'] for x in ds[1:])
        json.dump({'reply': json.dumps(d, ensure_ascii=False), 'stats': {'secs': round(secs, 2)}, 'vote': info},
                  open(f'{R}/drafts/{mid}.{var}vote.1.json', 'w'), ensure_ascii=False)
        stats.write(json.dumps({'id': mid, 'variant': var + 'vote', 'run': 1, 'stats': {'secs': round(secs, 2)}, 'vote': info}) + '\n')
        print(mid, var + 'vote', info, round(secs, 1))


if __name__ == '__main__':
    main()
