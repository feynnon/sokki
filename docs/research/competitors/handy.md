# Handy
Checked 5 Dec 2026. Vendor: CJ Pais and contributors (open source; Windows builds signed by YNYNG LLC, per the FAQ). Country: not stated. Website: https://handy.computer.

**Hands-on (28 Dec 2026):** used as a normal user would (black box), see [`../competitors-hands-on-2026-12.md`](../competitors-hands-on-2026-12.md#per-app).

**One line:** free, offline push-to-talk dictation: press a shortcut, speak, and the text is pasted into the focused app. Sokki is a fork of it.

**Platforms:** Mac yes (Apple Silicon and Intel .dmg) · Windows yes · Linux yes (.deb, AppImage; Wayland support "limited") · iOS no · Android no (asked for in discussion #195) · web no.

**Licence:** MIT (https://github.com/cjpais/Handy, 41,445 stars on 5 Dec 2026).

**Pricing:** free, no paid tier. Donations only ("donate" link on the site).

**Where it runs:** speech recognition is local for every model ("All models run locally on your machine. Nothing is sent to the cloud"). The optional post-processing sends the transcript to the provider the user picks (OpenAI, Anthropic, OpenRouter, Groq, Cerebras, Z.AI), or stays local with Apple Intelligence (macOS 26+) or a local OpenAI-compatible server. No telemetry: "Handy does not contain advertising, behavioral analytics, or user-tracking telemetry." Recordings and history stay on the device. Network use: update checks (GitHub), model downloads (Hugging Face, fallback blob.handy.computer). No training on user data (nothing is sent to Handy).

**Account required:** no.

## Features

### Dictation
- Push-to-talk or toggle — hold the shortcut to record, or tap to start/stop; hold-only and toggle-only modes; "auto push to talk mode" (v0.9.7) — Free — https://github.com/cjpais/Handy , https://handy.computer/docs/general
- Shortcuts — default Option+Space (Mac) / Ctrl+Space; separate shortcut for transcribe with post-processing (Option+Shift+Space); Escape cancels; fn/Globe works on Apple keyboards only — Free — https://handy.computer/docs
- Keyboard implementation switch — experimental "Handy Keys" backend for more flexible bindings — Free — https://handy.computer/docs/advanced
- Local models — Parakeet V3 (25 European languages, auto-detect) and V2 (English), Whisper Small/Medium/Large/Turbo (99+ languages), Cohere Transcribe (14 languages, highest English quality), Breeze ASR, Moonshine, GigaAM v3, Canary, SenseVoice; custom models; GPU acceleration — Free — https://handy.computer/docs/models
- Translate to English — Whisper models (not Turbo) can output English from other languages — Free — https://handy.computer/docs/models
- Language selection — pick a language or auto-detect (Whisper); Chinese script selector (v0.9.8) — Free — https://handy.computer/docs/models , https://github.com/cjpais/Handy/releases/tag/v0.9.8
- Custom words — list of terms; similar-sounding words are corrected to them, with an adjustable threshold. Docs call it "very imperfect" — Free — https://handy.computer/docs/advanced , https://handy.computer/docs/debug
- Filler-word removal — removes fillers, custom filler list (settings `filler_word_removal_enabled`, `custom_filler_words`) — Free — https://github.com/cjpais/Handy/blob/main/src-tauri/src/settings.rs , https://github.com/cjpais/Handy/releases/tag/v0.9.8
- Post-processing (Alpha, behind Experimental Features) — runs the transcript through an LLM with custom prompts (`${output}` template): fix grammar, bullets, translate, spoken punctuation — Free, own API key or local LLM — https://handy.computer/docs/post-processing
- Transcription hook — an executable script can rewrite text before paste (macOS, Linux); README example changes output per frontmost app — Free — https://github.com/cjpais/Handy#transcription-hook
- Paste methods — clipboard paste (Cmd/Ctrl+V, Ctrl+Shift+V, Shift+Insert), direct typing, external script; "Reliable Paste (Beta)" on Mac/Windows; paste delays — Free — https://handy.computer/docs/paste-methods , https://github.com/cjpais/Handy#troubleshooting
- Clipboard handling — restore previous clipboard (keeps non-text content, v0.9.5) or leave the transcript on it — Free — https://handy.computer/docs/advanced
- Auto submit — sends Enter / Cmd+Enter / Ctrl+Enter / Super+Enter after pasting — Free — https://handy.computer/docs/advanced
- Append trailing space — Free — https://handy.computer/docs/advanced
- Recording overlay — top, bottom or none; shows recording/processing; (x) cancels — Free — https://handy.computer/docs/advanced
- Audio — microphone choice, clamshell microphone, always-on microphone, mute system audio while recording, start/stop sounds with themes and custom sounds, output device and volume, VAD (Silero, experimental earshot) — Free — https://handy.computer/docs/general , https://handy.computer/docs/debug
- Long audio chunking — setting `long_form_chunking` — Free — https://github.com/cjpais/Handy/blob/main/src-tauri/src/settings.rs
- No voice commands for punctuation ("Not directly"; use a post-processing prompt) — https://handy.computer/docs/faq
- No live/streaming transcription ("Not yet ... a planned feature") — https://handy.computer/docs/faq

### Meetings
- None. "Handy only transcribes microphone input"; no system audio. A "Meeting Mode" idea is open (discussion #1923, 10 upvotes) — https://handy.computer/docs/faq , https://github.com/cjpais/Handy/discussions/1923

### Notes & AI
- History — every transcription with timestamp, text and audio playback; copy, star (keeps it from auto-delete), delete; open recordings folder — Free — https://handy.computer/docs/history
- History limit and auto-delete recordings (keep latest N, or 3 days / 2 weeks / 3 months); 0 disables history — Free — https://handy.computer/docs/advanced
- No summaries, no chat, no search across notes: not found.
- File transcription: not found as a feature (top-voted idea, discussion #299, 62 upvotes).

### Integrations & export
- Raycast extension (community) — start/stop, browse history, manage dictionary, switch models and languages — https://github.com/cjpais/Handy#integrations
- Homebrew cask and winget (community-maintained) — https://github.com/cjpais/Handy
- No other integrations or export formats found.

### Team & admin
- None found.

### Developer (API, MCP, CLI)
- CLI flags — `--toggle-transcription`, `--toggle-post-process`, `--cancel`, `--start-hidden`, `--no-tray`, `--debug` ("Largely this is a beta feature") — Free — https://handy.computer/docs/cli
- Unix signals — SIGUSR2 toggles transcription (macOS, Linux) — Free — https://handy.computer/docs/cli
- No API or MCP server found.

### Other
- App behaviour — start hidden, launch on login, tray icon toggle, unload model after idle (immediately to 1 h, or never) — Free — https://handy.computer/docs/advanced
- Debug menu (Cmd/Ctrl+Shift+D) — log level, live log viewer, paste delays, word correction threshold — Free — https://handy.computer/docs/debug
- UI in 18+ languages incl. RTL — https://handy.computer/docs/faq
- Signed releases verifiable with minisign — https://github.com/cjpais/Handy#verify-release-signatures
- Project goal: "Handy isn't trying to be the best speech-to-text app. It's trying to be the most forkable one." — https://handy.computer/about

## Recent changes
From GitHub releases (https://github.com/cjpais/Handy/releases):
- 1 Jul 2026, v0.9.0 — new transcribe.cpp engine; in-app live log viewer.
- 21 Jul 2026, v0.9.4 — Hindi UI; "direct" paste dropped from the Mac UI.
- 8 Aug 2026, v0.9.5 — keeps non-text clipboard content when restoring; Secure Input warning and fallback; Danish UI; Hugging Face mirror fallback.
- 24 Aug 2026, v0.9.6 — filler-word fixes; mic falls back to default after a disconnect.
- 18 Sep 2026, v0.9.7 — "auto push to talk mode"; experimental earshot VAD; tail audio no longer lost at stop; launches as accessory app; debug UI.
- 3 Oct 2026, v0.9.8 — Chinese script selector; model unloads after empty recordings.
- 2 Nov 2026, v0.10.0 — transcribe.cpp VAD; backend in its own worker; Anthropic Messages API format for the custom post-processing provider; new handy-recorder.
- 14 Nov 2026, v0.10.1 — decodes Opus audio (ogg, opus, webm); notice when the microphone sends only silence; Wayland opt-in for AppImage; TLS advisory fix.
- 24 Nov 2026, v0.10.2 — Thai and Hungarian UI; reverted resetting macOS permissions before asking (#2546).

## What users praise / complain about
Praise:
- Free, open source, offline, no account; Product Hunt 5.0 from 6 reviews — https://www.producthunt.com/products/handy-4/reviews
- Simple; a former Superwhisper user liked having no paywalled basics — https://www.producthunt.com/products/handy-4/reviews
- Used for dictating to coding agents (Claude Code) — https://www.producthunt.com/products/handy-4/reviews
- Broad open-model support, chosen over OpenWhispr by one reviewer — https://www.producthunt.com/products/handy-4/reviews
- 41,445 GitHub stars — https://github.com/cjpais/Handy

Complaints (open issues, 49 open on 5 Dec 2026, sorted by 👍):
- #502 pastes the clipboard instead of the spoken text (8 👍, 94 comments) — https://github.com/cjpais/Handy/issues/502
- #102 shortcut not working on Ubuntu 22.04 (7 👍, 45 comments); #844 Super can't be a modifier on Ubuntu — https://github.com/cjpais/Handy/issues/102
- #998 / #642 "Mute while recording" fails with USB interfaces or lags (4 👍 each) — https://github.com/cjpais/Handy/issues/998
- #1281 system-wide freeze when Accessibility is revoked while running (3 👍); #2546 not listed in Accessibility on macOS 26 (2 👍, 15 comments) — https://github.com/cjpais/Handy/issues/1281
- #1742 auto-paste fails on GNOME 50.1 Wayland — https://github.com/cjpais/Handy/issues/1742

Asks (GitHub discussions, Ideas, by upvotes; 650 discussions):
- Transcribe an uploaded audio file — #299 (62), #1855 (12) — https://github.com/cjpais/Handy/discussions/299
- Better post-processing / shared prompts — #168 (22), #715 (27) — https://github.com/cjpais/Handy/discussions/168
- Android app — #195 (21); more models: Voxtral #716 (21), GigaAM-v4 #2585 (11) — https://github.com/cjpais/Handy/discussions/195
- Hotkey to paste the last transcript — #1379 (12); double tap #1180 (10) — https://github.com/cjpais/Handy/discussions/1379
- Meeting mode — #1923 (10); type-as-you-talk #272 (9); follow keyboard layout for language / translate #2230 (8 👍, issue) — https://github.com/cjpais/Handy/discussions/1923

## Sources
- https://handy.computer
- https://handy.computer/about
- https://handy.computer/docs
- https://handy.computer/docs/models
- https://handy.computer/docs/general
- https://handy.computer/docs/history
- https://handy.computer/docs/advanced
- https://handy.computer/docs/post-processing
- https://handy.computer/docs/debug
- https://handy.computer/docs/cli
- https://handy.computer/docs/faq
- https://handy.computer/privacy (effective 18 Sep 2026)
- https://github.com/cjpais/Handy (README, settings.rs)
- https://github.com/cjpais/Handy/releases (v0.9.0 to v0.10.2)
- https://github.com/cjpais/Handy/issues (open, sorted by 👍)
- https://github.com/cjpais/Handy/discussions (GraphQL, sorted by upvotes)
- https://www.producthunt.com/products/handy-4/reviews
