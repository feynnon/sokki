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

## Second round, 17 Dec 2026 evening: photos, other repos, open-skydive tested

**Robin (17 Dec):** "Können wir fotos generell so gut es geht skippen? Aber wenn man klicks
auf nen Button geben will brauch man fotos oder nicht? … kannste das … Open source tool
erstmal testen, so, dass es mich nicht stört … gibts eventuell noch andere repos die das
abbilden die das schon besser machen?"

### Clicking without a photo (Apple docs)

- `AXUIElementPerformAction` with `kAXPressAction` "simulates a single click, such as on a
  button" [11][12]; no coordinates, no picture. Text: set `kAXValueAttribute` with
  `AXUIElementSetAttributeValue` [13]. Where a press isn't offered (some web content),
  `kAXPositionAttribute` + `kAXSizeAttribute` give the point for a CGEvent click [14].
- Chromium and Electron build their tree on request (`AXManualAccessibility`,
  `AXEnhancedUserInterface`, or a role read since Sonoma) [15][16]; backstage found Chrome
  159 answers to the role read and offers no `AXPress` on web elements (backstage README,
  16 Dec), so web buttons need the coordinate click.
- Where the tree fails: canvas apps (Figma, Google Docs) [17], games, remote desktops [18].
  Screen2AX measured only about a third of macOS apps with full accessibility [19]; that
  is the case for the screenshot fallback. Electron and web apps can report success without
  effect, so every action is checked by reading the tree again [20].
- Evidence for tree first: OSWorld, GPT-4o 11.4 % with the tree vs 5.0 % with screenshots
  [21]; UFO² on Windows, UIA only 25.3 % vs vision only 20.8 %, hybrid 27.9 % [22].

### Other repos (checked 17 Dec, `gh api`)

| Project | Licence | Language | Sees | Stars / push | For Sokki |
|---|---|---|---|---|---|
| vercel-labs/agent-desktop [23] | Apache-2.0 | Rust (macOS, Windows, Linux crates) | accessibility tree only; screenshot optional | 29.2k / 17 Dec | **best executor**: tree as JSON with refs, acts without moving the pointer or taking focus; no model inside |
| trycua/cua, Cua Driver [24] | MIT (driver); AGPL/FSL parts elsewhere | Rust | tree + screenshot | 36.2k / 17 Dec | strong background input (Chrome); take only MIT parts |
| openclaw/Peekaboo + AXorcist [25] | MIT | Swift | both, Ollama/LM Studio | 5.6k / 17 Dec | Mac-only Swift layer |
| open-skydive [10] | MIT | Python + Swift + Rust | screenshot first | 3.9k / 17 Dec | reference: command set, safety, instant grammar |
| simular-ai/Agent-S [26] | Apache-2.0 | Python | screenshots + grounding model | 13.2k / 17 Dec | best OSWorld score (72.6 %, README), pixel-based, heavy |
| microsoft/UFO [27] | MIT | Python | UIA + vision | 10.3k / 30 Oct | Windows reference |

Dead or unfit: UI-TARS-desktop and browser-use/macOS-use archived; mcp-server-macos-use BSL;
ghost-os no push since March.

### open-skydive tested on backstage (17 Dec, M1 Pro 32 GB)

How: built from 2cf394e8f (SwiftPM failed with the Command Line Tools' PackageDescription,
so the client was built with `swiftc`); its own `bench live` with its FixtureApp (made-up
search app) on backstage's hidden display, client in background mode (no pointer move,
no focus), FixtureApp herded onto the stage. Task: "Search for Jev. Then open the second
result." Speech replaced by text (Sokki has its own). Decider local, no grounder.

| Planner | OK | speech end → first action | → done | Actions |
|---|---|---|---|---|
| none (scripted, pipeline only) | 2/2 | 0.12–0.15 s | 0.44–0.51 s | pixel clicks |
| Claude Code CLI (`claude -p`, subscription) | 3/3 | 1.40–1.61 s | 2.73–3.32 s | `type #2`, `press #3`, `press #5`: element ids, no pixels |
| Gemma 4 E4B local (llama-server + 990 MB projector), task spelled "J E V" | 0/3 | 2.2–6.8 s | — | typed "Jev, J E V" literally, then looped |
| Gemma 4 E4B local, plain task | 0/5 | 1.8–4.8 s | — | `type #2 "Jev"`, `press #3`, again and again; never opened a result |

