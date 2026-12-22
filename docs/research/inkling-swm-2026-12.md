# Inkling 2 Mini and symbolic world models (SWM): anything for Sokki? (22 Dec 2026)

**Task (Robin, 22 Dec 2026, via the release manager):** a post by Yu Su
(NeoCognition, 21 Dec) says Thinking Machines' open model Inkling 2 Mini
plus a "symbolic world model" (SWM) reaches near-Opus success on a work
benchmark, on a MacBook, at almost no cost. "Let an agent investigate and
see if this is integratable into Sokki." Research only; a hands-on run only
if it fits the 6.4 GB per-job memory limit.

## Short version

- **Inkling 2 Mini as Sokki's model: no, not as a default.** Apache 2.0 and
  open, but 26.4B parameters; the smallest usable quant (Q4) is 16.6 GB,
  even the 1-bit quant 7.8 GB. Sokki's built-in Gemma 4 E4B uses 5.5 GB.
  German is not named on the model card. Anyone with a 32 GB Mac can
  already use it today through Sokki's existing `local` (Ollama) provider,
  without a code change; untested for German summaries.
- **SWM: an idea, not a component.** The method is NeoCognition's; no code,
  no paper, no licence, only a blog post and a design-partner programme.
  The SWM is built by a strong model (Opus 5.5) in an apprentice phase and
  then *used* by the small one. The open ancestor is SkillWeaver (OSU,
  Yu Su's group, 2025): agents distil practice into tested code skills.
- **What fits Sokki:** the "learn once with the expensive model, run with
  the cheap one" pattern for the tasks workflow ("Aufgaben abarbeiten
  lassen"): the person's Claude Code / Codex keeps a per-person work model
  (tools, rules, scripts) in the workflow folder, and later runs reuse it,
  possibly with a local model through OpenCode. Worth a small prototype
  later; no evidence yet that it helps Sokki's jobs.
- **No hands-on run:** every Inkling quant is above the 6.4 GB job limit,
  so none was run (limit not raised).

## Inkling 2 Mini (Thinking Machines, 20 Nov 2026)

| | |
|---|---|
| Parameters | 26.4B total; MoE, 8 of 128 experts; 3.4B active per pass, ~5.4B with its three loops ("looped transformer": the middle two of four blocks run three times with shared weights) [1][2] |
| Licence | Apache 2.0 plus a Model Acceptable Use Policy [1][3] |
| Weights | official checkpoint ~20 GB (NVFP4 + MXFP8) [1] |
| GGUF (Unsloth) | IQ1_S 7.76 GB · Q2_K_XL 9.14 · IQ3_XXS 11.66 · Q3_K_XL 13.63 · Q4_K_M 16.61 · Q8_K_XL 22.87 [4] |
| MLX | mlx-community 4-bit 17.3 GB [5] |
| Runtimes | Ollama (Mac, 32 GB+), llama.cpp GGUF, LM Studio (≥18 GB RAM), vLLM, SGLang, Exo [1][6] |
| Memory | official: Apple silicon with 32 GB or more; Unsloth/LM Studio: 16–18 GB for 4-bit [1][6] |
| Speed | 125 tok/s M5 Max 48 GB, 210 tok/s M5 Ultra (exolabs, quoted by VentureBeat); no M1–M4 figures found [7] |
| Context | up to 1M tokens; text and image in [1] |
| Languages | "English, general multilingual support"; German not named [1] |
| Quality | ties Qwen3.8-27B on the AA Intelligence Index (20.1), far above Gemma 4 31B (4.4); weaker on multi-turn chat and knowledge; hallucination rate worse than Qwen3.8-27B (non-hallucination 63.4 % vs 71.4 %) [1][2] |
| Caveats | reasoning cannot be fully switched off; sometimes loops in long reasoning; tool use less reliable than larger models; may act destructively without asking [1] |
| Cloud | OpenRouter, $0.15 / $0.50 per M tokens in/out [2] |

### Fit per Sokki job

- **Summaries, "ask Sokki", workflow chat:** over the built-in budget
  (`summary-quality-2026-12.md`: nothing above ~6.4 GB as default; Robin
  10 Dec: larger local models only as an option). Same position as Gemma 4
  26B-A4B and Qwen4-35B-A3B (`qwen4-availability-2026-12.md`). The
  hallucination figure is a warning sign for summaries, where mix-ups are
  the main fault.
- **Dictation cleanup:** needs sub-second latency next to the speech model;
  a 16 GB model does not fit beside it on most Macs.
- **8 GB Macs, Windows/Linux office PCs:** out of reach at any quant.
- **Agentic work (tasks workflow, computer use):** the model card's own
  computer-use and tool-use caveats argue against unattended runs;
  ScreenSpot Pro 76.5 % but no OSWorld figure from Thinking Machines [1].

## Symbolic world models (NeoCognition, Dec 2026)

From the blog post [8] (the X thread [9] adds the Inkling numbers):

- **What it is:** "the deep knowledge, structure, and workflows that define
  a job, written as structured files and code". Three parts: a map of the
  software (what each button does), knowledge of the business (policies,
  vendors, people, how work is judged), and programmatic skills (programs in
  a domain-specific language with pre/postconditions and exception
  handling, after SkillWeaver [10]).
- **How it is learned:** online, while doing tasks with reviewer feedback
  (ApprenticeBench apprentice phase: 100 accounting tasks in Odoo). In the
  evaluation **one SWM, learned by Opus 5.5** (learning cost ~$2.7–3.1 per
  task), is used by every model in the expert phase. So the small model
  does not build its own expertise; it borrows the frontier model's.
- **At run time:** the agent reads the map and knowledge and calls skills
  instead of clicking step by step (task 5 of the demo: 17 skill runs, no
  own action). Fewer steps, less thinking needed.
- **Numbers (company's own, ApprenticeBench is their own benchmark, no
  peer review):** DeepSeek V4.1 Flash 86 % at $0.14 vs Opus 5.5 with memory
  notes 88 % at $12.29; Qwen 3.8 27B 0 % → 80 %; pass^4 gap halved; an
  SWM from a $312 learning run beats $6,820 of RL (11 %). Thread: Inkling 2
  Mini 18 % → 72–82 %, 76 % on a MacBook at $0.0006 electricity. OSWorld
  2.1 (offline subset), AutomationBench, ServeLearnBench also up.
- **Open?** No. No code, paper or licence; the GitHub org has no SWM repo.
  Offered to design partners ("hosted by us or on your own hardware") [8].
  A third-party toy repo exists and is unrelated [11].

### What Sokki could take from it

Sokki already learns per person: vocabulary and typo fixes, speaker names,
the names check, and workflows the person's agent writes into hooks.toml.
What it lacks is learning *across workflow runs*. Each "Aufgaben abarbeiten
lassen" run starts from zero in `<app data>/workflows/<meeting>/`.

An SWM-style prototype would:

1. Keep one per-person folder (e.g. `<app data>/workflows/_model/`):
   `map.md` (the person's tools: mail client, where files go), `rules.md`
   (who gets which kind of mail, formats, sign-offs, learned from what the
   person sent, edited or dropped), `skills/` (scripts the agent wrote and
   tested, e.g. "draft follow-up mail to an external person").
2. Let the person's Claude Code / Codex update it after each run, with the
   person's own outcome (sent / edited / dropped on Aufgaben) as feedback.
3. Let later runs read it first; then try the same runs with a local model
   through OpenCode + Ollama on a 32 GB Mac and compare.

Limits: it is plain text and scripts, so it stays local and the person can
read it; but the learning step runs on the person's cloud agent (the note
goes to that vendor, as today). A local model executing skills still needs
memory most Sokki users lack. No measurement shows that Sokki's jobs (a
handful of tasks per meeting, each different) repeat enough for skills to
pay off; accounting bills repeat, meeting follow-ups vary more.

