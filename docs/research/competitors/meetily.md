# Meetily
Checked 5 Dec 2026. Vendor: Zackriya Solutions (country not stated on the pages fetched). Website: https://meetily.ai.

**Hands-on (28 Dec 2026):** used as a normal user would (black box), see [`../competitors-hands-on-2026-12.md`](../competitors-hands-on-2026-12.md#per-app).

**One line:** local meeting recorder and note taker (mic + system audio, no bot) with live transcription and summaries; free MIT Community edition plus a paid Pro licence. No dictation.

**Platforms:** Mac yes (Apple Silicon .dmg only; no Intel build listed) · Windows yes (x64, AVX2 CPU, Vulkan build) · Linux yes since v0.5.0 (14 Nov 2026; x86_64 .deb/AppImage, glibc 2.35+; Pro on Linux is "coming soon" with a waitlist) · iOS no · Android no · web no.

**Licence:** MIT for the Community edition (https://github.com/Zackriya-Solutions/meetily, 33,293 stars, 239 open issues on 5 Dec 2026). Pro is a commercial licence per user, one device per licence.

**Pricing:**
- Community: free, open source, no usage cap stated.
- Pro trial: 14 days, no credit card; key must be activated within 14 days; 1-day grace period after it ends.
- Pro: $10/user/month billed yearly ($120/user/year; shown struck through from $25). A Black Friday banner offered 55% off (about $4.50/user/month) until 4 Dec. README coupon LAUNCH20 = 20% off. 30-day money-back. Paid via Lemon Squeezy.
- Enterprise: custom price, "Any team size, no seat minimum", volume licensing, self-hosted deployment.

**Where it runs:** speech recognition local (Whisper or Parakeet; Metal/CoreML on Mac, Vulkan on Windows, CUDA only from a source build). Summaries local by default (Ollama or built-in Qwen 3.5 models, added v0.4.0); optional cloud provider (Claude, Groq, OpenRouter, OpenAI, any OpenAI-compatible endpoint) receives transcript text only, never audio. Speaker identification (Pro) runs on device. Analytics are opt-in since v0.4.0 (PR #452 "make analytics opt-in by default"). Training: Meetily has no server that receives meetings; retention with a BYOK provider is that provider's policy (meetily.ai/pro).

**Account required:** no for Community. Pro needs a licence key (bought per user).

## Features

### Dictation
- None. Not mentioned on the site, README or pricing page — https://meetily.ai/pricing , https://github.com/Zackriya-Solutions/meetily

### Meetings
- Botless capture — records microphone and system audio together, "intelligent ducking and clipping prevention" — Free — https://github.com/Zackriya-Solutions/meetily#key-features-in-action
- Live transcript — real-time transcription during the meeting — Free — README
- Local speech models — Whisper and Parakeet (Parakeet v3 via ONNX), model manager — Free — README
- GPU acceleration — Metal/CoreML on Mac, Vulkan on Windows, CUDA from source build — Free — README
- Import & Enhance (Beta) — import audio/video files (pricing page: 10 formats) and re-transcribe a recorded meeting with another model or language — Free — README, https://meetily.ai/pricing
- Transcript recovery — recovers interrupted transcripts (`TranscriptRecovery` component) — Free — repo tree `frontend/src/components/TranscriptRecovery`
- Bluetooth mic recovery — cold-start wake and mid-recording disconnect recovery on macOS (v0.4.1) — Free — https://github.com/Zackriya-Solutions/meetily/releases/tag/v0.4.1
- Audio playback of saved recordings — Free — repo `AudioPlayer.tsx`
- Speaker identification ("who said what") — live and on imported audio, on device; rename and merge speakers — Pro — https://meetily.ai/pro/ . Note: the GitHub repo description says "speaker diarization" without saying it is Pro; the pricing page and README say it is Pro.
- Auto-detect meetings ("Auto-detect and Join Meetings") — Pro — https://meetily.ai/pricing , README
- Calendar integration — "Soon" (Pro) — https://meetily.ai/pricing
- Languages — Whisper multilingual; multi-language summaries (v0.4.0, PR #447); summary language setting — Free — https://github.com/Zackriya-Solutions/meetily/releases/tag/v0.4.0
- Change recordings folder — not possible in Community (issue #376, 13 reactions) — https://github.com/Zackriya-Solutions/meetily/issues/376

### Notes & AI
- AI summaries — Ollama (recommended), built-in Qwen 3.5, Claude, Groq, OpenRouter, OpenAI, custom OpenAI-compatible endpoint — Free — README
- Built-in summary templates — standard meeting, daily standup, project sync, retrospective, sales/client call, psychiatric session (`frontend/src-tauri/templates/*.json`) — Free — https://github.com/Zackriya-Solutions/meetily/tree/main/frontend/src-tauri/templates
- Custom summary templates — "Seven built-in templates, plus the option to build and reuse your own" — Pro — https://meetily.ai/pro/
- Editable summary — BlockNote editor — Free — repo `BlockNoteEditor`
- Search across meetings — sidebar searches transcripts (`searchTranscripts`) — Free — https://github.com/Zackriya-Solutions/meetily/blob/main/frontend/src/components/Sidebar/index.tsx
- Folders in the sidebar — Free — same file
- Chat with meetings — "Coming Soon" — Pro — https://meetily.ai/pricing , README
- Action items — not listed as a separate feature (only via templates) — not found

### Integrations & export
- Copy ("Basic sharing (Copy)") — Free — https://meetily.ai/pricing
- Advanced exports: PDF, DOCX, Markdown — Pro — https://meetily.ai/pro/
- No CRM, Slack or Notion integrations found.

### Team & admin
- Per-user licences, team seats — Pro — https://meetily.ai/pro/
- Self-hosted deployment, volume licensing, "GDPR compliance built-in ... complete audit trails" — Enterprise — README, https://meetily.ai/pricing

### Developer (API, MCP, CLI)
- MCP server, signed webhooks, CLI ("AI assistant & script integrations", off by default) — Pro — https://meetily.ai/pro/
- Open source, Tauri (Rust + Next.js) — Free — README

### Other
- Opt-in analytics with a data viewer (`AnalyticsConsentSwitch`, `AnalyticsDataModal`) — Free — repo tree
- Local diagnostics log, bounded (v0.5.0) — Free — https://github.com/Zackriya-Solutions/meetily/releases/tag/v0.5.0
- Homebrew cask (broken in #251) — https://github.com/Zackriya-Solutions/meetily/issues/251

## Recent changes
- 14 Nov 2026, v0.5.0: Linux release packages (.deb, AppImage, one-line installer), native PipeWire/PulseAudio capture and Linux system audio, device switching fixes, local diagnostics log, Parakeet v3 download fix — https://github.com/Zackriya-Solutions/meetily/releases/tag/v0.5.0
- 12 Sep 2026, v0.4.1: summaries keep coverage across chunks, Claude thinking blocks handled, transcripts below confidence no longer dropped, Bluetooth mic recovery on macOS, VAD stops fragmenting live speech, hallucination filter on every engine, Windows ONNX Runtime fix — https://github.com/Zackriya-Solutions/meetily/releases/tag/v0.4.1
- 5 Jun 2026, v0.4.0: multi-language summaries, analytics made opt-in, built-in Qwen 3.5 summary models, close-to-tray, single instance — https://github.com/Zackriya-Solutions/meetily/releases/tag/v0.4.0
- Pro launched with MCP/CLI/webhooks, speaker identification and exports (date of launch not stated; the README offer runs "until the next Community Edition release").

## What users praise / complain about
Praise:
- Largest open-source project in this group: 33,293 GitHub stars (5 Dec 2026) — https://github.com/Zackriya-Solutions/meetily
- Linux support was the top request (issue #32, 49 reactions); it shipped in v0.5.0 though the issue is still open — https://github.com/Zackriya-Solutions/meetily/issues/32

Complaints:
- Crash at recording start (#228, 13 comments) — https://github.com/Zackriya-Solutions/meetily/issues/228
- GPU not used: local Whisper models (#456, 11 comments), CUDA (#333, 6 reactions) — https://github.com/Zackriya-Solutions/meetily/issues/456 , https://github.com/Zackriya-Solutions/meetily/issues/333
- Cannot change the recordings folder in Community (#376, 13 reactions) — https://github.com/Zackriya-Solutions/meetily/issues/376
- No microphone input / Ollama fails on long conversations (#25, 11 comments) — https://github.com/Zackriya-Solutions/meetily/issues/25
- Speaker identification only in Pro; free-tier users keep asking (#226, 15 reactions; #230, 7 reactions, 18 comments) — https://github.com/Zackriya-Solutions/meetily/issues/226 , https://github.com/Zackriya-Solutions/meetily/issues/230

Top asks (open issues by reactions): configurable summary templates (#243, 11), multitrack audio (#241, 9), OpenAI-compatible API for transcription (#301, 8), vocabulary hints / initial prompt (#474, 7), auto-record on meeting detection (#218, 6; #387, 13 comments), dark mode (#411, 6), inline transcript editing for re-summarising (#377, 5).

## Sources
- https://meetily.ai/pricing
- https://meetily.ai/pro/
- https://github.com/Zackriya-Solutions/meetily (README, repo metadata via GitHub API)
- https://github.com/Zackriya-Solutions/meetily/releases (v0.4.0, v0.4.1, v0.5.0)
- https://github.com/Zackriya-Solutions/meetily/issues (open issues sorted by reactions and comments, fetched via `gh`)
- https://github.com/Zackriya-Solutions/meetily/tree/main/frontend (repo tree: templates, analytics, sidebar search)
