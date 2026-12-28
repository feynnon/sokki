# OpenWhispr

Checked 5 Dec 2026. Vendor: Gizmo Labs Inc. (named as the macOS signer; country not stated). Website: https://openwhispr.com.

**Hands-on (28 Dec 2026):** used as a normal user would (black box), see [`../competitors-hands-on-2026-12.md`](../competitors-hands-on-2026-12.md#per-app).

**One line:** Open-source desktop app for dictation, meeting notes, a voice/chat AI agent and notes, local or cloud, with a paid cloud tier and an iOS app.

**Platforms:** Mac yes (Apple Silicon and Intel, macOS 12+; system audio in meetings needs 14.2+; on Intel no live speaker ID, voice fingerprints or semantic search) · Windows yes · Linux yes (AppImage, deb, rpm, tar.gz; Wayland incl. Hyprland, KDE, GNOME 48+) · iOS yes (iPhone and iPad, iOS 17+, App Store) · Android no ("Not yet — but it's actively being built"; source can be built locally, not released) · web: only shared notes at notes.openwhispr.com, no web app found.

**Licence:** MIT (https://github.com/OpenWhispr/openwhispr). 12,652 stars, 511 open issues on 5 Dec 2026. Electron 41, React, whisper.cpp, sherpa-onnx, llama.cpp.

**Pricing:**
- Free: everything on-device is unlimited, no account, no word limit (local dictation, local AI models, local speaker labels, local notes and search). Cloud transcription with your own API keys is unlimited. OpenWhispr Cloud: 2,000 words per rolling 7 days, 5 hours of cloud meeting transcription a month, 25 MB upload limit. Local meetings don't count toward the 5 hours. Team spaces are free for signed-in users.
- Pro: $80/user/year ($6.67/month billed yearly) or $8/month. Through the iOS App Store: $9.99/month or $99.99/year. Adds unlimited cloud transcription, Agent mode, 20 h cloud meetings/month, sync across devices, personal API and MCP, iPhone/iPad app, public note links, remote CLI, 500 MB uploads, email support.
- Business: $160/user/year ($13.33/month billed yearly). Adds unlimited meeting recordings, "Chat over your data", creating teams in a workspace, basic admin, shared team dictionary, priority support.
- Enterprise: custom. SSO (SAML/OIDC), SCIM, audit logs, retention controls, managed Bedrock/Azure OpenAI, device policies, custom DPA.
- Pro free trial only via referral (30 days).

**Where it runs:** per feature, user's choice: Local, OpenWhispr Cloud, own API key (OpenAI, Anthropic, Gemini, Groq, Deepgram, AssemblyAI, ElevenLabs, Mistral, OpenRouter and more), Self-Hosted (OpenAI-compatible) or Enterprise (AWS/Azure/GCP). Dictation, note recording and upload each have their own speech engine; cleanup, translation and agent each have their own language model.
- Speech: local Orukeet (recommended), Whisper (whisper.cpp; Metal/CUDA/Vulkan), Parakeet, Nemotron, Cohere Transcribe.
- Summaries and agent: local models via llama.cpp (Gemma 4, Qwen, LFM and others) or cloud.
- Speaker labels: on the device on every plan.
- Training: "OpenWhispr does not use your content for AI training", binding in DPA section 3; same for its providers. Cloud audio "not stored by us"; meeting recordings not kept after processing; desktop dictation audio kept on the device 30 days by default (1–90 days or off). Cloud backup is off by default and needs a paid plan. Website lists HIPAA, ISO 27001, SOC 2 Type II, GDPR.

**Account required:** no for local and own-key use; yes for OpenWhispr Cloud, paid plans, sync, sharing and MCP.

## Features

### Dictation
- Global dictation hotkey — dictate into any app, auto-paste; text stays on the clipboard if paste fails — Free — https://github.com/OpenWhispr/openwhispr
- Hold or tap activation — push-to-talk or toggle; push-to-talk on Wayland since 1.9.0 — Free — https://docs.openwhispr.com/help/dictation/hold-or-tap.md
- AI cleanup — removes filler words, fixes grammar and punctuation; on by default; local, cloud, own key, self-hosted or enterprise model — Free (local/own key) — https://docs.openwhispr.com/help/dictation/cleanup.md
- Tone & Style — a tone per app category (personal messages, work chats, email, other); off by default — Free — v1.10.4 release notes
- Custom dictionary — names and jargon passed to the model as hints; import a list, export; synced across devices — Free — https://docs.openwhispr.com/help/customise/custom-dictionary.md
- Auto-learn from corrections — adds words you fix in the target app — Free — same page
- Import Dragon vocabulary — Free — v1.12.0 release notes
- Shared team dictionary — Business/Enterprise — v1.11.0 release notes
- Snippets — say a trigger ("cal link"), get the saved text; `{{date}}`, `{{time}}` placeholders — Free — https://docs.openwhispr.com/help/customise/snippets.md
- Dictation translation — a second hotkey translates before pasting; up to 5 target languages, own model and prompt — Free — https://docs.openwhispr.com/help/dictation/translation.md
- 100+ languages with auto-detect and mid-sentence switching — Free — https://openwhispr.com
- Streaming dictation — Deepgram, AssemblyAI, Gemini Live, OpenAI realtime (own key) — Free with own key — v1.10.0 release notes
- Medical dictation via Corti — own key — v1.7.3 release notes
- History with raw transcript, retry, saved discarded dictations, lost-dictation recovery — Free — v1.8.0, v1.7.3 release notes
- Pill overlay with live waveform and cancel button — Free — v1.9.0 release notes
- Retention control — keep recordings 1–90 days, or never store dictations — Free — https://openwhispr.com/privacy
- File transcription — drag in audio/video (MP3, WAV, M4A, FLAC, OGG, MP4, MOV, MKV, AIFF), batch queue, optional speaker detection; SRT/TXT/JSON/MD export — Free (local no size limit; 25 MB Free cloud; 500 MB paid) — https://docs.openwhispr.com/guides/notes.md
- YouTube / media URL import — Free — same page
- iOS dictation keyboard — system-wide keyboard that hands off to the app to record — Free (on-device) — https://docs.openwhispr.com/platform/mobile.md

### Meetings
- Botless meeting recording — mic plus system audio, any call app, in-person too — Free (local unlimited; cloud 5 h/month) — https://docs.openwhispr.com/help/meetings/record-a-meeting.md
- Meeting detection — prompt on sustained mic activity or an upcoming calendar event; Zoom/Teams/Webex/FaceTime used as context; prompt bypasses Do Not Disturb, hidden from screen share — Free — https://docs.openwhispr.com/help/meetings/how-meeting-detection-works.md
- Calendar — Google, Microsoft, Apple (macOS); "Coming up" sidebar, "Join & transcribe" opens the call and starts the note — Free — same page
- Auto-stop — ends a forgotten recording when the call app releases the mic or audio goes quiet, 60 s countdown — Free — v1.9.0 release notes
- Live transcript — Free — record-a-meeting page
- Speaker labels — on-device diarization, up to 8 speakers, expected-count stepper, refined after the call — Free — https://docs.openwhispr.com/help/meetings/speaker-labels.md
- Speaker names remembered — name a voice once, it carries into later meetings ("Known speakers"); calendar attendees suggested; bulk "Assign to…" — Free (not on Intel Macs) — same page
- Meeting Mode hotkey — start a meeting note any time — Free — record-a-meeting page
- Mute mic during a recording — keep a side conversation out — Free — v1.12.2 release notes
- Block transcription of meetings with outside guests — org control — Enterprise — v1.12.2 release notes
- Local audit log of meeting recordings — org control — Enterprise — v1.12.1 release notes

### Notes & AI
- Generate AI Summary (Detailed Notes) — summary, topics, decisions, action items with owners and dates, open questions — Free (local/own key) — record-a-meeting page
- Note templates and actions — e.g. Follow-up email; custom actions; default summary template choice — Free — v1.10.3, v1.12.0 release notes
- Chat agent — answers from your notes ("what did we decide about pricing?"); per-note chat panel; background chats — tier unclear: the docs describe it without a plan, the pricing page lists "Chat over your data" under Business; the split is not stated — https://docs.openwhispr.com/help/notes/search-your-notes.md, https://openwhispr.com/pricing
- Voice agent / assistant window — hotkey or agent name; answers, edits selected text, types into the field; optional screen context; web search, calendar — Agent mode listed as Pro; README says local agent is free — https://docs.openwhispr.com/help/agent/voice-modes.md
- Skills — saved instructions the assistant picks automatically; synced — Free/Cloud sync — v1.11.0, v1.12.1 release notes
- Search — ⌘K keyword search; semantic search on device (keyword only on Intel) — Free — https://docs.openwhispr.com/help/notes/search-your-notes.md
- Notes editor — folders and subfolders, tables, toggles, callouts, math, `[[note links]]` with backlinks, find & replace — Free — v1.12.1, v1.12.2 release notes
- Insights — local usage stats, opt-in leaderboard — Free — v1.10.0 release notes
- Granola import — Free — v1.10.0 release notes

### Integrations & export
- Connectors — assistant drafts and sends Gmail, posts to Slack, works with Linear and GitHub issues; you press Send on a card — tier not stated — v1.10.3 release notes
- Export — one note as Markdown (note or transcript); "Save notes as files" mirrors all notes as Markdown to a folder (works with Obsidian); no DOCX/PDF — Free — https://docs.openwhispr.com/help/notes/export-your-notes.md
- Uploads export SRT/TXT/JSON/MD — Free — v1.9.0 release notes
- Share notes on the web — link, company domain or invite-only — signed-in; public links Pro — https://github.com/OpenWhispr/openwhispr
- Sync across devices (desktop and iOS) — Pro — pricing page

### Team & admin
- Team spaces with roles and invites — free for signed-in users; creating teams in a workspace is Business — README
- People page, bulk invites, guests, private section per workspace — v1.12.0 release notes
- SSO (SAML/OIDC), SCIM, managed device and update policy, local model allow lists, network allowlist — Enterprise — https://docs.openwhispr.com/guides/enterprise.md
- Managed Bedrock / Azure OpenAI / AI Foundry without keys on devices — Enterprise — README, v1.10.0

### Developer (API, MCP, CLI)
- REST API — notes, folders, transcriptions, dictionary, snippets, usage, spaces; cloud transcription endpoint in beta — Pro — https://docs.openwhispr.com/api/overview.md
- MCP server — hosted at mcp.openwhispr.com, OAuth for Claude/Claude Code, key for Cursor/VS Code — Pro — https://docs.openwhispr.com/integrations/mcp.md
- CLI (`@openwhispr/cli`) — notes, folders, transcriptions, dictionary, `openwhispr transcribe <file>` with the local model — Free local; remote needs Pro — https://docs.openwhispr.com/cli/commands.md
- Custom ASR shim example for non-OpenAI-compatible servers — README

### Other
- Automatic background updates — v1.10.0
- Signed model registry (new models between releases; can be turned off) — v1.12.0
- 11 UI languages incl. Arabic RTL — v1.10.0
- Homebrew cask — README
- No screen or video recording found (screen only as agent context).

## Recent changes
From GitHub releases (https://github.com/OpenWhispr/openwhispr/releases):
- 25 Nov 2026, 1.12.2 — subfolders; mute mic during a recording; date/time in snippets; block meetings with outside guests.
- 24 Nov 2026, 1.12.1 — richer note editor (`/` menu, backlinks); ElevenLabs Scribe and AssemblyAI dictation; skills backed up; faster mic start, local cleanup warms up while you speak.
- 17 Nov 2026, 1.12.0 — new assistant window; private notes; teams, guests; one-screen local setup with recommended models; signed model registry; Dragon vocabulary import; default summary template.
- 29 Oct 2026, 1.11.0 — shared team dictionary; Skills; workspace switcher; Whisper GPU fallback.
- 22 Oct 2026, 1.10.4 — Tone & Style per app type; detailed AI summary; calendar events on notes; reasoning effort setting; in-app help chat.
- 12 Oct 2026, 1.10.3 — connectors (Gmail, Slack, Linear, GitHub); note templates and actions; idle memory cut from about 500 MB.
- 11 Sep 2026, 1.10.0 — new shell with ⌘K; notes start recording on creation; Orukeet model; local models up to 3x faster on Apple silicon; CLI file transcription; local Cohere Transcribe; auto-updates; Insights.
- 24 Aug 2026, 1.9.0 — one voice assistant in the pill; rebuilt setup; real speaker names in notes; auto-stop meetings; in-person speaker labels; whisper.cpp hallucinations cut from 2.25% to 0.06%.
- 13 Aug 2026, 1.8.0 — team spaces; web note sharing; Gemma 4 local models; retention controls; dictionary via CLI.
- 24 Jun 2026, 1.7.3 — snippets; voice agent hotkey; Corti medical dictation; dictionary sync.

## What users praise / complain about
Praise:
- 12,652 GitHub stars (5 Dec 2026) — https://github.com/OpenWhispr/openwhispr
- "An excellent dictation program for Scrivener"; free for local use, "without compromising your privacy" (forum post, 27 Jul 2026) — https://forum.literatureandlatte.com/t/an-excellent-dictation-program-for-scrivener-openwhispr/154325
- Competitor review (Voibe, so biased) rates it 7/10: open source and local, but cloud tier no longer fully free and Electron is heavy — https://www.getvoibe.com/resources/openwhispr-review/
- No Reddit threads or Product Hunt reviews found (Product Hunt page: "No reviews yet").

Complaints and asks (open GitHub issues, reactions / comments on 5 Dec 2026):
- Android support — #459, 19 reactions, 12 comments — https://github.com/OpenWhispr/openwhispr/issues/459
- Whisper hallucinations ("Thank you for watching!") in silence with cloud backends — #462, 14 comments — https://github.com/OpenWhispr/openwhispr/issues/462
- Auto paste stopped working — #2384, 10 comments; voice assistant box stuck on screen — #3163, 6 comments; KDE Wayland popup accepts no input — #2640, 8 comments — https://github.com/OpenWhispr/openwhispr/issues/2384
- Cancel dictation in push-to-talk — #1400, 7 reactions; tap and hold modes at once — #1860, 8 comments; dual-language hotkey profiles — #233, 7 reactions; profiles switched by hotkey — #2773 — https://github.com/OpenWhispr/openwhispr/issues/1400
- Record meetings and transcribe after the call (deferred) — #1914, 7 comments; note recording ignores custom endpoint — #1280, 7 comments — https://github.com/OpenWhispr/openwhispr/issues/1914

## Sources
All fetched 5 Dec 2026.
- https://openwhispr.com
- https://openwhispr.com/pricing
- https://openwhispr.com/privacy (updated 25 Nov 2026)
- https://github.com/OpenWhispr/openwhispr (README, openwhispr-mobile/README.md)
- https://github.com/OpenWhispr/openwhispr/releases (v1.7.3 to v1.12.2)
- https://github.com/OpenWhispr/openwhispr/issues (sorted by reactions and comments)
- https://docs.openwhispr.com/llms.txt
- https://docs.openwhispr.com/help/account/is-openwhispr-free.md
- https://docs.openwhispr.com/help/meetings/meeting-hours-on-your-plan.md
- https://docs.openwhispr.com/help/meetings/record-a-meeting.md
- https://docs.openwhispr.com/help/meetings/how-meeting-detection-works.md
- https://docs.openwhispr.com/help/meetings/speaker-labels.md
- https://docs.openwhispr.com/help/dictation/cleanup.md
- https://docs.openwhispr.com/help/dictation/translation.md
- https://docs.openwhispr.com/help/agent/voice-modes.md
- https://docs.openwhispr.com/help/customise/snippets.md
- https://docs.openwhispr.com/help/customise/custom-dictionary.md
- https://docs.openwhispr.com/help/notes/export-your-notes.md
- https://docs.openwhispr.com/help/notes/search-your-notes.md
- https://docs.openwhispr.com/help/privacy/is-my-data-used-to-train-ai.md
- https://docs.openwhispr.com/guides/notes.md
- https://docs.openwhispr.com/guides/local-models.md
- https://docs.openwhispr.com/guides/cloud-vs-local.md
- https://docs.openwhispr.com/platform/mobile.md
- https://docs.openwhispr.com/platform/macos.md
- https://docs.openwhispr.com/cli/commands.md
- https://docs.openwhispr.com/integrations/mcp.md
- https://forum.literatureandlatte.com/t/an-excellent-dictation-program-for-scrivener-openwhispr/154325
- https://www.getvoibe.com/resources/openwhispr-review/
- https://www.producthunt.com/products/openwhisper/reviews
