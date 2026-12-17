# Vegaflow (vegaflow.dev): talk to your Mac, it acts (17 Dec 2026)

**Task (Robin, 17 Dec 2026):** "https://vegaflow.dev/ I'm considering adding this
capability to Sokki!" Later the same day he sent its LinkedIn launch post: "this is
supposed to be open source as well, apparently". Research what it does, check whether it
is open source, map it onto Sokki and propose ways to add it. Nothing is built until
Robin decides.

**How:** vendor site, privacy policy and terms, the launch post and its video captions,
GitHub and Hugging Face, all fetched 17 Dec. The app was downloaded and its bundle
inspected **without running it** (running it needs an account and would ask for
Accessibility, Microphone and Screen Recording on Robin's Mac). Only facts about how it is
built are noted here; its code is proprietary and nothing of it is copied.
Report for Robin: https://claude.ai/artifact/3XFtJj7fWn7uBDULMSxzzJ (copy in the vault's
`reports/vegaflow-2026-12.html`). Design boards: canvas page "Offen · Sag's Sokki",
https://claude.ai/artifact/CgS3dPVoeBLAUoJ2Lt1FFF#page-offen-sags-sokki.

Read with it: `skydive-2026-12.md` (OpenAI's cloud version of the same idea, 15 Dec) and
`scribe-mode-2026-12.md` (Sokki's writing mode, which already reads the front window).

## What it is

- A Mac voice agent. Tagline: "Press space. Talk. Done." — "A voice agent that runs on
  your Mac. Say what you want; it opens, clicks, types and searches for you." [1]
- Examples on the site: open safari; search youtube for rain sounds; play the first video;
  pause; put this window on the left half; scroll down a bit; new tab [1]. The launch video
  adds other languages ("Busca auriculares en Amazon"), "open the first result" and "put a
  note saying compare prices at the top right" [5].
- Features named [1]: hands-free ("a pause sends it"); "learns as you go" (remembers your
  apps and pages, gets quicker each visit); "writes on screen" (marks a spot with a note);
  "asks first" (sending, paying or deleting waits for your OK); "stop anytime" (Esc Esc, or
  move the mouse).
- Version 0.2.7, macOS 26 or later, Apple silicon only [1]. Launched 16 Dec 2026 [5].
  Maker: "Embedding Space" (bundle id `in.embedding.vegaflow`, `package.json` author).
- **Price:** free; no pricing page (`/pricing` is 404). An account is required ("You need
  an account to use Vegaflow"); sign-in through Clerk with email, Google or GitHub [3].
- **Licence:** proprietary. Terms: "Vegaflow is proprietary software" [3]; the app's
  `package.json` says `"license": "UNLICENSED"`. No public repo. An open computer-use
  directory lists it as "Apache 2.0 engine · Closed free app" [6].

## How it works (from the app bundle, 17 Dec)

- **Electron app** (1.1 GB installed) plus a native Swift helper `vegaflow-helper` for the
  microphone, Accessibility and actions; dependencies `node-llama-cpp`, `onnxruntime-node`,
  the Anthropic, OpenAI and Google SDKs, `electron-updater`.
- **Speech:** FluidAudio (Apache-2.0 Swift SDK, [9]) streaming recognition with end-of-turn
  detection; engine names in the code: Nemotron, Parakeet, Cohere, picked per language.
  Speech models download on first use.
- **Three tiers, cheapest first.** Its own description: "Rules, a continuously learning
  reader, and an LLM only when needed."
  1. Rules for known commands (apps, sites, windows, scrolling, media).
  2. The "reader": **Laya** (Apache-2.0, ~0.4B, a non-autoregressive classifier that answers
     typed choices in one forward pass [7]), shipped in the bundle as int8 ONNX (~650 MB),
     with a native "learner" head that is refitted on the person's own requests (stored as
     `intent_rows.jsonl`). It acts alone above a trust of 0.9.
  3. A generative model only when needed: **Qwen3.5-0.8B Q4_K_M** (~530 MB GGUF, downloaded
     from Hugging Face) through llama.cpp; or, when the person adds a key, Claude Haiku 5.5,
     GPT-5 nano, Gemini 2.5 Flash-Lite, Ollama or a custom server.
- **Seeing the screen:** through Accessibility (buttons, fields, text of the front app), not
  screenshots [2]. A cloud model gets "a text description of your screen (such as button
  names, window titles and selected text)" [2].
- **Guards:** a block list for destructive shell commands, secrets (API keys, card numbers)
  and terminals; sending, paying, deleting wait for a yes.
- **Privacy** [2]: audio not saved, no screenshots kept, a text log of requests and what it
  learned in `~/Library/Application Support/Vegaflow`, "capped at a few megabytes"; no
  telemetry. Leaves the Mac: the account (Clerk), update checks every few hours, model
  downloads, and the request plus screen text when a cloud model is switched on.

**Not verified:** how well or how fast it works (not run; the launch post's comments ask
about latency and prompt injection from screen text, both unanswered [5]); the size claim
"800M SLM" matches the Qwen3.5-0.8B file, but which tier handles which share of commands is
unknown.

## Open source: what is open, and what Sokki could take

| Project | Licence | What it is | Activity (17 Dec) | Use for Sokki |
|---|---|---|---|---|
| Vegaflow app | proprietary | the app | 0.2.7, 16 Dec | ideas only, no code |
| Laya [7] | Apache-2.0 | ~0.4B classifier, typed decisions in one pass, 100+ languages; ONNX and GGUF | 36.4k stars, pushed 14 Dec | a fast "which command is this?" step before the language model; measure first |
| VegaML [8] | Apache-2.0 | typed decisions from a frozen LM plus a 14M engine, calibrated, abstains | 328 stars, pushed 4 Dec | same, heavier; not needed |
| FluidAudio [9] | Apache-2.0 | Swift speech SDK (Parakeet, streaming, end of turn) | 3.4k stars, pushed 12 Dec | Sokki already runs Parakeet through transcribe.cpp; nothing needed |
| open-skydive [10] | MIT | open voice-and-screen agent, Mac app plus Rust clients for Windows and Linux; screenshots plus element numbers; cloud or local models | 3.8k stars, pushed 16 Dec | closest open code: action set, Esc-Esc, dry-run, Rust clients; MIT fits Sokki's MIT crates |

Apache-2.0 code may go into Sokki's MIT crates and the GPL-3.0 parts (keep its licence and
NOTICE). Robin's "open source" note fits Laya and VegaML, not Vegaflow itself.

