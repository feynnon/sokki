"""Search lab, round 2: more ways to index and query meetings, on top of search_lab.py (same set, split, scoring).

  fill CFG [CFG ...]   embed every text these configs need that isn't cached yet (needs llama-server --embedding on $PORT)
  gen MEETING_REFS|all an LLM writes, per window, one context sentence and three questions it answers (dev: Claude CLI
                       via ASK_LLM=claude:<model>; cached in $SOKKI_EVALS/runs/search-lab/gen/)
  eval CFG [CFG ...]   recall per config (dev / held-out test), plus per category with CATS=1

Config keys (comma list, k=v), on top of windows (units=win600 by default):
  units   win600 | ovl600 (overlapping windows, half stride) | turn | win300 | win900 | win300+win900 (both, fused)
  q       search | qa | fact | raw : EmbeddingGemma query prompt ("task: search result | query: …" etc.)
  d       title | inline | none : context line in EmbeddingGemma's "title:" slot, in the text, or left out
  dim     768 | 512 | 256 | 128 (Matryoshka truncation); i8=1 int8 vectors
  lex     weight of the words list (0 = off)        dense  weight of the vector list (0 = off)
  items   weight of the summary's tasks and decisions, embedded, each pointing to the window at its evidence time
  meet    weight of meeting routing: meetings ranked by their summary card vector, their windows in that order
  mboost  multiply each window's vector score by (1 + mboost * meeting card score rank prior)
  per     weight of a list of windows where a person named in the question speaks
  rec     weight of a newest-first list            cap  at most N windows per meeting in the top 10
  gen     ctx | qs | both : append the LLM's context sentence / questions to each window's vector text
"""
import hashlib, json, os, re, sqlite3, subprocess, sys, time, urllib.request
from concurrent.futures import ThreadPoolExecutor
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import search_lab as L
import ask_eval as A

OUT = L.OUT
GEN = os.path.join(OUT, 'gen')
os.makedirs(GEN, exist_ok=True)
VC = sqlite3.connect(os.path.join(OUT, 'vcache.sqlite'))
VC.execute('create table if not exists v (h text primary key, b blob)')
MISSING = []
FILE = 'embeddinggemma-300M-Q8_0.gguf'

QP = {'search': 'task: search result | query: {q}', 'qa': 'task: question answering | query: {q}',
      'fact': 'task: fact checking | query: {q}', 'raw': '{q}'}


def h(text):
    return hashlib.sha1((FILE + '\x00' + text).encode()).hexdigest()


def vecs(texts):
    """Vectors for texts from the cache; unknown ones are queued in MISSING and come back as None."""
    hs = [h(t) for t in texts]
    got = {}
    for i in range(0, len(hs), 500):
        chunk = hs[i:i + 500]
        for k, b in VC.execute(f"select h, b from v where h in ({','.join('?' * len(chunk))})", chunk):
            got[k] = np.frombuffer(b, dtype=np.float32)
    miss = [t for t, k in zip(texts, hs) if k not in got]
    if miss:
        MISSING.extend(miss)
        return None
    return np.stack([got[k] for k in hs])


def fill(texts):
    todo = sorted(set(texts) - {t for t in texts if VC.execute('select 1 from v where h=?', (h(t),)).fetchone()})
    t0 = time.time()
    for i in range(0, len(todo), 16):
        v = L.embed_texts(todo[i:i + 16])
        VC.executemany('insert or replace into v values (?, ?)', [(h(t), x.astype(np.float32).tobytes()) for t, x in zip(todo[i:i + 16], v)])
        VC.commit()
    print('embedded', len(todo), 'texts in', round(time.time() - t0, 1), 's')


