"""Search lab: try index units, lexical and dense search, fusion and reranking on the ask eval, offline.

  embed MODEL UNITS        embeddings of every unit and question, cached (needs a llama-server --embedding on $PORT)
  rerank-scores MODEL CFG  reranker scores for CFG's top 50 per question, cached (needs llama-server --reranking)
  eval CFG [CFG ...]       recall numbers per config, dev and held-out test split

A config is a comma list, e.g. "units=win600,ctx=1,lex=1,dense=gemma,wdense=1,rerank=bge"; see CONFIG below.
Data: $SOKKI_EVALS/meeting-ask-private (private). Caches and results: $SOKKI_EVALS/runs/search-lab/.
"""
import hashlib, json, os, re, sqlite3, sys, time, urllib.request
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ask_eval as A

OUT = os.path.join(A.EVALS, 'runs', 'search-lab')
os.makedirs(OUT, exist_ok=True)
PORT = int(os.environ.get('PORT', '18151'))

# ------------------------------------------------------------- data
CORPUS = A.load(os.path.join(A.SET, 'data', 'corpus.json'))
QUESTIONS = A.load(os.path.join(A.SET, 'data', 'questions.json'))


def split(qid):
    """A fixed third held out as test: tuning only ever looks at dev."""
    return 'test' if int(hashlib.md5(qid.encode()).hexdigest(), 16) % 3 == 0 else 'dev'


SENT = re.compile(r'(?<=[.!?…])\s+')


def units(kind):
    """kind: 'turn' (one turn each) or 'win<N>' (long turns cut at sentences into pieces of <= N chars,
    short consecutive turns merged up to N/3 chars). Each unit: text with speakers, the segs it covers."""
    out = []
    for m in CORPUS:
        meta = {'ref': m['ref'], 'title': m['title'] or '', 'date': (m['started_at'] or '')[:10],
                'started_at': m['started_at']}
        if kind == 'turn':
            for t in m['turns']:
                out.append({**meta, 'segs': [t['seg']], 'start_ms': t['start_ms'], 'speakers': [t['speaker'] or ''],
                            'text': f"{t['speaker'] or ''}: {t['text']}"})
            continue
        n = int(kind[3:])
        pieces = []  # (seg, start_ms, speaker, text) with long turns split
        for t in m['turns']:
            sents = [s for s in SENT.split(t['text']) if s.strip()]
            buf = ''
            for s in sents:
                if buf and len(buf) + len(s) + 1 > n:
                    pieces.append((t['seg'], t['start_ms'], t['speaker'] or '', buf))
                    buf = s
                else:
                    buf = (buf + ' ' + s).strip()
            if buf:
                pieces.append((t['seg'], t['start_ms'], t['speaker'] or '', buf))
        cur = None
        for seg, ms, sp, text in pieces:
            line = f'{sp}: {text}'
            if cur and len(cur['text']) + len(line) <= n and len(cur['text']) < n // 3:
                cur['text'] += '\n' + line
                if seg not in cur['segs']:
                    cur['segs'].append(seg)
                if sp not in cur['speakers']:
                    cur['speakers'].append(sp)
            else:
                if cur:
                    out.append(cur)
                cur = {**meta, 'segs': [seg], 'start_ms': ms, 'speakers': [sp], 'text': line}
        if cur:
            out.append(cur)
    return out


def ctx_line(u):
    return f"{u['title']} · {u['date']} · {', '.join(s for s in u['speakers'] if s)}"


# ------------------------------------------------------------- lexical (as crates/sokki-index does it)
def terms(q):
    return [t.lower() for t in re.split(r'[^\w]+', q) if len(t) > 1]