**Ideas worth taking (no code):** the three tiers (rules → small classifier → language
model only when needed) so most commands are instant; learning from the person's own
commands; reading the screen through Accessibility instead of screenshots; the hold before
send, pay or delete; Esc-Esc and "move the mouse" to stop; a short note on screen.

## Mapped onto Sokki (on `meetings` at 64948c4d2)

- **Already there:** local speech to text (Parakeet), text in the field 0.4 s after the key
  (`instant-paste-2026-11.md`); writing mode beta (⌥⇧Space, `writing_beta`): reads the app in
  front, the selection and the window's text through Accessibility and writes at the cursor
  (`src-tauri/src/writing.rs`); typing into other apps' fields through Accessibility
  (`crates/meeting-chat`); the built-in model (Gemma 4 E4B, llama-server) and the person's
  Claude Code or Codex; the pill and panel (`src/overlay`); MCP, CLI, workflows; memory of
  meetings, notes and dictations, which Vegaflow lacks.
- **Missing:** acting in other apps (open, press, set a value, scroll, move windows); a step
  shown in the pill; a hold before send; Esc-Esc to stop; notes on screen.
- **What Vegaflow changes against the Skydive note:** that note called local control hard
  because local vision models take 3–4 s per click. Vegaflow shows the other way: no
  vision, the Accessibility tree as text, rules first, and a model under 1B only when
  needed. Sokki already reads that tree for writing mode.

## Proposals (Robin decides)

1. **"Sag's Sokki" stage 1: commands, no model (~1–1.5 weeks). Recommended first.** The
   writing key (⌥⇧Space) hears the command; when it is one Sokki knows, Sokki does it at
   once, otherwise it writes as today. Commands: open an app or a website; search on a site
   (URL templates: YouTube, Google, Wikipedia, Amazon, maps); new tab; window left/right
   half, full; scroll; play/pause; German and English. Local, no model, acts within ~0.1 s
   of the text. The pill shows the step; Esc-Esc stops.
