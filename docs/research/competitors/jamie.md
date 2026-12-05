# Jamie
Checked 5 Dec 2026. Vendor: wespond UG (App Store developer name), Berlin, Germany; founded 2022. Website: https://www.meetjamie.ai.

**One line:** bot-free AI meeting notes for online and in-person meetings: the desktop app captures audio and streams it to EU cloud speech and language models; strong on CRM workflows, briefings and EU compliance. No dictation.

**Platforms:** Mac yes (desktop app; Apple Silicon/Intel not stated) · Windows yes · Linux no · iOS yes (App Store) · Android yes (Google Play, per docs) · web yes (app.meetjamie.ai for viewing and settings; recording needs desktop or phone).

**Licence:** closed.

**Pricing** (pricing page shows yearly prices; monthly from the docs):
- Free €0: "10 AI notes / month", "30min meeting duration limit", 50 vocabulary terms, 1 custom template, unlimited storage. When credits or duration run out, "your meeting notes will be locked".
- Plus: €21/month yearly or €25 monthly (US $29); 20 notes/month, 2 h per meeting, 3 templates.
- Pro: €39/month yearly or €47 monthly (US $55); unlimited notes, 5 h per meeting, unlimited templates, advanced integrations, API, webhooks, MCP.
- Team: €33/seat/month yearly or €39 monthly (US $45); shared templates/workspace/tags, admin, DealCloud, 100 vocabulary terms.
- Enterprise: custom, 10+ users; SSO, SCIM, audit logs, retention, IP allowlist, RBAC, BYOK/CMEK, Affinity, automatic exports, custom consent notice, 250 vocabulary terms; BYOC "coming soon".
- App Store in-app prices: Plus $22/month or $229/year; Pro $39/month or $399/year.
- One credit per meeting regardless of length; meetings too short for a summary cost nothing.

**Where it runs:** cloud. Audio is "captured on your device and streamed in real time to our transcription provider" (Soniox, EU). Language models run in EU data centres (Microsoft Azure, Google Cloud, Modal). "No audio recording is created or stored" except 1–3 s per speaker for optional Speaker Clips. Transcripts and summaries stored in an EU database until deleted. Training: "We do not use personal data – in particular no meeting content – to develop, improve, train, retrain or fine-tune" models, "neither our own nor those of our providers." ISO 27001, GDPR, DORA; SOC 2 Type II pending.

**Account required:** yes ("To use the App you need a user account").

## Features

### Dictation
- None found.

### Meetings
- Bot-free capture — desktop app, "No virtual participant"; Zoom, Teams, Meet or any platform — All — https://www.meetjamie.ai/
- In-person meetings — from laptop or phone — All — https://www.meetjamie.ai/ , https://docs.meetjamie.ai/getting-started/mobile-app
- Mobile app — record in-person meetings, view meetings and tasks, Ask AI, upcoming-meeting briefings; cannot record phone calls; no editing on mobile — All — https://docs.meetjamie.ai/getting-started/mobile-app
- Mic-based meeting detection — notification "Start Jamie" when a call starts; excluded apps — All — https://docs.meetjamie.ai/getting-started/recorder
- Auto-start recording — mic active in a known meeting app + calendar event (−5/+10 min), countdown, optional without calendar or without mic (in-person); off by default — All (desktop 5.7.13+ Mac) — https://docs.meetjamie.ai/getting-started/auto-start-recording
- Auto-stop — stops when the meeting goes silent (Aug 2026) — All — https://www.meetjamie.ai/changelog
- Calendar — Google, Outlook, Exchange Server (EWS); reminders scheduled on device (Jun 2026); macOS menu bar with "Join & Start Jamie" — All — https://docs.meetjamie.ai/llms.txt
- Meeting chat notice — posts a recording notice into the Teams/Meet/Zoom chat, off by default, Accessibility on Mac; Enterprise admins can enforce — All (enforce = Enterprise) — https://docs.meetjamie.ai/getting-started/meeting-chat-compliance-notice
- Recording widget, mic switching mid-meeting, private Scratchpad — All — https://docs.meetjamie.ai/getting-started/recorder
- Sidekick — live transcript in the meeting window and questions about the meeting so far ("Recap the last 5 minutes") — All — https://docs.meetjamie.ai/agent/sidekick
- Speaker identification and Speaker Memory — name a voice once, recognised in later meetings; auto-named; link to People contacts; sharing speaker memory with colleagues on Team/Enterprise — All — https://docs.meetjamie.ai/getting-started/identify-speaker
- Languages — "over 80 languages" for transcription and summaries (docs); site says "99+"; summary language setting — All — https://docs.meetjamie.ai/faqs-troubleshooting/language-support
- Custom vocabulary — 50/50/50/100/250 terms by plan — All — https://www.meetjamie.ai/pricing
- File import — not found
- Processing time 5–10 minutes after the meeting — https://docs.meetjamie.ai/getting-started/summary

