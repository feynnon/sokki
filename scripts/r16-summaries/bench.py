"""R16 bench: ways to keep Gemma's meeting notes from mixing up topics and owners.
All outputs hold private meeting text and go to $SOKKI_EVALS/runs/r16-summaries/, never the repo.

Variants per meeting and run (every one starts from today's request, captured byte for byte
from meeting-core through proxy.py):
  A   today's request
  V   A, then a second turn in the same chat (the transcript stays in llama-server's cache):
      check every point, decision and task against its cited lines; fix or drop
  S   today's prompt, consecutive lines of one speaker merged into one turn
  X   today's prompt, the reply first lists the facts per person/customer/topic (a scratch field),
      then the notes

usage: bench.py MEETINGS.tsv RUNS VARIANTS (e.g. A,V,S,X)   env PORT
"""
import json, os, re, sys, time, urllib.request

R = os.path.join(os.environ.get('SOKKI_EVALS', os.path.expanduser('~/sokki-evals')), 'runs', 'r16-summaries')
PORT = int(os.environ.get('PORT', '18141'))


def post(body):
    t0 = time.time()
    req = urllib.request.Request(f'http://127.0.0.1:{PORT}/v1/chat/completions', data=json.dumps(body).encode(),
                                 headers={'Content-Type': 'application/json'})
    with urllib.request.urlopen(req, timeout=900) as r:
        resp = json.loads(r.read())
    return resp, time.time() - t0


def timing(resp, secs):
    t = resp.get('timings', {})
    return {'secs': round(secs, 2), 'prompt_n': t.get('prompt_n'), 'cache_n': t.get('cache_n'),
            'predicted_n': t.get('predicted_n')}


def content(resp):
    return resp['choices'][0]['message']['content']


def loads(s):
    s = s.strip()
    if s.startswith('```'):
        s = s.split('\n', 1)[1].rsplit('```', 1)[0]
    return json.loads(s[s.find('{'): s.rfind('}') + 1])


# ---------------------------------------------------------------- V: verify turn
VERIFY = """Now check your notes against the transcript, item by item. The items, numbered:

{items}

For every item, look at the lines it cites and the lines around them, and check:
1. Every detail (a time, a date, a weekday, an availability, a number, a price) belongs to the same person, customer, company or project in the transcript as in the item. A detail said about one customer must not be attached to another.
2. Owner (tasks only): the person who said they will do it, or who was asked to do it. "I will …" belongs to the speaker of that line; "can you …" / "kannst du …" to the person addressed. Asking about something does not make someone its owner.
3. Still to do (tasks only): if the transcript says it is already done, it is not a task.
4. Decisions only: was it actually agreed, not only suggested or discussed?
5. Clearly said: not built on garbled or unclear words, and not small talk.

Answer with one JSON object: {{"checks": [{{"id": "T1", "problem": "...", "action": "keep" | "fix" | "drop", "text": "...", "owner": "..." or null}}]}}
- One entry per item, in order. "problem": what is wrong, in a few words, or "" if nothing.
- "keep": the item is right as it is. "fix": rewrite it correctly in "text" (and "owner" for a task), same language as before. "drop": it is wrong, not a task, not a decision, or not clearly said.
- For "keep" and "drop", "text" is "".
Return only the JSON object."""

VERIFY_SCHEMA = {'type': 'object', 'properties': {'checks': {'type': 'array', 'items': {
    'type': 'object', 'properties': {
        'id': {'type': 'string'}, 'problem': {'type': 'string'},
        'action': {'type': 'string', 'enum': ['keep', 'fix', 'drop']},
        'text': {'type': 'string'}, 'owner': {'type': ['string', 'null']}},
    'required': ['id', 'problem', 'action', 'text', 'owner'], 'additionalProperties': False}}},
    'required': ['checks'], 'additionalProperties': False}


