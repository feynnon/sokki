# tl;dv

Checked 5 Dec 2026. Vendor: tldx Solutions GmbH, Germany ("Made in Germany", https://tldv.io/). Website: https://tldv.io/.

**One line:** Cloud meeting recorder and AI note taker. A bot joins Zoom, Google Meet and Teams calls. A desktop app records any call without a bot, and a mobile app records in-person meetings.

**Platforms:**
- Mac: yes, desktop app for Apple Silicon ("M-series") and Intel (https://tldv.io/desktop-app/).
- Windows: yes, desktop app (https://tldv.io/desktop-app/).
- Linux: no desktop app. Not mentioned on the desktop page or in the help center. The web app works in any browser.
- iOS: yes. Android: yes. Mobile records in-person audio only; meetings, transcripts and notes are viewed in the web app (https://support.tldv.io/en/articles/8490450-mobile-app).
- Web: yes, the library, notes and Ask AI live in the web app (https://tldv.io/app/).
- Chrome extension: yes, for manual Google Meet recording; also works in Brave, Vivaldi, Opera (https://support.tldv.io/en/articles/14434178-chrome-extension).

**Licence:** closed source. An official MCP server repo is public (https://github.com/tldv-public/tldv-mcp-server).

**Pricing** (https://tldv.io/app/pricing/, read with a headless browser on 5 Dec 2026; the page showed EUR to us):

| Tier | Monthly billing | Annual billing |
|---|---|---|
| Free | €0 | €0 |
| Pro | €29 / seat / month | €18 / seat / month (€216 / year) |
| Business | €39 / seat / month | €29 / seat / month (€348 / year) |
| Enterprise | custom | custom |

- **USD prices: not confirmed on a vendor page.** The pricing page showed EUR even with a US locale and US time zone in the browser; it seems to pick the currency by IP. Third-party pages list the same numbers in USD: Pro $18 (annual) / $29 (monthly), Business $29 / $39 (https://toolradar.com/tools/tldv/pricing.md, https://www.getvoibe.com/resources/tldv-pricing.md). Treat USD as unverified.
- **Free limits** (pricing table and https://support.tldv.io/en/articles/8919450-what-are-the-limits-of-the-free-plan):
  - Unlimited recordings, unlimited transcription, unlimited viewers.
  - Recordings kept **3 months**, then deleted (monthly batches on the 1st, email 4 weeks before, download allowed in that window) (https://support.tldv.io/en/articles/8460967-how-long-do-you-keep-my-recordings; privacy policy: "Free user: 3 months", https://tldv.io/privacy/).
  - **The asterisk on "up to 3 months\*":** the pricing table says "Data retention period: up to 3 months\*". Its tooltip, read by hovering in a headless browser, showed only the AI-credits text ("Allows you to try AI features, such as Ask AI queries or AI-generated summaries."); no separate retention footnote was found. The help center and the privacy policy both say a flat 3 months. Settled: 3 months; "up to" refers to the monthly deletion batches.
  - After 3 days recordings move to archived storage; unarchiving to watch the video can take up to 1.5 hours. Transcripts and notes stay available.
  - AI notes: full notes for the first 10 meetings, then only the first 10 minutes of each meeting. Lifetime limit, does not reset monthly.
  - Ask AI: pricing page says 5 single-meeting and 5 multi-meeting queries; the hero card says "10x Ask AI queries"; the free-limits article says 10 prompts. Numbers conflict on the vendor's own pages.
  - Uploads: 5 (pricing page, free-limits article) or 3 (https://support.tldv.io/en/articles/7266251-uploads). Conflict.
  - 4 clips, not downloadable. 5 recording trims. 20 integration credits (Zapier, HubSpot, Salesforce, Salesloft).
  - No recording download; no transcript download (both need Pro, https://support.tldv.io/en/articles/6122489-how-to-download-transcripts).
  - No simultaneous meetings. Under heavy server load Pro users go first and a free meeting "may not be recorded".
  - Weekly web recording capacity: 40 (Free), 80 (Pro), 120 (Business), 500 (Enterprise). Mobile: unlimited.
  - Max 3 hours per recording on every plan.
- **Pro:** unlimited AI notes and single-meeting Ask AI, premium transcription, multi-language meetings, custom bot appearance, downloads, CRM, Zapier, MCP/API/webhooks (personal), voice prints, 2 simultaneous meetings. Multi-meeting Ask AI stays at 5 queries.
- **Business:** adds unlimited multi-meeting Ask AI, custom word dictionary, playbooks/coaching, objection handling, caller integrations, multiple teams, team integrations, priority support, 3 simultaneous meetings.
- **Enterprise:** SCIM, custom SSO (SAML, OIDC), privately hosted AI, org admin and activity log, optional usage-based pricing.

**Where it runs:** cloud for everything. Speech: AssemblyAI and ElevenLabs. AI: Anthropic and Google Vertex. Hosted in the EEA, but AI features "may process limited transcript portions within the United States", depending on the AI hosting location set in account preferences (https://tldv.io/privacy/). The desktop and mobile apps only capture audio and upload it (https://support.tldv.io/en/articles/14433337-how-to-record-without-the-bot, https://support.tldv.io/en/articles/8490450-mobile-app). "Privately hosted AI" is an Enterprise option (pricing page).
- **Training:** does not use customer content to train AI models; third-party providers are bound not to either (https://tldv.io/privacy/, https://tldv.io/).
- **Retention:** recordings and transcripts: Free 3 months, paid until account deletion; logs 10 days; support tickets not deleted unless requested (https://tldv.io/privacy/). Paid plans have "Custom" retention policies (pricing page).

**Account required:** yes (web app sign-in; everything lands in the cloud library).

## Features

### Dictation
- No dictation feature found on any vendor page. tl;dv is a meeting recorder only.

### Meetings
- Meeting bot (Notetaker) — joins Zoom, Google Meet, Microsoft Teams calls and records video + audio — Free — https://tldv.io/, https://support.tldv.io/en/articles/6633412-recording-meetings-with-zoom
- Calendar auto-join — bot joins calendar meetings by recording rules ("Auto-recording defaults") — Free (personal), team/org on higher tiers — https://tldv.io/app/pricing/
- Bot-free desktop recording — Mac/Windows app records mic + system audio of any call (Slack huddles, Discord, WhatsApp, browser calls); audio only, no video, screen or chat; other computer sounds are recorded too — plan not stated — https://support.tldv.io/en/articles/14433337-how-to-record-without-the-bot, https://tldv.io/desktop-app/
- Meeting detection — desktop app detects scheduled meetings, audio calls, Slack huddles, browser meetings and prompts to record; toggle "Live meeting notifications" — plan not stated — https://support.tldv.io/en/articles/14433922-installing-updating-or-removing-the-tl-dv-desktop-app
- Instant meeting — "Record instant meeting" for unscheduled calls in the desktop app — https://support.tldv.io/en/articles/14433337-how-to-record-without-the-bot
- Mobile in-person recording — iOS/Android, audio, pause/resume, background, offline queue of up to 5 recordings, auto-upload with 6 retries — Free — https://support.tldv.io/en/articles/8490450-mobile-app
- Chrome extension — manual Google Meet recording; can admit the bot from the waiting room — https://support.tldv.io/en/articles/14434178-chrome-extension
- File upload — 3 h max; many audio/video formats (MP4, MOV, MKV, WebM, WAV, FLAC, MP3, OGG, OPUS ...) — Free 3–5 files, Pro unlimited — https://support.tldv.io/en/articles/7266251-uploads
- Auto-upload via Zapier — push video files into tl;dv — https://support.tldv.io/en/articles/8490538-how-to-auto-upload-video-files-to-tl-dv
- YouTube / link import — not found.
- Transcription languages — pricing says "100+ languages"; the help article says "over 30" and lists 42 options. Conflict — https://tldv.io/app/pricing/, https://support.tldv.io/en/articles/6231678-how-to-change-transcript-language
- Language per meeting / default / "always ask" — per-meeting choice needs the Chrome extension; not supported for Zoom/Teams via desktop app — https://support.tldv.io/en/articles/6231678-how-to-change-transcript-language
- Auto-detect meeting language, multi-language meetings, premium transcript quality — Pro — https://tldv.io/app/pricing/ (premium quality moved from Business to Pro around Sept 2026, https://www.usagepricing.com/blueprint/activity/tldv-2026-09-21-premium-transcription-moves-to-pro)
- Automatic speaker detection, manual speaker labeling — Free — https://tldv.io/app/pricing/, https://support.tldv.io/en/articles/6171907-speaker-identification-in-transcript
- AI voice identification (voice prints) — recognises speakers by voice — Pro — https://tldv.io/app/pricing/
- Custom words dictionary — Business — https://tldv.io/app/pricing/, https://support.tldv.io/en/articles/17456722-custom-words-dictionary
- Highlight key moments live — mark moments during the call — Free — https://tldv.io/app/pricing/
- Live transcript during the call — not found.
- Simultaneous meetings — Pro 2, Business 3 — https://tldv.io/app/pricing/
- Recording trimming — Free 5, Pro unlimited — https://tldv.io/app/pricing/
- Shareable clips — Free (4 on Free) — https://tldv.io/app/pricing/
- Consent collection — consent prompts/settings for participants, GDPR consent management — Free — https://tldv.io/, https://support.tldv.io/en/articles/12109041-consent-collection
- Recording privacy defaults — Free (personal) — https://tldv.io/app/pricing/
- Custom bot appearance (name, avatar) — Pro — https://tldv.io/app/pricing/

### Notes & AI
- AI meeting notes — automatic notes after each meeting — Free 10 meetings, then Pro — https://tldv.io/app/pricing/
- Templates — meeting templates (sales calls, interviews, sprint planning); custom AI summary templates — Free per pricing table, Pro per plan card — https://tldv.io/, https://tldv.io/app/pricing/
- Action items and assignment — Free per pricing table — https://tldv.io/app/pricing/
- Follow-up email drafting — https://support.tldv.io/en/articles/9652712-draft-a-follow-up-email — https://tldv.io/app/pricing/
- Ask tl;dv AI, single meeting — chat bar on a meeting — Free limited, Pro unlimited — https://support.tldv.io/en/articles/9207514-how-to-use-ask-tl-dv-ai
- Ask AI, multi-meeting — select up to 100+ meetings and ask — Free/Pro 5 queries, Business unlimited — same
- AI Reports, scheduled — recurring AI reports by email — Pro (scheduled insights) — https://support.tldv.io/en/articles/9127269-set-up-recurring-ai-reports
- Smart Tracker — tracks topics across meetings — https://support.tldv.io/en/articles/9669909-create-a-smart-tracker
- AI speaker insights (talk ratio etc.) — Pro — https://tldv.io/app/pricing/, https://support.tldv.io/en/articles/9041193-speaker-insights-for-single-meetings
- Playbook monitoring & coaching, AI objection handling, scorecards — Business — https://tldv.io/app/pricing/
- AI dashboards — feature flags "webapp-ai-dashboards", "-beta" seen on the pricing page; home page mentions dashboards — https://tldv.io/
- AI agents for meetings — mentioned on home page — https://tldv.io/
- Global transcript search — Free per pricing table, Pro per plan card — https://tldv.io/app/pricing/, https://support.tldv.io/en/articles/5946343-how-to-use-transcript-search
- Folders — Free — https://support.tldv.io/en/articles/11458852-how-to-use-folders
- Translation of transcripts or notes — not found.
- Local or bring-your-own LLM — not found; Enterprise "privately hosted AI" only.

### Integrations & export
- Calendar: Google Calendar, Outlook — Free — https://tldv.io/integrations/
- CRM: HubSpot, Salesforce, Pipedrive (native), Zoho, Salesloft; CRM field mapping — Pro — https://tldv.io/integrations/, https://support.tldv.io/en/collections/3324425-integrations
- Messaging: Slack, Discord, Microsoft Teams — https://tldv.io/integrations/, https://support.tldv.io/en/articles/5946410-slack-integration
- Notes/docs: Notion (native), Confluence, Google Docs, Airtable — https://tldv.io/integrations/
- Project tools: Jira, ClickUp, Asana, Monday.com, Trello, Miro — https://tldv.io/integrations/
- Storage: Google Drive, Dropbox, Box, OneDrive — https://tldv.io/integrations/, https://support.tldv.io/en/articles/18624734-google-drive-integration
- Recruiting: Greenhouse — https://tldv.io/integrations/
- Phone: AirCall (beta), Zoom Phone (beta) — "Caller integrations", Business — https://support.tldv.io/en/articles/10279701-tl-dv-integration-with-aircall-beta, https://support.tldv.io/en/articles/10317155-tl-dv-integration-with-zoom-phone-beta
- Zapier, "5000+ integrations" — Pro — https://support.tldv.io/en/articles/8155030-zapier-integration
- Automatic notes sharing by email — Free — https://tldv.io/app/pricing/
- Share meeting / make recording public — https://support.tldv.io/en/articles/5946340-how-to-share-meetings
- Export: transcript is copied to the clipboard (no file format named); no bulk export; recording download — Pro (owner and downloader) — https://support.tldv.io/en/articles/6122489-how-to-download-transcripts, https://tldv.io/app/pricing/

### Team & admin
- Unlimited workspace members — all tiers — https://tldv.io/app/pricing/
- Team shared libraries, feedback layer — Pro — same
- Multiple teams, team-wide integrations and automations — Business — same
- Automated workflows — Free (personal) to Enterprise (org) — same
- SCIM, custom SSO (SAML, OIDC), org admin role, restricted workspace access, custom policies, activity log, custom retention — Enterprise — same; https://tldv.io/
- SOC 2 Type II, GDPR, EU-US DPF, "EU AI Act compliant" (vendor claims) — https://tldv.io/

### Developer (API, MCP, CLI)
- REST API (v1alpha1, OpenAPI) — Pro (personal), Business (team), Enterprise (org) — https://doc.tldv.io/, https://support.tldv.io/en/articles/11583137-api
- Webhooks — same tiers — https://support.tldv.io/en/articles/15416775-webhooks
- MCP connector — for Claude and ChatGPT connectors; Pro or higher; returns 50 meetings per query — https://support.tldv.io/en/articles/15322415-mcp
- Open-source MCP server (Node/Docker, API key) — https://github.com/tldv-public/tldv-mcp-server
- CLI — not found.

### Other
- Mobile offline recording queue — https://support.tldv.io/en/articles/8490450-mobile-app
- Black Friday 2026 banner flag on the pricing page (feature flags), no other detail.

## Recent changes
No official changelog found (https://tldv.io/changelog/ returns 404; no "what's new" page found in search). Dated items from other sources:
- Sept 2026 (captured 21 Sept): premium transcription quality moved from Business to Pro; Business now "Advanced transcription" (multi-language, custom vocabulary) — https://www.usagepricing.com/blueprint/activity/tldv-2026-09-21-premium-transcription-moves-to-pro (third party, archive diff of the pricing page).
- Jun–Jul 2026: Slack removed from the pricing page's integration rows (same source). Slack is still listed on https://tldv.io/integrations/ and in the help center.
- Summer 2026: support split into AI chat/self-serve (Free) and email & chat (Pro); "Dedicated Success Manager" naming on Enterprise (same source).
- Desktop app page last modified 27 Nov 2026 per page metadata (https://tldv.io/desktop-app/); help articles on bot-free recording carry IDs in the 1443xxxx range, i.e. recent, but no date was shown.

## What users praise / complain about
Reddit could not be fetched (blocked for our tools); no Reddit threads cited.

Praise:
- Time saving and transcription accuracy are the most cited strengths; Product Hunt 4.1/5 from 34 reviews — https://www.producthunt.com/products/tl-dv/reviews
- Highlights to jump to key moments; AI summaries — same
- Bot attends meetings the user can't join; daily reports — Chrome Web Store listing (4.6 from 553 ratings, ~400,000 users, per search snapshot, not opened directly) — https://chromewebstore.google.com/detail/lknmjhcajhfbbglglccadlfdjbaiifig/reviews?hl=en

Complaints:
- Transcript errors, no way to correct them by hand — https://www.producthunt.com/products/tl-dv/reviews
- Export limits: a Pro user could copy only one transcript paragraph at a time — same
- Bot doesn't join reliably, or misses meetings booked a few hours before — https://www.trustradius.com/reviews/tl-dv-2025-10-15-11-05-37, https://g2.com/products/tl-dv/reviews?page=3 (G2 page itself returned 403; quote via search snippet)
- 3-hour recording cap drops the bot from long meetings — https://omr.com/en/reviews/product/tl-dv/all
- Price too high, wants a cheaper middle tier; free tier restrictive — https://g2.com/products/tl-dv/reviews?page=3 (search snippet)

## Sources
Fetched 5 Dec 2026:
- https://tldv.io/
- https://tldv.io/app/pricing/ (headless browser; plan cards, comparison table, tooltips)
- https://tldv.io/desktop-app/
- https://tldv.io/integrations/
- https://tldv.io/privacy/
- https://tldv.io/changelog/ (404)
- https://support.tldv.io/en/
- https://support.tldv.io/en/articles/14433337-how-to-record-without-the-bot
- https://support.tldv.io/en/articles/14433922-installing-updating-or-removing-the-tl-dv-desktop-app
- https://support.tldv.io/en/articles/8919450-what-are-the-limits-of-the-free-plan
- https://support.tldv.io/en/articles/8460967-how-long-do-you-keep-my-recordings
- https://support.tldv.io/en/articles/9970006-how-long-is-data-saved (404)
- https://support.tldv.io/en/articles/8490450-mobile-app
- https://support.tldv.io/en/articles/14434178-chrome-extension
- https://support.tldv.io/en/articles/7266251-uploads
- https://support.tldv.io/en/articles/6231678-how-to-change-transcript-language
- https://support.tldv.io/en/articles/6171907-speaker-identification-in-transcript
- https://support.tldv.io/en/articles/6122489-how-to-download-transcripts
- https://support.tldv.io/en/articles/9207514-how-to-use-ask-tl-dv-ai
- https://support.tldv.io/en/articles/15322415-mcp
- https://support.tldv.io/en/collections/19651658-mcp-api-and-webhooks
- https://support.tldv.io/en/collections/3415930-transcripts
- https://support.tldv.io/en/collections/3324425-integrations
- https://support.tldv.io/en/collections/2866583-my-meetings
- https://www.usagepricing.com/blueprint/activity/tldv-2026-09-21-premium-transcription-moves-to-pro
- https://www.producthunt.com/products/tl-dv/reviews
- Search snippets only (not opened): https://toolradar.com/tools/tldv/pricing.md, https://www.getvoibe.com/resources/tldv-pricing.md, https://doc.tldv.io/, https://github.com/tldv-public/tldv-mcp-server, https://chromewebstore.google.com/detail/lknmjhcajhfbbglglccadlfdjbaiifig/reviews?hl=en, https://g2.com/products/tl-dv/reviews?page=3, https://www.trustradius.com/reviews/tl-dv-2025-10-15-11-05-37, https://omr.com/en/reviews/product/tl-dv/all
- Not reachable: Reddit (blocked), G2 review page (403), Chrome Web Store page (consent wall).
