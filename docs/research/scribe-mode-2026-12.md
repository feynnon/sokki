# Writing mode ("Schreiben", like Willow Scribe) (4 Dec 2026)

**Task.** A user on Slack asked for a mode like Willow's Scribe: press a key,
say what you want, and Sokki writes the message at the cursor. Robin (4 Dec):
"Finds ne nice idee." The same day the user narrowed it: "it doesn't even
need to have tool chains … just as simple as tell him that I'll get back to
him by Monday. And it just writes a nice message with my tone and my
preferences". Robin: "That is much simpler, let's do that first!"

So the work has stages:

1. **Stage 1 (first):** only the spoken intent. Sokki writes the message in
   the user's tone and puts it at the cursor. No screen, no calendar.
2. Then rewrite selected text, then reply to the window in front, then the
   calendar.

Research and design only (launch freeze 4–10 Dec). All test data is made up
(`$SOKKI_EVALS/scribe-made-up`, `docs/evals.md`). Mac: M1 Pro, 32 GB.

## How others do it

| Product | Trigger | Context | Draft | Where it runs |
|---|---|---|---|---|
| Willow Scribe | own key, Fn+Ctrl on Mac [1][2] | app, "your screen", selection [1] | Windows: review window, auto-insert optional [2]; Mac: in place (marketing) | cloud, US, "no retention" [3] |
| Wispr Flow Command Mode | hold own key, Fn+Ctrl; off by default, paid [4] | selection; "Context Awareness" reads app text via Accessibility, screenshots optional [5] | replaces directly | cloud |
| Superwhisper Super Mode | mode key | app and field text, selection, clipboard ≤3 s [6] | direct | recommends Claude/GPT: "local models can lead to unexpected results" [6] |
| Raycast Quick AI / AI Commands | Raycast key | selection, window, screenshot [7][8] | Quick AI shown first, ↩ pastes | cloud |
| Apple Writing Tools | Control-click a selection | selection | dialog; Friendly / Professional / Concise [9] | device + Private Cloud Compute |
| Typeless "Ask anything" | Fn+Space | selection, web | edits direct, answers previewed [10] | not stated |
| VoiceInk | mode key, or per app/URL | selection, clipboard, window OCR [11] | direct | local transcription; LLM local or cloud |

### Willow Scribe in detail (second round, 4 Dec 2026, Robin: "wie funktioniert das?")

- **Trigger:** its own key, separate from dictation. Mac Fn+Left Control,
  Windows Left Windows+Left Shift (Willow's blog also says Left Ctrl+Left
  Shift), changeable in Settings › Shortcuts [31]. Held; Windows got a
  hands-free start/stop with the same key on 23 Aug 2026 [2]. No voice
  trigger found. Since 25 Aug 2026 the Mac app also *suggests* Scribe while
  you type in supported message and mail composers [2].