2. **Stage 2: "Sokki klickt" (~3–4 weeks on top of 1).** For anything stage 1 doesn't know:
   read the front window's controls through Accessibility (writing.rs has the reader), give
   them numbered to the built-in Gemma or the person's Claude Code, which picks press / set
   value / type; repeat until done. Hold 2 s before send, pay, delete ("⇥ jetzt", the hold
   runs out by itself); user input pauses; Esc-Esc stops. Remembers per app and site which
   control worked, locally. Laya as a fast first guess only if a measurement shows the
   model is too slow.
3. **Through the person's own agent (~1–2 weeks).** The command goes to Claude Code or Codex
   with session-only tools (read the window, press, set value, open). Strongest planning,
   but ~1–2 s per step, the screen's text goes to Anthropic or OpenAI, and it needs a
   subscription.

Checked against the rules: local-first (1 and 2 stay on the Mac; 3 only with the person's
agent); "Sokki does the step itself" (it acts; the hold before send runs out by itself);
instant (1 acts as the text arrives; the pill reacts at once in all); no plugins (built in,
extends the writing key; 3 uses the person's agent). Core priorities (10 Dec:
transcription, summary, autocorrect) still come first; this is new ground.

**Design:** four versions of what the screen shows while Sokki acts, on the canvas page
"Offen · Sag's Sokki": A the pill says the step (recommended: calmest, uses the existing
pill), B a ring around the control, C all steps in the panel, D a note on screen. The pill
in all four is a fake-app screenshot (`tests/voice-command-versions.spec.ts`).

## Sources

1. https://vegaflow.dev/ (fetched 17 Dec 2026)
2. https://vegaflow.dev/privacy (last updated 16 Dec 2026)
3. https://vegaflow.dev/terms (last updated 16 Dec 2026)
4. Download: https://vegaflow.dev/download → `storage.googleapis.com/vegaflow-releases/mac/Vegaflow-0.2.7-arm64.dmg` (bundle inspected, not run)
5. Launch post, 16 Dec 2026: https://www.linkedin.com/posts/nandakishorpilicode_free-private-offline-openai-skydive-computer-ugcPost-7538845779264921600-eew9/ (short link https://lnkd.in/p/d9P-ScST), with its video captions and comments
6. https://openskydive.ai/ecosystem/ (entry dated 16 Dec 2026)
7. https://github.com/NandhaKishorM/laya, https://huggingface.co/convaiinnovations/laya
8. https://github.com/NandhaKishorM/vegaml, https://pypi.org/project/vegaml/
9. https://github.com/FluidInference/FluidAudio
10. https://github.com/Anil-matcha/open-skydive

## Plan, adjusted 17 Dec 2026 (Robin's answer)

**Robin (17 Dec):** "ich fänds nice open-skydive (MIT) einfach voll bei uns drin zu haben! …
Den open-source weg, komplett lokal anbieten, und alternativ aber auch anbieten, dass wir
bei wichtigen Schritten wo es die performance boostet über cli andere Modelle einbinden …
muss auch nicht das open source repo direkt hergenommen werden, wir können es auch in
unserer verwendeten Sprache nachbauen." So: proposals 2 and 3 merge into one feature,
"Sokki macht's", built in Rust after open-skydive's capabilities.

### open-skydive in detail (clone of 2cf394e8f, 17 Dec)

- ~73k lines: Python "brain" 35k (planner loop, providers, safety gate, voice, MCP), Swift
  Mac app 25k, Rust clients for Windows and Linux 13k (`clients/core`, `clients/windows`
  with UI Automation, `clients/linux` with AT-SPI, X11, portals, PipeWire). Brain and
  clients talk over a local WebSocket protocol with a JSON Schema
  (`protocol/openskydive-protocol.v1.json`).
- Loop: change-gated, downscaled **screenshots** plus the request go to the planner; it
  writes one command per line (`move`, `click`, `double`, `drag`, `scroll`, `type`,
  `press`, `wait`, `open`, `say`, `done`, element actions `press #12`, drawing for Guide
  mode); each line passes the safety gate, runs, fresh frames come back. An Accessibility
  element table (≤150 elements, id, role, name, value, rect) goes next to the screenshot;
  the client re-reads an element before acting and refuses a stale one.