### Notes & AI
- Summary — Executive Summary + Full Summary by topic; detail Extensive or Brief; editable — All — https://docs.meetjamie.ai/getting-started/summary
- Transcript, word for word by speaker — All — same
- Tasks (action items) with assignees, editable — All — same
- Templates — apply, regenerate, create custom (1 / 3 / unlimited by plan) — All — https://docs.meetjamie.ai/getting-started/templates
- Ask Jamie (chat) — across all meetings, rewrite summaries, create tasks, act in connected tools, web search, skills — All — https://docs.meetjamie.ai/agent/ask-jamie
- Briefings — pre-meeting brief ~30 min before, from past meetings and connected tools, with open tasks — All — https://docs.meetjamie.ai/agent/briefings
- Workflows (Preview) — describe a post-meeting action in one sentence; runs automatically or asks first; workspace-wide on Team/Enterprise — All/Team — https://docs.meetjamie.ai/agent/workflows
- Semantic search across meetings — All — https://docs.meetjamie.ai/developers/api/meetings/search-meetings
- Tags, shared tags for projects — All (shared = Team) — https://docs.meetjamie.ai/getting-started/tags

### Integrations & export
- Google Docs, Notion, OneNote — All — https://www.meetjamie.ai/pricing
- Asana, Salesforce, HubSpot, Attio, Dynamics 365, Pipedrive — Pro+ — same
- DealCloud (Team+), Affinity (Enterprise) — same
- Connectors for Ask Jamie/workflows: Affinity, Asana, Attio, Blockbrain, Box, Carta, Confluence, DealCloud, Dynamics 365, Ezekia, fynk, GitHub, HubSpot, Jira, Linear, Microsoft 365 (OneDrive, SharePoint, Outlook, Teams, Planner, OneNote), Notion, Pipedrive, Planhat, Salesforce, Slack, Streak, Todoist, Zoho CRM — https://docs.meetjamie.ai/llms.txt
- ChatGPT plugin, Claude directory connector — Pro+ — https://docs.meetjamie.ai/integrations/chatgpt , /integrations/claude
- Sharing — email summary to anyone, public link (all plans), team sharing (Team+) — https://docs.meetjamie.ai/getting-started/share-meetings
- Automatic exports to any endpoint — Enterprise — https://www.meetjamie.ai/pricing

### Team & admin
- Shared workspace, templates, tags, user management, usage dashboard with CSV export — Team — https://docs.meetjamie.ai/billing-pricing/subscriptions-plans
- SAML SSO, SCIM, verified domains, audit logs, retention, IP allowlist, RBAC permissions page (Oct 2026), BYOK key in own Google Cloud (Nov 2026) — Enterprise — https://www.meetjamie.ai/pricing , https://www.meetjamie.ai/changelog

### Developer (API, MCP, CLI)
- REST API (meetings list/get/delete/search, tasks, tags; API key) — Pro+ — https://docs.meetjamie.ai/developers/api/api
- Webhooks with signing and retries, Make.com guide — Pro+ — https://docs.meetjamie.ai/developers/webhooks/webhooks
- MCP (Claude, ChatGPT, Cursor, Windsurf, Copilot) — Pro, Team, Enterprise — https://docs.meetjamie.ai/integrations/mcp
- CLI — not found

### Other
- Recording consent guidance and consent email — All — https://docs.meetjamie.ai/getting-started/recording-consent , pricing page
- Firewall/ports list for enterprise rollout — https://docs.meetjamie.ai/enterprise/admins/firewall-ports

## Recent changes
From https://www.meetjamie.ai/changelog:
- 10 Nov 2026: Bring Your Own Key — Enterprise meetings encrypted with a key in the customer's Google Cloud project.
- 1 Oct 2026: resource-based access control (who can share, export, read transcripts, use Ask AI, connect integrations).
- 30 Sep 2026: agentic workflows (post-meeting actions, automatic or with approval).
- 16 Aug 2026: autopilot — auto-start with countdown, auto-stop on silence.
- 21 Jun 2026: calendar reminders scheduled on device, configurable lead time.
- iOS app 2.13.1 released 5 Dec 2026 ("smoother and more reliable") — https://apps.apple.com/app/id6747801435

## What users praise / complain about
Praise:
- App Store 4.9/5 from 273 ratings; "clear, accurate" summaries — https://apps.apple.com/app/id6747801435
- Trustpilot 4.8 from 90 reviews; fast support ("super fast support", 18 Nov 2026), transcription ("The best transcription tool I have tried", 26 Nov 2026) — https://www.trustpilot.com/review/meetjamie.ai
- Bot-free makes the other side more comfortable; multi-language meetings — https://www.producthunt.com/products/jamie/reviews (5.0, 26 reviews)

Complaints:
- Lost transcript, meeting not populating (~5 of 100 meetings) (6 Oct 2026) — https://www.trustpilot.com/review/meetjamie.ai
- Price, especially for teams ("quite pricy", 23 Nov 2026; "pricey ... multiple users", 11 Nov 2026) — same
- iPhone can't transcribe when earbuds are used (App Store review) — https://apps.apple.com/app/id6747801435
- Free plan locks notes after 10 meetings or 30 minutes — https://docs.meetjamie.ai/billing-pricing/subscriptions-plans

## Sources
- https://www.meetjamie.ai/
- https://www.meetjamie.ai/pricing
- https://www.meetjamie.ai/privacy
- https://www.meetjamie.ai/changelog and https://www.meetjamie.ai/changelogs-sitemap.xml
- https://docs.meetjamie.ai/llms.txt and pages: quickstart, mobile-app, identify-speaker, language-support, recorder, meeting-chat-compliance-notice, sidekick, subscriptions-plans, summary, auto-start-recording, integrations/mcp, share-meetings, templates, agent/workflows, developers/api/api
- https://apps.apple.com/app/id6747801435
- https://www.trustpilot.com/review/meetjamie.ai
- https://www.producthunt.com/products/jamie/reviews
