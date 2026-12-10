"""Blind judge packets: per meeting, the notes of several variants shuffled under letters, with the numbered
transcript. Writes $R/<JUDGE_DIR>/<id>.<packet>.md (private) and key.json.
usage: make_judge.py MEETINGS.tsv PACKET VAR:RUN[,VAR:RUN...]
A Gemma variant ("g-…") is read from drafts/ (the model's raw reply) when it is there, else from out/ (the app's notes)."""
import json, os, random, re, sys

R = os.path.join(os.environ.get('SOKKI_EVALS', os.path.expanduser('~/sokki-evals')), 'runs', 'summary-quality')
LINE = re.compile(r'^\[\d+(?::\d+)+\] [^:]+: \S')

RUBRIC = """You are a strict, careful judge of meeting notes. Below is the transcript of a meeting (from speech
recognition, so some words are misheard; speaker labels can be wrong now and then) and several sets of notes written
from it by different systems, under letters. You do not know which system wrote which. The notes are forwarded to
people who were not in the meeting.

For EVERY set of notes, read the title, the TL;DR and every point, decision and task, and compare them with the
transcript. Then give:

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
     suggestion / question / idea stated as decided or done.
   - "invented": not in the transcript at all.
   - "other_wrong": any other factual error.
   Count an error once, at the item where it appears (the TL;DR counts as an item). Do not count style, length or
   language choices.
3. "missing": the number of important decisions or tasks from the transcript the notes leave out (0 if none).
4. "readable" 1-5: how quickly someone who was not there understands the notes and finds what matters, regardless
   of correctness: clear structure, the outcome first, short items, no repetition, no unexplained references.
   5 = scannable at a glance; 3 = usable but long-winded or repetitive; 1 = hard to follow.

Judge each set on its own; the same mistake in two sets counts in both. Be concrete: only mark an error if you can
point at the transcript lines that contradict it (or show it is absent).

Answer with ONLY one JSON object: {"A": {"score": 3, "readable": 4, "errors": [...], "missing": 1}, "B": {...}, ...}
"""


def transcript_lines(note):
    out = []
    for l in open(note).read().splitlines():
        l = re.sub(r'^\*\*(\[[\d:]+\] [^:*]+:)\*\* ', r'\1 ', l)
        if LINE.match(l):
            out.append(l)
    return out


def loads(s):
    return json.loads(s[s.find('{'): s.rfind('}') + 1])


def render(s):
    txt = lambda p: p['text'] if isinstance(p, dict) else p
    summ = s.get('summary', [])
    if isinstance(summ, str):
        summ = [l[2:] if l.startswith('- ') else l for l in summ.splitlines() if l.strip()]
    out = [f'Title: {s.get("title", "")}']
    if s.get('tldr'):
        out.append(f'TL;DR: {s["tldr"]}')
    out.append('Summary:')
    out += [f'- {txt(p)}' for p in summ]
    out.append('Decisions:')
    out += [f'- {txt(p)}' for p in s.get('decisions', [])] or ['- (none)']
    out.append('Tasks:')
    out += [f'- [{(p.get("owner") if isinstance(p, dict) else None) or "no owner"}] {txt(p)}' for p in s.get('action_items', [])] or ['- (none)']
    return '\n'.join(out)


def load(mid, var, run):
    if var.startswith('r16:'):  # notes from the R16 runs (before the TL;DR), for comparison
        p = f'{R}/../r16-summaries/out/{mid}.{var[4:]}.{run}.json'
        if not os.path.exists(p):
            return None
        d = json.load(open(p))
        return d.get('summary') if isinstance(d.get('summary'), dict) else d
    p = f'{R}/drafts/{mid}.{var}.{run}.json'
    if var.startswith('g-') and os.path.exists(p):
        return loads(json.load(open(p))['reply'])
    p = f'{R}/out/{mid}.{var}.{run}.json'
    return json.load(open(p)) if os.path.exists(p) else None


def main():
    tsv, packet, specs = sys.argv[1], sys.argv[2], [x.rsplit(':', 1) for x in sys.argv[3].split(',')]
    J = f'{R}/' + os.environ.get('JUDGE_DIR', 'judge')
    os.makedirs(J, exist_ok=True)
    keyp = f'{J}/key.json'
    key = json.load(open(keyp)) if os.path.exists(keyp) else {}
    for line in open(tsv).read().splitlines():
        mid, note = line.split('\t')[:2]
        got = [(f'{v}.{r}', load(mid, v, r)) for v, r in specs]
        got = [(v, s) for v, s in got if s]
        random.Random(f'{mid}-{packet}-sq').shuffle(got)
        parts = [RUBRIC, '\n# Transcript\n'] + [f'#{i} {l}' for i, l in enumerate(transcript_lines(note), 1)]
        for (v, s), L in zip(got, 'ABCDEFGHIJKL'):
            parts.append(f'\n# Notes {L}\n{render(s)}')
        open(f'{J}/{mid}.{packet}.md', 'w').write('\n'.join(parts) + '\n')
        key[f'{mid}.{packet}'] = {L: v for (v, _), L in zip(got, 'ABCDEFGHIJKL')}
        print(mid, packet, len(got), 'sets')
    json.dump(key, open(keyp, 'w'), indent=1)


if __name__ == '__main__':
    main()
