# Qwen4: what is out, and whether it matters for Sokki (5 December 2026)

**Task (Robin, 5 Dec):** a video says Qwen 4 is out; our tests were on
Qwen3.5. Which Qwen4 models exist, and are smaller ones out? No model was
run; these are published figures.

## Result

- One open-weight Qwen4 model: **Qwen4-35B-A3B** (and its FP8 repository),
  on Hugging Face since 3 December, Apache 2.0, with image and video input,
  1,048,576 tokens of context. 35B parameters (about 3B active per token),
  plus a 20B n-gram table ("engram") and a 2B prediction head (MTP).
- No Qwen4 at 27B, 9B or 4B. The model card says the open Qwen4 series "is
  now on its way", with no sizes or dates. Qwen4-Max is cloud only.
- Newest official small Qwen: still **Qwen3.5** (0.8B, 2B, 4B, 9B,
  February 2026). Qwen3.6 and 3.8 came only at 27B and above. Sokki's
  research tested Qwen3.5 0.8B–9B.

## Size

Unsloth GGUF, GB as listed (main weights + engram, which llama.cpp reads
from disk as needed):

| Quant | main | engram file | download |
|---|---|---|---|
| UD-IQ1_S (1-bit) | 9.7 | 11.5 | 21.2 |
| UD-IQ3_XXS | 17.2 | 11.5 | 28.7 |
| UD-Q3_K_XL | 19.3 | 11.5 | 30.8 |
| UD-Q4_K_XL | 24.7 | 11.5 | 36.2 |

Unsloth's memory guide (RAM or unified memory): 1-bit 10–11 GB, 2-bit
12–16, 3-bit 17–19, 4-bit 21–25. It says the 1-bit and smallest 2-bit
quants sometimes loop. Sokki's built-in summary model (Qwen3.5-9B Q4_K_M)
uses 6.4 GB, so no Qwen4 quant fits Sokki's budget.

## Speed, others' measurements

- IAmFabian (video), M4 Pro Mac mini 48 GB, llama.cpp, UD-Q4, no MTP:
  Qwen4-35B-A3B 44 tok/s, Qwen3.8-27B 10 tok/s; about 25 GB loaded at 16k
  context, about 28 GB at 131k. M5 Max 128 GB with MTP: about 70 vs 31
  tok/s. His quality runs were small (four tasks; Qwen4 lost points on one
  coding task).
- Unsloth, M5 Max 128 GB: llama.cpp UD-Q4_K_XL 91 tok/s without MTP.
- No M1 or M2 figures found. No measurement of German meeting summaries or
  dictation cleanup.

## Runtime

llama.cpp needs a build from `master` with PR #33626 (the video: 3 December
or newer). mlx-lm support is not in the official release yet (Hugging Face
blog, 4 December).

## Sources

- https://huggingface.co/Qwen/Qwen4-35B-A3B (model card) and the Hugging
  Face API's model list for `Qwen`, read 5 December.
- https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF (file sizes)
- https://unsloth.ai/docs/models/qwen4 (updated 4 December)
- https://huggingface.co/blog/qwen4 (4 December)
- https://www.youtube.com/watch?v=3I-wgwKp6eY (IAmFabian, 4 December)
