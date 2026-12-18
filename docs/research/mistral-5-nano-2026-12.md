# Mistral 5 Nano ("NemoChonk") as a Sokki model, 18 Dec 2026

**Task:** Robin asked whether Mistral 5 Nano, released in preview on
18.12.2026 (95B parameters, about 7B active per token), fits Sokki for
summaries, and how much memory it needs loaded.

**Result: too big to run on the Mac. Usable only through the cloud, for example OpenCode with OpenRouter.**

- In a mixture-of-experts model like this one, every expert has to be in
  memory even though only about 6.7B parameters compute per token. The
  sizes reported so far:
  - MXFP4 GGUF: 59.9 GB, about 64 GB with the vision part.
  - IQ2_M: 37 GB.
  - The smallest community build: 30.7 GB on disk and 29.8 GB in GPU
    memory, plus 0.8 GB of context at 32k tokens.
- Sokki's budget for its summary model is 6.4 GB (Qwen3.5-9B Q4_K_M,
  `.claude/rules/building.md`). Even the 2-bit build is about 5 times that.
  It doesn't fit on 16 or 32 GB Macs next to the other apps (the test Mac
  is an M1 Pro with 32 GB), and quality at 2 bits is untested.
- In the cloud it costs very little: $0.105 per million input tokens and
  $0.30 per million output tokens (Mistral's price). A one-hour meeting,
  about 15k tokens in and 1k out, costs about $0.002.
- Sokki's engine already talks to any OpenAI-compatible server
  (`meetings.llm_provider = "local"`, `meetings.llm_base_url`, CONFIG.md), so an
  OpenRouter, Mistral or company server works without new code. Only the
  settings field for the address is missing (corrected 18.12. after the CEO
  review; an earlier version said "only through OpenCode"). With a cloud
  endpoint the transcript leaves the Mac, the same as with Claude Code or
  Codex.
- Not measured: summary quality on Sokki's eval set. Run that before
  offering it.

**Sources** (all from the release week; the GGUF sizes are community
builds and may change):
- https://huggingface.co/loom-fun/NemoChonk-Nano-95B-A7B-Preview-GGUF
- https://huggingface.co/Me-Daniel/NemoChonk-Nano-95B-A7B-Preview-30.7GB-GGUF
- https://www.pondhouse-data.com/blog/mistral-5-nano-nemochonk-local-benchmark
- https://aicrier.com/post/i9vccocy20lxxagtst9t
- The release post Robin pasted (prices, Artificial Analysis index 36 for
  Nano and 40.4 for Flash)

**Follow-up, same day: is there a smaller one?** No. Mistral 5 so far is
only Nano (95.2B, 6.7B active) and Flash (422.1B, 24.1B active). Both are
MoE models, and the "7B" in the release post means the active parameters.
Nano fits on one Hopper GPU (about 58 GiB in MXFP4 according to vLLM), on a
Mac Studio with 64 GB or more, or on a 128-GB Strix Halo box. Because only
6.7B parameters compute per token, it runs about as fast as a 7B model.
That makes it a model for a company's own server that the whole team
reaches through `meetings.llm_base_url` (an OpenAI-compatible endpoint), not for a laptop.
Sources: https://github.com/mistral/Mistral5-NemoChonk-Preview ·
https://cellcog.ai/blog/mistral-5-flash-nano/ ·
https://www.pondhouse-data.com/blog/mistral-5-nano-nemochonk-local-benchmark
