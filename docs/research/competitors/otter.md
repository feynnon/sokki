# Otter

Checked 5 Dec 2026. Vendor: Otter.ai Inc. (Mountain View, California, USA, per its
28 Apr 2026 press release). Website: https://otter.ai.

**One line:** Cloud AI meeting notetaker. A bot ("Otter Notetaker") joins Zoom, Teams and
Meet, or a botless desktop app records the call from your computer. Transcripts, summaries,
action items, AI Chat across meetings, CRM sync. No dictation into other apps.

**Platforms:** Mac yes (macOS 13.0 or later; Apple Silicon/Intel not stated). Windows yes
(Windows 10 or later). Linux no. iOS yes. Android yes. Web yes. Chrome extension yes.
Sources: https://help.otter.ai/hc/en-us/articles/360047247594-System-requirements-hardware-compatibility,
https://otter.ai/pricing.

**Licence:** closed source.

**Pricing** (https://otter.ai/pricing, fetched 5 Dec 2026, USD, per user):

- **Basic, free.** 300 transcription minutes a month. 30 minutes per conversation: a longer
  recording keeps going, but you see only the first 30 minutes until you upgrade. 3 file imports
  per account, for life. Only the 25 most recent conversations are visible; older ones are
  archived, not deleted. Deleted conversations still count against the minutes. 20 AI Chat
  queries a month (3 per conversation). 5 custom vocabulary terms. Export as TXT only (the
  pricing table says mp3 and txt). Playback at 1x only. 1 meeting at a time. Up to 5 workspace
  members. Source: https://help.otter.ai/hc/en-us/articles/360047538094-Conversation-import-and-app-limits-on-the-Basic-free-plan
- **Pro,** $16.99 a month or $8.33 a month billed yearly. On 5 Dec the page also showed $8.49 and
  $4.17 at "save 50%", with the footnote "Offer valid only with an India-issued credit card."
  1,200 minutes a month, 90 minutes per meeting, 10 imports a month, 50 AI Chat queries,
  unlimited history, 100 names + 100 terms of vocabulary, export mp3/txt/pdf/docx/srt, playback
  0.5x to 3x with skip silence, 2 concurrent meetings, Zapier, Salesforce/HubSpot sync for 1
  user, advanced templates.
- **Business,** $30 a month ($24 for the first 3 months for first-time subscribers) or $19.99 a
  month billed yearly. Unlimited meeting and in-app recording minutes, 6,000 imported-file
  minutes a month, 4 hours per meeting, unlimited imports, 200 AI Chat queries, team vocabulary
  800 + 800, bulk export, 3 concurrent meetings, activity logs, usage analytics, Salesforce/HubSpot
  sync for 5 users, up to 25 members.
- **Enterprise,** custom price. Adds Otter Sales Notetaker, custom CRM/dialer integrations,
  SSO/SCIM/domain capture (100-user minimum), HIPAA (paid add-on), Otter API and webhooks,
  video replay for Zoom and Meet, AI Chat connectors to Gmail, Google Drive, Notion, Jira,
  Salesforce sync for unlimited users, custom data retention.
- Student/teacher discount: 20% off Pro with a .edu address (pricing page FAQ).

**Where it runs:** cloud for everything. Audio is uploaded and transcribed on Otter's servers.
Offline, the apps keep recording and upload once online; live transcription pauses until then
(https://help.otter.ai/hc/en-us/articles/44008744581271-Record-with-Otter-offline-or-without-an-internet-connection).
Storage and compute on AWS in the US. Unnamed "artificial intelligence service providers" back
some features. The new languages run on Otter's own speech models (TechCrunch, 9 Nov 2026).

**Training and retention:** the privacy policy says Otter trains its "proprietary AI technology on
de-identified audio recordings and on transcriptions", which "may contain Personal Information".
No training opt-out is described; only a general right to withdraw consent. Data labelling
vendors also get data to build training sets. Retention: "for as long as necessary"; no period
given. Enterprise admins can set a custom retention period that auto-deletes conversations
(https://help.otter.ai/hc/en-us/articles/19500988656279-Set-a-custom-Data-Retention-policy).
Enterprise admins can also turn off voice-print speaker learning.
Source: https://otter.ai/privacy-policy.

**Account required:** yes. The desktop app asks you to sign in or create an account first.

### Which plans include the botless desktop app (open question from competitors-2026-12.md)

Settled as far as public pages go: **all plans, including the free Basic plan.**

- The pricing page puts "Download for Mac" and "Download for Windows" buttons in the Basic
  (free) column (https://otter.ai/pricing).
- The help article on the desktop app (updated 26 Nov 2026) describes botless recording with no
  plan note. Other articles carry a "Plan:" line when a feature is restricted; this one has none
  (https://help.otter.ai/hc/en-us/articles/35973988280215-Otter-Desktop-App-Mac-Windows).
- Desktop recordings count against the plan's minutes. On Basic that means 300 minutes a month,
  30 minutes per conversation.
- Mixed signal: Otter's blog post "Bot-Free AI Notetakers and Shadow AI Risks" lists the
  "bot-free desktop app" next to SSO and HIPAA under Enterprise custom pricing
  (https://otter.ai/blog/bot-free-ai-notetakers). The 7 Oct 2025 launch post points enterprise teams
  to a demo but does not limit the app to Enterprise
  (https://otter.ai/blog/introducing-the-otter-desktop-app). Not tested with a free account.

## Features

### Dictation
- Dictation into other apps — not found. Otter has no system-wide dictation or keyboard.
- Mobile keyboard — not found.

### Meetings
- Otter Notetaker (bot) — joins Zoom, Microsoft Teams and Google Meet, records, transcribes live and shares notes — Free (1 meeting at a time), Pro 2, Business 3 — https://otter.ai/pricing, https://help.otter.ai/hc/en-us/articles/4425393298327-Otter-Notetaker-Overview
- Auto-join from calendar — the bot joins scheduled events from a connected Google, Outlook or iOS calendar (primary calendar only) — Free — https://help.otter.ai/hc/en-us/articles/360048070154-Connect-your-Calendar-and-Contacts-to-Otter
- Rules for which meetings the bot joins, block by title keywords — Free (admin controls on Enterprise) — https://help.otter.ai/hc/en-us/articles/26010355877911-Choose-which-meetings-Otter-Notetaker-records, https://help.otter.ai/hc/en-us/articles/40395809941015-Block-Otter-Notetaker-from-joining-meetings-based-on-meeting-title-keywords
- Botless desktop recording (Mac, Windows) — records system audio and mic, works with headphones, no participant joins — all plans, see above — https://help.otter.ai/hc/en-us/articles/35973988280215-Otter-Desktop-App-Mac-Windows
- Meeting detection — the desktop app detects calls in Zoom, Teams, Meet, Slack huddles, Jitsi, Whereby, GoToMeeting, Webex, dialers (RingCentral, Dialpad, Aircall, Five9, Talkdesk and more), WhatsApp, FaceTime, Discord, Messenger, Google Chat, Telegram and browser calls; per app it either reminds you or starts recording automatically — all plans — same URL
- Auto-stop — stops when the meeting ends, or after 10 minutes without speech (with a "Keep recording" prompt) — all plans — same URL
- Floating recording controller — pause, resume, finish, open live transcript, draggable — all plans — same URL
- Calendar reminders and "Notetaker couldn't join, record manually" prompt — desktop — same URL
- Teams chat notice — posts a custom message (max 128 characters, default "I am using Otter to record this meeting.") when a desktop recording starts in Teams — desktop — same URL
- Desktop auto-mute — stops recording your mic while you are muted in Zoom, Teams, Meet or Slack huddles; on by default — desktop — https://help.otter.ai/hc/en-us/articles/44964349177239-Desktop-Auto-Mute
- Automatic screenshots of shared screens — Zoom and Teams, desktop app; manual capture too — all plans except Enterprise (on request) — https://help.otter.ai/hc/en-us/articles/44255228081559-Desktop-Automatic-Screenshots
- Slide capture by the bot — adds slides and screen shares to the notes — https://help.otter.ai/hc/en-us/articles/360047872833-Otter-ai-features
- Chrome extension — adds the bot to Meet or Zoom, or "Record on my device instead" (Google Meet only), floating live transcript in Meet — all plans — https://help.otter.ai/hc/en-us/articles/1500001857021-Otter-Chrome-extension
- Mobile recording — in-person recording on iOS and Android, built-in mic, Bluetooth, AirPods, widgets and Siri shortcuts, Lock Screen Live Activities — Free — https://otter.ai/pricing, https://apps.apple.com/us/app/otter-transcribe-voice-notes/id1276437113
- Live transcription — Free — https://otter.ai/pricing
- Offline recording — records without internet, uploads later — Free — https://help.otter.ai/hc/en-us/articles/44008744581271-Record-with-Otter-offline-or-without-an-internet-connection
- Speaker identification — automatic speaker tags; tagging teaches Otter the voice for later meetings; shared speakers in workspaces; live names from Zoom participant list with the bot — Free (by name), shared speakers Pro+ — https://help.otter.ai/hc/en-us/articles/21665587209367-Speaker-Identification-Overview
- Disable speaker learning (no voice enrolment) — Enterprise, via account manager — https://help.otter.ai/hc/en-us/articles/40643231903639-Disable-Speaker-Learning
- Otter Live Notes for Zoom — live transcript, highlights and action items inside Zoom — Business, plus a paid Zoom licence — https://help.otter.ai/hc/en-us/articles/7795227077399-Set-up-Otter-Live-Notes
- Live transcription via RTMP (webinars, events) — extra fees — https://otter.ai/pricing
- Live Assist — private, real-time coaching tips during Zoom, Teams, Meet and desktop calls (competitors, pricing objections, scorecards; custom agents on your playbook) — Enterprise since 21 Jul 2026, "rolling out to all paid users" from 27 Oct 2026 — https://otter.ai/blog/otter-rethinks-the-meeting-new-ai-preps-you-coaches-you-and-follows-through
- Video replay for Zoom and Google Meet — Enterprise — https://otter.ai/pricing
- Languages — 17 transcription languages: English (US, UK), French, Spanish, Japanese, Mandarin (Simplified), German, Italian, Cantonese, Korean, Portuguese (Brazil), Russian, Indonesian, Malay, Dutch, Turkish, Vietnamese, Polish; 14 more announced as "coming soon" (Swedish, Danish, Finnish, Arabic, Hindi, Thai, Hebrew, Norwegian, Greek, Macedonian, Persian, Czech, Hungarian, Romanian); automatic language switching mid-meeting announced, no date — Free — https://help.otter.ai/hc/en-us/articles/360047247414-Supported-Languages, https://techcrunch.com/2026/11/09/otter-ai-can-now-follow-conversations-across-30-languages/
- Reprocess a conversation in another language — web and desktop — https://help.otter.ai/hc/en-us/articles/26660468516631-Transcribe-conversations-in-different-languages-with-Otter
- Custom vocabulary — names, jargon, acronyms — Free 5 terms, Pro 100+100, Business team 800+800 and user 200+200 — https://help.otter.ai/hc/en-us/articles/360048571373-Manage-vocabulary

### Notes & AI
- Automated summary — overview, action items, outline, insights; regenerate — Free — https://help.otter.ai/hc/en-us/articles/9156381229079-Meeting-Summary-Overview
- Meeting Summary email — sent to you and all calendar guests within about 2 hours when auto-share is on — Free — same URL
- Auto-share — share notes by default with guests, teammates or channels; per-event overrides — Free; admin limits on Enterprise — https://help.otter.ai/hc/en-us/articles/20424842990999-Manage-auto-share-settings
- Live Summary during the meeting — https://help.otter.ai/hc/en-us/articles/360047872833-Otter-ai-features
- Custom Meeting Type Templates — Otter or own templates that shape the summary tab; personal and workspace templates — all plans, Standard on Free, Advanced on Pro+ — https://help.otter.ai/hc/en-us/articles/31402572907415-Custom-Meeting-Type-Templates
- Automations — rules (title, host, participant, meeting type) that apply a template and share notes with people or channels — plan not stated — https://help.otter.ai/hc/en-us/articles/44843850638999-Create-and-manage-Automations-in-Otter
- AI meeting workflows — Free; advanced Pro, custom Business, unlimited custom Enterprise — https://otter.ai/pricing
- Action Items tab — collects action items assigned to you across all meetings; edit, reassign, jump to transcript — https://help.otter.ai/hc/en-us/articles/25983095114519-Action-Items-Overview
- My notes — private notes during a live meeting (headings, lists, tables), enhanced with the transcript, plus a personal summary — rolling out to Basic, Pro, Business on web and desktop; not Enterprise, not mobile — https://help.otter.ai/hc/en-us/articles/45189713707671-Take-private-meeting-notes-and-enhance-them-with-AI
- AI Chat — ask questions within one meeting or across all meetings, channels or folders; private by default since Apr 2026; generate content; translate content — Free 20 queries/month, Pro 50, Business 200 — https://help.otter.ai/hc/en-us/articles/19682180167575-Otter-AI-Chat-Overview, https://otter.ai/pricing
- Work Mode — AI Chat mode that does tasks: pre-meeting briefs from past calls and connected apps, follow-up emails, proposals, PDFs, offer letters, scorecards, CRM updates, Jira tickets, Notion pages, Drive files, Gmail drafts — all paid users since 27 Oct 2026; automatic briefs "soon" — https://otter.ai/blog/otter-rethinks-the-meeting-new-ai-preps-you-coaches-you-and-follows-through
- AI Chat connectors (Otter as MCP client) — Gmail, Google Drive, Notion, Jira, Salesforce; Outlook, Teams, SharePoint, Slack announced — Enterprise — https://otter.ai/pricing, https://otter.ai/blog/otter-ai-evolves-from-ai-notetaker-to-create-100b-enterprise-conversational-knowledge-engine-market
- Image-enriched AI Chat — chat uses captured slides and screenshots — https://help.otter.ai/hc/en-us/articles/33060176539671-Image-Enriched-Conversation-AI-Chat
- Search — keyword search on Free; advanced search by speaker and date range on Pro+; ⌘K search — https://otter.ai/pricing, https://help.otter.ai/hc/en-us/articles/29431724341399-Keyboard-Shortcuts
- Keywords and speaker talk time — https://otter.ai/pricing
- Takeaways, highlights, comments, images in the transcript — real-time annotation — https://otter.ai/pricing
- Transcript editing, editable time codes, synced word highlighting on playback — https://otter.ai/pricing
- Playback speeds 0.5x–3x and skip silence — Pro+ — https://otter.ai/pricing
- File import — audio and video up to 5 GB (MP3, M4A incl. Voice Memos, WAV, AAC, WMA, OGG, MP4, MOV, AVI, MPEG, WMV, MKV, 3GP); Dropbox auto-sync on Business+; Zoom cloud recording sync — Free 3 lifetime, Pro 10/month, Business unlimited — https://help.otter.ai/hc/en-us/articles/360047733574-Import-an-audio-or-video-file
- YouTube — no URL import; download the video yourself and import it, or record it playing — https://help.otter.ai/hc/en-us/articles/29295890009239-Transcribe-a-YouTube-video
- Translation — no translated transcript; AI Chat can translate content — https://help.otter.ai/hc/en-us/articles/360047247414-Supported-Languages

### Integrations & export
- Export — Free TXT (and mp3); Pro+ TXT, PDF, DOCX, SRT, mp3, clipboard, highlights and comments, remove Otter branding; bulk export Business+ — https://help.otter.ai/hc/en-us/articles/360047733634-Export-conversations
- SRT captions and subtitles — paid plans — https://help.otter.ai/hc/en-us/articles/11742706003735-Create-captions-subtitles-for-your-video
- Slack — mention and action-item notifications, rich link previews, post summaries to channels — all plans — https://help.otter.ai/hc/en-us/articles/13627121851799-Connect-Slack-to-Otter-ai
- Notion export — conversation as a Notion page with chosen parts; automatic export Enterprise only — https://help.otter.ai/hc/en-us/articles/42444446525207-Export-to-Notion
- Google Drive export — Google Doc or TXT, audio optional; automatic export Enterprise only — https://help.otter.ai/hc/en-us/articles/42385276728727-Export-to-Google-Drive
- Salesforce, HubSpot — sync notes and insights to CRM, custom fields — Pro (1 user), Business (5), Enterprise (unlimited) — https://otter.ai/pricing, https://help.otter.ai/hc/en-us/articles/29730579913751-CRM-Integration-Sync-Insights-to-Custom-Fields
- Zapier — Pro+ — https://help.otter.ai/hc/en-us/articles/27616131311127-Connect-Otter-to-Zapier
- Jira, Trello, Outreach, Dropbox, Zoom, Google Calendar, Outlook, Microsoft Teams (Outlook extension) — help center articles listed under Sources
- Add Otter notes to Google Calendar events — https://help.otter.ai/hc/en-us/articles/34963639460119-Add-Otter-meeting-notes-to-Google-calendar-events

### Team & admin
- Workspaces — Pro, Business, Enterprise; 5 / 25 / unlimited members — https://help.otter.ai/hc/en-us/articles/360047872833-Otter-ai-features
- Channels, folders, direct messages, sharing by public link — https://help.otter.ai/hc/en-us/articles/360049379794-Channels-Overview
- Shared team vocabulary and shared speakers — Pro+ — https://otter.ai/pricing
- Admin: usage analytics, activity logs (Business+); SSO, SCIM, domain capture, custom retention, audio removal, recording disclaimer email, export permissions, transcript/summary display controls, custom bot name and image (Enterprise) — https://otter.ai/pricing
- MDM deployment of the desktop app, proxy and VDI support — Enterprise — https://help.otter.ai/hc/en-us/articles/42147119697047-Deploy-the-Otter-desktop-app-in-your-Enterprise-organization
- HIPAA — Enterprise add-on — https://otter.ai/pricing
- 2FA — authenticator app; SMS on Business+ (US/Canada) — https://otter.ai/pricing

### Developer (API, MCP, CLI)
- Otter MCP server — `https://mcp.otter.ai/mcp`, OAuth; tools: search, fetch transcript, get user info; listed for Claude, ChatGPT, Cursor, Perplexity — pricing page lists it under Basic (free) — https://help.otter.ai/hc/en-us/articles/35287607569687-Otter-MCP-Server
- Public API — channels, conversations, transcripts, audio, action items, insights, outlines; 10 requests/second — Enterprise only — https://help.otter.ai/hc/en-us/articles/36130822688279-Otter-ai-Public-API
- Workspace webhooks — Enterprise — https://help.otter.ai/hc/en-us/articles/35634832371735-Workspace-Webhooks
- CLI — not found.

### Other
- Otter Sales Notetaker, call objectives and live coaching — Enterprise / sales — https://otter.ai/pricing
- Keyboard shortcuts in the web app (search, playback, editing) — https://help.otter.ai/hc/en-us/articles/29431724341399-Keyboard-Shortcuts

## Recent changes

No public changelog found. From Otter's blog, press and help center:

- 28 Apr 2026 — "Conversational Knowledge Engine": rebuilt AI Chat (private by default), AI Chat
  connectors (Gmail, Drive, Notion, Jira, Salesforce), expanded MCP server, Otter for Desktop
  capturing calls in any app.
- 21 Jul 2026 — Live Assist, live coaching during calls, Enterprise first (BusinessWire, per search result).
- 22 Oct 2026 — iOS 3.110.1: iPhone "Duo" support (App Store version history).
- 27 Oct 2026 — Work Mode for all paid users; Live Assist rolling out to all paid users.
- 28 Oct 2026 — desktop automatic screenshots of shared screens (help article date).
- 9–10 Nov 2026 — 13 new transcription languages live, 14 more and automatic language switching announced.
- Nov 2026 — My notes (private notes enhanced with AI) rolling out; desktop auto-mute (article
  updated 30 Nov).
- Older: the desktop app was announced 7 Oct 2025.

## What users praise / complain about

Reddit could not be fetched (blocked for this tool). Product Hunt shows no reviews.

Praise:
- iOS app 4.8 of 5 from 91K ratings; students praise live transcripts in class — https://apps.apple.com/us/app/otter-transcribe-voice-notes/id1276437113
- Trustpilot 4.6 of 5, 1,003 reviews; recent 5-star reviews mostly praise support agents and refunds — https://www.trustpilot.com/review/otter.ai
- Saves time reviewing discussions ("an extremely useful tool", Trustpilot, 4 Dec 2026) — same URL

Complaints:
- The bot joins meetings and invites participants to sign up; a federal class action (In re
  Otter.AI Privacy Litigation, N.D. Cal. 5:25-cv-06911) claims it records people who never
  consented. Ruling on the motion to dismiss not found —
  https://www.npr.org/2025/08/15/g-s1-83087/otter-ai-transcription-class-action-lawsuit,
  https://www.zwillgen.com/litigation/first-major-ai-meeting-assistant-lawsuit-practical-lessons-otter-ai-litigation/
- Bot keeps auto-joining after people stop using Otter, until auto-join is turned off —
  https://www.carleton.edu/ai/blog/an-uninvited-guest-what-you-should-know-about-otter-ais-notetaker/,
  https://community.zoom.com:443/t5/Zoom-Meetings/Stopping-users-with-Otter-ai-from-joining-meeting/td-p/106298
- Free plan too tight (30-minute cut-off, 3 imports); features moved to higher tiers ("Bait and
  switch", App Store) — https://apps.apple.com/us/app/otter-transcribe-voice-notes/id1276437113
- Billing: charges after a colleague joined the workspace, hard to cancel; 21% of Trustpilot
  reviews are 1-star — https://www.trustpilot.com/review/otter.ai
- Marketing emails continue after unsubscribing; card on file required (Trustpilot, 2–4 Dec 2026) — same URL

## Sources

Fetched 5 Dec 2026:
- https://otter.ai/
- https://otter.ai/pricing
- https://otter.ai/desktop
- https://otter.ai/integrations/desktop
- https://otter.ai/blog
- https://otter.ai/blog/bot-free-ai-notetakers
- https://otter.ai/blog/introducing-the-otter-desktop-app
- https://otter.ai/blog/otter-ai-evolves-from-ai-notetaker-to-create-100b-enterprise-conversational-knowledge-engine-market
- https://otter.ai/blog/otter-rethinks-the-meeting-new-ai-preps-you-coaches-you-and-follows-through
- https://otter.ai/privacy-policy
- Help center articles (read through the Zendesk help-center API; the web pages answer 403 to scripts):
  - https://help.otter.ai/hc/en-us/articles/35973988280215-Otter-Desktop-App-Mac-Windows
  - https://help.otter.ai/hc/en-us/articles/360047538094-Conversation-import-and-app-limits-on-the-Basic-free-plan
  - https://help.otter.ai/hc/en-us/articles/360047247594-System-requirements-hardware-compatibility
  - https://help.otter.ai/hc/en-us/articles/35287607569687-Otter-MCP-Server
  - https://help.otter.ai/hc/en-us/articles/360047872833-Otter-ai-features
  - https://help.otter.ai/hc/en-us/articles/45189713707671-Take-private-meeting-notes-and-enhance-them-with-AI
  - https://help.otter.ai/hc/en-us/articles/360047247414-Supported-Languages
  - https://help.otter.ai/hc/en-us/articles/26660468516631-Transcribe-conversations-in-different-languages-with-Otter
  - https://help.otter.ai/hc/en-us/articles/29295890009239-Transcribe-a-YouTube-video
  - https://help.otter.ai/hc/en-us/articles/44008744581271-Record-with-Otter-offline-or-without-an-internet-connection
  - https://help.otter.ai/hc/en-us/articles/36130822688279-Otter-ai-Public-API
  - https://help.otter.ai/hc/en-us/articles/4412365535895-Does-Otter-offer-an-open-API
  - https://help.otter.ai/hc/en-us/articles/31402572907415-Custom-Meeting-Type-Templates
  - https://help.otter.ai/hc/en-us/articles/44843850638999-Create-and-manage-Automations-in-Otter
  - https://help.otter.ai/hc/en-us/articles/13627121851799-Connect-Slack-to-Otter-ai
  - https://help.otter.ai/hc/en-us/articles/42444446525207-Export-to-Notion
  - https://help.otter.ai/hc/en-us/articles/42385276728727-Export-to-Google-Drive
  - https://help.otter.ai/hc/en-us/articles/360047733634-Export-conversations
  - https://help.otter.ai/hc/en-us/articles/11742706003735-Create-captions-subtitles-for-your-video
  - https://help.otter.ai/hc/en-us/articles/21665587209367-Speaker-Identification-Overview
  - https://help.otter.ai/hc/en-us/articles/40643231903639-Disable-Speaker-Learning
  - https://help.otter.ai/hc/en-us/articles/360048571373-Manage-vocabulary
  - https://help.otter.ai/hc/en-us/articles/19682180167575-Otter-AI-Chat-Overview
  - https://help.otter.ai/hc/en-us/articles/44964349177239-Desktop-Auto-Mute
  - https://help.otter.ai/hc/en-us/articles/44255228081559-Desktop-Automatic-Screenshots
  - https://help.otter.ai/hc/en-us/articles/9156381229079-Meeting-Summary-Overview
  - https://help.otter.ai/hc/en-us/articles/20424842990999-Manage-auto-share-settings
  - https://help.otter.ai/hc/en-us/articles/29431724341399-Keyboard-Shortcuts
  - https://help.otter.ai/hc/en-us/articles/42147119697047-Deploy-the-Otter-desktop-app-in-your-Enterprise-organization
  - https://help.otter.ai/hc/en-us/articles/1500001857021-Otter-Chrome-extension
  - https://help.otter.ai/hc/en-us/articles/25983095114519-Action-Items-Overview
  - https://help.otter.ai/hc/en-us/articles/360048070154-Connect-your-Calendar-and-Contacts-to-Otter
  - https://help.otter.ai/hc/en-us/articles/7795227077399-Set-up-Otter-Live-Notes
  - https://help.otter.ai/hc/en-us/articles/360047733574-Import-an-audio-or-video-file
  - https://help.otter.ai/hc/en-us/articles/19500988656279-Set-a-custom-Data-Retention-policy
- https://techcrunch.com/2026/11/09/otter-ai-can-now-follow-conversations-across-30-languages/
- https://apps.apple.com/us/app/otter-transcribe-voice-notes/id1276437113
- https://www.trustpilot.com/review/otter.ai
- https://www.producthunt.com/products/otter-ai/reviews (no reviews)
- Search results only, not fetched: https://www.npr.org/2025/08/15/g-s1-83087/otter-ai-transcription-class-action-lawsuit,
  https://www.zwillgen.com/litigation/first-major-ai-meeting-assistant-lawsuit-practical-lessons-otter-ai-litigation/,
  https://www.carleton.edu/ai/blog/an-uninvited-guest-what-you-should-know-about-otter-ais-notetaker/,
  https://www.businesswire.com/news/home/20260721446216/en/
