# Anarlog (formerly Hyprnote, briefly "char")
Checked 5 Dec 2026. Vendor: Fastrepl (YC S25 per its Hacker News launch; country not stated). Website: https://anarlog.so. Docs: https://docs.anarlog.so.

**Name:** the project "started as **Hyprnote**, then briefly used the **char** name". Fastrepl then split the work: **char** (char.com) is now a separate "AI todo notepad", and **anarlog** is the open-source meeting notetaker. The GitHub repo `fastrepl/hyprnote` redirects to `fastrepl/anarlog`. (README "Name history".)

**One line:** open-source, local-first AI meeting notepad ("Granola, rearranged"): records device audio without a bot, local SQLite storage, local or BYOK transcription and summaries, with a paid cloud tier that adds dictation, sync, sharing and automations.

**Platforms:** Mac yes (Apple Silicon and Intel DMGs, macOS 15+; built-in on-device transcription only on Apple Silicon) · Windows beta (x64 EXE, Microsoft Store) · Linux beta (x64/ARM64 AppImage, DEB, APT repo, Arch PKGBUILD) · iOS beta (TestFlight) · Android beta (Google Play testing) · web partial (shared-note pages and account portal, not the notepad) · watchOS companion source in the repo.

**Licence:** MIT for the community app; `enterprise/` is source-visible under a commercial licence (https://github.com/fastrepl/anarlog, 10,072 stars on 5 Dec 2026; GitHub issues are disabled). Desktop app rewritten in native Rust/GPUI (`apps/desktop-gpui`); 2.0 shipped 26 Nov 2026.

**Pricing:**
- Free $0: on-device transcription, local recordings, BYOK for speech and AI, notes, folders, community templates, chat, exports, local API/CLI/MCP/webhooks, manual speaker labelling. "No app minute cap for local/BYOK; provider charges can apply."
- Pro $14/person/month or $140/year, 30-day free trial: scheduled auto-record and join, custom templates, system-wide dictation, cloud transcription and cloud LLM, improved speaker identification, end-to-end encrypted sync on unlimited devices, note and folder sharing, integrations and automations, custom dictionaries, shared workspaces with roles and per-seat billing, web research in chat.
- Enterprise custom: SSO (SAML) and SCIM, sharing/retention/consent policies, audit visibility, custom subdomain, customer-hosted capture and data plane, MDM managed settings, self-hosting.

**Where it runs:** user's choice per stage. Transcription: on device (Soniqo Parakeet Streaming/Batch, Apple Speech, whisper.cpp files) on Apple Silicon; Anarlog Cloud (Pro) uses Soniox 6 with Deepgram Nova 3 fallback; or own API key (many providers) or a local Deepgram-compatible server. Summaries/chat: local (LM Studio, Ollama, Apple Intelligence), own key or subscription (ChatGPT, Claude Pro/Max, Grok, Copilot), or Anarlog Cloud "Auto" = latest Claude Sonnet via OpenRouter. Storage: local SQLite plus files. Training: "depends on the provider you choose". Diagnostics are opt-in (2.0.3).

**Account required:** no for local use. "Sign in if you want Anarlog Cloud, sync, or connected calendars." Sharing and Pro need an account.

## Features

### Dictation
- System-wide dictation — shortcut, hold to talk or hands-free toggle, live preview, mic choice, local or hosted provider, 5-minute limit, pauses during meetings, "Copy last dictation" if insertion fails; Linux Wayland supported — Pro — https://docs.anarlog.so/dictation
- Custom dictionary — editable entries (1.4.19) — Pro ("custom dictionaries") — https://anarlog.so/pricing , https://anarlog.so/changelog
- No styles per app, snippets, voice editing or mobile keyboard found.

### Meetings
- Botless capture — mic + system audio, any call app — Free — https://docs.anarlog.so/meetings
- Join & record from a calendar event; global recording shortcut — Free — https://docs.anarlog.so/meetings
- Scheduled auto-start and auto-join — Pro — https://docs.anarlog.so/automatic-capture
- Microphone detection reminder (5 s – 2 min delay, excluded apps; macOS and Linux) — Free — https://docs.anarlog.so/automatic-capture
- Stop when the meeting app releases the mic — Free — same
- Post a recording disclosure in the meeting chat; capture meeting chat into Memos (macOS/Linux) — Free — same
- Live transcript (model dependent) and floating recording bar — Free — https://docs.anarlog.so/meetings
- Primary recording device across computers — Pro — same
- On-device speaker diarization (1.4.17); speaker identification for people sharing one mic and speaker learning (1.4.18); "This is me" labels the own mic — Free/Pro (manual labelling is Free, "improved speaker identification" is Pro) — https://anarlog.so/changelog , https://docs.anarlog.so/contacts
- Transcript editing — write mode, change speaker, apply to all, re-transcribe retained audio — Free — https://docs.anarlog.so/notes
- Import audio (WAV, MP3, OGG, MP4, M4A, FLAC, WebM, AAC, Opus) or transcripts (VTT, SRT) — Free — https://docs.anarlog.so/import-recordings
- Import meeting history from other assistants ("30 assistants" per 1.4.6), Zoom cloud recordings import — Free — https://docs.anarlog.so/imports , https://docs.anarlog.so/zoom
- Calendars — Apple Calendar (macOS), Google, Outlook (read-only) — Free (sign-in for Google/Outlook) — https://docs.anarlog.so/calendar
- Languages — main language plus additional spoken languages; summaries follow the dominant language — Free — https://docs.anarlog.so/languages
- Playback speed 0.5x–3x — Pro — https://docs.anarlog.so/meetings
- Offline mode with local models — Free — https://docs.anarlog.so/offline

### Notes & AI
- Memos (own notes) + generated Summary + Transcript per meeting — Free — https://docs.anarlog.so/notes
- Templates — community templates and per-series default template; creating/editing custom templates and custom Auto prompt editing — custom = Pro — https://docs.anarlog.so/customize-summaries
- Chat with meetings — open meeting, search other meetings, contacts, calendar; live prompts ("recap last five minutes"); make shorter/longer; staged edits with diff review — Free with own AI; related-meeting discovery and web research Pro — https://docs.anarlog.so/chat
- Action items — collected in exports and automations; chat lists them — Free — https://docs.anarlog.so/automations
- Pre-meeting briefs — Pro (automation) — https://docs.anarlog.so/automations
- Folders (nested), contacts, CRM enrichment (HubSpot, Attio, Pipedrive) — Free folders; CRM via account — https://docs.anarlog.so/contacts
- Conversation insights, personal stats, badges (1.4.21–1.4.23) — https://anarlog.so/changelog

### Integrations & export
- Export PDF, text, Markdown, Org — Free — https://docs.anarlog.so/notes
- Automations: Slack recap, Notion page update, Linear issues, CRM update (HubSpot/Attio/Pipedrive), Markdown export per meeting, custom trigger/action workflows — Pro — https://docs.anarlog.so/automations
- Sharing — invite by email (view/comment/edit), email recap, Slack post, link; live co-editing — Pro + account — https://docs.anarlog.so/sharing
- End-to-end encrypted Cloud Sync — Pro — https://docs.anarlog.so/sync

### Team & admin
- Shared workspaces, members, roles, team folders/templates/automations — Pro — https://anarlog.so/pricing , https://docs.anarlog.so/teams
- SSO/SCIM, policies, MDM, self-hosting, EU GDPR/DPIA/works council packet — Enterprise — https://docs.anarlog.so/enterprise/overview

### Developer (API, MCP, CLI)
- Local CLI and MCP server (stdio), agent skill — Free — https://docs.anarlog.so/agents/mcp , https://docs.anarlog.so/reference/cli
- Webhooks (signed meeting events) — Free per pricing page — https://docs.anarlog.so/reference/webhooks
- Cloud REST API and remote MCP (OAuth), opt-in server-readable copy — account — https://docs.anarlog.so/reference/api-cloud

### Other
- App and note locking (1.4.12) — https://anarlog.so/changelog

## Recent changes
From https://anarlog.so/changelog (selection, June–Dec 2026):
- 3 Dec, 2.0.7: pre-meeting brief and CRM update automations, ElevenLabs Scribe v3 and AssemblyAI, per-series default templates, own-mic speaker naming.
- 1 Dec, 2.0.6: draggable meeting and dictation bars. 2.0.5: Opus/WebM import.
- 30 Nov, 2.0.4: native desktop parity on macOS/Windows/Linux, full localisation, collaborative shared notes, Soniox 6 + Deepgram fallback.
- 26–28 Nov, 2.0.2–2.0.3: Anarlog 2.0 (native app), floating controls, opt-in diagnostics.
- 25 Nov, 1.4.36: new dictation controls. 29 Oct: iOS TestFlight beta (mobile 0.1.9); 25 Oct: Android internal testing.
- 20 Oct, 1.4.31: audio import via CLI and MCP.
- 20 Sep, 1.4.25: dictate into other apps.
- 2–4 Sep, 1.4.17–1.4.18: Pro/Team/Enterprise plans, on-device diarization, speaker learning, Claude Pro/Max connection.
- Aug 2026: automations (Slack, Linear, Notion, Markdown), history imports from other assistants, ChatGPT/Claude/Grok/Copilot subscriptions, Claude and Cursor connection, meeting chat capture.
- 18 Jul, 1.3.0: secure sharing and E2E CloudSync. 7 Jul, 1.1.9: Free and Pro plan model.

## What users praise / complain about
GitHub issues are disabled, so there are no public issue counts. Reddit (r/anarlog) returned nothing fetchable.
Praise:
- Product Hunt 4.8/5 from 5 reviews (Hyprnote era): "this is the first one that's truly private"; local processing, speed, "surprisingly accurate" notes — https://www.producthunt.com/products/hyprnote/reviews
- 10,072 GitHub stars — https://github.com/fastrepl/anarlog

Complaints:
- Recording kept running for hours after the meeting; asked for calendar-based start/stop reminders (Product Hunt review; since addressed by auto-stop and mic detection) — https://www.producthunt.com/products/hyprnote/reviews
- Built-in local transcription needs Apple Silicon and macOS 15; none on Windows, Linux or Intel Macs — https://docs.anarlog.so/help
- Auto-stop "can misfire and end the recording early without warning" (vendor's own warning) — https://docs.anarlog.so/automatic-capture

## Sources
- https://github.com/fastrepl/anarlog (README, metadata, releases via GitHub API)
- https://anarlog.so/pricing
- https://anarlog.so/changelog
- https://docs.anarlog.so/llms.txt and pages: dictation, desktop-installation, help, data-and-privacy, meetings, automatic-capture, automations, import-recordings, imports, contacts, languages, notes, chat, sharing, customize-summaries, calendar, quickstart
- https://www.producthunt.com/products/hyprnote/reviews
- https://hn.svelte.dev/item/44725306 (Launch HN: Hyprnote, YC S25; search result only)