class Lexical:
    def __init__(self, us, ctx, cov='count'):
        self.db = sqlite3.connect(':memory:')
        self.db.execute("create virtual table w using fts5(t, tokenize='unicode61 remove_diacritics 2')")
        self.db.execute("create virtual table g using fts5(t, tokenize='trigram')")
        for i, u in enumerate(us):
            t = (ctx_line(u) + '\n' if ctx else '') + u['text']
            self.db.execute('insert into w(rowid, t) values (?, ?)', (i, t))
            self.db.execute('insert into g(rowid, t) values (?, ?)', (i, t))
        self.us, self.ctx, self.cov = us, ctx, cov
        self.texts = [A.norm(u['text'] + ' ' + ' '.join(u['speakers'])) for u in us]
        self.N = len(us)
        self.df_cache = {}

    def idf(self, t):
        if t not in self.df_cache:
            df = sum(1 for x in self.texts if t in x)
            self.df_cache[t] = np.log((self.N + 1) / (df + 1))
        return self.df_cache[t]

    def search(self, q, limit=500, rerank=True):
        ts = sorted(set(terms(q)))
        lists = []
        if ts:
            fq = ' OR '.join(f'"{t}"*' for t in ts)
            lists.append([r[0] for r in self.db.execute('select rowid from w where w match ? order by rank limit ?', (fq, limit))])
        tg = [t for t in ts if len(t) >= 3]
        if tg:
            fq = ' OR '.join(f'"{t}"' for t in tg)
            lists.append([r[0] for r in self.db.execute('select rowid from g where g match ? order by rank limit ?', (fq, limit))])
        ids = rrf(lists)
        if rerank and len(ts) > 1:
            def found(i):
                text = self.texts[i]
                if self.cov == 'idf':
                    return sum(self.idf(A.norm(t)) for t in ts if A.norm(t) in text)
                return sum(A.norm(t) in text for t in ts) + (len(ts) if len(q) > 3 and A.norm(q.strip()) in text else 0)
            head = ids[:400]
            order = {i: r for r, i in enumerate(head)}
            head.sort(key=lambda i: (-found(i), order[i]))
            ids = head + ids[400:]
        return ids


def rrf(lists, weights=None, k=60):
    score = {}
    for li, lst in enumerate(lists):
        w = 1.0 if weights is None else weights[li]
        for r, i in enumerate(lst):
            score[i] = score.get(i, 0) + w / (k + r + 1)
    return sorted(score, key=lambda i: -score[i])


# ------------------------------------------------------------- dense
MODELS = {
    'gemma': {'file': 'embeddinggemma-300M-Q8_0.gguf', 'pooling': None,
              'q': 'task: search result | query: {q}', 'd': 'title: {title} | text: {text}'},
    'qwen': {'file': 'Qwen3-Embedding-0.6B-Q8_0.gguf', 'pooling': 'last',
             'q': 'Instruct: Given a question about the user\'s past meetings, retrieve the transcript passage that answers it\nQuery:{q}',
             'd': '{text}'},
}


def embed_texts(texts, batch=16):
    vecs = []
    for i in range(0, len(texts), batch):
        body = json.dumps({'input': texts[i:i + batch], 'model': 'x'}).encode()
        req = urllib.request.Request(f'http://127.0.0.1:{PORT}/v1/embeddings', data=body, headers={'Content-Type': 'application/json'})
        with urllib.request.urlopen(req, timeout=600) as r:
            d = json.loads(r.read())
        vecs += [x['embedding'] for x in sorted(d['data'], key=lambda x: x['index'])]
    v = np.array(vecs, dtype=np.float32)
    return v / np.linalg.norm(v, axis=1, keepdims=True)


def cache(model, kind, ctx):
    return os.path.join(OUT, f'emb-{model}-{kind}-ctx{int(ctx)}.npz')


