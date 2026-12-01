"""Blind judging of the ask eval's answers (private outputs, $SOKKI_EVALS/runs/ask-eval/judge-<name>/).

  make NAME RUN:ANSWERS [RUN:ANSWERS ...]   packets for judge agents: every answer of every listed
                                             file, shuffled, under a random key; key.json maps back
  score NAME                                 reads verdicts-*.json the judges wrote, prints per source

A packet item: the question, the reference answer and key facts, the answer to judge, and the text of
the passages it cites. The judge writes {"key", "verdict": correct|partial|wrong|abstain_ok|abstain_wrong,
"cites": full|partial|none|n/a, "invented": true|false, "why"}.
"""
import json, os, random, sys

EVALS = os.environ.get('SOKKI_EVALS', os.path.expanduser('~/sokki-evals'))
SET = os.path.join(EVALS, 'meeting-ask-private')
RUNS = os.path.join(EVALS, 'runs', 'ask-eval')
PER_PACKET = int(os.environ.get("PER_PACKET", "45"))


def load(p):
    with open(p) as f:
        return json.load(f)


def make(name, sources):
    qs = {q['id']: q for q in load(os.path.join(SET, 'data', 'questions.json'))}
    d = os.path.join(RUNS, 'judge-' + name)
    os.makedirs(d, exist_ok=True)
    items, key = [], {}
    rnd = random.Random(7)
    for src in sources:
        run, af = src.split(':')
        retr = {json.loads(l)['id']: json.loads(l) for l in open(os.path.join(RUNS, run, 'retrieval.jsonl'))}
        for l in open(os.path.join(RUNS, run, af)):
            a = json.loads(l)
            q = qs[a['id']]
            by_cite = {p['cite']: p for p in retr[a['id']]['passages']}
            cited = []
            for c in a.get('cited', []):
                p = by_cite.get(c)
                if p:
                    cited.append(f"{p.get('title')} · {(p.get('date') or '')[:10]} · {c} · {p.get('speaker') or ''}: "
                                 + ''.join(x['text'] for x in p['parts'])[:1200])
            k = '%08x' % rnd.getrandbits(32)
            key[k] = {'source': src, 'id': a['id']}
            items.append({'key': k, 'question': q['question'], 'discussed': bool(q['gold']),
                          'reference_answer': q['answer'], 'key_facts': q.get('key_facts', []),
                          'answer': a.get('answer', ''), 'said_found': a.get('found'), 'cited_passages': cited})
    rnd.shuffle(items)
    json.dump(key, open(os.path.join(d, 'key.json'), 'w'), indent=1)
    n = 0
    for i in range(0, len(items), PER_PACKET):
        n += 1
        json.dump(items[i:i + PER_PACKET], open(os.path.join(d, f'packet-{n}.json'), 'w'), ensure_ascii=False, indent=1)
    print(len(items), 'items in', n, 'packets ->', d)


def score(name):
    d = os.path.join(RUNS, 'judge-' + name)
    key = load(os.path.join(d, 'key.json'))
    qs = {q['id']: q for q in load(os.path.join(SET, 'data', 'questions.json'))}
    by = {}
    for f in sorted(os.listdir(d)):
        if f.startswith('verdicts-'):
            for v in load(os.path.join(d, f)):
                k = key.get(v['key'])
                if k:
                    by.setdefault(k['source'], []).append({**v, 'id': k['id'], 'cat': qs[k['id']]['category']})
    out = {}
    for src, vs in sorted(by.items()):
        ans = [v for v in vs if qs[v['id']]['gold']]
        no = [v for v in vs if not qs[v['id']]['gold']]
        pc = lambda xs, f: round(100 * sum(map(f, xs)) / len(xs), 1) if xs else None
        cats = {}
        for c in sorted({v['cat'] for v in ans}):
            cv = [v for v in ans if v['cat'] == c]
            cats[c] = {'n': len(cv), 'correct': pc(cv, lambda v: v['verdict'] == 'correct'),
                       'correct_or_partial': pc(cv, lambda v: v['verdict'] in ('correct', 'partial'))}
        out[src] = {'judged': len(vs), 'answerable': len(ans),
                    'correct': pc(ans, lambda v: v['verdict'] == 'correct'),
                    'partial': pc(ans, lambda v: v['verdict'] == 'partial'),
                    'wrong': pc(ans, lambda v: v['verdict'] == 'wrong'),
                    'said_not_found': pc(ans, lambda v: v['verdict'] == 'abstain_wrong'),
                    'invented': pc(vs, lambda v: bool(v.get('invented'))),
                    'cites_full': pc([v for v in ans if v.get('cites') not in (None, 'n/a')], lambda v: v['cites'] == 'full'),
                    'not_discussed_abstained': pc(no, lambda v: v['verdict'] == 'abstain_ok'),
                    'by_category': cats}
    json.dump(out, open(os.path.join(d, 'score.json'), 'w'), indent=1)
    print(json.dumps(out, indent=1, ensure_ascii=False))


if __name__ == '__main__':
    if sys.argv[1] == 'make': make(sys.argv[2], sys.argv[3:])
    elif sys.argv[1] == 'score': score(sys.argv[2])
    else: sys.exit(__doc__)
