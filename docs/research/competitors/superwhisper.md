# Superwhisper

Checked 5 Dec 2026. Vendor: Superwhisper; company and country not stated on the site. Website: https://superwhisper.com.

**Hands-on (28 Dec 2026):** used as a normal user would (black box), see [`../competitors-hands-on-2026-12.md`](../competitors-hands-on-2026-12.md#per-app).

**One line:** Mac-first dictation app with local or cloud models and AI "modes", plus botless meeting notes on the Mac (since 3.0, Oct 2026).

**Platforms:** Mac yes (separate Apple Silicon and Intel downloads since 3.3.0; "Offline models only run really well on Apple Silicon macs") · Windows yes (Windows 10/11) · Linux ? (named in the site footer, no Linux doc or download found) · iOS yes (keyboard, Action Button) · Android yes (floating bubble, not a keyboard; phones only) · web no.

**Licence:** closed source.

**Pricing** (https://superwhisper.com/docs/billing/plans):
- Free: unlimited dictation with all local Whisper models (free since 2.18.2, 26 Aug 2026); up to two modes without AI processing; custom vocabulary and text replacements.
- Pro: $8.49/month, $84.99/year, $249.99 lifetime ("Every plan includes the same features; only the billing differs"). Adds cloud voice models, local Parakeet and Cohere Transcribe, unlimited and AI modes, Meetings, system audio, file transcription, Realtime, translation via models, own API keys.
- Trial: "New users get 3000 words of free access to all Pro features, including Meetings"; then falls back to Free, past meetings become read-only.
- 40% student discount; 14-day refund; Enterprise custom (SOC 2 Type II, SSO, SCIM, MDM) — https://superwhisper.com

**Where it runs:**
- Speech: local (Whisper free; Parakeet, Cohere Transcribe, S1-mini Pro) or cloud (S1-Voice, Deepgram Nova 2/3, ElevenLabs Scribe; Pro) — https://superwhisper.com/docs/models/voice.md
- Summaries / AI modes: cloud LLMs by default (S1-Language, GPT-5, Claude Haiku 4.5, Gemini, Grok...) or local (Tiny Aya 3B, Qwen 3.5 2B); own API keys (Pro). Meeting diarization runs on the Mac (~150 MB model) — https://superwhisper.com/docs/meetings/overview.md
- Fully local setup: "no audio or text ever leaves your machine" — https://superwhisper.com/docs/security/sensitive-data.md
- Training: content "not used to train any AI models" under its API agreements; providers do not retain data under those agreements. History stored locally — same source.
- Share links upload only summary text, title and date, expire after 30 days — https://superwhisper.com/docs/meetings/share.md

**Account required:** not found. Pro uses a licence key (QR or manual activation); no statement that free use needs an account.

## Features

### Dictation
- Dictation in any app with push-to-talk and shortcuts; double-tap shortcuts and a Shortcuts tab (3.4.0) — Free — https://superwhisper.com, https://superwhisper.com/changelog
- Local Whisper models, unlimited, offline — Free — https://superwhisper.com/docs/billing/plans
- Local Parakeet (English, multilingual 24 languages), Cohere Transcribe (14 languages), S1-mini — Pro — https://superwhisper.com/docs/models/voice.md
- Cloud voice models (S1-Voice 100+ languages, Nova, Scribe, Nova Medical) — Pro — same
- Realtime (live text while speaking) — Pro, specific models — https://superwhisper.com/docs/common-issues/realtime.md
- Modes — built-in Message, Super, Mail, Note, Voice to Text; custom modes with own AI instructions; tone control (Formal, Casual, Legal, Chat) — Free: 2 modes without AI; Pro: unlimited and AI — https://superwhisper.com/docs/modes/built-in.md
- Auto-activation of modes per app (styles per app) and deep links — Pro for AI modes — https://superwhisper.com/docs/modes/switching-modes.md
- Super Mode / context awareness — uses selected text, app and clipboard — Pro — https://superwhisper.com/docs/common-issues/context.md
- Custom vocabulary and automatic text replacements — Free — https://superwhisper.com/docs/billing/plans
- Snippets — managed via CLI (`superwhisper snippets`) — tier not stated — https://superwhisper.com/docs/get-started/cli.md
- Spoken commands in Message mode (3.3.0); "Polish" picker (3.5.0) — https://superwhisper.com/changelog
- Translation to English — Whisper multilingual models translate; "translation to English (Pro)" on homepage — https://superwhisper.com/docs/models/voice.md, https://superwhisper.com
- 100+ languages; Japanese UI — https://superwhisper.com
- History — search, reprocess, delete past dictations — Free — https://superwhisper.com/docs/get-started/history.md
- File transcription — audio and video (incl. .mov) — Pro — https://superwhisper.com/docs/get-started/transcribe-files.md
- Import vocabulary and history from other dictation apps (3.2.0) — https://superwhisper.com/changelog
- Silence removal, clipboard preservation, "Muffle" (lower other apps' audio while recording) — https://superwhisper.com/changelog
- iOS keyboard and Action Button shortcut — https://superwhisper.com/docs/get-started/ios.md
- Android floating bubble (not a keyboard); modes and vocabulary per device — https://superwhisper.com/docs/get-started/android.md
- Coding agents — Cursor, Claude Code, Codex, OpenCode, Grok, DeepSeek Harness; voice answers and completion alerts — https://superwhisper.com/docs/get-started/coding-agents.md
- YouTube import — not found.

### Meetings (Mac; a "Meeting" mode exists on Windows)
- Botless recording of mic plus system audio — Pro (trial words on Free) — https://superwhisper.com/docs/meetings/overview.md
- Auto-detect calls in Zoom, Meet, Teams, Slack huddles (app or browser), FaceTime (3.1.0); suggestion Off / Notify / Auto — Pro — same
- Calendar — Apple Calendar and Google Calendar reminders a minute before, countdown in menu bar — Pro — same
- Live transcript with speaker labels — Pro — same
- Speaker diarization on the Mac; name speakers — Pro — https://superwhisper.com/docs/meetings/record.md (index)
- Summary when the call ends, with the LLM you pick (cloud or local) — Pro — https://superwhisper.com/docs/meetings/overview.md
- Templates — change the summary format or write your own — Pro — https://superwhisper.com/docs/meetings/summaries.md (index)
- Action items — in summaries; readable by agents — https://superwhisper.com/docs/meetings/share.md
- Private notes during meetings; pause, resume (resumable meetings 3.2.0), discard — https://superwhisper.com/docs/llms.txt, https://superwhisper.com/changelog
- Meetings timeline (3.5.0) — https://superwhisper.com/changelog
- Chat with meeting — agent button in the meeting toolbar, during and after (3.3.0) — https://superwhisper.com/docs/meetings/share.md
- Search across meetings — via MCP agents and CLI (`meetings search`); in-app search not described — same
- Import meetings from Granola, Wispr Flow, Otter (transcripts and notes, no audio) — https://superwhisper.com/docs/meetings/overview.md
- Fully local meetings possible (Parakeet/Cohere + local LLM) — https://superwhisper.com/docs/meetings/offline.md (index)

### Notes & AI
- Choice of LLM per mode: GPT-5, Claude Haiku 4.5, Llama 4, Grok 4.1, Gemini 3.0 Flash, Ministral, own S1 models — https://superwhisper.com
- Own API keys — Pro — https://superwhisper.com
- Amazon Bedrock as custom provider — Enterprise — https://superwhisper.com/docs/enterprise/amazon-bedrock.md

### Integrations & export
- Share meeting note to Slack, Teams, ChatGPT, Claude, Obsidian, Notion, Notes, Mail, Gmail (opens the app with the note) — https://superwhisper.com/docs/meetings/share.md
- Drag note out as a Markdown file; copy summary or transcript as text; share link (summary only, 30 days) — same
- CLI export of history as JSONL or Markdown — https://superwhisper.com/docs/get-started/cli.md
- CRM integrations — not found.

### Team & admin (Enterprise)
- SAML SSO, SCIM, MDM silent deployment (Jamf, Intune), member management, org model policies, retention policies, update control, optional usage analytics, admins can turn Meetings off, restrict share links — https://superwhisper.com/docs/llms.txt
- SOC 2 Type II; DPA/BAA — https://superwhisper.com, https://superwhisper.com/docs/security/compliance.md

### Developer (API, MCP, CLI)
- CLI (macOS) — search, history, read, stats, export, meetings, vocab, snippets, record/start/stop/switch, transcribe a file (Pro), doctor — https://superwhisper.com/docs/get-started/cli.md
- MCP server (`superwhisper mcp`) — search/read dictations and meetings; `mcp install` connects Claude Code, Codex, Claude Desktop, Cursor and installs a meetings skill — same
- Deep links (start/stop recording, history) — https://superwhisper.com/changelog
- Public cloud API — not found.

### Other
- Settings backup by copying one folder — https://superwhisper.com/docs/get-started/backing-up-settings.md
- Sound themes, light/dark theme, stats share card — https://superwhisper.com/changelog
- Free web tools (mic test, typing speed test) — https://superwhisper.com
- Screen or video recording — not found.

## Recent changes
Mac releases from https://superwhisper.com/changelog (no Windows/iOS/Android entries in this period):
- 3 Dec 2026 (3.5.2) — faster start with AirPods, S1 realtime in 14 languages, shorter meeting summaries.
- 30 Nov 2026 (3.5.1) — Agent action with command-line agents.
- 27 Nov 2026 (3.5.0) — new Home screen, meetings timeline, Polish picker.
- 19 Nov 2026 (3.4.0) — double-tap shortcuts, Shortcuts tab, S1 Realtime for English.
- 16 Nov 2026 (3.3.1) — menu-bar-only mode, double-paste fix in Electron apps.
- 12 Nov 2026 (3.3.0) — meeting imports, agent chat during/after meetings, separate Apple Silicon and Intel downloads, spoken commands.
- 5 Nov 2026 (3.2.0) — vocabulary/history import, Google Calendar meetings, resumable meetings, auto-updates.
- 28 Oct 2026 (3.1.0) — FaceTime recording, Japanese UI, fix for memory growth in long meetings.
- 15 Oct 2026 (3.0.0) — Meetings launch with speaker identification, cloud or local models.
- Aug–Sep 2026 — S1 model family and on-device S1-mini (2.17.2, 2.18.0); all local Whisper models free and Pro trial changed to 3,000 words (2.18.2); Cohere Transcribe GA (2.17.0).
- Jun–Jul 2026 — themes, deep links, .mov transcription, macOS 14+ required (2.16.x).

## What users praise / complain about
Praise (Product Hunt, 4.9/5 from 22 reviews — https://www.producthunt.com/products/superwhisper/reviews):
- Accuracy ("the transcription accuracy blows me away every time").
- Customisation: modes, custom prompts, model choice.
- Local models for privacy; lifetime licence and free tier.
- Responsive developer.

Complaints:
- iPhone app sometimes doesn't register a recording; mobile needs polish — same Product Hunt page.
- Per-app mode auto-switching "not 100% reliable" — same.
- Reliability: a feedback-board post "buggy app july 2025" reports lost recordings — https://superwhisper.userjot.com/board/p/buggy-app-july-2025 (via search; board returned HTTP 500 on 5 Dec, vote count not verified).
- Many troubleshooting pages for pasting twice/old text, hallucinated text, wrong-language output, crashes — https://superwhisper.com/docs/llms.txt
- Paywall on Parakeet, meetings and system audio (noted in docs/research/competitors-2026-12.md).

## Sources
- https://superwhisper.com
- https://superwhisper.com/docs/billing/plans
- https://superwhisper.com/docs
- https://superwhisper.com/docs/llms.txt
- https://superwhisper.com/docs/meetings/overview.md
- https://superwhisper.com/docs/meetings/share.md
- https://superwhisper.com/docs/security/sensitive-data.md
- https://superwhisper.com/docs/get-started/cli.md
- https://superwhisper.com/docs/models/voice.md
- https://superwhisper.com/docs/get-started/android.md
- https://superwhisper.com/changelog
- https://www.producthunt.com/products/superwhisper/reviews
- https://feedback.superwhisper.com (HTTP 500 on 5 Dec 2026)