- **Three modes, chosen by what is on screen** [32]: nothing selected and no
  message to answer → write from scratch ("write a follow-up to John about
  the design review"); a message on screen → reply ("reply and tell him I'll
  send the deck by Friday"); text selected → rewrite it in place ("make this
  clearer", "rewrite this in Mandarin") [1][33].
- **Flow:** click into a field, hold the key, say one sentence ("no prompt
  engineering"), release; the draft streams in "matched to the app and
  ready to send", "Review and send" [1]. Windows shows a review window by
  default, auto-insert optional [2]; on the Mac a (paid-partnership)
  reviewer had to press Tab to paste it [34], the founder's demo pressed
  Enter [35]. Scribe keeps a history; a failed request retries from the saved
  recording [2]. No published latency.
- **Principle:** cloud models, not named, "Zero Data Retention" [36][37].
  Tone per app category (Formal, Casual, Extremely casual), shared with
  dictation, plus "Additional preferences" for Scribe; saved snippets
  (calendar link, company intro) are put in when relevant [38]. Later
  launches: "Willow Knowledge" (your own notes) and "Wally", "your Scribe
  agent that learns how you write" [39].
- **What it reads on screen:** text, not pictures, as far as stated:
  "relevant text from the active window" [37]; dictation's Context Awareness
  reads "small bits of text around your cursor", Scribe's screen context has
  its own setting [36]. Concretely: the app (for tone), the text field and
  the text around the cursor, the selection, the conversation being answered
  (the mail or Slack thread: "uses the existing thread" [33], "writes from
  the conversation history"), and names: Slack user and channel names, file
  names in code editors (Mac 1.9.2) [2]. Named apps: Gmail, Outlook, Slack
  threads, Teams, Superhuman, iMessage, Google Docs, coding tools [2][33].
  Mac permissions: Microphone and Accessibility only, no Screen Recording
  [40], so the text most likely comes through Accessibility (inference).
  With nothing on screen, it has nothing to go on [34].
- **Problems:** it picked other context than the user meant [23]; a user in
  Scribe expected word-for-word text [41]; facts in the thread but not in
  the spoken sentence were dropped [34]; "can change a promise or figure
  while making a sentence sound better" [42]. Free: 20 Scribe uses a week;
  Pro $15/month unlimited [43].

**Tone ("my tone and my preferences"):**

| Product | How tone is captured |
|---|---|
| Wispr Flow Styles | 4 presets per app category (Formal, Casual, Very casual, Excited), chosen by the user; touches only capitals and punctuation, never words; English only [12] |
| Willow | learned from the user's edits to transcripts; reset with "Redo Personalization Setup" [13] |
| Typeless | learned "abstract patterns" (formal/casual, concise/detailed), with a report, can be switched off [14] |
| Superwhisper | own prompt per mode plus 2–3 "Examples" (input → output) [15] |
| Aqua Voice | custom instructions in plain words, each with an example [16] |
| Grammarly | learned voice profile, editable traits [17] |
| Superhuman, Gmail | learned from sent mail; Superhuman per recipient [18][19] |
| Shortwave | 5–10 most similar sent mails as examples at draft time; per-user fine-tuning "worked really well" but cost too much [20] |

Research on in-context style: examples beat zero-shot by a wide margin
[21]; imitation is good for structured text (mail), weaker for informal
text [22]. No product handles German du/Sie; nothing found in reviews.

**What users complain about:** the wrong context was picked [6][23]; a
dictation was "answered" by a chatbot instead of typed (Wispr) [24];
screenshots sent to a server (Wispr, Aqua) [25]; text that "isn't quite
sendable", too much AI polish [26]; dropped words like "not" [27].

## Measurements

Gemma = Sokki's built-in Gemma 4 E4B Q4_K_M with MTP in Sokki's own
llama-server, Sokki's flags (`crates/sokki-engine/src/llm.rs`), temperature
1.0 (the model's default). Claude = the person's Claude Code CLI with the
flags of `cli_llm.rs`. Rating: blind Claude Opus judge, all candidates of a
case shuffled in one call (seed 20261204), score 1–5 ("5 = send as is",
≥4 counted as sendable) plus error flags. Numbers in
`$SOKKI_EVALS/runs/scribe/`.

### Stage 1: intent only, with tone (sample `tone-v1`, 10 intents)

Prompt modes: **plain** (no tone), **style** (the user's 4-line
description), **style+ex** (description plus 6 earlier messages of the user).
Gemma 2 tries each, Claude Sonnet 1.

| Setup | Score | Sounds like the user | Sendable | Main error | Time after the stop |
|---|---|---|---|---|---|
| Gemma, plain, prompt v1 | 1.2 | 1.2 | 0 / 20 | repeats the instruction ("sag ihm, dass …") 18× | 0.45 s |
| Gemma, plain, prompt v2 | 2.8 | 2.5 | 4 / 20 | | 0.49 s |
| Gemma, style, v1 | 3.75 | 3.7 | 14 / 20 | repeats the instruction 4× | 0.79 s |
| Gemma, style+ex, v1 | 4.0 | 4.1 | 15 / 20 | repeats the instruction 3× | 0.55 s (max 1.3) |
| Gemma, style+ex, v2 | 4.0 | 4.15 | 15 / 20 | repeats 2×, 1 invented fact | 0.61 s (max 1.2) |
| Claude Sonnet, style+ex | 4.4–4.7 | 4.4–4.7 | 10 / 10 | none | 1.9 s (CLI start included) |

Prompt v2 adds: "never repeat the instruction, write the message" and two
examples of said → message. Times are with the fixed prompt (rules, tone,
examples) cached in llama-server, as Sokki would keep it warm during the
recording; cold, the first call took 1.3 s. Loading the model took 2.2–5.3 s
and runs while the user speaks (as for the dictation cleanup).

Findings:
- **Tone is not optional.** Without it Gemma mostly gives the instruction
  back. With the user's own examples it writes like them 3 times of 4.
- **Language:** the description said "writes German"; English intents (I4,
  I9) came out German in Gemma and in Sonnet. The rule "the language you
  spoke wins" must come after the tone, and the description must not name
  one language.
- **Gemma takes words too literally:** "erinner ihn freundlich" became "ich
  wollte freundlich erinnern".

### Later stages: with context (sample `scribe-v1`, 12 cases)

| Setup | Score | Sendable | Errors |
|---|---|---|---|
| Gemma, prompt v1 (raw calendar) | 3.61 | 23 / 36 | 5 invented facts (all calendar), 5 layout, 4 ignored instruction |
| Gemma, prompt v2 (free times computed beforehand) | 3.81 | 24 / 36 | 4 wrong du/Sie, 2 layout, 1 copied the other person's message (long window) |
| Claude Haiku, v2 | 4.67 | 11 / 12 | none |
| Claude Sonnet, v2 | 4.83 | 12 / 12 | none |

- **Calendar:** with the raw busy list Gemma got the free times wrong in 6
  of 6 tries ("booked solid this week" while Thursday afternoon was free;
  a slot inside a client call). With free times computed by code it got
  them right in 6 of 6. **Sokki computes free slots itself; the model only
  phrases them.**
- **Time:** 1.1–3.9 s per draft for short context (median ~2 s). A 4.5k-token
  Slack window: 10.2–10.7 s, almost all of it reading the window. Read while
  the user speaks (prefill with `cache_prompt`), the wait after the stop is
  **0.45–2.2 s** for every case; the 4.5k window's 9 s prefill is longer than
  a spoken instruction, so the window must be cut to its last ~1.5k tokens.
- **Claude** (Sokki's CLI path): 1.7–3.7 s per draft, no prefill possible.

### Reading the screen (for stage 3)

- **Vision OCR** on the made-up Retina screens (3456×2234, one screen;
  `ocr_time.swift`, warm median): fast 0.03–0.11 s, accurate 0.21–0.70 s;
  first call 0.07–0.90 s. Another made-up 2560×1600 screen: fast 193 ms,
  accurate 681 ms, accurate with language correction 1,881 ms (VoiceInk's
  setting). Apple's WWDC19 figure: ~0.25 s fast, ~2 s accurate [28]. Needs
  Screen Recording, which Sokki asks for only for "Meeting with screen".
- **Accessibility** (Sokki already has it): `AXSelectedText` and the focused
  window's tree. Chrome exposes web content only after
  `AXEnhancedUserInterface` (about 2 s to wake, `mac-autocorrect-2026-11.md`),
  Electron after `AXManualAccessibility` [29]. A Chrome window that is not
  the active app (off-screen test with a made-up page) gave only its
  toolbar (37 elements, 402–432 characters, 8–24 ms) and no focused element;
  the reading has to happen on the app in front, so the real test is a
  night run. VoiceInk reads the selection by `AXSelectedText`, then
  `AXSelectedTextMarkerRange`, then presses Edit › Copy and restores the
  clipboard [11]. Setting `AXEnhancedUserInterface` breaks window managers
  such as Magnet [30].

### Calendar (for stage 4)

Sokki already reads the Mac calendar through EventKit
(`src-tauri/src/meeting/calendar.rs`, `events(from, to)`, only the user's own
calendars since `own-calendars-2026-12.md`) and Google Calendar directly
(`crates/meeting-mail/src/gcal.rs`). Free slots are not computed anywhere yet.

## How stage 1 fits Sokki

- **Key:** `⌥⇧Space` is already a binding, `transcribe_with_post_process`
  (Handy's post-processing, not shown in Sokki's settings). Writing mode can
  take it over: it records like a dictation.
- **Recording:** the same pipeline as a dictation. At the press: start the
  cleanup model's server (already done by `dictation_cleanup::begin`), read
  the app in front, load that app's tone and examples, and send them as a
  prefill so the model is warm when the user stops.
- **Tone source, local:** the user's own earlier dictations
  (`history.db`, `transcription_history.target_app` and the pasted
  `post_processed_text`), the newest 6 from the same app or the same kind of
  app; when "Keep what I write" is on, also the typing journal. A short tone
  description per app kind, written by the model from those examples,
  editable in Settings and with `sokki config` (`writing.tone`).
- **Müsli / dictation cleanup:** not used. Dictation writes down what was
  said; writing mode writes what was meant. The spoken instruction goes to
  the model raw; its output is pasted as is.
- **Pill:** "Schreiben" with the app and tone ("Slack · locker"), then
  "Schreibt …", then "Eingefügt · ⌘Z nimmt es zurück · Nochmal".
- **Model:** Gemma by default (nothing leaves the Mac, ~0.6 s); Claude Code
  as the user's choice, as for summaries (better tone, ~2 s, text goes to
  Anthropic).
- **Privacy:** screen content (later stages) is read only while the key is
  held, never stored, never logged.

## Designs (canvas "Sokki app", page "Offen", 4 Dec 2026)

1. Own key ⌥⇧Space, tone learned from your dictations and shown as text,
   direct insert. **Recommended:** own key like Willow and Wispr, no
   dictation turned into a command by accident; tone from own examples is
   what measured best; direct insert per "Sokki does the step itself".
2. Dictation key as usual, ⇧ during the dictation makes it a message; tone as
   three levels per app kind (like Wispr Styles).
3. No key: a dictation that starts with "Sokki, …"; tone as your own text.
4. Own key, the message first as a card with Locker/Normal/Förmlich, ↩
   inserts.

Robin's pick and the dropped versions go here once he decides.

## Reading conversations, permissions, rules (6 Dec 2026)

**Task (Robin):** most common use cases; which new permissions; may and can
Sokki read conversations (Slack, mail, Claude Code); drafting replies from
Sokki's meeting knowledge. Desk research by two agents plus one local probe.

**Use cases, by how often vendors and reviews name them:** (1) replies to
mail/chat from the conversation on screen [44][45][46]; (2) rewrite the
selection (shorter, friendlier) [47]; (3) prompts for AI and coding tools
[46][48]; (4) summarise/proofread; (5) translate (rare). Numbers: Gmail Smart
Reply ~10 % of mobile replies (2016) [49]; Pew 2025: of US workers who use
AI chatbots at work, 52 % edit and 47 % draft with them [50].

**Permissions:** Willow, Wispr, Superwhisper ask only for Microphone and
Accessibility [40][45][51]. Sokki has both and already reads the focused
field (`crates/sokki-journal`, `crates/sokki-autocorrect`) and the calendar.
Screen Recording (OCR fallback) re-prompts about monthly since macOS 15 [52].

**Local probe (count only, no text read or kept; `AXManualAccessibility`
set, tree walk of the app's windows):**

| App | windows | text nodes | chars | ms |
|---|---|---|---|---|
| Claude desktop (Electron) | 1 | 499 | 18,731 | 299 |
| T3 Code (Electron) | 1 | 329 | 9,323 | 99 |
| WhatsApp | 1 | 29 | 1,223 | 193 |
| Terminal.app | 1 | 2 | 632 | 126 |
| Slack, Chrome | 0 (window on another Space) | — | — | — |

Per sources: Slack shows messages after `AXManualAccessibility` [53];
Chromium needs `AXEnhancedUserInterface` (breaks window managers) [54];
terminals expose the buffer as one AXTextArea (ChatGPT reads the last 200
lines of Terminal/iTerm/Warp this way) [55]; new Teams and Telegram are
unreliable, OCR there. Lists are virtualised: only what is on screen.

**Rules:** Apple allows Developer ID apps to read other apps with the
Accessibility grant [56]. Slack's API terms (Oct 2025) bind "API Data", not
on-screen reading; still never store, index or train on it [57]. GDPR applies
to work chats (no household exemption [58]); local-only lowers the risk and
keeps Sokki out of the data flow (our reading; no source on this exact case).
Design: read only while the key is held, nothing stored, per-app off switch,
never password fields.

**Proactive drafts:** Superhuman Auto Drafts (40 % sent within a day, 60 % of
those unedited) [59], Fyxer [60], Lindy [61], Gmail Suggested Replies. None
auto-sends. Complaints: agree too readily, generic tone, missing thread
context, Fyxer "good about 50 % of the time".

## Reading in the background (6 Dec 2026, second probe)

**Task (Robin):** "teste, was wir alles lesen können … im Hintergrund", and
whether Sokki can read without the user being in the window (for drafts made
ahead of time). Probe on Robin's Mac, macOS 26, from a shell with
Accessibility; counts and structure only, no text printed or kept
(scratchpad `probe.swift`, `spaces.swift`, `shape.swift`).

| App, state | Plain AX (`AXWindows`) | Window via remote token (AltTab's trick) |
|---|---|---|
| Slack, window on another Space | 0 windows | 1 window, 798 nodes, 12,914 chars, 98 rows, 19 time labels, 62–200 ms |
| Chrome, window on another Space | 0 windows | tabs and toolbar only (148 nodes); web content stays empty even with `AXEnhancedUserInterface` (-25208, 3 s) |
| Claude desktop, behind other windows | 20,547 chars, 176 rows | — |
| T3 Code, in front | 15,628 chars | — |
| WhatsApp, behind | 1,309 chars | — |
| Terminal, behind | 766 chars, buffer as one text area | — |
| Spotify, other Space | 0 windows | 1 window, 30 chars |

- `AXWindows` lists only windows on the current Space. Windows behind
  others on the current Space read fine. Windows on other Spaces need
  `_AXUIElementCreateWithRemoteToken` (private API, used by AltTab), which
  found Slack's in 62–200 ms. Private API: may break with a macOS update.
- Chrome renders no accessible web content for a window that isn't visible,
  so Gmail/Outlook web are readable only while on screen.
- **Notification store** (`~/Library/Group Containers/group.com.apple.usernoted/db2/db`):
  readable with Full Disk Access on macOS 26; 127 records; each holds app,
  title, subtitle, body (WhatsApp body 200 chars) and thread id. Sokki has
  no Full Disk Access today.
- **Mail.app:** Sokki already holds Apple Events → Mail (TCC). On this Mac Mail
  received 0 messages in 7 days (mail is read in Chrome), so Mail.app is no
  source here.
- **Claude Code:** session files in `~/.claude/projects` (143 changed in 24 h)
  are plain files in the home folder, no extra permission; hooks are
  configured in `~/.claude/settings.json`.
- Sokki's TCC grants today: Microphone, Accessibility, Calendar, Documents,
  Audio Capture, Apple Events → Mail.

**Hooks and read-anytime, per source (desk research, 6 Dec 2026):**
- Notification banners via Accessibility: text only while shown, in a
  private attributed string; fragile [62]. Notification store: Full Disk
  Access since macOS 15 (moved as a privacy fix) [63].
- Note: one source says windows on other Spaces can't be reached through
  Accessibility [64]; the remote-token probe above reached Slack's.
- Apple Mail: "Run AppleScript" rule action exists, but Tahoe users report
  rules not running on their own [65]; polling via AppleScript is safer.
- Gmail API: `gmail.readonly` is restricted; a third-party server path needs
  a yearly security assessment; personal use (own Cloud project) exempt [66];
  testing mode: 100 users, 7-day tokens [67].
- Slack API: non-Marketplace commercial apps limited to 1 req/min and 15
  messages on history since 29 May 2025 [68]; LLM context only via the
  Real-time Search API, Marketplace/internal apps only, no storing [69];
  `chat.postMessage` with a user token posts as the user [70].
- WhatsApp: unofficial clients against the terms [71]. iMessage `chat.db`:
  Full Disk Access.
- Claude Code `Notification` hook (`idle_prompt` ~60 s, `permission_prompt`)
  with `transcript_path` [72]; Codex has `Stop`/`PermissionRequest` hooks [73].
- Superhuman Auto Drafts are made on arrival (Gmail/Outlook) [74]; no product
  found that pre-drafts in Slack or posts there as the user; all use APIs.

## How other tools trigger writing vs dictation (6 Dec 2026)

**Task (Robin):** "Haben Superwhisper und Konsorten das Feature? Wie
triggern andere Tools das, vs. Diktat? Oder selber Button?" Desk research.

| Tool | Write/command mode | Trigger | Hold/toggle |
|---|---|---|---|
| Wispr Flow | Command Mode (off by default, paid) | own key Fn+Ctrl; also "Hey Flow" at the start of a dictation [75] | hold |
| Willow | Scribe | own key ⌃+Fn; since Aug 2026 also offers itself in mail/chat boxes [3][76] | Windows: toggle |
| Superwhisper | modes (Super Mode) | pick a mode: ⌥⇧K cycles, a key per mode, or per app [77] | ⌥Space toggle |
| VoiceInk | Rewrite / Assistant | key per mode, per app, ⌥1–9 while recording [78] | – |
| Aqua Voice | Edit Mode | same key as dictation; edits when text is selected [79] | hold |
| Typeless | Ask Anything | own key Fn+Space [80] | toggle |
| Spokenly | modes | key per mode, or a spoken trigger word ("email …") [81] | per mode |
| Handy (upstream) | post-processing | own key, ⌥⇧Space [82] | – |

- A second key is the norm; Wispr and Willow both use Fn+Ctrl.
- Same key with a selection (Aqua) works for rewriting, not for new text;
  its troubleshooting lists "dictates instead of editing".
- Spoken triggers misfire (OpenWhispr's own help [83]; Superwhisper users:
  "AI answers instead of transcribing" [84]).
- Picking a mode in advance (Superwhisper, VoiceInk) covers formatting;
  users ask for a direct key per mode [85].

## Beta build (6 Dec 2026)

`writing_beta` (off by default; `sokki config writing_beta true`) makes the
post-processing key (⌥⇧Space) a writing key (`src-tauri/src/writing.rs`).
At the press: model warm-up, embedding warm-up, screen read (selection,
field, focused window's text in reading order, last 6,000 chars). At the
stop: passages (meetings + notes, words and meaning), free times (weekdays
9–18, worked out in code), the last 5 texts dictated into the same app,
then Gemma (or Claude Code with `writing_beta_claude`), pasted.

**End-to-end, test app, made-up data** (`scripts/test-dictation.sh` with
`WRITE=1 SCREEN=… CALENDAR=…`; fixture meetings from `sokki-index`
`make_fixture`), Gemma 4 E4B, M1 Pro, stop → draft:

| Case | Draft | Time | Verdict |
|---|---|---|---|
| Slack, "wie lief das Release, Donnerstag Call?", no matching passage | greets, says it went well, asks for Thursday | 3.2 s | "lief gut" not backed by anything |
| Mail, selection, "mach das kürzer und freundlicher" | 291 → 152 chars, same content | 1.6 s | good |
| Slack, deployment problems + monitoring, no matching passage | "es gab keine Probleme … Monitoring geht [Datum] weiter" | 1.4 s | **invented "keine Probleme"** → rule added |
| Slack, contract end + notice period, passage in a fixture meeting | "läuft im März aus … drei Monate" | 2.1 s | correct, from the meeting |
| Slack, "wann habe ich Zeit", raw busy list | named the two busy blocks as free | 2.3 s | **wrong** → free times now computed in code |

## Sources

1. https://willowvoice.com/features/scribe
2. https://internal-changelog.willowvoice.com/ (Mac ⌃+Fn misfire 1 Jun 2026; Windows auto-insert 16 Jul 2026)
3. https://willowvoice.com/security
4. https://docs.wisprflow.ai/articles/4816967992-how-to-use-command-mode
5. https://docs.wisprflow.ai/articles/4678293671-Context-Awareness
6. https://superwhisper.com/docs/modes/super, https://superwhisper.com/docs/common-issues/context
7. https://manual.raycast.com/ai/ai-commands
8. https://manual.raycast.com/ai/quick-ai.md
9. https://support.apple.com/guide/mac-help/mchldcd6c260/mac, https://www.apple.com/newsroom/2024/10/apple-intelligence-is-available-today-on-iphone-ipad-and-mac/
10. https://www.typeless.com/help/quickstart/ask-anything
11. https://github.com/Beingpax/VoiceInk (commit c7a2e27), https://tryvoiceink.com/docs/context-awareness, https://tryvoiceink.com/docs/power-mode
12. https://docs.wisprflow.ai/articles/2368263928-how-to-setup-flow-styles
13. https://willowvoice.featurebase.app/changelog/personalization-has-arrived
14. https://www.typeless.com/help/quickstart/personalization
15. https://superwhisper.com/docs/modes/custom
16. https://aquavoice.com/guide/custom-intructions
17. https://support.grammarly.com/hc/en-us/articles/23153676821773-Introducing-voice-features
18. https://blog.superhuman.com/leveraging-ghostwrite-ai-to-amplify-your-voice/
19. https://support.google.com/mail/answer/15464729
20. https://shortwave.com/blog/introducing-ghostwriter-ai-writing-that-learns-from-you, https://zenml.io/llmops-database/building-an-ai-powered-email-writing-assistant-with-personalized-style-matching
21. https://arxiv.org/abs/2509.24930
22. https://arxiv.org/abs/2509.14543
23. https://www.producthunt.com/products/willow-voice?page=2 (search snippet, not found on the page)
24. https://www.producthunt.com/@geozon/reviews
25. https://www.getvoibe.com/resources/is-wispr-flow-safe.md (second-hand), https://www.producthunt.com/products/aqua-voice/reviews
26. https://www.producthunt.com/p/willow-voice/willow-scribe
27. https://digg.com/ai/ve5pkh0s
28. https://devstreaming-cdn.apple.com/videos/wwdc/2019/234rye7511ohnx5dmvl/234/234_text_recognition_in_vision_framework.pdf
29. https://www.electronjs.org/docs/tutorial/accessibility, https://developer.apple.com/forums/thread/659755
30. https://github.com/Hammerspoon/hammerspoon/issues/3224
31. https://help.willowvoice.com/en/articles/10876257-hotkey-settings, https://willowvoice.com/blog/gmail-voice-dictation
32. https://help.willowvoice.com/en/articles/15043797-introduction-to-scribe-in-willow
33. https://www.producthunt.com/p/willow-voice/willow-scribe
34. https://kevintpayne.substack.com/p/keyboard-optional (paid Willow partnership)
35. https://www.thisweekinstartups.com/2328/willow-ai-powered-voice-dictation-app-with-scribe-feature
36. https://help.willowvoice.com/en/articles/12854269-how-willow-protects-your-data-and-privacy
37. https://willowvoice.com/privacy-policy
38. https://help.willowvoice.com/en/articles/12864746-personalization-and-style-matching
39. https://www.producthunt.com/posts/willow-knowledge, https://www.producthunt.com/posts/wally-by-willow
40. https://help.willowvoice.com/en/articles/10876111-install-and-setup-willow-voice-mac-windows
41. https://www.producthunt.com/posts/willow-knowledge (comments)
42. https://usevoicy.com/blog/willow-voice-review
43. https://willowvoice.com/pricing
44. https://willowvoice.com/features/scribe
45. https://docs.wisprflow.ai/articles/4678293671-Context-Awareness
46. https://wisprflow.ai/post/how-do-you-flow
47. https://support.apple.com/guide/mac-help/mchldcd6c260/mac
48. https://www.computerworld.com/article/4107331/wispr-ceo-interview-post-keyboard-office.html
49. https://arxiv.org/abs/1606.04870
50. https://www.pewresearch.org/social-trends/2025/02/25/workers-experience-with-ai-chatbots-in-their-jobs/
51. https://superwhisper.com/docs/common-issues/context
52. https://www.macrumors.com/2024/08/15/macos-sequoia-screen-recording-app-permissions/
53. https://electronjs.org/docs/latest/tutorial/accessibility
54. https://chromium.org/developers/design-documents/accessibility, https://github.com/Hammerspoon/hammerspoon/issues/3224
55. https://help.openai.com/en/articles/10119604-work-with-apps-on-macos
56. https://developer.apple.com/forums/thread/749494
57. https://slack.com/terms-of-service/api
58. https://gdpr-info.eu/recitals/no-18/
59. https://techcrunch.com/2026/07/14/superhumans-new-auto-draft-feature-almost-makes-me-like-ai-replies/
60. https://support.fyxer.com/en/articles/11042871-does-fyxer-ai-send-emails-automatically
61. https://docs.lindy.ai/features/inbox-management/email-drafting
62. https://forum.latenightsw.com/t/parsing-notifications-in-macos-sequoia/5001
63. https://9to5mac.com/2024/09/01/security-bite-apple-addresses-privacy-concerns-around-notification-center-database-in-macos-sequoia/
64. https://community.folivora.ai/t/how-to-get-access-to-other-space-windows/30078
65. https://discussions.apple.com/thread/256216195
66. https://developers.google.com/identity/protocols/oauth2/production-readiness/restricted-scope-verification
67. https://support.google.com/cloud/answer/15549945
68. https://docs.slack.dev/changelog/2025/05/29/rate-limit-changes-for-non-marketplace-apps
69. https://docs.slack.dev/apis/web-api/real-time-search-api
70. https://docs.slack.dev/reference/methods/chat.postMessage
71. https://faq.whatsapp.com/5957850900902049/
72. https://code.claude.com/docs/en/hooks
73. https://learn.chatgpt.com/docs/hooks
74. https://blog.superhuman.com/auto-drafts-2-0/
75. https://docs.wisprflow.ai/articles/4816967992-how-to-use-command-mode
76. https://internal-changelog.willowvoice.com/
77. https://superwhisper.com/docs/modes/switching-modes
78. https://tryvoiceink.com/docs/power-mode
79. https://aquavoice.com/guide/edit-mode
80. https://www.typeless.com/help/quickstart/ask-anything
81. https://spokenly.app/docs/modes
82. https://handy.computer/docs/post-processing
83. https://docs.openwhispr.com/help/fix/it-answers-instead-of-typing.md
84. https://superwhisper.com/docs/common-issues/troubleshooting
85. https://superwhisper.canny.io/feature-requests/p/keyboard-shortcuts-for-different-modes