Even with a screenshot in hand, Claude Code acted on the accessibility element ids only.

Gemma typed and pressed the right controls, then repeated the search instead of noticing
the results and moving on. With open-skydive's prompt (~8.7k tokens in per run) the small
local model can't run a multi-step loop; it may do better with a short Sokki prompt on the
tree alone and a check after each step, which stage 2 has to measure. In the second
Gemma round backstage's display didn't start (`display didn't start`, 21:17), so the
fixture window opened on the main screen for about 12 minutes; the runner must stop when
`up` fails.

### Plan, adjusted again

- **Executor: vercel-labs/agent-desktop (Apache-2.0, Rust)** instead of porting
  open-skydive's clients: it already reads the tree and acts in the background on macOS,
  Windows and Linux. Use its crates (or vendor them, NOTICE kept) in `crates/sokki-act`.
- **From open-skydive (MIT), as ideas and small code:** the command lines, the instant
  grammar, the safety words, the hold before send, Esc-Esc, modes.
- **Planner tiers unchanged:** instant grammar → Gemma on the tree (short Sokki prompt,
  a re-read after each step, at most a few steps, else hand to the CLI) → Claude Code /
  Codex (`claude -p`, proven 3/3 above, ~1.5 s to the first action). Screenshots only for
  apps whose tree is empty.
- **Timeline:** week 0 is done (this test). Weeks 1–2 Mac beta (commands, pill, hold,
  Esc-Esc); weeks 3–4 clicks with Gemma and the Claude Code boost; week 5 screenshot
  fallback, Guide mode, `sokki do`; week 6 Windows and Linux through agent-desktop.
  About 6 weeks instead of 8.

Sources (second round):
11. https://developer.apple.com/documentation/applicationservices/1462091-axuielementperformaction
12. https://developer.apple.com/documentation/applicationservices/kaxpressaction
13. https://developer.apple.com/documentation/applicationservices/1460434-axuielementsetattributevalue
14. https://developer.apple.com/documentation/applicationservices/kaxpositionattribute
15. https://www.electronjs.org/docs/latest/tutorial/accessibility
16. https://chromium.org/developers/design-documents/accessibility
17. https://www.figma.com/blog/building-accessibility-into-a-canvas-based-product/
18. https://webaim.org/discussion/mail_message?id=35272
19. https://arxiv.org/html/2507.16704 (Screen2AX)
20. https://cua.ai/docs/cua-driver/concepts/how-cua-driver-works
21. https://arxiv.org/html/2404.07972 (OSWorld, Table 5)
22. https://arxiv.org/html/2504.14603v2 (UFO²)
23. https://github.com/vercel-labs/agent-desktop
24. https://github.com/trycua/cua
25. https://github.com/openclaw/Peekaboo, https://github.com/openclaw/AXorcist
26. https://github.com/simular-ai/Agent-S
27. https://github.com/microsoft/UFO

## Third round, 17–18 Dec 2026: agent-desktop tested

Task from Robin: test agent-desktop first; is it open source; how is it normally used; what
does it offer over Claude Code's computer use?

### What it is and how it's normally used

- **Open source: yes.** Apache-2.0 (LICENSE in the repo [23]), Rust, by Vercel Labs; v1.4.1
  (9 Dec 2026) tested. Apache-2.0 code may go into Sokki (MIT) if its NOTICE and licence
  text are kept.
- **No model inside.** It is the hands and eyes for an agent that thinks elsewhere. Usual use:
  an AI coding agent (Claude Code, Codex, Cursor) calls it as a CLI or through its MCP server
  (`agent-desktop mcp`, tools `desktop_*`); apps can link its C library. Install with npm,
  Homebrew or the release archive; `agent-desktop skills get desktop` prints the guide the
  agent reads.
- **The loop:** `snapshot` (accessibility tree as JSON, each control with a ref like
  `@s2q9…:e4`) → act on a ref (`click`, `set-value`, `select`, `toggle`, `scroll`, …) → read
  again to check. Headless by default: no pointer move, no focus change; everything that
  would need either (typing keys, menus, dialogs, drag) is refused unless `--headed`.

### Against Claude Code's computer use [28]