def embed(model, kind):
    m = MODELS[model]
    us = units(kind)
    for ctx in (0, 1):
        p = cache(model, kind, ctx)
        if os.path.exists(p):
            continue
        docs = [m['d'].format(title=(ctx_line(u) if ctx else 'none'), text=((ctx_line(u) + '\n') if ctx and model == 'qwen' else '') + u['text'][:3000]) for u in us]
        t0 = time.time()
        dv = embed_texts(docs)
        secs = time.time() - t0
        qv = embed_texts([m['q'].format(q=q['question']) for q in QUESTIONS])
        t1 = time.time()
        embed_texts([m['q'].format(q=q['question']) for q in QUESTIONS[:20]], batch=1)
        q_ms = (time.time() - t1) / 20 * 1000
        np.savez(p, d=dv, q=qv, ids=np.array([q['id'] for q in QUESTIONS]))
        json.dump({'units': len(us), 'embed_secs': round(secs, 1), 'units_per_s': round(len(us) / secs, 1),
                   'query_ms': round(q_ms, 1), 'chars_mean': int(sum(len(d) for d in docs) / len(docs))},
                  open(p + '.json', 'w'))
        print(model, kind, 'ctx', ctx, len(us), 'units', round(secs, 1), 's, query', round(q_ms, 1), 'ms')


# ------------------------------------------------------------- eval
def parse(cfg):
    c = {'units': 'turn', 'ctx': '0', 'lex': '1', 'dense': '', 'wdense': '1', 'wlex': '1', 'query': 'kw', 'rerank': ''}
    for part in cfg.split(','):
        if part:
            k, v = part.split('=')
            c[k] = v
    return c


GOLD = {}