- "Instant" commands skip the model (open, scroll, next tab, zoom, press, type; English
  only). Modes: dry-run (default), background (acts without moving the pointer), drive,
  guide (points, never acts). Esc twice stops; touching mouse or keyboard pauses; asks
  before send, delete, pay, credentials; password fields never read.
- Models: API keys, local OpenAI-compatible servers (Ollama, LM Studio, vLLM), and
  **Claude Code / Codex CLI** with the person's subscription (`claude -p` stream-json with
  the screenshot as an image block, every tool off).
- Maturity: young. Its list of models that passed its own benchmark is empty
  (`tested_models.json`, 15 Dec); 5 open issues, 639 forks; the copyright names the
  project it grew from (Freefall, MIT).

### What changes against open-skydive

1. **Rust, in process.** The Python brain is rewritten as a crate `crates/sokki-act`
   (pure core, no platform code): command lines, the instant grammar (German and English),
   safety gate, planner loop, element table. No WebSocket split: the hosts call it
   directly, as they call `sokki_engine::process`.
2. **Accessibility first, screenshots only as a fallback.** open-skydive is screenshot-
   first; locally a vision step costs seconds (`skydive-2026-12.md`). Sokki plans on the
   element table as text, like Vegaflow, and sends a screenshot only when the table is
   empty or the model asks (canvas, some Electron and web apps).
3. **Models in tiers.** (a) instant grammar, no model; (b) the built-in Gemma 4 E4B on the
   element table (already on disk for most users); (c) the same Gemma with its image
   projector for the screenshot fallback: `mmproj-F16.gguf`, 990 MB, published next to the
   model Sokki pins (`unsloth/gemma-4-E4B-it-GGUF`, checked 17 Dec); (d) **optional
   boost** through the CLI that Sokki already uses for summaries
   (`meeting_core::cli_llm`): Claude Code or Codex for the hard steps — planning a long
   task, a step the local model is unsure of or failed twice. Setting: "Nur lokal" (default)
   / "Lokal, schwere Schritte mit Claude Code" / "Immer Claude Code". With (d) the screen's
   text (and a screenshot, if one is needed) goes to that vendor; the pill shows it.
4. **Taken as code (MIT, notice kept):** the Windows and Linux executors of
   `clients/windows` and `clients/linux` (already Rust), the command set, the safety
   word lists, the element-table rules. **Taken as ideas:** modes, Guide drawing,
   prompts. **Not taken:** the Python providers (Sokki has its own LLM layer), telemetry,
   updater, the WebSocket protocol.

### Timeline (one agent, tested on backstage; Robin decides)

| Week | Stage | What ships |
|---|---|---|
| 0 (1–2 days) | Measure | Gemma 4 E4B planning on element tables and on screenshots with the projector, Claude Code per step: time and success on ~20 made-up tasks (backstage). Decides how far local carries. |
| 1–2 | 1 · Befehle | `sokki-act` core, instant commands DE/EN, Mac executor (AX press/set value, keys, open), pill A, Esc-Esc, hold before send. Beta behind the writing key. |
| 3–4 | 2 · Sokki klickt | planner loop on the element table with Gemma; Claude Code / Codex boost; learns per app which control worked; settings for the model tiers (four designs first). |
| 5–6 | 3 · Sehen und zeigen | screenshot fallback with the projector; Guide mode (notes and rings on screen, boards B/D); `sokki do "…"` in the CLI and an MCP tool. |
| 7–8 | 4 · Windows, Linux | port open-skydive's Rust executors into Sokki's Windows host and the Omarchy daemon. |

Mac beta after ~2 weeks, "clicks anything on the Mac" after ~4, all platforms after ~8.

**Risks:** text on screen can carry instructions (the hold before send/pay/delete stays,
secrets and password fields are never read); local quality is unknown until week 0; a new
permission (Screen Recording) only for the fallback; Gemma's memory while a meeting is
processed (a meeting outranks everything: during processing, acting falls back to the
CLI model or waits); core priorities (transcription, summary, autocorrect) still come
first, so this runs as its own thread next to them.
