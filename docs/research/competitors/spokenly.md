# Spokenly

Checked 5 Dec 2026. Vendor: not stated as a company; App Store seller is an individual developer; country not stated. Contact admin@spokenly.app. Website: https://spokenly.app.

**Hands-on (28 Dec 2026):** used as a normal user would (black box), see [`../competitors-hands-on-2026-12.md`](../competitors-hands-on-2026-12.md#per-app).

**One line:** Dictation app on every platform with free unlimited local models, bring-your-own API keys, AI modes, and basic botless meeting recording on the Mac.

**Platforms:** Mac yes (macOS 13+; Intel supported, Whisper Intel crash fixes in changelog) · Windows yes (incl. native ARM64 since 2 Dec 2026) · Linux yes (deb, rpm, AppImage; X11 and Wayland) · iOS yes (custom keyboard, iPad, Apple Watch) · Android yes (since 12 Nov 2026; floating "Spokenly button", Wear OS) · web partial (Chrome extension).

**Licence:** closed source. "Not open source and is not available on GitHub" — https://spokenly.app/open-source

**Pricing** (https://spokenly.app/pricing, https://spokenly.app):
- Free $0 forever: "Unlimited use", no account; Whisper and Parakeet local models, offline dictation, real-time transcription, own API keys.
- Local+ $39 once: Notch/Capsule recording styles, phone-to-computer (Mobile) dictation, settings sync, priority support. No hosted cloud models.
- Pro: pricing page says $12/month or $144/year; homepage says $12/month yearly or $15 month-to-month. Adds managed cloud transcription and hosted AI cleanup. 14-day refund.
- Students: 50% off Pro and Local+. One-time trial allowance for Spokenly Cloud.

**Where it runs:**
- Speech: local (Whisper, Parakeet variants, Cohere Transcribe Q4, Phonon-2, Bark 3.0, Apple Speech) or cloud (Spokenly Cloud on Pro, or your own key for OpenAI, ElevenLabs, AssemblyAI, Deepgram, Gemini, Soniox, Azure, MAI, Voxtral, Sarvam and more) — https://spokenly.app, https://spokenly.app/changelog
- AI cleanup: Local Model Cleanup on device (since Oct 2026); hosted AI on Pro; or own keys (OpenAI, Anthropic, Gemini, OpenRouter, Bedrock...)
- Local Only Mode blocks all of Spokenly's network access, also enforceable by MDM / Group Policy — https://spokenly.app/docs/local-only-mode
- Retention: Spokenly's servers "do not keep the audio or the text" for cloud models; history on device with user-chosen retention — https://spokenly.app/docs/local-only-mode, https://spokenly.app/privacy
- Training: privacy policy says it picks providers "that do not use customer data for model training where available"; no explicit default. Changelog 30 Oct 2026 lists a "Deepgram training opt-in" (opt-in, so off by default for that provider).

**Account required:** no for local use ("no account needed"); yes for Pro, Local+ and cloud models.

## Features

### Dictation
- System-wide dictation into any app; Quick Send (insert and press Return with one key) — Free — https://spokenly.app, https://spokenly.app/llms.txt
- Local Whisper and Parakeet, unlimited and offline — Free — https://spokenly.app/pricing
- More local models: Parakeet Unified/Ultra/Redux, Cohere Transcribe Q4, Phonon-2, Bark 3.0 — Free — https://spokenly.app/changelog
- Real-time / live text (notch, capsule) — Free (Capsule/Notch styles Local+) — https://spokenly.app/pricing
- Bring your own API keys for many speech and LLM providers — Free — https://spokenly.app
- Modes with AI Instructions — Free with own keys or local models; hosted AI Pro — https://spokenly.app/docs/modes
- Per-app and per-website mode triggers (styles per app); trigger words switch mode by voice — Free — same
- Local Model Cleanup — removes filler words on device — Free — https://spokenly.app/changelog (11 Oct 2026)
- Translation — "Translate as you speak" mode template — Free with own keys / Pro — https://spokenly.app/docs/modes
- Custom Dictionary (cloud models), Word Replacements (import/export JSON), Whisper Prompting — Free — https://spokenly.app/llms.txt
- Punctuation commands, Smart Spacing, Smart Capitalization, Smart Paragraphs, Markdown paste — Free — same, changelog 24 Nov 2026
- Snippets — not found as a separate feature (Text Replacement shortcuts on iOS keyboard, 23 Nov 2026).
- Agentic Actions — voice-controlled macOS automation — Mac — https://spokenly.app/docs/modes/agentic-actions (index)
- Bash scripts that post-process the transcript — Mac — https://spokenly.app/llms.txt
- Triggers — MacBook tap, trackpad/mouse gestures and swipe-to-send, dictation key, double-tap, multiple shortcuts per mode, mouse side buttons — https://spokenly.app/changelog
- Mobile Dictation — dictate on iPhone or Apple Watch into the computer — Local+ — https://spokenly.app/pricing, changelog 5 Nov 2026
- iOS keyboard — full keyboard with swipe typing, autocorrect, suggestions, emoji, 19+ layouts, one-handed mode — Free — changelog Nov 2026
- Android button over any app; Wear OS; offline Whisper on phone — changelog 12–23 Nov 2026
- History with per-stage diffs, search, re-transcription, apply modes to past dictations — Free — changelog Jun, Nov 2026
- File transcription — audio and video (Mac, Windows, Linux, iPhone); speaker labels; text or subtitle export; Telegram/WhatsApp voice messages — Free (speaker labels need a cloud upload) — https://spokenly.app, https://spokenly.app/llms-full.txt
- 100+ languages, auto-detect; UI in Italian, Brazilian Portuguese and others — https://spokenly.app
- Optional end-to-end encrypted settings sync; API keys in Keychain (1 Dec 2026) — Local+/Pro — https://spokenly.app/changelog
- YouTube import — not found.

### Meetings (Mac, macOS 14.4+)
- Records mic plus system audio "without a bot", then transcribes the saved recording with local or cloud models — tier not stated — https://spokenly.app
- Meeting shortcut; Safari meeting detection; echo removal — changelog 12 Sep, 27 Sep, 22 Sep 2026
- Speaker identification — via cloud (ElevenLabs Scribe, OpenRouter BYOK); "`--speakers` ... always uploads the audio" — https://spokenly.app/llms-full.txt, changelog
- iOS: speaker identification and transcript export (27 Nov 2026) — https://spokenly.app/changelog
- Live transcript — not found for meetings.
- Calendar, summaries, templates, action items, chat, search across meetings — not found.

### Integrations & export
- Export: text, subtitles (SRT/VTT), Markdown, JSON (CLI) — https://spokenly.app/llms-full.txt
- ChatGPT/Claude plugins (temporary audio kept up to one hour) — https://spokenly.app/privacy
- Raycast paste, deep links (`spokenly://`) — https://spokenly.app/changelog, https://spokenly.app/llms.txt
- Slack/Notion/CRM — not found.

### Team & admin
- MDM-enforced Local-only mode (Mac), Group Policy/Intune (Windows) — changelog 2 and 11 Oct 2026
- Team workspace, SSO — not found.

### Developer (API, MCP, CLI)
- MCP "Voice for AI Agents" — Claude Code, Codex, Cursor request spoken answers on the Mac — https://spokenly.app/docs/macos/voice-for-agents (index)
- `spokenly` CLI (Mac) — transcribe files, speakers, channels, answer agents by voice, manage replacements — https://spokenly.app/llms-full.txt
- Public API — not found.

### Other
- Home screen with stats, streaks, share cards (Sep 2026) — https://spokenly.app/changelog
- Auto-boost for quiet mics, records from a chosen mic without changing macOS input — same
- Screen or video recording — not found.

## Recent changes
Highlights from https://spokenly.app/changelog (very frequent releases, several per week):
- 4 Dec 2026 — MAI-Transcribe 2.5; iOS Mini keyboard, Japanese Kana/Romaji, VoiceOver.
- 1–2 Dec 2026 — optional end-to-end encrypted sync; Keychain API keys; Windows ARM64; speaker ID via OpenRouter BYOK.
- 23–27 Nov 2026 — redesigned file transcription with speaker labels and channels; apply modes to past dictations; Wear OS and offline Whisper on Android; iOS speaker identification and export; Nemotron default for cloud files.
- 12 Nov 2026 — first Android release.
- 5 Nov 2026 — Mobile Dictation from iPhone and Apple Watch to Mac/Windows/Linux.
- Oct 2026 — Local Model Cleanup on all platforms; MDM/Group Policy local-only; new local models (Phonon-2, Bark 3.0); Apple Watch app; Deepgram training opt-in.
- Sep 2026 — meeting recording on Mac (5 Sep); MacBook tap to dictate; Home screen with stats.
- Jul–Aug 2026 — first Linux release (5 Jul); settings sync; trackpad triggers; speaker identification with ElevenLabs; Cohere Transcribe Q4 local.
- Jun 2026 — Windows AI modes, file transcription, local-only mode; per-stage history diffs.

## What users praise / complain about
Praise:
- Free unlimited local models; own API keys "a game changer" — App Store 4.3/5 from 84 ratings — https://apps.apple.com/app/id6740315592
- Responsive developer, fast support — Trustpilot 4.2 from 7 reviews — https://se.trustpilot.com/review/spokenly.app
- Simple, no clutter; local model with auto language selection — same
- Works in every app — Product Hunt 5.0 from 2 reviews — https://www.producthunt.com/products/spokenly/reviews

Complaints:
- iOS keyboard unreliable: switches to the app mid-typing, recording won't start (developer blames local models on older devices) — https://apps.apple.com/app/id6740315592
- Settings confusing, "Some settings are simply undocumented" — https://se.trustpilot.com/review/spokenly.app
- Setup burden: choosing local vs cloud and handling API keys (third-party reviews, via search) — https://usevoicy.com/blog/spokenly-review/
- Few public reviews overall; no Reddit threads found.

## Sources
- https://spokenly.app
- https://spokenly.app/pricing
- https://spokenly.app/llms.txt
- https://spokenly.app/llms-full.txt
- https://spokenly.app/changelog
- https://spokenly.app/open-source
- https://spokenly.app/docs/modes
- https://spokenly.app/docs/local-only-mode
- https://spokenly.app/privacy
- https://www.producthunt.com/products/spokenly/reviews
- https://apps.apple.com/app/id6740315592
- https://se.trustpilot.com/review/spokenly.app
