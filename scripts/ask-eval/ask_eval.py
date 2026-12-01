"""Ask eval: questions about one's own meetings, answered from Sokki's index.

Stages (each writes to $SOKKI_EVALS/runs/ask-eval/<run>/, never into the repo):

  merge                       q-*.json of the set -> data/questions.json (checks gold ids)
  retrieve RUN METHOD [K]     METHOD: raw | keywords | gemma   (gemma needs a llama-server on $PORT)
  answer RUN [TOP]            Gemma answers from the top passages of RUN's retrieval, with cites
  score RUN                   retrieval and answer numbers -> RUN/score.json and stdout

Set: $SOKKI_EVALS/meeting-ask-private (private; docs/evals.md). The language model is only ever
Sokki's own (Gemma 4 E4B via Sokki's llama-server, scripts/ask-eval/serve.sh) with the model's own
sampling: no temperature is set here.
"""
import json, os, re, subprocess, sys, time, unicodedata, urllib.request

EVALS = os.environ.get('SOKKI_EVALS', os.path.expanduser('~/sokki-evals'))
SET = os.path.join(EVALS, 'meeting-ask-private')
RUNS = os.path.join(EVALS, 'runs', 'ask-eval')
REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..'))
PORT = int(os.environ.get('PORT', '18141'))
INDEX = os.environ.get('ASK_INDEX', os.path.join(SET, 'data', 'snapshot', 'index.sqlite'))
TODAY = '2026-11-30'  # the set's "today" (questions say "letzte Woche")
WINDOW_MS = 45_000    # a passage within 45 s of a gold line in the same meeting counts as found


def load(p):
    with open(p) as f:
        return json.load(f)


def corpus_index():
    seg = {}
    for m in load(os.path.join(SET, 'data', 'corpus.json')):
        for t in m['turns']:
            seg[t['seg']] = (m['ref'], t['start_ms'], m['title'], m['started_at'])
    return seg


# ------------------------------------------------------------------ merge
def merge():
    seg = corpus_index()
    out, bad = [], 0
    for f in sorted(os.listdir(os.path.join(SET, 'data'))):
        if not re.fullmatch(r'q-[A-Z]+\.json', f):
            continue
        for q in load(os.path.join(SET, 'data', f)):
            for g in q.get('gold', []):
                if g.get('seg') not in seg:
                    bad += 1
                    print('unknown seg', q['id'], g, file=sys.stderr)
            q['gold'] = [g for g in q.get('gold', []) if g.get('seg') in seg]
            out.append(q)
    json.dump(out, open(os.path.join(SET, 'data', 'questions.json'), 'w'), ensure_ascii=False, indent=1)
    cats = {}
    for q in out:
        cats[q['category']] = cats.get(q['category'], 0) + 1
    print(len(out), 'questions,', bad, 'unknown gold ids;', cats)


# ------------------------------------------------------------- the model
LLM = os.environ.get('ASK_LLM', 'gemma')  # gemma (Sokki's llama-server on $PORT) | claude:<model> (the Claude Code CLI)


def chat(messages, schema=None, max_tokens=700):
    if LLM.startswith('claude:'):
        return chat_claude(messages, schema)
    return chat_gemma(messages, schema, max_tokens)


def chat_claude(messages, schema=None):
    """Development only (Robin, 30.11.): the local Claude Code CLI, no tools, no MCP, no hooks."""
    system = '\n'.join(m['content'] for m in messages if m['role'] == 'system')
    user = '\n'.join(m['content'] for m in messages if m['role'] == 'user')
    cmd = ['claude', '-p', '--model', LLM.split(':', 1)[1], '--output-format', 'json', '--tools', '',
           '--strict-mcp-config', '--setting-sources', '', '--no-session-persistence', '--system-prompt', system]
    if schema:
        cmd += ['--json-schema', json.dumps(schema)]
    t0 = time.time()
    p = subprocess.run(cmd, input=user, capture_output=True, text=True, cwd='/tmp', timeout=600)
    d = json.loads(p.stdout)
    u = d.get('usage', {})
    st = {'secs': round(time.time() - t0, 3), 'api_ms': d.get('duration_api_ms'),
          'prompt_n': (u.get('input_tokens') or 0) + (u.get('cache_creation_input_tokens') or 0) + (u.get('cache_read_input_tokens') or 0),
          'prompt_ms': None, 'predicted_n': u.get('output_tokens'), 'predicted_ms': None, 'model': LLM}
    out = d.get('structured_output')
    return (json.dumps(out, ensure_ascii=False) if out is not None else d.get('result', '')), st