## Not done

- No run of Inkling 2 Mini (every quant > 6.4 GB job limit). A run on
  Robin's 32 GB Mac needs the limit lifted for one job (~17 GB, Q4).
- No German summary or cleanup measurement exists for Inkling anywhere.
- The sibling experiment `claude-r/reasoning-core-experiment` (pruned
  Qwen MoE for summaries) was not finished when this was written; its card
  notes that published pruned variants start at 10.6 GB, also above the
  budget.

## Sources

1. Thinking Machines, Inkling 2 Mini announcement and model card, 20 Nov
   2026: https://thinkingmachines.ai/news/inkling-2-mini ,
   https://thinkingmachines.ai/model-card/inkling-2-mini/ ,
   https://huggingface.co/thinkingmachines/Inkling-2-Mini
2. Artificial Analysis: https://artificialanalysis.ai/articles/inkling-2-mini ;
   Neurohive: https://neurohive.io/en/news/inkling-2-mini-thinking-machines-open-looped-model/
3. AUP: https://thinkingmachines.ai/model-acceptable-use-policy/
4. https://huggingface.co/unsloth/Inkling-2-Mini-GGUF (file sizes from the HF tree API, 22 Dec)
5. https://huggingface.co/mlx-community/Inkling-2-Mini-4bit
6. Penchan: https://penchan.co/en/ai/inkling-2-mini/
7. VentureBeat: https://venturebeat.com/technology/thinking-machines-wows-with-inkling-2-mini-looped-transformer-model-that-runs-locally-on-laptops
8. NeoCognition, "Continual learning is world modeling", Dec 2026 (read in a
   browser; the page renders by script):
   https://neocognition.io/blog/continual-learning-is-world-modeling
9. Yu Su on X, 21 Dec 2026: https://x.com/ysu_nlp/status/2135058002109751521
10. Zheng et al., SkillWeaver, 2025: https://arxiv.org/abs/2504.07079
11. https://github.com/tjonesy10/just-keep-swm-ing (unofficial, not NeoCognition's)
