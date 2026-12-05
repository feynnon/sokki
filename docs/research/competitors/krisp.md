# Krisp (AI Meeting Assistant / AI Note Taker)
Checked 5 Dec 2026. Vendor: Krisp ("a Voice AI company"; legal entity and country not stated on the pages fetched). Website: https://krisp.ai.

**One line:** noise cancellation and accent conversion app that installs a virtual mic and speaker, with a bot-free AI note taker (transcripts, summaries, action items, chat) on top; transcripts and notes live in Krisp's cloud. No dictation into other apps found.

**Platforms:** Mac yes (Apple Silicon/Intel not stated) · Windows yes · Linux no · iOS yes · Android yes (mobile app records in-person meetings and transcribes uploads; noise cancellation "coming" on mobile) · web partial (Chrome extension for browser calls; no web app listed).

**Licence:** closed.

**Pricing** (Meeting AI plans, https://krisp.ai/pricing/):
- Free trial: 7 days, no credit card; unlimited transcription, noise cancellation, audio/video recording, AI notes; "Limited AI Accent Conversion".
- A permanent Free plan is still advertised ("Get Krisp for free") and a help-center article describes limited free daily minutes after the trial, but that article now redirects to a login and the pricing grid shows no Free plan. Free limits: not confirmed today.
- Core: $16/user/month, or $8 billed yearly: unlimited bot-free note taker incl. in-person, unlimited noise cancellation, accent conversion 1 h/day, integrations and webhooks, mobile app, multilingual transcripts, AI chat, MCP, 10 GB storage.
- Advanced: $30/user/month, or $15 yearly: accent conversion 4 h/day speaker side and unlimited listener side, SSO/SCIM, Salesforce, ConnectWise, admin controls, manager view, team webhooks, trim and comment, 60 GB.
- Enterprise: custom; SOC 2 report, BAA/HIPAA (100+ seats), unlimited storage.
- Separate Call Center AI (CC Core $15/agent/month yearly) and developer SDK/API plans (Voice Isolation $0.18/h, Voice Translation $4/h pay-as-you-go).

**Where it runs:** noise cancellation on device ("Noise cancellation is processed on device"; "no audiovisual data leaves the users' devices"). Transcription: on-device English plus server-based transcription for 15 more languages (homepage FAQ); non-English audio "instantly and securely deleted" from servers after transcription. Transcripts, recordings and summaries: "We may store such meeting transcripts, recordings and summaries on our servers", shared with third-party service providers, kept "until you instruct us to delete". Training: for meeting content "we do not monitor, sell or use such content for any purpose"; no general training opt-out described.

**Account required:** yes (sign-up for the app; "One account across every device").

## Features

### Dictation
- None found on krisp.ai (homepage product list has no dictation or voice keyboard). One third-party review (Laxis, Jul 2026) claims a bundled "AI voice keyboard"; not confirmed by any Krisp page.

### Meetings
- Bot-free note taker — works at the audio level on the device via Krisp Microphone/Speaker; optional bot for platforms like Zoom — Core+ (trial) — https://krisp.ai/ai-meeting-assistant/
- Call apps — Zoom, Teams, Google Meet, Slack Huddles, Webex; "integrates with every conferencing app" — https://krisp.ai/
- In-person meetings — desktop and mobile — Core+ — https://krisp.ai/ai-note-taker/
- Recording modes — audio, video, or transcribe-only — Core+ — https://krisp.ai/ai-meeting-assistant/
- Live transcripts — Core+ — same
- Speaker identification with timestamps; rename speakers (MCP "fix speaker names") — Core+ — same, https://krisp.ai/mcp/
- Languages — "17+ languages for meeting notes" (note taker page); FAQ: on-device English + 15 server languages; another section says "60+ languages" (inconsistent) — https://krisp.ai/ai-note-taker/
- Custom vocabulary — included per comparison table, no details — https://krisp.ai/ai-note-taker/
- File upload — audio or video recordings — Core+ — https://krisp.ai/ai-note-taker/
- Calendar — Google Calendar, Outlook; "one-click meeting access" — https://krisp.ai/ai-meeting-assistant/
- Auto-start — the note taker starts with calls; Settings → AI Note-taker lets users exclude apps from auto-start (G2 reviewer and earlier Sokki research: triggered when Krisp's virtual mic is used in a call app) — https://www.g2.com/products/krisp/reviews , docs/research/auto-meeting-2026-11.md
- Chrome extension for browser calls — https://krisp.ai/
- Noise cancellation both directions, voice isolation — Free/trial, unlimited on Core+ — https://krisp.ai/pricing/
- Accent conversion, speaker and listener side — 1 h/day Core, 4 h/unlimited Advanced — https://krisp.ai/pricing/
- Trim and comment on recordings — Advanced — https://krisp.ai/pricing/

### Notes & AI
- AI summaries and action items with assignees — Core+ — https://krisp.ai/ai-meeting-assistant/
- AI Chat across past meetings — Core+ — https://krisp.ai/ai-note-taker/
- Searchable transcripts — Core+ — https://krisp.ai/ai-meeting-assistant/
- Templates — regenerate notes "with a template" via MCP; not described on the note taker page — https://krisp.ai/mcp/
- Tags, filters, groups by client/project/meeting type; folders — https://krisp.ai/ai-note-taker/ , https://krisp.ai/mcp/
- Voice translation — Call Center add-on and developer API only — https://krisp.ai/pricing/

### Integrations & export
- HubSpot, Slack (post summary to a channel), Notion, Zapier, Teams, API, webhooks — Core+ — https://krisp.ai/pricing/
- Salesforce, ConnectWise — Advanced — same
- Pipedrive, Affinity, Asana, Jira, monday.com — https://krisp.ai/ai-meeting-assistant/
- Export formats — not specified

### Team & admin
- Team and billing management — Core+; manager view, advanced admin, SSO/SCIM, team webhooks — Advanced; SOC 2, HIPAA BAA — Enterprise — https://krisp.ai/pricing/

### Developer (API, MCP, CLI)
- Krisp MCP — 29 tools: search meetings and transcripts, pull passages, list/create/assign/complete action items, edit or regenerate notes, folders, tags, rename meetings, fix speaker names, import recordings; clients Claude, ChatGPT, Codex, Cursor, Gemini, Grok and others — Core and Advanced — https://krisp.ai/mcp/
- Public API and webhooks — Core+ — https://krisp.ai/pricing/
- Voice SDKs / APIs (voice isolation, translation, noise cancellation, accent conversion, turn-taking) — developer plans — https://krisp.ai/pricing/
- CLI — not found

## Recent changes
No official changelog found (help-center release notes are behind a login). Dated items from other sources:
- 18 Feb 2026: AI Note Taker suite expanded with accent conversion; "more than 130 million calls" transcribed (press release) — https://www.newswire.ca/news-releases/krisp-ai-note-taker-raises-the-bar-for-meetings-by-expanding-its-ai-meeting-suite-with-accent-conversion-824423955.html
- Product Hunt launches: Mobile Call Recorder (23 Jan 2026), Accent Conversion (3 Mar 2026), Accent Converter for YouTube (13 Apr 2026) — https://www.producthunt.com/products/krisp/launches
- Krisp MCP and VIVA 2.5 voice isolation models (dates not stated) — https://krisp.ai/mcp/ , https://krisp.ai/

## What users praise / complain about
Praise:
- Noise reduction ("it performs well at reducing background noise", 12 Jun 2026) — https://www.trustpilot.com/review/krisp.ai
- G2 4.7/5 from about 1,500 reviews; noise cancellation and time saved by the note taker (search summary of G2; G2 blocks direct fetch) — https://www.g2.com/products/krisp

Complaints (Trustpilot 2.9/5 from 413 reviews):
- Billing and auto-renewal without notice, refunds refused (25 Jun 2026) — https://www.trustpilot.com/review/krisp.ai
- Slow or unhelpful support; locked out of own content (May–Jul 2026) — same
- High memory use on Mac even when idle (22 Jul 2026) — same
- Hard to uninstall, keeps restarting (19 Sep 2026) — same
- Transcript and summary quality dropped after an update (3 Jun 2026); note taker switched on unasked — same; transcription starting when it shouldn't (G2) — https://www.g2.com/products/krisp

## Sources
- https://krisp.ai/
- https://krisp.ai/pricing/
- https://krisp.ai/ai-meeting-assistant/
- https://krisp.ai/ai-note-taker/
- https://krisp.ai/mcp/
- https://krisp.ai/privacy-policy/
- https://help.krisp.ai/hc/en-us/articles/360012140419 (redirects to login; not readable)
- https://www.trustpilot.com/review/krisp.ai
- https://www.producthunt.com/products/krisp/launches (search result)
- https://www.newswire.ca/news-releases/krisp-ai-note-taker-raises-the-bar-for-meetings-by-expanding-its-ai-meeting-suite-with-accent-conversion-824423955.html (search result)
- docs/research/auto-meeting-2026-11.md (earlier Sokki research)