def items_of(s):
    out = []
    for i, p in enumerate(s.get('summary', []), 1):
        out.append((f'P{i}', 'summary', p))
    for i, p in enumerate(s.get('decisions', []), 1):
        out.append((f'D{i}', 'decisions', p))
    for i, p in enumerate(s.get('action_items', []), 1):
        out.append((f'T{i}', 'action_items', p))
    return out


def render_items(s):
    lines = []
    for iid, kind, p in items_of(s):
        cites = ', '.join(f'#{c}' for c in p.get('cites', []))
        own = f" (owner: {p.get('owner') or 'none'})" if kind == 'action_items' else ''
        lines.append(f'{iid} [{kind[:-1] if kind != "summary" else "point"}]{own}: {p["text"]} — cites {cites}')
    return '\n'.join(lines)


def apply_checks(s, checks):
    by = {c['id']: c for c in checks}
    out = {'title': s.get('title', ''), 'summary': [], 'decisions': [], 'action_items': []}
    changes = {'fix': 0, 'drop': 0}
    for iid, kind, p in items_of(s):
        c = by.get(iid)
        act = (c or {}).get('action', 'keep')
        if act == 'drop':
            changes['drop'] += 1
            continue
        q = dict(p)
        if act == 'fix' and c.get('text', '').strip():
            changes['fix'] += 1
            q['text'] = c['text'].strip()
            if kind == 'action_items':
                q['owner'] = c.get('owner')
        out[kind].append(q)
    return out, changes


def variant_v(body, a_reply):
    s = loads(a_reply)
    b = json.loads(json.dumps(body))
    b['messages'] = b['messages'] + [{'role': 'assistant', 'content': a_reply},
                                     {'role': 'user', 'content': VERIFY.format(items=render_items(s))}]
    b['response_format'] = {'type': 'json_schema', 'json_schema': {'name': 'checks', 'schema': VERIFY_SCHEMA}}
    resp, secs = post(b)
    checks = loads(content(resp))['checks']
    fixed, changes = apply_checks(s, checks)
    return fixed, timing(resp, secs), {'checks': checks, 'changes': changes}


# ---------------------------------------------------------------- S: speaker turns merged
LINE = re.compile(r'^#\d+ (\[[\d:]+\]) ([^:]+): (.*)$')


def merge_turns(user):
    head, text = user.split('\n\n', 1)
    turns = []
    for l in text.split('\n'):
        m = LINE.match(l)
        if not m:
            if turns:
                turns[-1][2].append(l)
            continue
        ts, spk, t = m.groups()
        if turns and turns[-1][1] == spk:
            turns[-1][2].append(t)
        else:
            turns.append([ts, spk, [t]])
    out = [f'#{i} {ts} {spk}: {" ".join(ts_)}' for i, (ts, spk, ts_) in enumerate(turns, 1)]
    return head + '\n\n' + '\n'.join(out)


def variant_s(body):
    b = json.loads(json.dumps(body))
    b['messages'][1]['content'] = merge_turns(b['messages'][1]['content'])
    sys_m = b['messages'][0]['content']
    old = 'Every transcript line starts with its number, like #12.'
    assert old in sys_m
    b['messages'][0]['content'] = sys_m.replace(old, 'Every transcript line is one speaker\'s turn and starts with its number, like #12.')
    resp, secs = post(b)
    return loads(content(resp)), timing(resp, secs), {}


# ---------------------------------------------------------------- X: facts first
X_RULE = ('- Before the notes, fill "facts": for every person, customer, company or project the meeting talks about, '
          'one entry with "about" (its name) and "facts" (short facts said about exactly that one, each with the times, '
          'dates and numbers that belong to it, and who said it). Then write the notes from these entries only, '
          'keeping every detail with the one it belongs to.\n')