| | agent-desktop | Claude Code computer use |
|---|---|---|
| Sees | accessibility tree (text); screenshot optional | screenshots |
| Acts | AX actions on refs, in the background | real mouse and keyboard; hides other apps while it works |
| Runs in | any agent or program: CLI, MCP, C library; scripts and `claude -p` | interactive Claude Code sessions only (not `-p`), macOS CLI, one session at a time |
| Model | any (or none) | Claude only, Pro/Max plans |
| Platforms | macOS, Windows, Linux | macOS |
| Purpose | a building block for apps and agents | a ready agent for the person at the keyboard |

For Sokki the deciding rows are "in the background" and "embeddable": a voice command must not
take Robin's screen, and Sokki has to run the executor itself, with Gemma or a CLI model.

### Test on backstage (17 Dec, M1 Pro 32 GB)

FixtureApp from open-skydive (made-up SwiftUI search app) on backstage's hidden display,
agent-desktop 1.4.1 headless. Task: "Search for Jev. Then open the second result."

Pipeline alone (scripted, no model):

| Step | Time | Result |
|---|---|---|
| first snapshot (cold) | 2.3–2.5 s | 6 refs: field, Search, Send, window buttons; complete |
| snapshot (warm) | 0.24 s | |
| `set-value` on the field | 0.10 s | reported delivered, **but SwiftUI's binding stayed empty** ("Type something first") |
| `focus` then `set-value` | ~0.3 s | works: "Results for Jev", three result links as `link` refs |
| `type` (keys) headless | — | refused: needs keyboard focus (`--headed`) |
| `click` (AXPress) | 0.47 s | works, result links open |

Found on the way:
- A plain AX value write doesn't reach a SwiftUI text field; focusing it first does. Sokki's
  executor always focuses before it writes.
- agent-desktop refuses to read or act while the screen is locked (`screen_locked`); so would
  a voice command, so that is fine, but night runs need an unlocked Mac.
- `backstage keep` started from Python with captured output hangs the caller (the herd
  processes inherit the pipe): pass `stdout=DEVNULL`. Noted in backstage's README.

With a planner (18 Dec morning, same app and task; the loop reads the tree as indented text,
asks for one JSON action, Sokki's executor focuses before writing, re-reads after each step;
at most 6 steps; success = the app shows "Opened Jev result 2"):

| Planner | OK | first action | done | Notes |
|---|---|---|---|---|
| none (scripted) | 3/3 | 0.40–0.46 s | 2.3 s | pipeline only: 3 actions + 4 reads |
| Claude Code (`claude -p`, a fresh process per step) | 3/3 | 4.1–4.7 s | 16–18 s | always `set e1 Jev; click e2; click e4`, then "done" |
| Gemma 4 E4B local (`--reasoning off`), plain JSON | 3/10 | 1.7–4.0 s | 18–24 s | invents refs (`window "FixtureApp"/textfield …`, XPath), repeats steps |
| Gemma 4 E4B, refs constrained by a JSON schema | 3/5 | 3.5–5.5 s | 14–35 s | no invented refs any more; still doesn't stop: clicks the result again or searches again |

Gemma 4 E4B, on the tree alone with a short prompt, does better than with open-skydive's
screenshot prompt (0/8 the evening before), and a schema that allows only refs from the
current tree removes the invented refs. It still doesn't recognise "done" and repeats steps.
Claude Code is reliable but slow per step here because each step starts a new `claude -p`;
open-skydive kept one stream-json session and reached its first action in 1.4–1.6 s.

What this means for the plan:
- **agent-desktop works as Sokki's executor**: headless, ~0.1–0.5 s per action, refs a model
  can use. One rule to add: focus before writing.
- **Local Gemma: single steps, not chains.** "Click Send", "fill in the subject" (one action
  from the tree, schema-constrained) is in reach; multi-step tasks go to Claude Code or Codex
  until a local model passes this test. Sokki, not the model, checks whether a step worked
  and when the task is done where it can (the expected text appears).
- **Claude Code boost: one long-lived session** (stream-json input) instead of a process per
  step, to get to ~1.5 s per step.
- To re-run: the loop is ~80 lines of Python over the agent-desktop CLI and open-skydive's
  FixtureApp; a Sokki version belongs in the eval scripts (`$SOKKI_EVALS/runs/act/`) once
  stage 1 starts.

Sources (third round):
23. https://github.com/vercel-labs/agent-desktop (LICENSE, README, `skills get desktop|platform` of v1.4.1)
28. https://code.claude.com/docs/en/computer-use
29. https://platform.claude.com/docs/en/agents-and-tools/tool-use/computer-use-tool
