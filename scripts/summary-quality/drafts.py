"""More drafts of one meeting's captured requests (llama-server keeps the transcript in its cache, so a draft
costs only the writing), and the "late" variant: prompt p2 with the instructions after the transcript, in one
user message. Raw replies (with the model's cites) go to $R/drafts/<id>.<variant>.<k>.json (private).
usage: drafts.py ID N   env PROMPTS (default "today p2"), NOLATE=1"""
import json, os, sys, time, urllib.request

R = os.path.join(os.environ.get('SOKKI_EVALS', os.path.expanduser('~/sokki-evals')), 'runs', 'summary-quality')
PORT = int(os.environ.get('PORT', '18151'))


def post(body):
    t0 = time.time()
    req = urllib.request.Request(f'http://127.0.0.1:{PORT}/v1/chat/completions', data=json.dumps(body).encode(),
                                 headers={'Content-Type': 'application/json'})
    with urllib.request.urlopen(req, timeout=900) as r:
        resp = json.loads(r.read())
    t = resp.get('timings', {})
    return resp['choices'][0]['message']['content'], {'secs': round(time.time() - t0, 2), 'prompt_n': t.get('prompt_n'),
                                                       'cache_n': t.get('cache_n'), 'predicted_n': t.get('predicted_n')}


def late(body):
    b = json.loads(json.dumps(body))
    sys_m, user = b['messages'][0]['content'], b['messages'][1]['content']
    b['messages'] = [{'role': 'user', 'content': user + '\n\n' + sys_m}]
    return b


def main():
    mid, n = sys.argv[1], int(sys.argv[2])
    os.makedirs(f'{R}/drafts', exist_ok=True)
    stats = open(f'{R}/stats.jsonl', 'a')
    jobs = []
    for p in os.environ.get('PROMPTS', 'today p2').split():
        p = p + os.environ.get('MODEL_TAG', '')
        cap = f'{R}/capture/{mid}.{p}.json'
        if not os.path.exists(cap):
            continue
        c = json.load(open(cap))
        if not c['request']['messages'][1]['content'].startswith('Transcript:'):
            print('read in parts, no drafts', mid); return
        json.dump({'reply': c['response']['choices'][0]['message']['content'], 'stats': {'secs': round(c['secs'], 2)}},
                  open(f'{R}/drafts/{mid}.g-{p}.1.json', 'w'), ensure_ascii=False)
        jobs += [(f'g-{p}', k, c['request']) for k in range(2, n + 1)]
        if p == 'p2' and not os.environ.get('NOLATE'):
            jobs += [('g-p2late', k, late(c['request'])) for k in (1, 2)]
    for var, k, body in jobs:
        out = f'{R}/drafts/{mid}.{var}.{k}.json'
        if os.path.exists(out):
            continue
        try:
            reply, st = post(body)
            json.loads(reply[reply.find('{'): reply.rfind('}') + 1])
        except Exception as e:
            print(mid, var, k, 'FAILED', repr(e)[:150], flush=True)
            stats.write(json.dumps({'id': mid, 'variant': var, 'run': k, 'failed': repr(e)[:150]}) + '\n'); stats.flush()
            continue
        json.dump({'reply': reply, 'stats': st}, open(out, 'w'), ensure_ascii=False)
        stats.write(json.dumps({'id': mid, 'variant': var, 'run': k, 'stats': st}) + '\n'); stats.flush()
        print(mid, var, k, st, flush=True)


if __name__ == '__main__':
    main()