def variant_x(body):
    b = json.loads(json.dumps(body))
    sys_m = b['messages'][0]['content']
    anchor = '\nAnswer with one JSON object in exactly this shape:\n'
    assert anchor in sys_m
    sys_m = sys_m.replace(anchor, '\n' + X_RULE + anchor, 1)
    sys_m = sys_m.replace('{"title": "...", "summary"', '{"facts": [{"about": "...", "facts": ["..."]}], "title": "...", "summary"', 1)
    b['messages'][0]['content'] = sys_m
    sch = b['response_format']['json_schema']['schema']
    facts = {'type': 'array', 'maxItems': 10, 'items': {'type': 'object', 'properties': {
        'about': {'type': 'string'}, 'facts': {'type': 'array', 'maxItems': 6, 'items': {'type': 'string'}}},
        'required': ['about', 'facts'], 'additionalProperties': False}}
    sch['properties'] = {'facts': facts, **sch['properties']}
    sch['required'] = ['facts'] + sch['required']
    resp, secs = post(b)
    s = loads(content(resp))
    extra = {'facts': s.pop('facts', [])}
    return s, timing(resp, secs), extra


# ---------------------------------------------------------------- Q: evidence words for decisions and tasks
Q_RULE = ('- Decisions and tasks need clear words in the transcript: a task needs someone saying they will do it, or '
          'agreeing when asked to; a decision needs the participants agreeing. Ideas, suggestions, examples, questions, '
          'opinions, musings ("we could", "maybe", "I would like to") and side remarks are not decisions or tasks; at most '
          'mention them in a summary point as an idea. For every decision and task, first copy into "evidence" the few '
          'words from the transcript where it was agreed or committed to, exactly as written there. If there are no '
          'such words, leave the item out.\n')


def q_body(body):
    b = json.loads(json.dumps(body))
    sys_m = b['messages'][0]['content']
    anchor = '\nAnswer with one JSON object in exactly this shape:\n'
    assert anchor in sys_m
    sys_m = sys_m.replace(anchor, '\n' + Q_RULE + anchor, 1)
    old_d = '"decisions": [{"text": "...", "cites": [40]}]'
    old_t = '"action_items": [{"owner": "..." or null, "text": "...", "cites": [41]}]'
    assert old_d in sys_m and old_t in sys_m
    sys_m = sys_m.replace(old_d, '"decisions": [{"evidence": "...", "text": "...", "cites": [40]}]', 1)
    sys_m = sys_m.replace(old_t, '"action_items": [{"evidence": "...", "owner": "..." or null, "text": "...", "cites": [41]}]', 1)
    b['messages'][0]['content'] = sys_m
    sch = b['response_format']['json_schema']['schema']['properties']
    for k in ('decisions', 'action_items'):
        it = sch[k]['items']
        it['properties'] = {'evidence': {'type': 'string'}, **it['properties']}
        it['required'] = ['evidence'] + it['required']
    return b


def s_body(body):
    b = json.loads(json.dumps(body))
    b['messages'][1]['content'] = merge_turns(b['messages'][1]['content'])
    old = 'Every transcript line starts with its number, like #12.'
    assert old in b['messages'][0]['content']
    b['messages'][0]['content'] = b['messages'][0]['content'].replace(old, 'Every transcript line is one speaker\'s turn and starts with its number, like #12.')
    return b


def variant_sq(body):
    resp, secs = post(q_body(s_body(body)))
    s = loads(content(resp))
    ev = [p.pop('evidence', '') for k in ('decisions', 'action_items') for p in s.get(k, [])]
    return s, timing(resp, secs), {'evidence': ev}


# ---------------------------------------------------------------- V2: stricter check, words required
VERIFY2 = """Now check your notes against the transcript, item by item. The items, numbered:

{items}

For every item, find the words in the transcript that state it, and check:
1. It is really said: an idea, suggestion, example, question, opinion, musing or side remark is not a decision and not a task; garbled words and small talk are not facts.
2. Every detail (a time, a date, an availability, a number, a person, a customer, a company) belongs to the same one in the transcript as in the item.
3. Tasks: the owner is the person who said they will do it, or agreed when asked; if the transcript says it is already done, it is not a task.

Answer with one JSON object: {{"checks": [{{"id": "T1", "words": "...", "action": "keep" | "fix" | "drop", "text": "...", "owner": "..." or null}}]}}
- One entry per item, in order. "words": the few words from the transcript that state it, copied exactly, or "" if there are none.
- "keep": right as it is. "fix": rewrite it correctly in "text" (and "owner" for a task), same language as before. "drop": no words state it, or it is an idea or remark rather than a decision or task.
- For "keep" and "drop", "text" is "".
Return only the JSON object."""


