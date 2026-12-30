# VoiceInk

Checked 5 Dec 2026. Vendor: one developer, "Pax" (country not stated). Website: https://tryvoiceink.com.

**Hands-on (28 Dec 2026):** used as a normal user would (black box), see [`../competitors-hands-on-2026-12.md`](../competitors-hands-on-2026-12.md#per-app).

**One line:** Native Mac dictation app with local speech models, per-app "Modes" and optional AI cleanup. No meeting recording.

**Platforms:** Mac yes (macOS 15+; "Local models work best on Apple Silicon", Intel Macs advised to use cloud transcription). iPhone/iPad yes (separate App Store app, iOS/iPadOS 17+, "Free during beta. One-time purchase after"; a Mac licence doesn't cover it). Windows no. Linux no. Android no. Web no.

**Licence:** GPL-3.0 source (https://github.com/Beingpax/VoiceInk). Pull requests not accepted ("not accepting pull requests at this time"). The paid build adds automatic updates and support.

**Pricing:** one-time, no subscription, lifetime updates, 14-day money-back.
- Free: 7-day trial (the buy page is inconsistent: the footer says 7 days, the button gives no length). Building from source is free.
- Solo $25 (1 Mac) · Personal $39 (2 Macs) · Extended $49 (3 Macs) · Startup $159 (10 Macs).
- Student discount on request.

**Where it runs:**
- Speech: local by default (Whisper, Parakeet incl. Parakeet Ultra, Nemotron, Cohere Transcribe, SenseVoice, Apple Speech on macOS 26+). Optional cloud providers with your own API key (Groq, OpenAI, Deepgram, ElevenLabs, Speechmatics, Soniox, Mistral, AssemblyAI, Gemini, xAI Grok, OpenRouter, Zoom Scribe and others).
- AI cleanup ("enhancement"): optional. Local options: VoiceInk Refine (on-device, no key), Ollama, or a "Local CLI" provider (Claude Code, Codex, Copilot, Pi). Cloud: OpenAI, Anthropic, Gemini, Groq, Cerebras, Mistral, OpenRouter, custom OpenAI-compatible endpoints.
- Privacy policy (updated 27 Sep 2026): "The VoiceInk apps do not collect or transmit transcription data when you use local processing." API keys stay in the Keychain, "never sent to VoiceInk servers". Transcripts and audio kept on the Mac "indefinitely by default until you delete them", with optional auto-delete. Training on user data: not addressed (VoiceInk has no server copy of local data; cloud providers' own policies apply).

**Account required:** no account found; a licence key unlocks the paid build (https://tryvoiceink.com/docs/license-management).

## Features

### Dictation
- Dictate into any app — "write anywhere, in any application" — all paid tiers — https://tryvoiceink.com
- Global shortcuts, push-to-talk, double-tap shortcuts, mouse shortcuts — paid — README; v2.20, v2.21 releases
- Per-mode shortcut — start recording directly in a given Mode — paid — https://tryvoiceink.com/docs/mode-settings
- Modes (styles per app) — per-app / per-website / trigger-word settings: model, language, prompt, output — paid — https://tryvoiceink.com/docs/modes, /docs/mode-triggers
- Real-time (live) text — words show as you speak on supported models (Parakeet, Nemotron, several cloud ones; not Whisper) — paid — https://tryvoiceink.com/docs/realtime-transcription
- Filler-word removal — paid — https://tryvoiceink.com/docs/filler-words
- Smart Punctuation, paragraph breaks — paid — v2.25 release; /docs/mode-settings
- AI enhancement / cleanup — prompts for cleanup, emails, structured notes — paid — https://tryvoiceink.com/docs/prompt-management
- VoiceInk Refine — on-device AI cleanup, no API key — paid — https://tryvoiceink.com/docs/voiceink-refine (v2.11)
- Selected-text rewrite (edit by voice) — select text, say how to change it, it is replaced — paid — https://tryvoiceink.com/docs/context-awareness
- Context awareness — clipboard, selected text, screen content (sent as text, "never a screenshot") to the AI — paid — https://tryvoiceink.com/docs/context-awareness
- Assistant Mode — ask a question, answer shown in the recorder ("Respond" output) — paid — https://tryvoiceink.com/docs/assistant-mode
- Personal dictionary / vocabulary — paid — https://tryvoiceink.com/docs/vocabulary
- Dictionary Auto Learn — learns from corrections — paid — https://tryvoiceink.com/docs/auto-learn-dictionary (v2.20)
- Word replacements ("Smart Replace", acts as snippets) — paid — https://tryvoiceink.com/docs/word-replacements
- Dictionary import/export — paid — https://tryvoiceink.com/docs/import-export-dictionary
- Auto Send — presses Return after paste, per mode — paid — v2.25 release
- Paste methods incl. direct typing and Remote Desktop typing; clipboard restore — paid — v2.25 release
- Media pause during recording (MediaRemoteAdapter) — paid — README
- Translation — no built-in setting found; open request #484 — https://github.com/Beingpax/VoiceInk/issues/484
- Languages — number not stated; UI in English, German, Simplified Chinese, French, Japanese — v2.0, v2.20, v2.25 releases

### Meetings
- None. System-audio capture closed as "not planned" (#31, #199; the maintainer points to Hyprnote / Anarlog for meetings) — https://github.com/Beingpax/VoiceInk/issues/199

### Notes & AI
- Journal — saves timestamped notes to a Markdown journal (custom-command template) — paid — https://tryvoiceink.com, /docs/custom-commands
- History — search by text, filter by Mode, replay audio, "Transcribe again", "Enhance again" — paid — https://tryvoiceink.com/docs/transcription-history
- Quick History — fast access to recent transcriptions — paid — v2.20 release
- Dashboard — stats, time saved, history analysis — paid — https://tryvoiceink.com/docs/dashboard
- File transcription — WAV, MP3, M4A, AIFF, MP4, MOV, AAC, FLAC, CAF, AMR, OGG, OPUS, 3GP; batch queue; copy or save text — paid — https://tryvoiceink.com/docs/transcribe-audio-files
- YouTube / URL import — not found
- Speaker diarization — not found

### Integrations & export
- History export as CSV (original + enhanced text, model, prompt, Mode, timings, date) — paid — https://tryvoiceink.com/docs/transcription-history
- Custom Commands — send dictated text to your own script (`$VOICEINK_TRANSCRIPT` or stdin) instead of pasting — paid — https://tryvoiceink.com/docs/custom-commands
- Backup and restore of settings — paid — https://tryvoiceink.com/docs/backup-and-restore
- Browser URL triggers incl. Dia — v2.1 release
- No Slack/Notion/CRM integrations found.

### Team & admin
- Startup licence for 10 Macs; no team workspace or admin console found — https://tryvoiceink.com/buy

### Developer (API, MCP, CLI)
- Local CLI provider — uses your installed Claude Code / Codex / Copilot as the cleanup model — paid — https://tryvoiceink.com/docs/local-cli
- Own CLI, API or MCP — not found; open requests #801 (CLI transcribe, 11 👍), #436, #704 (MCP)
- Install via Homebrew (`brew install --cask voiceink`) — README

### Other
- iOS/iPadOS app with Quick Dictation via Action Button or Back Tap, then paste (no keyboard extension described) — beta, free during beta — https://tryvoiceink.com/ios, /docs/quick-dictation
- Keeps the display awake during dictation — v2.27

## Recent changes
From https://github.com/Beingpax/VoiceInk/releases:
- 11 Nov 2026 (2.27): ElevenLabs Scribe V3; keep display awake during dictation.
- 7 Nov 2026 (2.26): streaming stability for Soniox and ElevenLabs.
- 3 Nov 2026 (2.25): Smart Punctuation; better Dictionary Auto Learn; direct typing and Remote Desktop paste; per-mode Auto Send back; Mistral Voxtral 3, Soniox V6, AssemblyAI 3.6 Pro, ElevenLabs Medical; custom enhancement model names; Japanese UI.
- 28 Sep 2026 (2.21): Parakeet Ultra; OpenRouter transcription; GPT-6 Luna/Sol; double-tap shortcuts; mode duplication; Local CLI for Auto Learn.
- 19 Sep 2026 (2.20): Dictionary Auto Learn; dictionary import/export; Quick History; mouse shortcuts; Grok Voice Transcribe 2.0; French UI.
- 27 Aug 2026 (2.13): Gemini 3.5 Transcribe; SenseVoice Small; clamshell mic fix.
- 12 Aug 2026 (2.11): VoiceInk Refine (on-device cleanup); Cohere Transcribe (experimental).
- 27 Jul 2026 (2.1): Dia browser triggers; Apple Speech fix.
- 16 Jul 2026 (2.0): redesign; Modes; VoiceInk Assistant; new AI providers; insights; German and Chinese UI.

## What users praise / complain about
Praise:
- Local and private, one-time price; the maintainer's own testimonial page collects this (vendor-curated) — https://tryvoiceink.com/walloflove
- Popular open-source repo: 7,287 GitHub stars (5 Dec 2026) — https://github.com/Beingpax/VoiceInk
- Third-party review rates it 8.1/10 for privacy-focused Mac users — https://makerstack.co/reviews/voiceink-review/

Complaints (open GitHub issues, 👍 counts on 5 Dec 2026):
- ~1 s capture delay after the start sound loses the first words (#572, 6 👍) — https://github.com/Beingpax/VoiceInk/issues/572
- Global shortcut not working on macOS 26 (#735, 4 👍, 23 comments) — https://github.com/Beingpax/VoiceInk/issues/735
- Regressions: ESC leaks to the front app (interrupts Claude Code/Codex), emoji shortcut hijacked, model reliability (#983, 2 👍) — https://github.com/Beingpax/VoiceInk/issues/983
- High background CPU, battery drain (#672, 2 👍) — https://github.com/Beingpax/VoiceInk/issues/672
- Privacy policy doesn't fully document data sent to external services (#537, 2 👍); Refine translates French dictation to English (#1059) — https://github.com/Beingpax/VoiceInk/issues/537, /issues/1059

Asks (open issues):
- CLI to transcribe files, scriptable / agent-callable (#801, 11 👍; #436, 2 👍) — https://github.com/Beingpax/VoiceInk/issues/801
- Sync data and settings across devices (#33, 4 👍) — https://github.com/Beingpax/VoiceInk/issues/33
- Beta and stable channels (#417, 3 👍); more AI providers/models (#886, 3 👍)
- MCP integration for talking to coding agents (#704, 3 👍) — https://github.com/Beingpax/VoiceInk/issues/704
- Pin paste target to the field focused at record start (#803); switch language with keyboard layout (#499); voice translation (#484)

## Sources
Fetched 5 Dec 2026:
- https://tryvoiceink.com
- https://tryvoiceink.com/buy
- https://tryvoiceink.com/privacy
- https://tryvoiceink.com/ios
- https://tryvoiceink.com/docs
- https://tryvoiceink.com/docs/quick-dictation
- https://tryvoiceink.com/docs/transcribe-audio-files
- https://tryvoiceink.com/docs/local-cli
- https://tryvoiceink.com/docs/context-awareness
- https://tryvoiceink.com/docs/custom-commands
- https://tryvoiceink.com/docs/ai-models
- https://tryvoiceink.com/docs/transcription-history
- https://tryvoiceink.com/docs/realtime-transcription
- https://tryvoiceink.com/docs/mode-settings
- https://github.com/Beingpax/VoiceInk (README, releases v2.0–v2.27, open issues sorted by 👍, issues #31, #199, #484, #983)
- https://makerstack.co/reviews/voiceink-review/ (search result only)
- https://tryvoiceink.com/walloflove (search result only)
