# Summary quality bench (Dec 2026)

The bench behind `docs/research/summary-quality-2026-12.md`. Builds on `../r16-summaries/` (its `sumbench`, now
with `PROMPT_FILE`, `CTX` and Codex) and its private set `r16-summaries`. Everything it writes holds meeting text
and goes to `$SOKKI_EVALS/runs/summary-quality/`, never into the repo.

Prompts (templates in `DEFAULT_PROMPT`'s form, passed as the person's own prompt): `today` (Sokki's), `r` (today
+ the commitment rules of branch `t3/summary-mixups-2`), `p2` (written for readers who were not there: one point
per topic with a topic label, outcome first, short tasks, a milder commitment rule), `p2r` (p2's form + the
commitment rules).

    R=$SOKKI_EVALS/runs/summary-quality
    # Gemma (heavy: Sokki's llama-server; per meeting one summary through meeting-core, then drafts by replay):
    ~/.local/bin/build-slot submit --priority low --name "sq: Gemma" -- env PROMPTS="today p2" ./run.sh $R/m1-7.tsv 3
    # long meetings, larger context, no drafts:
    ~/.local/bin/build-slot submit --priority low --name "sq: long" -- env CTX=32768 PROMPTS=today NODRAFTS=1 ./run.sh $R/long.tsv 1
    python3 vote.py g-today 3          # majority vote over 3 drafts (no model)
    # the person's Claude Code / Codex (not heavy):
    ./cli.sh $R/m1-8.tsv 2 claude sonnet p2
    CODEX_BIN=$R/codex-high.sh TAG=-high ./cli.sh $R/u1-4.tsv 2 codex "" today
    # blind judges: packets, then one fresh Claude Code (Opus, no tools) per packet
    python3 make_judge.py $R/m1-7.tsv G g-today:1,g-p2:1,g-todayvote:1
    ./judge_cli.sh judge
    python3 score_judge.py judge
