# Muesli
Checked 5 Dec 2026. Vendor: Muesli-HQ (privacy contact at muesli.works; no company or country named in the privacy policy, footer "© 2026 Muesli"). Website: https://muesli.works.

**Hands-on (28 Dec 2026):** used as a normal user would (black box), see [`../competitors-hands-on-2026-12.md`](../competitors-hands-on-2026-12.md#per-app).

**One line:** native Mac app for dictation and botless meeting transcription, local by default, with a long tail of experimental extras (screen history, voice rewriting, autocomplete, voice-controlled settings). Closest to Sokki in scope.

**Platforms:** Mac yes (Apple Silicon only, macOS 14.2+; some models need macOS 15 or 26) · Windows no · Linux no · iOS partial (v0.8.0 notes mention syncing "with the iPhone companion app"; the website lists "muesli for iPhone" as "Coming soon") · Android no · web no.

**Licence:** MIT (https://github.com/Muesli-HQ/muesli, 1,693 stars, 80 open issues on 5 Dec 2026). Contributions need a DCO sign-off and disclosure of AI assistance.

**Pricing:** free. "Free and open source · For Apple Silicon Macs." No paid tier and no donation tier found on the site; README links sponsors.

**Where it runs:** speech recognition local by default (CoreML/ANE, MLX, WhisperKit, Apple Speech). Optional hosted dictation via OpenAI or OpenRouter (v0.8.4). Dictation cleanup local (fine-tuned Qwen/LFM/Gemma models) or ChatGPT-hosted. Summaries via OpenAI or Anthropic key, OpenRouter, ChatGPT sign-in, Claude Code, Ollama, LM Studio or a custom endpoint; hosted providers get the transcript. Telemetry: TelemetryDeck for "broad feature usage, device compatibility, failures, and app health"; it excludes audio, transcripts, notes, dictionary, calendar and screen content; no opt-out described. iCloud sync sends text only, "Voice recordings ... are not synced". Training on user data: not addressed in the policy (only "not for advertising"). Local content stays until the user deletes it.

**Account required:** no (none mentioned; optional ChatGPT, iCloud or calendar accounts).

## Features

### Dictation
- Hotkey dictation — hold a hotkey, double-tap for hands-free, or Press to toggle (v0.8.5); text pasted at the cursor — Free — https://github.com/Muesli-HQ/muesli#features
- Streaming dictation — words appear while speaking with supported Parakeet and Whisper models (v0.8.6) — Free — https://github.com/Muesli-HQ/muesli/releases/tag/v0.8.6
- Many local models — Parakeet (Unified, v2, v3, Redux, Realtime), Nemotron, Whisper, Qwen3 ASR, SenseVoice, Cohere Transcribe, Canary, LFM3 Audio, Gemma 4, Apple Speech (macOS 26), Phonon-2.5 — Free — README "Models"
- Indic languages — Bodhan Core/Flex for 22 Indian languages incl. Hinglish, Native/Mixed/Romanized script — Free — https://muesli.works/ , v0.8.5 notes
- Medical dictation — Google MedASR (English) — Free — README acknowledgements, v0.8.6
- Filler removal and AI cleanup — local cleanup models (Cleanup Lite, Pro Cleanup) that use app and screen context, or ChatGPT-hosted cleanup — Free — README "Models", v0.8.0
- Custom vocabulary — preferred spellings with aliases, similarity threshold, import/export as JSON, usable in the CLI — Free — README "Custom vocabulary and dictionary"
- Dictionary suggestions — notices repeated corrections and suggests entries (opt-in, needs Accessibility) — Free — v0.8.0 notes
- Snippets ("Shortcuts" tab) — spoken phrase expands to text, e.g. "my email" → address — Free — README
- Voice rewriting (Quill) — rewrite selected text with a spoken instruction, or generate text at the cursor, local or hosted model — Free (experimental) — README, v0.8.4
- Computer Use voice commands — control apps, browsers and Muesli settings by voice with local Gemma or ChatGPT — Free (experimental) — README, v0.8.5
- AutoType / Cotypist — on-device inline writing suggestions as you type, Tab to accept — Free (experimental, off by default) — README, v0.8.6
- Translation — Canary 1B v2 "translation to and from English" (CLI `--canary-pair cs-en`) — Free — README
- Hosted dictation — OpenAI or OpenRouter (optional) — Free — v0.8.4
- Failed dictation recovery — keeps audio of failed dictations for retry — Free — README
- Microphone capture health warning — Free — README
- Dictate while a meeting records — mutes the meeting mic track during dictation (v0.8.6) — Free — README
- Shortcuts and Siri actions — start/stop dictation and meetings, fetch last text — Free — README, v0.8.4
- Per-app dictation modes — not available; open request #337 — https://github.com/Muesli-HQ/muesli/issues/337
- Mobile keyboard — not found

### Meetings
- Botless capture — mic + system audio (Core Audio process tap, ScreenCaptureKit fallback), Zoom, Meet, Teams, Slack named — Free — https://muesli.works/ , README tech stack
- Echo cancellation — LocalVQE on-device — Free — README acknowledgements
- Speaker labels (diarization) — pyannote via FluidAudio; labels, not names — Free — README; names are on the roadmap (#638, #31)
- Live captions — optional, off by default (Apple Speech, Nemotron, Parakeet Realtime EOU) — Free — README, v0.8.0
- Import files — MP3/MP4/M4A/WAV — Free — README
- Re-transcribe saved meetings — Free — v0.8.5
- Pause/resume, continue a meeting, linked follow-ups — Free — v0.8.0
- Meeting video recording — record a window or display with meeting audio — Free — README, v0.8.6
- Calendar — macOS Calendar via EventKit (iCloud, Google, Exchange accounts), reminders, join actions, per-calendar visibility; direct Google sign-in unavailable — Free — README, v0.8.4
- Meeting detection — optional camera and mic activity detection; auto-record from calendar events — Free — README; issue #218 (auto-record not triggering for Outlook/Teams events)
- Participants from calendar, add from Apple Contacts, search meetings by participant — Free — v0.8.3

### Notes & AI
- Meeting notes with templates; re-summarise with another model — Free — README, v0.8.4
- Ask Meetings — chat with notes and transcripts, @-attach meetings, cited passages — Free — README
- Chat across all Muesli data (meetings, dictations, Time Turner) with images, PDFs, Markdown attachments — Free — v0.8.6
- Timeline of dictations and meetings with source and target-app filters — Free — v0.8.3
- Insights — on-device activity trends and word patterns — Free — v0.8.0
- Time Turner — searchable screen history with OCR, daily recaps, to-dos (off by default) — Free (experimental) — README, v0.8.6
- Vidshot — record a window/region with narration for coding agents — Free (experimental) — README

### Integrations & export
- Export notes, transcripts and answers as Markdown or PDF; audio export — Free — README, v0.8.0
- iCloud text sync (private CloudKit) — Free — README
- ChatGPT and Codex plugin; Claude Code plugin (skill) — extract decisions and action items, write plans — Free — README
- Post-meeting executable hooks — Free — README tech stack
- No CRM, Slack or Notion integrations found.

### Team & admin
- None found.

### Developer (API, MCP, CLI)
- `muesli-cli` bundled in the app — list/get meetings, update notes, transcribe files with any local model, dictionaries, JSON output — Free — README "Agent CLI", https://muesli.works/docs/cli/
- Agent skill in the repo — Free — README
- MCP server — not found (the plugin uses the CLI)

### Other
- Notch or floating indicator — Free — v0.8.5
- Homebrew cask `muesli` — Free — README

## Recent changes
- 8 Nov 2026, 0.8.6: Time Turner, Vidshots, Cotypist autocomplete, chat across all data with file attachments, streaming dictation, Parakeet Redux / Phonon-2.5 / MedASR, meeting screen recording, dictation during meetings, Keychain credentials — https://github.com/Muesli-HQ/muesli/releases/tag/v0.8.6
- 8 Oct 2026, 0.8.5: notch indicator, voice-controlled settings (Computer Use), Claude API or Claude Code for summaries, re-transcribe meetings, Press to toggle, Bodhan script choice — https://github.com/Muesli-HQ/muesli/releases/tag/v0.8.5
- 9 Sep 2026, 0.8.4: Quill voice rewriting, Bodhan, Parakeet Unified, hosted dictation (OpenAI/OpenRouter), Apple Speech live meeting transcription, re-summarise, Shortcuts/Siri, Slack huddle links, calendars through macOS only — https://github.com/Muesli-HQ/muesli/releases/tag/v0.8.4
- 18 Aug 2026, 0.8.2/0.8.3: one timeline for dictations and meetings, Apple Speech on macOS 26, participants from calendar, resumable model downloads, CLI file transcription — https://github.com/Muesli-HQ/muesli/releases/tag/v0.8.3
- 15 Jul 2026, 0.8.0: Insights, live captions, pause/resume, ChatGPT/local cleanup, dictionary suggestions, iCloud sync with iPhone companion — https://github.com/Muesli-HQ/muesli/releases/tag/v0.8.0
- 12 and 26 Jun 2026: 0.7.0, 0.7.1 (release-quality work) — https://github.com/Muesli-HQ/muesli/releases

## What users praise / complain about
Few reactions on issues (max 2), so counts are thin.
Complaints:
- Speakers labelled but not named (#31, 6 comments; roadmap #638) — https://github.com/Muesli-HQ/muesli/issues/31 , https://github.com/Muesli-HQ/muesli/issues/638
- Dictation "Automatic" mic never picks an external input (#496) — https://github.com/Muesli-HQ/muesli/issues/496
- System audio goes silent mid-meeting after a CoreAudio overload (0.8.5, #611) — https://github.com/Muesli-HQ/muesli/issues/611
- Must restart Muesli after each use (#774) — https://github.com/Muesli-HQ/muesli/issues/774
- Custom dictionary rewrites everyday words and drops possessives (#772) — https://github.com/Muesli-HQ/muesli/issues/772

Asks: ignore meetings under 1 minute (#86, 6 comments), mute sync with Teams (#289), remember export preference (#293, 2 reactions), Enter to submit after toggle dictation (#758, 2), mute mic when recording a lecture (#415, 2), per-app dictation modes (#337), multiple dictation shortcuts (#596), hide Dock icon (#260).

Praise: no public review threads found; 1,693 stars in 9 months (repo created 5 Mar 2026).

## Sources
- https://muesli.works/
- https://muesli.works/privacy
- https://github.com/Muesli-HQ/muesli (README, repo metadata via GitHub API)
- https://github.com/Muesli-HQ/muesli/releases (0.7.0 to 0.8.6)
- https://github.com/Muesli-HQ/muesli/issues (open issues by reactions and comments, via `gh`)