def chat_gemma(messages, schema=None, max_tokens=700):
    body = {'messages': messages, 'max_tokens': max_tokens}
    if schema:
        body['response_format'] = {'type': 'json_schema', 'json_schema': {'name': 'out', 'schema': schema}}
    t0 = time.time()
    req = urllib.request.Request(f'http://127.0.0.1:{PORT}/v1/chat/completions', data=json.dumps(body).encode(),
                                 headers={'Content-Type': 'application/json'})
    with urllib.request.urlopen(req, timeout=600) as r:
        resp = json.loads(r.read())
    t = resp.get('timings', {})
    st = {'secs': round(time.time() - t0, 3), 'prompt_n': t.get('prompt_n'), 'prompt_ms': t.get('prompt_ms'),
          'predicted_n': t.get('predicted_n'), 'predicted_ms': t.get('predicted_ms')}
    text = resp['choices'][0]['message']['content']
    return text, st


def loads(s):
    s = s.strip()
    return json.loads(s[s.find('{'): s.rfind('}') + 1])


# ------------------------------------------------------------- retrieval
STOP = set('''
a about all also am an and any are as at be been but by can could did do does for from had has have how i if in into is
it its me my nochmal of on or our so that the their them then there these they this to us was we were what when where
which who why will with would you your
aber alle allem allen alles als also am an auch auf aus bei beim bin bis bitte da damit dann das dass dem den denn der
des die dies diese diesem diesen dieser doch du ein eine einem einen einer eines er es etwas für gab gibt hab habe haben
hat hatte hatten hier ich ihr im in ist ja jetzt kam kann man mal mehr mich mir mit muss nach nicht noch nochmal nun nur
ob oder sein sich sie sind so soll sollte sollten über um und uns unser unsere unserem unseren unter vom von vor war
waren was weil welche welchem welchen welcher welches wenn wer wie wieder wir wo wollte wollten wurde wurden zu zum zur
genau eigentlich gesagt besprochen verblieben gesprochen nochmal thema meeting meetings call besprechung
'''.split())


def keywords(q):
    words = re.findall(r'[\wÄÖÜäöüß][\w\-ÄÖÜäöüß]*', q)
    return ' '.join(w for w in words if w.lower() not in STOP and len(w) > 1) or q


REWRITE_SCHEMA = {'type': 'object', 'properties': {
    'queries': {'type': 'array', 'items': {'type': 'string'}, 'minItems': 1, 'maxItems': 5},
    'since': {'type': ['string', 'null']}, 'until': {'type': ['string', 'null']}},
    'required': ['queries', 'since', 'until']}

REWRITE2_SCHEMA = {'type': 'object', 'properties': {
    'queries': {'type': 'array', 'items': {'type': 'string'}, 'minItems': 1, 'maxItems': 5},
    'guess': {'type': 'string'},
    'since': {'type': ['string', 'null']}, 'until': {'type': ['string', 'null']}},
    'required': ['queries', 'guess', 'since', 'until']}

REWRITE2_EXTRA = '''
Schreib außerdem in "guess" einen Satz, wie die Antwort in einem Meeting gesagt worden sein könnte (erfunden, nur
damit die Suche passende Wörter hat), in der Sprache, in der das Meeting vermutlich war.'''

REWRITE_PROMPT = '''Du hilfst, in Transkripten eigener Meetings zu suchen (Deutsch und Englisch gemischt, mit Hörfehlern).
Die Suche findet nur Wörter, die wirklich gesagt wurden (auch Wortteile), keine Bedeutung.
Schreib für die Frage 2 bis 5 kurze Suchanfragen aus 1–3 Wörtern: die Schlüsselwörter der Frage, Wörter, die man
stattdessen sagt (z. B. "Deadline" -> "bis Freitag", "Frist"; "Kosten" -> "Preis", "Euro"), und dieselben Begriffe
auf Englisch bzw. Deutsch. Keine Füllwörter, keine Namen von Wochentagen allein.
Heute ist {today}. Nennt die Frage einen Zeitraum ("letzte Woche"), gib since/until als YYYY-MM-DD, sonst null.
Antworte nur mit JSON.'''