# ------------------------------------------------------------- units
def units(kind):
    if '+' in kind:
        out = []
        for k in kind.split('+'):
            out += units(k)
        return out
    if kind.startswith('ovl'):
        n = int(kind[3:])
        base = L.units('win%d' % (n // 2))  # half-size windows, then pairs of neighbours
        out = []
        for a, b in zip(base, base[1:] + [None]):
            if b is None or b['ref'] != a['ref']:
                out.append(a)
                continue
            out.append({**a, 'segs': a['segs'] + [s for s in b['segs'] if s not in a['segs']],
                        'speakers': a['speakers'] + [s for s in b['speakers'] if s not in a['speakers']],
                        'text': a['text'] + '\n' + b['text']})
        return out
    return L.units(kind)


def doc_text(u, c, gen=None):
    body = u['text'][:3000]
    if gen:
        body = body + '\n' + gen
    if c['d'] == 'title':
        return f"title: {L.ctx_line(u)} | text: {body}"
    if c['d'] == 'inline':
        return f"title: none | text: {L.ctx_line(u)}\n{body}"
    return f"title: none | text: {body}"


def gen_for(u, mode):
    if mode == 'ctxg' or mode.startswith('ctx-'):  # Gemma 4 E4B (gen-gemma) or a CLI with Sokki's prompt (gen-cli)
        p = os.path.join(GEN + ('-gemma' if mode == 'ctxg' else mode[3:]), u['ref'] + '.json')
        g = json.load(open(p)) if os.path.exists(p) else {}
        x = g.get(str(u['segs'][0]) + ':' + u['text'][:40])
        return x and x.get('context')
    p = os.path.join(GEN, u['ref'] + '.json')
    if not mode or not os.path.exists(p):
        return None
    g = json.load(open(p))
    x = g.get(str(u['segs'][0]) + ':' + u['text'][:40])
    if not x:
        return None
    parts = []
    if mode in ('ctx', 'both'):
        parts.append(x.get('context', ''))
    if mode in ('qs', 'both'):
        parts += x.get('questions', [])
    return '\n'.join(p for p in parts if p)


def meeting_card(m):
    sp = sorted({t['speaker'] for t in m['turns'] if t['speaker']})
    lines = [f"{m['title'] or ''} · {(m['started_at'] or '')[:10]} · {', '.join(sp)}"]
    lines += list(m['summary'] or [])
    lines += [f"{i['kind']}: {i['text']}" for i in m['items']]
    return f"title: {m['title'] or 'none'} | text: " + '\n'.join(lines)[:6000]


def item_units(us):
    """Each task and decision of a summary, pointing to the window that holds its evidence time."""
    by_ref = {}
    for i, u in enumerate(us):
        by_ref.setdefault(u['ref'], []).append(i)
    out = []
    for m in L.CORPUS:
        turns = m['turns']
        for it in m['items']:
            ms = it.get('evidence_ms')
            if ms is None:
                continue
            seg = None
            for t in turns:
                if t['start_ms'] <= ms:
                    seg = t['seg']
                else:
                    break
            if seg is None:
                continue
            win = next((i for i in by_ref.get(m['ref'], []) if seg in us[i]['segs']), None)
            if win is None:
                continue
            out.append((f"title: {m['title'] or 'none'} | text: {it['kind']}: {it['text']}", win))
    return out


# ------------------------------------------------------------- classical lexical variants
import snowballstemmer
_STEM = {'de': snowballstemmer.stemmer('german'), 'en': snowballstemmer.stemmer('english')}
STOP = set(A.STOP) if hasattr(A, 'STOP') else set()


def toks(text, stem):
    ws = [w for w in re.findall(r'\w+', text.lower()) if len(w) > 1]
    if stem == 'de':
        return [_STEM['de'].stemWord(w) for w in ws]
    if stem == 'both':  # German and English stem side by side
        return [x for w in ws for x in {_STEM['de'].stemWord(w), _STEM['en'].stemWord(w)}]
    return ws


class BM25:
    """Plain BM25 over two fields (context line, text) as BM25F; optional stemming, RM3 expansion, proximity."""
    def __init__(self, us, stem='', k1=1.2, b=0.75, wctx=1.0):
        self.us, self.stem, self.k1, self.b, self.wctx = us, stem, k1, b, wctx
        self.docs = []
        df = {}
        for u in us:
            tf = {}
            for t in toks(u['text'], stem):
                tf[t] = tf.get(t, 0) + 1
            for t in toks(L.ctx_line(u), stem):
                tf[t] = tf.get(t, 0) + wctx
            ln = sum(tf.values())
            self.docs.append((tf, ln))
            for t in tf:
                df[t] = df.get(t, 0) + 1
        self.N = len(us)
        self.avg = sum(l for _, l in self.docs) / self.N
        self.idf = {t: np.log(1 + (self.N - n + 0.5) / (n + 0.5)) for t, n in df.items()}
        self.post = {}
        for i, (tf, _) in enumerate(self.docs):
            for t in tf:
                self.post.setdefault(t, []).append(i)

    def scores(self, qterms):
        sc = {}
        for t, qw in qterms.items():
            idf = self.idf.get(t)
            if not idf:
                continue
            for i in self.post[t]:
                tf, ln = self.docs[i]
                f = tf[t]
                sc[i] = sc.get(i, 0) + qw * idf * f * (self.k1 + 1) / (f + self.k1 * (1 - self.b + self.b * ln / self.avg))
        return sc

    def search(self, q, rm3=0, fb_docs=10, fb_terms=10, lam=0.5):
        qt = {}
        for t in toks(q, self.stem):
            qt[t] = qt.get(t, 0) + 1
        sc = self.scores(qt)
        if rm3:
            top = sorted(sc, key=lambda i: -sc[i])[:fb_docs]
            w = {}
            tot = sum(sc[i] for i in top) or 1
            for i in top:
                tf, ln = self.docs[i]
                for t, f in tf.items():
                    if len(t) > 3:
                        w[t] = w.get(t, 0) + (sc[i] / tot) * (f / ln) * self.idf.get(t, 0)
            exp = sorted(w, key=lambda t: -w[t])[:fb_terms]
            z = sum(w[t] for t in exp) or 1
            q2 = {t: lam * v / sum(qt.values()) for t, v in qt.items()}
            for t in exp:
                q2[t] = q2.get(t, 0) + (1 - lam) * w[t] / z
            sc = self.scores(q2)
        return sorted(sc, key=lambda i: -sc[i])[:200]


_BM = {}
RR = {}


# ------------------------------------------------------------- run
DEF = {'lexm': 'fts', 'stem': '', 'k1': '1.2', 'b': '0.75', 'wctx': '1', 'rm3': '0', 'prf': '0', 'prfk': '3', 'nb': '0',
       'fuse': 'rrf', 'units': 'win600', 'q': 'search', 'd': 'title', 'dim': '768', 'i8': '0', 'lex': '0.5', 'dense': '1',
       'items': '0', 'meet': '0', 'mboost': '0', 'per': '0', 'rec': '0', 'cap': '0', 'gen': ''}


def parse(cfg):
    c = dict(DEF)
    for part in cfg.split(','):
        if part:
            k, v = part.split('=')
            c[k] = v
    return c


def prep(v, c):
    d = int(c['dim'])
    v = v[:, :d]
    v = v / np.linalg.norm(v, axis=1, keepdims=True)
    if c['i8'] == '1':
        v = np.round(v * 127).astype(np.int8).astype(np.float32) / 127
    return v


# questions about tasks and outcomes; with iroute=1 only these use the summary's tasks and decisions
ROUTE = re.compile(r'\b(noch (machen|schicken|tun|klären|anschauen|prüfen)|erledigen|to-?dos?|aufgaben?|verblieben|vereinbart|'
                   r'entschieden|entscheidung|abgemacht|follow.?up|was wollte|wer (macht|kümmert)|was sollte|next steps?|'
                   r'agreed|decided|decision|action items?|supposed to|end up)\b', re.I)
SPEAKERS = sorted({t['speaker'] for m in L.CORPUS for t in m['turns'] if t['speaker']})
_LEX = {}


def run(cfg):
    c = parse(cfg)
    us = units(c['units'])
    seg_unit = {}
    for i, u in enumerate(us):
        for s in u['segs']:
            seg_unit.setdefault(s, set()).add(i)
    if c.get('base') == 'today':  # today's app search (words on turns), each turn shown as the window around it
        tus, _, tres, _ = L.run('units=turn')
        results = {}
        for qid, ids in tres.items():
            seen, out = set(), []
            for i in ids:
                w = min(seg_unit.get(tus[i]['segs'][0], {None}) - {None}, default=None)
                if w is not None and w not in seen:
                    seen.add(w); out.append(w)
            results[qid] = out[:200]
        return us, seg_unit, results
    qtexts = [QP[c['q']].format(q=q['question']) for q in L.QUESTIONS]
    need_dense = float(c['dense']) or float(c['per']) or float(c['rec']) or float(c['meet'])
    D = Q = None
    if need_dense:
        D = vecs([doc_text(u, c, gen_for(u, c['gen'])) for u in us])
        Q = vecs(qtexts)
    items = item_units(us) if float(c['items']) else []
    IV = vecs([t for t, _ in items]) if items else None
    refs = [m['ref'] for m in L.CORPUS]
    MV = vecs([meeting_card(m) for m in L.CORPUS]) if (float(c['meet']) or float(c['mboost'])) else None
    if MISSING:
        return None
    Dp, Qp = (prep(D, c), prep(Q, c)) if D is not None else (None, None)
    lex = None
    if float(c['lex']):
        key = (c['units'], 1)
        if key not in _LEX:
            _LEX[key] = L.Lexical(us, True)
        lex = _LEX[key]
    unit_meet = np.array([refs.index(u['ref']) for u in us])
    DB = (Dp > 0) if Dp is not None else None
    results = {}
    for qi, q in enumerate(L.QUESTIONS):
        lists, ws = [], []
        s = Dp @ Qp[qi] if Dp is not None else None
        if s is not None and float(c['mboost']):
            ms = prep(MV, c) @ Qp[qi]
            s = s + float(c['mboost']) * ms[unit_meet]
        if s is not None and float(c['prf']):  # dense pseudo-relevance feedback (Rocchio on vectors)
            top = np.argpartition(-s, int(c['prfk']))[:int(c['prfk'])]
            qv = Qp[qi] + float(c['prf']) * Dp[top].mean(axis=0)
            s = Dp @ (qv / np.linalg.norm(qv))
        if s is not None and float(c['nb']):  # a window also counts a share of its best neighbour in the same meeting
            left = np.r_[-1, s[:-1]]; right = np.r_[s[1:], -1]
            same_l = np.r_[False, unit_meet[1:] == unit_meet[:-1]]; same_r = np.r_[unit_meet[:-1] == unit_meet[1:], False]
            nbm = np.maximum(np.where(same_l, left, -1), np.where(same_r, right, -1))
            s = s + float(c['nb']) * np.clip(nbm, 0, None)
        if s is not None and c.get('bin') == '1':  # binary vectors (sign bits, Hamming) for the top 100, then the float scores re-rank them
            qb = Qp[qi] > 0
            ham = (DB != qb).sum(axis=1)
            cand = np.argsort(ham)[:100]
            s2 = np.full(len(us), -1.0); s2[cand] = s[cand]; s = s2
        if s is not None and float(c.get('mmr', '0')):  # MMR over the top 20: penalise windows close to ones already picked
            lam = 1 - float(c['mmr'])
            cand = list(np.argsort(-s)[:20]); picked = []
            while cand:
                best = max(cand, key=lambda i: lam * s[i] - (1 - lam) * max((float(Dp[i] @ Dp[j]) for j in picked), default=0))
                picked.append(best); cand.remove(best)
            rest = [i for i in np.argsort(-s)[20:200]]
            results[q['id']] = picked + rest
            continue
        if c['fuse'] == 'cc' and float(c['lex']) and s is not None:  # convex combination of min-max normalised scores
            key = (c['units'], c['stem'], c['k1'], c['b'], c['wctx'])
            if key not in _BM:
                _BM[key] = BM25(us, c['stem'], float(c['k1']), float(c['b']), float(c['wctx']))
            bm = _BM[key]
            qt = {}
            for t in toks(A.keywords(q['question']), c['stem']):
                qt[t] = qt.get(t, 0) + 1
            ls = bm.scores(qt)
            lv = np.zeros(len(us))
            if ls:
                mx = max(ls.values())
                for i, v in ls.items():
                    lv[i] = v / mx
            top = np.argsort(-s)[:200]
            dn = (s - s[top[-1]]) / (s[top[0]] - s[top[-1]] + 1e-9)
            a = float(c.get('alpha', '0.8'))
            comb = a * np.clip(dn, 0, None) + (1 - a) * lv
            results[q['id']] = list(np.argsort(-comb)[:200])
            continue
        if lex and c['lexm'] == 'fts':
            lists.append(lex.search(A.keywords(q['question']))[:200]); ws.append(float(c['lex']))
        elif float(c['lex']):
            key = (c['units'], c['stem'], c['k1'], c['b'], c['wctx'])
            if key not in _BM:
                _BM[key] = BM25(us, c['stem'], float(c['k1']), float(c['b']), float(c['wctx']))
            qtext = A.keywords(q['question']) if c.get('kw', '1') == '1' else q['question']
            lists.append(_BM[key].search(qtext, rm3=int(c['rm3']))); ws.append(float(c['lex']))
        if s is not None and float(c['dense']):
            lists.append(list(np.argsort(-s)[:200])); ws.append(float(c['dense']))
        use_items = items and (c.get('iroute') != '1' or ROUTE.search(q['question']))
        if use_items:
            isc = prep(IV, c) @ Qp[qi]
            seen, lst = set(), []
            for j in np.argsort(-isc)[:100]:
                w = items[j][1]
                if w not in seen:
                    seen.add(w); lst.append(w)
            lists.append(lst); ws.append(float(c['items']))
        if float(c['meet']):
            ms = prep(MV, c) @ Qp[qi]
            mrank = {m: r for r, m in enumerate(np.argsort(-ms))}
            order = sorted(range(len(us)), key=lambda i: (mrank[unit_meet[i]], -s[i]))
            lists.append(order[:200]); ws.append(float(c['meet']))
        if float(c['per']):
            ql = q['question'].lower()
            names = [sp for sp in SPEAKERS if any(len(p) > 2 and re.search(r'\b' + re.escape(p.lower()) + r'\b', ql) for p in sp.split())]
            if names:
                lst = [i for i in np.argsort(-s) if any(n in us[i]['speakers'] for n in names)][:200]
                lists.append(lst); ws.append(float(c['per']))
        if float(c['rec']):
            lst = sorted(range(len(us)), key=lambda i: (us[i]['started_at'] or '', s[i]), reverse=True)[:200]
            lists.append(lst); ws.append(float(c['rec']))
        ids = L.rrf(lists, ws)[:200]
        if c.get('rrfile'):  # a small cross-encoder's order for the top rtop (scripts/ask-eval/rerank_small.py)
            rr = RR.setdefault(c['rrfile'], json.load(open(os.path.join(OUT, 'rr-' + c['rrfile'] + '.json'))))
            sc = rr.get(q['id'], {})
            top = int(c.get('rtop', '10'))
            head = ids[:top]
            ids = sorted(head, key=lambda i: -sc.get(str(i), -1e9)) + ids[top:]
        if int(c['cap']):
            per, head, rest = {}, [], []
            for i in ids:
                r = us[i]['ref']
                if len(head) < 10 and per.get(r, 0) < int(c['cap']):
                    head.append(i); per[r] = per.get(r, 0) + 1
                else:
                    rest.append(i)
            ids = head + rest
        results[q['id']] = ids
    return us, seg_unit, results


def expand_score(us, seg_unit, results, k=5):
    """What a reader sees with the top k windows each widened by its neighbour before and after."""
    rows = []
    for q in L.QUESTIONS:
        if not q['gold']:
            continue
        gold = set().union(*[seg_unit.get(g['seg'], set()) for g in q['gold']])
        seen = set()
        for i in results[q['id']][:k]:
            for j in (i - 1, i, i + 1):
                if 0 <= j < len(us) and us[j]['ref'] == us[i]['ref']:
                    seen.add(j)
        rows.append((L.split(q['id']), bool(seen & gold)))
    p = lambda sp: round(100 * sum(x for s, x in rows if s == sp) / sum(1 for s, _ in rows if s == sp), 1)
    return p('dev'), p('test')


# ------------------------------------------------------------- LLM-written context and questions per window
GEN_SYS = ("You index meeting transcripts for search. For each numbered window of the transcript, write in the "
           "window's language: (1) one sentence of context that situates the window in the meeting (who talks about what, "
           "and what it refers to; resolve pronouns and vague references); (2) three short questions a participant could "
           "later ask that this window answers. Only use what the transcript says.")
GEN_SCHEMA = {'type': 'object', 'properties': {'windows': {'type': 'array', 'items': {'type': 'object', 'properties': {
    'n': {'type': 'integer'}, 'context': {'type': 'string'}, 'questions': {'type': 'array', 'items': {'type': 'string'}}},
    'required': ['n', 'context', 'questions']}}}, 'required': ['windows']}


def gen_meeting(ref, kind='win600'):
    p = os.path.join(GEN, ref + '.json')
    if os.path.exists(p):
        return ref, 'cached', 0
    us = [u for u in units(kind) if u['ref'] == ref]
    m = next(m for m in L.CORPUS if m['ref'] == ref)
    head = f"Meeting: {m['title']} · {(m['started_at'] or '')[:10]}\n\n"
    out, secs = {}, 0
    for start in range(0, len(us), 40):  # ~24k characters per call at most
        part = us[start:start + 40]
        body = head + '\n\n'.join(f"[{start + j + 1}]\n{u['text'][:1500]}" for j, u in enumerate(part))
        A.LLM = os.environ.get('ASK_LLM', 'claude:sonnet')
        txt, st = A.chat_claude([{'role': 'system', 'content': GEN_SYS}, {'role': 'user', 'content': body}], GEN_SCHEMA)
        secs += st['secs']
        for w in json.loads(txt).get('windows', []):
            n = w['n'] - 1
            if 0 <= n < len(us):
                u = us[n]
                out[str(u['segs'][0]) + ':' + u['text'][:40]] = {'context': w['context'], 'questions': w['questions'][:3]}
    json.dump(out, open(p, 'w'), ensure_ascii=False)
    return ref, len(out), round(secs, 1)


GEN_SYS_G = ("Du indexierst Meeting-Transkripte für eine Suche. Schreibe zu jedem nummerierten Fenster genau einen kurzen "
             "Satz (höchstens 30 Wörter) in der Sprache des Fensters (deutsches Fenster: deutscher Satz). Der Satz sagt, wer "
             "worüber spricht und worauf sich das bezieht; löse \"das\", \"er\", \"die\" mit Hilfe der früheren Fenster auf. "
             "Nenne Namen, Firmen und Produkte ausdrücklich. Nur was im Transkript steht. Antworte nur mit einer Zeile je "
             "Fenster in der Form: [Nummer] Satz")
GEN_SCHEMA_G = {'type': 'object', 'properties': {'windows': {'type': 'array', 'items': {'type': 'object', 'properties': {
    'n': {'type': 'integer'}, 'context': {'type': 'string', 'maxLength': 300}}, 'required': ['n', 'context']}}},
    'required': ['windows']}


def gen_meeting_gemma(ref, kind='win600', per_call=6):
    """The same with Sokki's on-device Gemma (serve.sh on $PORT): 6 windows per call, the previous 3 as context."""
    d = GEN + '-gemma'
    os.makedirs(d, exist_ok=True)
    p = os.path.join(d, ref + '.json')
    if os.path.exists(p):
        return ref, 'cached', 0
    us = [u for u in units(kind) if u['ref'] == ref]
    m = next(m for m in L.CORPUS if m['ref'] == ref)
    head = f"Meeting: {m['title']} · {(m['started_at'] or '')[:10]}\n\n"
    out, stats = {}, []
    for start in range(0, len(us), per_call):
        prev = us[max(0, start - 3):start]
        part = us[start:start + per_call]
        body = head + (('Earlier (for reference only):\n' + '\n'.join(u['text'][:600] for u in prev) + '\n\n') if prev else '')
        body += 'Windows:\n\n' + '\n\n'.join(f"[{j + 1}]\n{u['text'][:1500]}" for j, u in enumerate(part))
        try:
            txt, st = A.chat_gemma([{'role': 'system', 'content': GEN_SYS_G}, {'role': 'user', 'content': body}], None, max_tokens=120 * len(part))
            ws = [{'n': int(m_.group(1)), 'context': m_.group(2).strip()} for m_ in re.finditer(r'^\s*\[?(\d+)\]?[.:)]?\s+(.+)$', txt, re.M)]
        except Exception as e:
            print(ref, start, 'FAIL', e, flush=True); continue
        stats.append(st)
        for w in ws:
            n = w['n'] - 1
            if 0 <= n < len(part):
                u = part[n]
                out[str(u['segs'][0]) + ':' + u['text'][:40]] = {'context': w['context']}
    json.dump(out, open(p, 'w'), ensure_ascii=False)
    t = {'windows': len(us), 'written': len(out), 'secs': round(sum(x['secs'] for x in stats), 1),
         'prompt_n': sum(x['prompt_n'] or 0 for x in stats), 'prompt_ms': round(sum(x['prompt_ms'] or 0 for x in stats)),
         'predicted_n': sum(x['predicted_n'] or 0 for x in stats), 'predicted_ms': round(sum(x['predicted_ms'] or 0 for x in stats)),
         'duration_min': m.get('duration_min')}
    json.dump(t, open(p + '.timing.json', 'w'))
    return ref, len(out), t['secs']


# The prompt Sokki ships (sokki_engine::window_context), run through the person's CLI.
CTX_SYS = ("You index meeting transcripts for search. For each numbered window of the transcript, write one sentence of "
           "context in the window's language that situates the window in the meeting: who talks about what, and what it "
           "refers to. Resolve pronouns and vague references, and name people, companies and products explicitly. "
           "Only use what the transcript says.")
CTX_SCHEMA = {'type': 'object', 'properties': {'windows': {'type': 'array', 'items': {'type': 'object', 'properties': {
    'n': {'type': 'integer'}, 'context': {'type': 'string'}}, 'required': ['n', 'context'], 'additionalProperties': False}}},
    'required': ['windows'], 'additionalProperties': False}


def chat_cli(kind, model, system, user, schema):
    import tempfile
    t0 = time.time()
    with tempfile.TemporaryDirectory() as d:
        if kind == 'claude':
            cmd = ['claude', '-p', '--model', model, '--output-format', 'json', '--tools', '', '--strict-mcp-config',
                   '--setting-sources', '', '--no-session-persistence', '--system-prompt', system,
                   '--json-schema', json.dumps(schema)]
            p = subprocess.run(cmd, input=user, capture_output=True, text=True, cwd=d, timeout=900)
            j = json.loads(p.stdout)
            out = j.get('structured_output')
            txt = json.dumps(out) if out is not None else j.get('result', '')
        elif kind == 'opencode':  # as meeting_core::cli_llm runs it: own config, all tools denied
            x = os.path.join(d, 'xdg', 'opencode'); os.makedirs(x); w = os.path.join(d, 'w'); os.makedirs(w)
            sysp = (system + '\n\nAnswer with one JSON object only, no other text and no code fence, that follows '
                    'this JSON schema:\n' + json.dumps(schema))
            json.dump({'update': 'disable', 'permissions': [{'action': '*', 'resource': '*', 'effect': 'deny'}],
                       'agents': {'sokki': {'mode': 'primary', 'system': sysp}}}, open(os.path.join(x, 'opencode.json'), 'w'))
            env = dict(os.environ, XDG_CONFIG_HOME=os.path.join(d, 'xdg'), OPENCODE_DISABLE_PROJECT_CONFIG='1',
                       OPENCODE_DISABLE_CLAUDE_CODE='1')
            p = subprocess.run(['opencode', 'run', '--standalone', '--agent', 'sokki', '--format', 'json', '--archived',
                                '--model', model], input=user, capture_output=True, text=True, cwd=w, env=env, timeout=900)
            txt = ''
            for line in p.stdout.splitlines():
                try:
                    e = json.loads(line)
                except Exception:
                    continue
                if e.get('type') == 'step_start':
                    txt = ''
                elif e.get('type') == 'text':
                    txt += e['part'].get('text', '')
                elif e.get('type') == 'error':
                    raise RuntimeError(json.dumps(e['error'])[:300])
            txt = txt.strip()
            if txt.startswith('```'):
                txt = txt[3:].lstrip('json').strip().rstrip('`').strip()
        else:
            sf, of = os.path.join(d, 'schema.json'), os.path.join(d, 'out.txt')
            json.dump(schema, open(sf, 'w'))
            cmd = ['codex', 'exec', '--ephemeral', '--ignore-user-config', '--ignore-rules', '--skip-git-repo-check',
                   '--sandbox', 'read-only', '--color', 'never', '-c', 'approval_policy="never"', '-c',
                   'web_search="disabled"', '--cd', d, '--model', model, '--output-schema', sf, '-o', of, '-']
            p = subprocess.run(cmd, input=system + '\n\n' + user, capture_output=True, text=True, timeout=900)
            txt = open(of).read() if os.path.exists(of) else ''
    return txt, round(time.time() - t0, 1)


def gen_meeting_cli(ref, tag, kind, model, kindw='win600'):
    d = GEN + '-' + tag
    os.makedirs(d, exist_ok=True)
    p = os.path.join(d, ref + '.json')
    if os.path.exists(p):
        return ref, 'cached', 0
    us = [u for u in units(kindw) if u['ref'] == ref]
    m = next(m for m in L.CORPUS if m['ref'] == ref)
    head = f"Meeting: {m['title']} · {(m['started_at'] or '')[:10]}\n\n"
    out, secs = {}, 0
    for start in range(0, len(us), 40):
        part = us[start:start + 40]
        body = head + '\n\n'.join(f"[{j + 1}]\n{u['text'][:1500]}" for j, u in enumerate(part))
        try:
            txt, s_ = chat_cli(kind, model, CTX_SYS, body, CTX_SCHEMA)
            ws = json.loads(txt).get('windows', [])
        except Exception as e:
            print(ref, start, 'FAIL', repr(e)[:200], flush=True); continue
        secs += s_
        for w in ws:
            n = w['n'] - 1
            if 0 <= n < len(part):
                u = part[n]
                out[str(u['segs'][0]) + ':' + u['text'][:40]] = {'context': w['context']}
    json.dump(out, open(p, 'w'), ensure_ascii=False)
    json.dump({'windows': len(us), 'written': len(out), 'secs': round(secs, 1), 'duration_min': m.get('duration_min')},
              open(p + '.timing.json', 'w'))
    return ref, len(out), round(secs, 1)


# ------------------------------------------------------------- pooled relevance judgments (TREC style)
JDIR = os.path.join(OUT, 'judged')
os.makedirs(JDIR, exist_ok=True)
J_SYS = ("You judge search results over a person's meeting transcripts. For each numbered passage, grade how well it "
         "serves the question: 2 = it contains (part of) the answer; 1 = same topic, useful context, but not the answer; "
         "0 = not relevant. Judge only the passage text. The reference answer tells you what the answer is.")
J_SCHEMA = {'type': 'object', 'properties': {'grades': {'type': 'array', 'items': {'type': 'object', 'properties': {
    'n': {'type': 'integer'}, 'grade': {'type': 'integer', 'enum': [0, 1, 2]}}, 'required': ['n', 'grade']}}},
    'required': ['grades']}


def jkey(u):
    return hashlib.md5((u['ref'] + u['text']).encode()).hexdigest()[:16]


def jload(qid):
    p = os.path.join(JDIR, qid + '.json')
    return json.load(open(p)) if os.path.exists(p) else {}


def judge_q(args):
    q, cands = args
    have = jload(q['id'])
    todo = [u for u in cands if jkey(u) not in have]
    if not todo:
        return q['id'], 0, 0
    body = (f"Question: {q['question']}\nReference answer: {q['answer']}\n\n" +
            '\n\n'.join(f"[{n + 1}] {L.ctx_line(u)}\n{u['text'][:1500]}" for n, u in enumerate(todo)))
    A.LLM = os.environ.get('ASK_LLM', 'claude:sonnet')
    txt, st = A.chat_claude([{'role': 'system', 'content': J_SYS}, {'role': 'user', 'content': body}], J_SCHEMA)
    for g in json.loads(txt)['grades']:
        if 1 <= g['n'] <= len(todo):
            have[jkey(todo[g['n'] - 1])] = g['grade']
    json.dump(have, open(os.path.join(JDIR, q['id'] + '.json'), 'w'))
    return q['id'], len(todo), st['secs']


def judge(cfgs, depth=10):
    pools = {}
    for cfg in cfgs:
        us, _, res = run(cfg)
        for q in L.QUESTIONS:
            if q['gold']:
                pools.setdefault(q['id'], {}).update({jkey(us[i]): us[i] for i in res[q['id']][:depth]})
    work = [(q, list(pools[q['id']].values())) for q in L.QUESTIONS if q['gold']]
    with ThreadPoolExecutor(int(os.environ.get('PAR', '1'))) as ex:
        for r in ex.map(judge_q, work):
            print(*r, flush=True)


def graded(us, results):
    """With judgments: answer in top 5 (a grade-2 passage), nDCG@10; unjudged passages count as 0 (and are counted)."""
    rows, unj = [], 0
    for q in L.QUESTIONS:
        if not q['gold']:
            continue
        J = jload(q['id'])
        if not J:
            return None
        gs = []
        for i in results[q['id']][:10]:
            g = J.get(jkey(us[i]))
            unj += g is None
            gs.append(g or 0)
        ideal = sorted(J.values(), reverse=True)[:10]
        dcg = lambda xs: sum((2 ** x - 1) / np.log2(r + 2) for r, x in enumerate(xs))
        rows.append((L.split(q['id']), 2 in gs[:5], 2 in gs[:10], dcg(gs) / (dcg(ideal) or 1)))
    out = {}
    for sp in ('dev', 'test'):
        xs = [r for r in rows if r[0] == sp]
        out[sp] = (round(100 * sum(r[1] for r in xs) / len(xs), 1), round(100 * sum(r[2] for r in xs) / len(xs), 1),
                   round(sum(r[3] for r in xs) / len(xs), 3))
    return out, unj


if __name__ == '__main__':
    cmd = sys.argv[1]
    if cmd == 'fill':
        for cfg in sys.argv[2:]:
            run(cfg)
        print(len(set(MISSING)), 'texts to embed')
        fill(list(set(MISSING)))
    elif cmd == 'gen':
        refs = [m['ref'] for m in L.CORPUS] if sys.argv[2] == 'all' else sys.argv[2:]
        with ThreadPoolExecutor(int(os.environ.get('PAR', '2'))) as ex:
            for r in ex.map(gen_meeting, refs):
                print(*r, flush=True)
    elif cmd == 'gen-gemma':
        A.PORT = int(os.environ.get('PORT', '18141'))
        refs = [m['ref'] for m in L.CORPUS] if sys.argv[2] == 'all' else sys.argv[2:]
        for ref in refs:
            print(*gen_meeting_gemma(ref), flush=True)
    elif cmd == 'gen-cli':  # gen-cli <tag> <claude|codex> <model> all|refs…
        tag, kind, model = sys.argv[2:5]
        refs = [m['ref'] for m in L.CORPUS] if sys.argv[5] == 'all' else sys.argv[5:]
        with ThreadPoolExecutor(int(os.environ.get('PAR', '2'))) as ex:
            for r in ex.map(lambda r_: gen_meeting_cli(r_, tag, kind, model), refs):
                print(*r, flush=True)
    elif cmd == 'dump':  # top 20 windows per question for an external reranker
        us, _, res = run(sys.argv[2])
        out = {q['id']: {'q': q['question'], 'c': [[int(i), L.ctx_line(us[i]) + '\n' + us[i]['text'][:2000]] for i in res[q['id']][:20]]}
               for q in L.QUESTIONS}
        json.dump(out, open(sys.argv[3], 'w'), ensure_ascii=False)
    elif cmd == 'judge':
        judge(sys.argv[2:])
    elif cmd == 'eval':
        res, base = {}, None
        for cfg in sys.argv[2:]:
            r = run(cfg)
            if r is None:
                print(cfg, '-> missing', len(set(MISSING)), 'vectors; run fill'); MISSING.clear(); continue
            us, su, out = r
            s = L.score(us, su, out)
            ex = expand_score(us, su, out)
            d, t = s['dev'], s['test']
            res[cfg] = {k: v for k, v in s.items() if k != 'rows'} | {'exp5': ex}
            print(f"{cfg:52s} {len(us):5d} | dev r@5 {d['r@5']:5} r@10 {d['r@10']:5} r@20 {d['r@20']:5} 4k {d['r@4kchars']:5} mrr {d['mrr']:.3f} 5±1 {ex[0]:5} | test r@5 {t['r@5']:5} r@10 {t['r@10']:5} 4k {t['r@4kchars']:5} 5±1 {ex[1]:5}", flush=True)
            gr = graded(us, out)
            if gr:
                gres, unj = gr
                gd, gt = gres['dev'], gres['test']
                print(f"    judged: dev answer@5 {gd[0]} @10 {gd[1]} ndcg@10 {gd[2]} | test answer@5 {gt[0]} @10 {gt[1]} ndcg@10 {gt[2]} | unjudged {unj}")
            hit = {x['id']: x['first'] is not None and x['first'] < 10 for x in s['rows']}
            if base is None:
                base = hit
            else:  # paired, all 124: questions this config finds in the top 10 that the first config doesn't, and back
                print(f"    vs first, all {len(hit)}: +{sum(hit[k] and not base[k] for k in hit)} -{sum(base[k] and not hit[k] for k in hit)}")
            if os.environ.get('CATS'):
                print('    ' + ' '.join(f"{k}:{v['r@10']:.0f}" for k, v in s['cats'].items()))
        json.dump(res, open(os.path.join(OUT, 'lab2-last.json'), 'w'), indent=1)
    else:
        sys.exit(__doc__)