def run(cfg, k_max=50):
    c = parse(cfg)
    us = units(c['units'])
    seg_unit = {}
    for i, u in enumerate(us):
        for s in u['segs']:
            seg_unit.setdefault(s, set()).add(i)
    lex = Lexical(us, c['ctx'] == '1', c.get('cov', 'count')) if c['lex'] == '1' else None
    dense = None
    if c['dense']:
        z = np.load(cache(c['dense'], c['units'], c['ctx'] == '1'))
        dense = (z['d'], {qid: z['q'][i] for i, qid in enumerate(z['ids'])})
    results = {}
    t_lex = []
    for q in QUESTIONS:
        lists, weights = [], []
        if lex:
            text = A.keywords(q['question']) if c['query'] == 'kw' else q['question']
            t0 = time.time()
            lists.append(lex.search(text)[:200])
            t_lex.append((time.time() - t0) * 1000)
            weights.append(float(c['wlex']))
        if dense:
            s = dense[0] @ dense[1][q['id']]
            lists.append(list(np.argsort(-s)[:200]))
            weights.append(float(c['wdense']))
        ids = rrf(lists, weights)[:k_max]
        if c['rerank']:
            ids = rerank_cached(c['rerank'], cfg, q, ids, us, int(c.get('rtop', 50)))
        results[q['id']] = ids
    return us, seg_unit, results, (sorted(t_lex)[len(t_lex) // 2] if t_lex else None)


def score(us, seg_unit, results, budget=4000):
    rows = []
    for q in QUESTIONS:
        if not q['gold']:
            continue
        ids = results[q['id']]
        gold_units = set().union(*[seg_unit.get(g['seg'], set()) for g in q['gold']])
        first = next((r for r, i in enumerate(ids) if i in gold_units), None)
        used, inb = 0, False
        for i in ids:
            used += len(us[i]['text'])
            if used > budget:
                break
            if i in gold_units:
                inb = True
                break
        rows.append({'id': q['id'], 'cat': q['category'], 'split': split(q['id']), 'first': first, 'budget': inb})
    def agg(xs):
        p = lambda f: round(100 * sum(map(f, xs)) / len(xs), 1) if xs else None
        return {'n': len(xs), 'r@1': p(lambda x: x['first'] is not None and x['first'] < 1),
                'r@5': p(lambda x: x['first'] is not None and x['first'] < 5),
                'r@10': p(lambda x: x['first'] is not None and x['first'] < 10),
                'r@20': p(lambda x: x['first'] is not None and x['first'] < 20),
                'r@4kchars': p(lambda x: x['budget']),
                'mrr': round(sum(1 / (x['first'] + 1) for x in xs if x['first'] is not None) / len(xs), 3)}
    return {'dev': agg([r for r in rows if r['split'] == 'dev']), 'test': agg([r for r in rows if r['split'] == 'test']),
            'all': agg(rows), 'cats': {c: agg([r for r in rows if r['cat'] == c]) for c in sorted({r['cat'] for r in rows})},
            'rows': rows}


# ------------------------------------------------------------- rerank (cached scores)
RERANKERS = {'bge': 'bge-reranker-v2-m3-Q8_0.gguf', 'qwenr': 'qwen3-reranker-0.6b-q8_0.gguf'}


def rr_cache(model):
    return os.path.join(OUT, f'rerank-{model}.json')


def rerank_scores(model, cfg, top=50):
    """Scores (question, unit text) pairs for cfg's top `top`; cached by question + text hash."""
    p = rr_cache(model)
    cachej = json.load(open(p)) if os.path.exists(p) else {}
    us, _, results, _ = run(cfg)
    t_all, n_all = 0, 0
    for q in QUESTIONS:
        ids = results[q['id']][:top]
        todo = [i for i in ids if f"{q['id']}|{hashlib.md5(us[i]['text'].encode()).hexdigest()}" not in cachej]
        if not todo:
            continue
        docs = [f"{ctx_line(us[i])}\n{us[i]['text'][:2000]}" for i in todo]
        body = json.dumps({'query': q['question'], 'documents': docs, 'model': 'x'}).encode()
        req = urllib.request.Request(f'http://127.0.0.1:{PORT}/v1/rerank', data=body, headers={'Content-Type': 'application/json'})
        t0 = time.time()
        with urllib.request.urlopen(req, timeout=600) as r:
            d = json.loads(r.read())
        t_all += time.time() - t0
        n_all += 1
        for x in d['results']:
            i = todo[x['index']]
            cachej[f"{q['id']}|{hashlib.md5(us[i]['text'].encode()).hexdigest()}"] = x['relevance_score']
    json.dump(cachej, open(p, 'w'))
    if n_all:
        json.dump({'questions': n_all, 'secs_per_question_top%d' % top: round(t_all / n_all, 3)}, open(p + f'.{top}.timing.json', 'w'))
        print(model, 'rerank', round(t_all / n_all, 3), 's per question of', top)


def rerank_cached(model, cfg, q, ids, us, top=50):
    cachej = getattr(rerank_cached, 'c_' + model, None)
    if cachej is None:
        cachej = json.load(open(rr_cache(model)))
        setattr(rerank_cached, 'c_' + model, cachej)
    head = ids[:top]
    sc = {i: cachej.get(f"{q['id']}|{hashlib.md5(us[i]['text'].encode()).hexdigest()}", -1e9) for i in head}
    return sorted(head, key=lambda i: -sc[i]) + ids[top:]


if __name__ == '__main__':
    cmd = sys.argv[1]
    if cmd == 'embed':
        embed(sys.argv[2], sys.argv[3])
    elif cmd == 'rerank-scores':
        rerank_scores(sys.argv[2], sys.argv[3])
    elif cmd == 'eval':
        allres = {}
        for cfg in sys.argv[2:]:
            base = cfg.replace(',rerank=bge', '').replace(',rerank=qwenr', '')
            us, su, res, lex_ms = run(cfg)
            s = score(us, su, res)
            allres[cfg] = {k: v for k, v in s.items() if k != 'rows'}
            d, t = s['dev'], s['test']
            print(f"{cfg:60s} units {len(us):5d} | dev r@5 {d['r@5']:5} r@10 {d['r@10']:5} r@20 {d['r@20']:5} 4k {d['r@4kchars']:5} mrr {d['mrr']} | test r@10 {t['r@10']:5} 4k {t['r@4kchars']:5} | lex {lex_ms and round(lex_ms, 1)} ms")
        json.dump(allres, open(os.path.join(OUT, 'last-eval.json'), 'w'), indent=1)
    else:
        sys.exit(__doc__)
