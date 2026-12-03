# R16 bench: summaries that mix up topics and owners

The bench behind `docs/research/summary-mixups-2026-12.md`. Data: the private set `r16-summaries`
(`docs/evals.md`). Everything it writes holds meeting text and goes to
`$SOKKI_EVALS/runs/r16-summaries/`, never into the repo.

    cd scripts/r16-summaries
    (cd sumbench && cargo build --target-dir "$SOKKI_EVALS/runs/r16-summaries/sumbench-target")
    D=$SOKKI_EVALS/r16-summaries/data
    # Gemma (heavy: Sokki's llama-server; low priority, small chunks):
    ~/.local/bin/build-slot submit --priority low --name "r16: Gemma" -- ./run.sh $D/m1-4.tsv 1 A,S,SQ
    # today's code end to end, as variant "new":
    ~/.local/bin/build-slot submit --priority low --name "r16: Gemma" -- env NEWVAR=new ./run.sh $D/m1-4.tsv 1 -
    # the person's Claude Code (not heavy):
    CLAUDE_BIN=~/.local/bin/claude ./cli_runs.sh $D/meetings.tsv 1 sonnet
    # blind judges: packets, then one Claude agent per few packets writes <packet>.verdict.json
    JUDGE_DIR=judge python3 make_judge.py $D/meetings.tsv 1 A,S,cli-sonnet
    JUDGE_DIR=judge python3 score_judge.py

Variants (`bench.py`): A today's request (captured byte for byte from meeting-core through
`../summary-citations/proxy.py`), V + a check turn, S speaker turns, X facts first, SQ speaker turns +
agreed words, SV2 speaker turns + a stricter check turn. Set `RUN_FROM=2` for a second run.