def day_ms(d, end=False):
    import datetime as dt
    t = dt.datetime.fromisoformat(d) + (dt.timedelta(days=1) if end else dt.timedelta())
    return int(t.timestamp() * 1000)


def retrieve(run, method, k=20):
    qs = load(os.path.join(SET, 'data', 'questions.json'))
    d = os.path.join(RUNS, run)
    os.makedirs(d, exist_ok=True)
    reqs, extra, prev_rows = [], {}, {}
    for q in qs:
        if method == 'raw':
            r = {'queries': [q['question']]}
        elif method == 'keywords':
            r = {'queries': [keywords(q['question'])]}
        elif method.startswith('reuse:'):
            # gemma's rewrites from an earlier run, weighted: reuse:<run>:<keyword weight>:<rewrite weight>
            _, src, kw, rw = method.split(':')
            prev = prev_rows.setdefault(src, {json.loads(l)['id']: json.loads(l) for l in open(os.path.join(RUNS, src, 'retrieval.jsonl'))})
            o = prev[q['id']].get('rewrite') or {'queries': []}
            r = {'queries': [{'q': keywords(q['question']), 'w': float(kw)}] + [{'q': x, 'w': float(rw)} for x in o['queries'] if x.strip()]}
            for f in ('since_ms', 'until_ms'):
                if f in prev[q['id']]['request']:
                    r[f] = prev[q['id']]['request'][f]
            extra[q['id']] = {'rewrite': o, 'rewrite_stats': prev[q['id']].get('rewrite_stats')}
        elif method in ('gemma', 'gemma2'):
            v2 = method == 'gemma2'
            text, st = chat([{'role': 'system', 'content': REWRITE_PROMPT.format(today=TODAY) + (REWRITE2_EXTRA if v2 else '')},
                             {'role': 'user', 'content': q['question']}], REWRITE2_SCHEMA if v2 else REWRITE_SCHEMA, 260 if v2 else 200)
            try:
                o = loads(text)
            except Exception:
                o = {'queries': [keywords(q['question'])], 'since': None, 'until': None}
            if v2:
                r = {'queries': [{'q': keywords(q['question']), 'w': 2}] + [{'q': x, 'w': 1} for x in o['queries'] if x.strip()]
                     + ([{'q': keywords(o['guess']), 'w': 1}] if o.get('guess', '').strip() else [])}
            else:
                r = {'queries': [keywords(q['question'])] + [x for x in o['queries'] if x.strip()]}
            if o.get('since'):
                try: r['since_ms'] = day_ms(o['since'])
                except Exception: pass
            if o.get('until'):
                try: r['until_ms'] = day_ms(o['until'], True)
                except Exception: pass
            extra[q['id']] = {'rewrite': o, 'rewrite_stats': st}
        else:
            sys.exit('method: raw | keywords | gemma')
        reqs.append({'id': q['id'], 'k': k, **r})
    exe = os.path.join(os.environ.get('CARGO_TARGET_DIR', '/tmp/hm-target-cli'), 'release', 'examples', 'ask_eval_search')
    subprocess.run(['cargo', 'build', '-q', '--release', '--example', 'ask_eval_search'],
                   cwd=os.path.join(REPO, 'crates', 'sokki-index'), check=True,
                   env={**os.environ, 'CARGO_TARGET_DIR': os.environ.get('CARGO_TARGET_DIR', '/tmp/hm-target-cli')})
    p = subprocess.run([exe, INDEX], input='\n'.join(json.dumps(r, ensure_ascii=False) for r in reqs),
                       capture_output=True, text=True, check=True)
    with open(os.path.join(d, 'retrieval.jsonl'), 'w') as f:
        for line, r in zip(p.stdout.splitlines(), reqs):
            o = json.loads(line)
            o['request'] = r
            o.update(extra.get(o['id'], {}))
            f.write(json.dumps(o, ensure_ascii=False) + '\n')
    json.dump({'method': method, 'k': k, 'index': INDEX}, open(os.path.join(d, 'meta.json'), 'w'))
    print('retrieved', len(reqs), '->', d)


