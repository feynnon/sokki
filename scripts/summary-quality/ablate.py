"""Ablations of today's captured request (Gemma's drafts by replay): why Gemma made more R16 errors on 10 Dec
than in the R16 round of 2 Dec. Variants: g-notldr (no "tldr" field, rule or schema entry), g-oldgloss (the
dictionary line of the 2 Dec capture, 40 terms, instead of today's), g-notldr-oldgloss (both).
Writes $R/drafts/<id>.<var>.<k>.json (private). usage: ablate.py ID N   (run.sh's server on PORT)"""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from drafts import R, post

OLD = os.path.join(R, '..', 'r16-summaries', 'capture')
TLDR_RULE = '- "tldr": one or two plain sentences on top of the notes: the outcome of the meeting, what someone who missed it needs to know first. Only what the points, decisions and tasks above say.\n'


def gloss_line(s):
    return next((l for l in s.split('\n') if l.startswith('- Names and terms')), None)


def notldr(b):
    s = b['messages'][0]['content']
    assert TLDR_RULE in s and ', "tldr": "..."}' in s
    b['messages'][0]['content'] = s.replace(TLDR_RULE, '').replace(', "tldr": "..."}', '}')
    sch = b['response_format']['json_schema']['schema']
    sch['properties'].pop('tldr'); sch['required'].remove('tldr')
    return b


def oldgloss(b, mid):
    old = gloss_line(json.load(open(f'{OLD}/{mid}.json'))['request']['messages'][0]['content'])
    s = b['messages'][0]['content']
    new = gloss_line(s)
    b['messages'][0]['content'] = s.replace(new, old) if old else s.replace(new + '\n', '')
    return b


def main():
    mid, n = sys.argv[1], int(sys.argv[2])
    base = json.load(open(f'{R}/capture/{mid}.today.json'))['request']
    stats = open(f'{R}/stats.jsonl', 'a')
    cp = lambda: json.loads(json.dumps(base))
    for var, body in (('g-notldr', notldr(cp())), ('g-oldgloss', oldgloss(cp(), mid)),
                      ('g-notldr-oldgloss', oldgloss(notldr(cp()), mid))):
        for k in range(1, n + 1):
            out = f'{R}/drafts/{mid}.{var}.{k}.json'
            if os.path.exists(out):
                continue
            try:
                reply, st = post(body)
                json.loads(reply[reply.find('{'): reply.rfind('}') + 1])
            except Exception as e:
                print(mid, var, k, 'FAILED', repr(e)[:150], flush=True); continue
            json.dump({'reply': reply, 'stats': st}, open(out, 'w'), ensure_ascii=False)
            stats.write(json.dumps({'id': mid, 'variant': var, 'run': k, 'stats': st}) + '\n'); stats.flush()
            print(mid, var, k, st, flush=True)


if __name__ == '__main__':
    main()