def variant_sv2(body):
    b = s_body(body)
    resp, secs = post(b)
    a_reply = content(resp)
    s0 = loads(a_reply)
    b2 = json.loads(json.dumps(b))
    b2['messages'] = b2['messages'] + [{'role': 'assistant', 'content': a_reply},
                                       {'role': 'user', 'content': VERIFY2.format(items=render_items(s0))}]
    sch = json.loads(json.dumps(VERIFY_SCHEMA))
    it = sch['properties']['checks']['items']
    it['properties'] = {'id': {'type': 'string'}, 'words': {'type': 'string'}, **{k: v for k, v in it['properties'].items() if k not in ('id', 'problem')}}
    it['required'] = ['id', 'words', 'action', 'text', 'owner']
    b2['response_format'] = {'type': 'json_schema', 'json_schema': {'name': 'checks', 'schema': sch}}
    resp2, secs2 = post(b2)
    checks = loads(content(resp2))['checks']
    fixed, changes = apply_checks(s0, checks)
    t = timing(resp2, secs2)
    t['secs_total'] = round(secs + secs2, 2)
    return fixed, t, {'checks': checks, 'changes': changes, 'first': s0}


def main():
    tsv, runs, variants = sys.argv[1], int(sys.argv[2]), sys.argv[3].split(',')
    meetings = [l.split('\t')[:2] for l in open(tsv).read().splitlines() if l.strip()]
    os.makedirs(f'{R}/out', exist_ok=True)
    stats = open(f'{R}/stats.jsonl', 'a')
    for run in range(int(os.environ.get('RUN_FROM', '1')), runs + 1):
        for mid, _ in meetings:
            cap = f'{R}/capture/{mid}.json'
            if not os.path.exists(cap):
                print('no capture', mid); continue
            body = json.load(open(cap))['request']
            if not body['messages'][1]['content'].startswith('Transcript:'):
                print('read in parts (map-reduce), only A through sumbench', mid); continue

            def save(var, s, t, extra):
                json.dump({'summary': s, 'extra': extra}, open(f'{R}/out/{mid}.{var}.{run}.json', 'w'), ensure_ascii=False, indent=1)
                stats.write(json.dumps({'id': mid, 'variant': var, 'run': run, 'stats': t}) + '\n'); stats.flush()
                print(mid, var, run, t, extra.get('changes', ''), flush=True)

            done = lambda v: os.path.exists(f'{R}/out/{mid}.{v}.{run}.json')
            if ('A' in variants and not done('A')) or ('V' in variants and not done('V')):
                resp, secs = post(body)
                a_reply = content(resp)
                save('A', loads(a_reply), timing(resp, secs), {})
                if 'V' in variants:
                    try:
                        s, t, extra = variant_v(body, a_reply)
                    except Exception as e:
                        print(mid, 'V', run, 'FAILED', repr(e)[:200], flush=True)
                        continue
                    t['secs_total'] = round(secs + t['secs'], 2)
                    save('V', s, t, extra)
            for v, fn in (('S', variant_s), ('X', variant_x), ('SQ', variant_sq), ('SV2', variant_sv2)):
                if v in variants and not done(v):
                    try:
                        save(v, *fn(body))
                    except Exception as e:  # a broken reply counts as a failure, the bench goes on
                        print(mid, v, run, 'FAILED', repr(e)[:200], flush=True)
                        stats.write(json.dumps({'id': mid, 'variant': v, 'run': run, 'failed': repr(e)[:200]}) + '\n'); stats.flush()


if __name__ == '__main__':
    main()