# ---------------------------------------------------------------- answer
ANSWER_SCHEMA = {'type': 'object', 'properties': {
    'found': {'type': 'boolean'},
    'answer': {'type': 'string'},
    'cites': {'type': 'array', 'items': {'type': 'integer'}, 'maxItems': 6}},
    'required': ['found', 'answer', 'cites']}

ANSWER_PROMPT = '''Du beantwortest Fragen über die eigenen Meetings des Nutzers ("ich" ist {me}). Du bekommst nummerierte
Stellen aus den Transkripten (Meeting, Datum, Minute, Sprecher, Text; mit Hörfehlern). Heute ist {today}.
Regeln:
- Antworte nur mit dem, was in den Stellen steht. Nichts dazuerfinden.
- 1 bis 4 Sätze, in der Sprache der Frage. Nenne Meeting und Datum, wenn es hilft.
- Gib in "cites" die Nummern der Stellen an, die die Antwort belegen (1 bis 4).
- Wenn sich etwas über die Zeit geändert hat, nenne den neuesten Stand und dass es sich geändert hat.
- Steht die Antwort nicht in den Stellen: found=false, answer="Dazu finde ich nichts in deinen Meetings." (oder Englisch), cites=[].
Antworte nur mit JSON.'''


def fmt_passage(i, p, ctx):
    date = (p.get('date') or '')[:10]
    at = '' if p.get('start_ms') is None else ' %02d:%02d' % (p['start_ms'] // 60000, p['start_ms'] // 1000 % 60)
    title = p.get('title') or p.get('kind')
    text = ''.join(x['text'] for x in p['parts'])
    s = f'[{i}] {title} · {date}{at} · {p.get("speaker") or ""}: {text}'
    if ctx:
        if p.get('before'):
            s = f'    (davor, {p["before"].get("speaker") or ""}: {p["before"]["text"][:300]})\n' + s
        if p.get('after'):
            s += f'\n    (danach, {p["after"].get("speaker") or ""}: {p["after"]["text"][:300]})'
    return s


ANSWER2_PROMPT = '''Du beantwortest Fragen über die eigenen Meetings des Nutzers ("ich" ist {me}). Du bekommst einen
Überblick über die passendsten Meetings (Zusammenfassungen, nur zur Orientierung, oft ungenau) und nummerierte
Stellen aus den Transkripten (Meeting, Datum, Minute, Sprecher, Text; mit Hörfehlern, gekürzt mit …). Heute ist {today}.
Regeln:
- Die Antwort muss aus den Stellen stammen; der Überblick hilft nur beim Einordnen. Nichts dazuerfinden.
- Antworte mit dem, was die Stellen hergeben, auch wenn es nur ein Teil ist; sag dann, was offen bleibt.
- 1 bis 4 Sätze, in der Sprache der Frage. Nenne Meeting und Datum, wenn es hilft.
- "cites": die Nummern der Stellen, die die Antwort belegen (1 bis 4).
- Kam ein Thema in mehreren Meetings vor, nenne den neuesten Stand (die Stellen sind nach Datum sortiert) und was sich geändert hat.
- Nur wenn keine Stelle zur Frage passt: found=false, answer="Dazu finde ich nichts in deinen Meetings." (oder Englisch), cites=[].
Antworte nur mit JSON.'''

ANSWER3_PROMPT = '''You answer questions about the user's own meetings ("I" is {me}). You get numbered passages from the
transcripts (meeting, date, minute, speaker, text; with speech-recognition errors, shortened with …), sorted by date. Today is {today}.
Rules:
- Answer ONLY from the passages. Never add anything that is not in them.
- Write the answer in the language of the question: an English question gets an English answer, a German one a German
  answer. In German, address the user with "du".
- 1 to 3 short sentences. Name the meeting and date when it helps.
- If the passages give only part of the answer, give that part and say what stays open.
- If the topic came up in several meetings, give the latest state and say what changed.
- "cites": the numbers of the passages that state the answer (1 to 4).
- Only if no passage fits the question: found=false, answer "Dazu finde ich nichts in deinen Meetings." (German) or
  "I can't find anything about that in your meetings." (English), cites=[].
Reply with JSON only.'''

CLIP = 420      # characters of a passage around its first marked word
CTX_CLIP = 160  # characters of the turn before and after


def clip(text, at, n):
    if len(text) <= n:
        return text
    a = max(0, min(at - n // 3, len(text) - n))
    return ('…' if a else '') + text[a:a + n] + ('…' if a + n < len(text) else '')


def fmt2(i, p):
    date = (p.get('date') or '')[:10]
    at = '' if p.get('start_ms') is None else ' %02d:%02d' % (p['start_ms'] // 60000, p['start_ms'] // 1000 % 60)
    text, first, pos = '', None, 0
    for x in p['parts']:
        if x['hit'] and first is None:
            first = pos
        text += x['text']
        pos += len(x['text'])
    s = f'[{i}] {p.get("title") or p.get("kind")} · {date}{at} · {p.get("speaker") or ""}: {clip(text, first or 0, CLIP)}'
    if p.get('before'):
        b = p['before']['text']
        s = f'    (davor, {p["before"].get("speaker") or ""}: {b[-CTX_CLIP:] if len(b) > CTX_CLIP else b})\n' + s
    if p.get('after'):
        s += f'\n    (danach, {p["after"].get("speaker") or ""}: {clip(p["after"]["text"], 0, CTX_CLIP)})'
    return s


def overview(ps, n=3):
    meet = {m['ref']: m for m in load(os.path.join(SET, 'data', 'corpus.json'))}
    count = {}
    for p in ps:
        if p['kind'] == 'meeting':
            count[p['source_ref']] = count.get(p['source_ref'], 0) + 1
    out = []
    for ref, _ in sorted(count.items(), key=lambda x: -x[1])[:n]:
        m = meet.get(ref)
        if not m:
            continue
        items = [f"- {it['kind']}: {it['text']}" for it in m['items'] if it['kind'] in ('decision', 'task')][:8]
        out.append(f"## {m['title']} · {m['started_at'][:10]}\n" + '\n'.join(f'- {b}' for b in m['summary'][:6]) + ('\n' + '\n'.join(items) if items else ''))
    return '\n'.join(out)


def user_name():
    """The name the app knows for the person at this Mac (meetings.user_name), as the summary uses it."""
    try:
        st = load(os.path.expanduser('~/Library/Application Support/org.sokki.app/settings_store.json'))
        return st['settings']['meetings'].get('user_name') or 'ich'
    except Exception:
        return 'ich'


def answer2(run, top=20, me=None, tag='v2'):
    me = me or user_name()
    qs = {q['id']: q for q in load(os.path.join(SET, 'data', 'questions.json'))}
    d = os.path.join(RUNS, run)
    rows = [json.loads(l) for l in open(os.path.join(d, 'retrieval.jsonl'))]
    name = f'answers-{tag}-top{top}.jsonl' if LLM == 'gemma' else f'answers-{tag}-top{top}-{LLM.replace(":", "-")}.jsonl'
    out = open(os.path.join(d, name), 'w')
    import threading
    from concurrent.futures import ThreadPoolExecutor
    lock = threading.Lock()

    def one(r):
        q = qs[r['id']]
        ps = r['passages'][:top]
        if os.environ.get('CTX', '1') == '0':
            ps = [{**p, 'before': None, 'after': None} for p in ps]
        ov = overview(ps) if os.environ.get('OV', '1') == '1' else ''
        ps = sorted(ps, key=lambda p: ((p.get('started_ms') or 0), (p.get('start_ms') or 0)))
        body = '\n'.join(fmt2(i + 1, p) for i, p in enumerate(ps))
        prompt = ANSWER3_PROMPT if os.environ.get('PROMPT') == '3' else ANSWER2_PROMPT
        text, st = chat([{'role': 'system', 'content': prompt.format(me=me, today=TODAY)},
                         {'role': 'user', 'content': (f'Überblick:\n{ov}\n\n' if ov else '') + f'Stellen:\n{body}\n\nFrage: {q["question"]}'}], ANSWER_SCHEMA, 500)
        try:
            o = loads(text)
        except Exception:
            o = {'found': False, 'answer': text, 'cites': [], 'parse_error': True}
        o['cited'] = [ps[c - 1]['cite'] for c in o.get('cites', []) if isinstance(c, int) and 0 < c <= len(ps)]
        o['cited_passages'] = [{'ref': ps[c - 1]['source_ref'], 'start_ms': ps[c - 1].get('start_ms')}
                               for c in o.get('cites', []) if isinstance(c, int) and 0 < c <= len(ps)]
        with lock:
            out.write(json.dumps({'id': r['id'], 'stats': st, 'search_ms': r['ms'],
                                  'rewrite_secs': (r.get('rewrite_stats') or {}).get('secs', 0), **o}, ensure_ascii=False) + '\n')
            out.flush()
            print(r['id'], st['secs'], 's', st['prompt_n'], 'tok', file=sys.stderr)

    with ThreadPoolExecutor(1 if LLM == 'gemma' else 2) as ex:
        list(ex.map(one, rows))
    print('answered', len(rows))


def answer(run, top=10, ctx=True, me=None):
    me = me or user_name()
    qs = {q['id']: q for q in load(os.path.join(SET, 'data', 'questions.json'))}
    d = os.path.join(RUNS, run)
    rows = [json.loads(l) for l in open(os.path.join(d, 'retrieval.jsonl'))]
    out = open(os.path.join(d, f'answers-top{top}{"" if ctx else "-noctx"}.jsonl'), 'w')
    for r in rows:
        q = qs[r['id']]
        ps = r['passages'][:top]
        # oldest first, so "the latest state" reads at the end
        ps = sorted(ps, key=lambda p: ((p.get('started_ms') or 0), (p.get('start_ms') or 0)))
        body = '\n'.join(fmt_passage(i + 1, p, ctx) for i, p in enumerate(ps))
        text, st = chat([{'role': 'system', 'content': ANSWER_PROMPT.format(me=me, today=TODAY)},
                         {'role': 'user', 'content': f'Stellen:\n{body}\n\nFrage: {q["question"]}'}], ANSWER_SCHEMA, 500)
        try:
            o = loads(text)
        except Exception:
            o = {'found': False, 'answer': text, 'cites': [], 'parse_error': True}
        o['cited'] = [ps[c - 1]['cite'] for c in o.get('cites', []) if isinstance(c, int) and 0 < c <= len(ps)]
        o['cited_passages'] = [{'ref': ps[c - 1]['source_ref'], 'start_ms': ps[c - 1].get('start_ms')}
                               for c in o.get('cites', []) if isinstance(c, int) and 0 < c <= len(ps)]
        out.write(json.dumps({'id': r['id'], 'stats': st, 'search_ms': r['ms'],
                              'rewrite_secs': (r.get('rewrite_stats') or {}).get('secs', 0), **o}, ensure_ascii=False) + '\n')
        out.flush()
        print(r['id'], st['secs'], 's', file=sys.stderr)
    print('answered', len(rows))


# ----------------------------------------------------------------- score
def norm(s):
    s = unicodedata.normalize('NFKD', s.lower())
    return ''.join(c for c in s if not unicodedata.combining(c))


def hit(p_ref, p_ms, g, seg):
    ref, ms = seg[g['seg']][0], seg[g['seg']][1]
    return p_ref == ref and p_ms is not None and ms is not None and abs(p_ms - ms) <= WINDOW_MS


def pct(xs):
    return round(100 * sum(xs) / len(xs), 1) if xs else None


def median(xs):
    xs = sorted(x for x in xs if x is not None)
    return round(xs[len(xs) // 2], 2) if xs else None


def p90(xs):
    xs = sorted(x for x in xs if x is not None)
    return round(xs[int(len(xs) * 0.9)], 2) if xs else None


def score(run, answers=None):
    seg = corpus_index()
    qs = {q['id']: q for q in load(os.path.join(SET, 'data', 'questions.json'))}
    d = os.path.join(RUNS, run)
    rows = {json.loads(l)['id']: json.loads(l) for l in open(os.path.join(d, 'retrieval.jsonl'))}
    res = {'run': run, 'n': len(rows), 'retrieval': {}, 'by_category': {}}
    per = []
    for qid, r in rows.items():
        q = qs[qid]
        if not q['gold']:
            continue
        ps = r['passages']
        first = next((i for i, p in enumerate(ps) if any(hit(p['source_ref'], p.get('start_ms'), g, seg) for g in q['gold'])), None)
        cover10 = sum(any(hit(p['source_ref'], p.get('start_ms'), g, seg) for p in ps[:10]) for g in q['gold']) / len(q['gold'])
        meetings = {seg[g['seg']][0] for g in q['gold']}
        mcover10 = len(meetings & {p['source_ref'] for p in ps[:10]}) / len(meetings)
        per.append({'id': qid, 'cat': q['category'], 'first': first, 'cover10': cover10, 'mcover10': mcover10})
    def agg(xs):
        return {'n': len(xs), 'r@1': pct([x['first'] is not None and x['first'] < 1 for x in xs]),
                'r@5': pct([x['first'] is not None and x['first'] < 5 for x in xs]),
                'r@10': pct([x['first'] is not None and x['first'] < 10 for x in xs]),
                'r@20': pct([x['first'] is not None and x['first'] < 20 for x in xs]),
                'gold_cover@10': pct([x['cover10'] for x in xs]), 'meeting_cover@10': pct([x['mcover10'] for x in xs]),
                'mrr': round(sum(1 / (x['first'] + 1) for x in xs if x['first'] is not None) / len(xs), 3) if xs else None}
    res['retrieval'] = agg(per)
    for c in sorted({x['cat'] for x in per}):
        res['by_category'][c] = agg([x for x in per if x['cat'] == c])
    res['search_ms_median'] = median([r['ms'] for r in rows.values()])
    res['rewrite_secs_median'] = median([(r.get('rewrite_stats') or {}).get('secs') for r in rows.values()]) if any(r.get('rewrite_stats') for r in rows.values()) else None
    for af in sorted(f for f in os.listdir(d) if f.startswith('answers')):
        if answers and af != answers:
            continue
        A = [json.loads(l) for l in open(os.path.join(d, af))]
        facts, abst, cite_ok, found_when_gold = [], [], [], []
        for a in A:
            q = qs[a['id']]
            ans = norm(a.get('answer', ''))
            if not q['gold']:
                abst.append(not a.get('found', True))
                continue
            found_when_gold.append(bool(a.get('found')))
            kf = q.get('key_facts') or []
            if kf:
                facts.append(sum(norm(k) in ans for k in kf) / len(kf))
            cp = a.get('cited_passages') or []
            if cp:
                cite_ok.append(sum(any(hit(c['ref'], c['start_ms'], g, seg) or c['ref'] in {seg[x['seg']][0] for x in q['gold']}
                                       for g in q['gold']) for c in cp) / len(cp))
        res[af] = {'n': len(A), 'key_facts_literal': pct(facts), 'answered_when_answerable': pct(found_when_gold),
                   'abstained_when_not_discussed': pct(abst), 'cites_in_gold_meeting': pct(cite_ok),
                   'answer_secs_median': median([a['stats']['secs'] for a in A]), 'answer_secs_p90': p90([a['stats']['secs'] for a in A]),
                   'total_secs_median': median([a['stats']['secs'] + a.get('rewrite_secs', 0) + a['search_ms'] / 1000 for a in A]),
                   'total_secs_p90': p90([a['stats']['secs'] + a.get('rewrite_secs', 0) + a['search_ms'] / 1000 for a in A]),
                   'prompt_tokens_median': median([a['stats']['prompt_n'] for a in A]),
                   'prompt_ms_median': median([a['stats']['prompt_ms'] for a in A]),
                   'output_tokens_median': median([a['stats']['predicted_n'] for a in A])}
    json.dump(res, open(os.path.join(d, 'score.json'), 'w'), indent=1)
    print(json.dumps(res, indent=1))


if __name__ == '__main__':
    cmd = sys.argv[1]
    if cmd == 'merge': merge()
    elif cmd == 'retrieve': retrieve(sys.argv[2], sys.argv[3], int(sys.argv[4]) if len(sys.argv) > 4 else 20)
    elif cmd == 'answer': answer(sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 10, ctx=os.environ.get('CTX', '1') == '1')
    elif cmd == 'answer2':
        CLIP = int(os.environ.get('CLIP', CLIP))
        CTX_CLIP = int(os.environ.get('CTX_CLIP', CTX_CLIP))
        answer2(sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 20, tag=os.environ.get('TAG', 'v2'))
    elif cmd == 'score': score(sys.argv[2])
    else: sys.exit(__doc__)
