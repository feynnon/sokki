"""Blind judge packets: per meeting and run, every variant's notes shuffled under letters, with the numbered
transcript. Writes $R/judge/<id>.<run>.md (private) and $R/judge/key.json.
usage: make_judge.py MEETINGS.tsv RUN[,RUN] VARIANTS (e.g. A,V,S,X,cli-sonnet,cli-opus)"""
import json, os, random, re, sys

R = os.path.join(os.environ.get('SOKKI_EVALS', os.path.expanduser('~/sokki-evals')), 'runs', 'r16-summaries')
LINE = re.compile(r'^\[\d+(?::\d+)+\] [^:]+: \S')

RUBRIC = """You are a strict, careful judge of meeting notes. Below is the transcript of a real meeting (from speech
recognition, so some words are misheard; speaker labels can be wrong now and then) and several sets of notes written
from it by different systems, under letters. You do not know which system wrote which.

For EVERY set of notes, read every point, decision and task and compare it with the transcript. Then give:

1. "score" 1-5: overall usefulness and correctness for someone who missed the meeting.
   5 = all main topics, decisions and tasks with the right owners, no wrong facts.
   4 = small gaps or one minor inaccuracy. 3 = useful but with a real mistake or clear gaps.
   2 = several mistakes or misses the main content. 1 = misleading or mostly wrong.
2. "errors": a list of every wrong item, each {"type", "item", "why"}. "item" quotes the first words of the item (max 8
   words), "why" says in max 15 words what the transcript says instead. Types:
   - "detail_moved": a time, date, weekday, availability, number, price, person or task attached to the wrong
     customer, person, company, project or topic (the transcript says it about another one).
   - "done_as_open": listed as a task / to do, but the transcript says it is already done.
   - "wrong_owner": a task given to the wrong person (or the wrong side, e.g. us vs. the customer).
   - "unclear_as_fact": stated as fact although it comes from garbled/unclear speech or small talk, or a plan /
     suggestion / question stated as decided or done.
   - "invented": not in the transcript at all.
   - "other_wrong": any other factual error.
   Count an error once, at the item where it appears. Do not count style, length or language choices.
3. "missing": the number of important decisions or tasks from the transcript the notes leave out (0 if none).

Judge each set on its own; the same mistake in two sets counts in both. Be concrete: only mark an error if you can
point at the transcript lines that contradict it (or show it is absent).

Answer with ONLY one JSON object: {"A": {"score": 3, "errors": [...], "missing": 1}, "B": {...}, ...}
"""


def transcript_lines(note):
    # Note lines look like "**[00:01] Name:** text"; the bench sends "[00:01] Name: text".
    out = []
    for l in open(note).read().splitlines():
        l = re.sub(r'^\*\*(\[[\d:]+\] [^:*]+:)\*\* ', r'\1 ', l)
        if LINE.match(l):
            out.append(l)
    return out


def render(s):
    out = []
    summ = s.get('summary', [])
    if isinstance(summ, str):
        summ = [l[2:] if l.startswith('- ') else l for l in summ.splitlines() if l.strip()]
    txt = lambda p: p['text'] if isinstance(p, dict) else p
    out.append('Summary:')
    out += [f'- {txt(p)}' for p in summ]
    out.append('Decisions:')
    out += [f'- {txt(p)}' for p in s.get('decisions', [])] or ['- (none)']
    out.append('Tasks:')
    out += [f'- [{p.get("owner") or "no owner"}] {p["text"]}' for p in s.get('action_items', [])] or ['- (none)']
    return '\n'.join(out)


def load(mid, var, run):
    p = f'{R}/out/{mid}.{var}.{run}.json'
    if not os.path.exists(p):
        return None
    d = json.load(open(p))
    return d.get('summary') if isinstance(d.get('summary'), dict) else d


def main():
    tsv, runs, variants = sys.argv[1], [int(x) for x in sys.argv[2].split(',')], sys.argv[3].split(',')
    J = f'{R}/' + os.environ.get('JUDGE_DIR', 'judge')
    os.makedirs(J, exist_ok=True)
    keyp = f'{J}/key.json'
    key = json.load(open(keyp)) if os.path.exists(keyp) else {}
    for line in open(tsv).read().splitlines():
        mid, note = line.split('\t')[:2]
        lines = transcript_lines(note)
        for run in runs:
            got = [(v, load(mid, v, run)) for v in variants]
            got = [(v, s) for v, s in got if s]
            rnd = random.Random(f'{mid}-{run}-r16')
            rnd.shuffle(got)
            letters = 'ABCDEFGHIJ'
            parts = [RUBRIC, '\n# Transcript\n'] + [f'#{i} {l}' for i, l in enumerate(lines, 1)]
            for (v, s), L in zip(got, letters):
                parts.append(f'\n# Notes {L}\n{render(s)}')
            open(f'{J}/{mid}.{run}.md', 'w').write('\n'.join(parts) + '\n')
            key[f'{mid}.{run}'] = {L: v for (v, _), L in zip(got, letters)}
            print(mid, run, len(got), 'sets', len(lines), 'lines')
    json.dump(key, open(keyp, 'w'), indent=1)


if __name__ == '__main__':
    main()
