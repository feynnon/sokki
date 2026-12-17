# Fireflies

Checked 5 Dec 2026. Vendor: Fireflies.ai Corp. (US; its privacy policy places it under the EU-U.S. Data Privacy Framework). Website: https://fireflies.ai.

**One line:** cloud meeting notetaker (bot, botless desktop app, Chrome extension, mobile app), now sold as "Fred, your AI teammate", with free cloud dictation (Fireflies Talk) built in.

**Platforms:** Mac yes (macOS 12+; Apple Silicon/Intel not stated) · Windows yes (10+) · Linux no (no download found) · iOS yes (app + Fireflies Keyboard for Talk; Talk needs iOS 18+) · Android yes (Talk needs Android 13+) · web yes (app.fireflies.ai). Chrome extension for Google Meet (Chrome, Brave, Edge). Sources: https://fireflies.ai/desktop, https://fireflies.ai/talk, https://apps.apple.com/us/app/fireflies-ai-notetaker/id6463164203

**Licence:** closed.

**Pricing** (https://fireflies.ai/pricing; "save up to 44%" yearly):
- Free, $0: "Unlimited transcription*" (table says "Limited"), limited AI summaries, 400 min storage per team, 20 AI credits, 2 h recording limit per meeting, 3 public channels, API 30 req/min and 500/day. Desktop app, mobile app, Chrome extension, file upload, global search, AskFred (limited) included. Talk dictation free and unlimited.
- Pro, $18/seat/month or $10 yearly: unlimited transcription and summaries, 8,000 min storage per seat, 20 AI credits, 2 h recording limit, video recording (720p), downloads, Personal/Email Assistant, AI Skills, Voice Agents, tasks, all integrations, API 60/min and 5,000/day.
- Business, $29/seat/month or $19 yearly: unlimited storage, 30 AI credits, 3 h recording limit, 1080p video, multi-language mode, conversation intelligence, team analytics, public meeting access, user groups, pooled API limits.
- Enterprise, $39/seat/month, yearly only: 50 AI credits, rules engine, SSO + SCIM, audit logs API, HIPAA (with BAA, Private Storage), private storage, custom retention, "transcript + summary only" mode, super admin.
- Earlier tracker note: free storage was cut ~50% and moved to per-team billing in June 2026 (third-party, https://pricingsaas.com/companies/fireflies/diffs/2026W34, not fetched in full).

**Where it runs:**
- Meetings: cloud. Bot records in the cloud; the desktop app's botless "Take Notes" captures system audio and sends it to Fireflies; transcripts and summaries are made in the cloud. https://guide.fireflies.ai/articles/1208704416-getting-started-with-the-fireflies-desktop-app
- Dictation (Talk): cloud. "the application sends your dictation audio, the transcribed text, and the Screen Context ... to Fireflies and to the providers listed at trust.fireflies.ai/subprocessors." Audio and Screen Context not stored after processing; dictation text is stored on the device. https://fireflies.ai/terms/talk
- Training: "We do not use personal information for AI model training and we contractually prohibit our vendors from using this information." Zero data retention for vendors on meeting content and Talk data. Account data deleted within 30 days of closing the account. Shares hashed identifiers with ad partners for targeted ads (opt-out by state). https://fireflies.ai/privacy (updated 28 Sep 2026)

**Account required:** yes (sign-in with Google, Microsoft or Apple; email signup not confirmed). https://guide.fireflies.ai/articles/1208704416-getting-started-with-the-fireflies-desktop-app

## Features

### Dictation (Fireflies Talk, launched 29 Sep 2026)
- Hold-to-talk dictation into any app — Mac: hold Fn, double-tap Fn for hands-free; Windows: Ctrl+Win — Free — https://guide.fireflies.ai/articles/1208704416-getting-started-with-the-fireflies-desktop-app
- Unlimited, no word limit — Free — https://fireflies.ai/talk
- AI cleanup: removes filler words and false starts, adds punctuation — Free — https://fireflies.ai/talk
- Formats for the app you're in using "Screen Context" (reads text of the current app; can be turned off) — Free — https://fireflies.ai/terms/talk
- Slack: spoken names become @mentions — Free — https://fireflies.ai/talk
- 90+ languages, auto-detect or pick — Free — https://fireflies.ai/talk
- Talk pill (status, click for hands-free, move/hide) — Free — https://fireflies.ai/talk (via search summary of Talk pages)
- Local dictation history, delete single dictations or clear — Free — https://fireflies.ai/terms/talk
- Command Mode: spoken instructions to Fred; on Mac can act on selected text; uses AI credits — Free (credits) — https://guide.fireflies.ai/articles/1208704416-getting-started-with-the-fireflies-desktop-app
- Mobile: Fireflies Keyboard on iPhone ("Tap the mic on the Fireflies Keyboard"), Talk on Android — Free — https://apps.apple.com/us/app/fireflies-ai-notetaker/id6463164203, https://fireflies.ai/talk
- Admin can turn Talk off for a workspace — https://fireflies.ai/terms/talk
- Custom dictionary for Talk: "Not at launch" — https://fireflies.ai/blog/fireflies-talk-vs-wispr-flow
- Tone presets per app: "Not at launch" — https://fireflies.ai/blog/fireflies-talk-vs-wispr-flow
- Snippets: not found. Translation in dictation: not found. Local model: no (cloud).
- Terms forbid using Talk to transcribe meetings or pre-recorded audio — https://fireflies.ai/terms/talk

### Meetings
- Notetaker bot auto-joins calendar meetings (Zoom, Meet, Teams, Webex, GoToMeeting, 10+) — Free — https://fireflies.ai/pricing, https://fireflies.ai/notetaker
- Botless desktop capture ("Take Notes", system audio) for Zoom, Meet, Teams, Slack Huddles and more — Free — https://fireflies.ai/desktop
- Botless mode limits: no speaker names ("Speaker 1/2"), no audio/video saved — https://guide.fireflies.ai/articles/1208704416-getting-started-with-the-fireflies-desktop-app, https://guide.fireflies.ai/articles/9115463123-does-the-desktop-app-save-an-audio-recording
- Meeting auto-detect in apps/browsers (Meet, Zoom, Teams, Webex, Slack Huddle, WhatsApp, FaceTime, Discord, Dialpad and more) with "Take Notes" or "Invite Notetaker" — Free — same guide
- Phone calls: iPhone calls via FaceTime on Mac, Phone Link on Windows — same guide
- Chrome extension: botless Google Meet capture with live transcript — Free — https://fireflies.ai/product/chrome-extension
- Mobile app records in-person conversations — Free — https://fireflies.ai/notetaker
- Live transcript and real-time notes — Free — https://fireflies.ai/pricing
- Live Assist: floating pane with live transcript, notes, action items, AskFred answers, coaching, speaking nudges — https://fireflies.ai/live-assist, https://fireflies.ai/desktop
- "Talk to Fireflies" / "Hey Fireflies" voice questions inside live meetings — https://guide.fireflies.ai/articles/8186888414-talk-to-fireflies-in-live-meetings
- Calendar integration: upcoming meetings, reminders, per-meeting auto-join toggle, meeting prep 15 min before — Free — getting-started guide
- Consent notice in meeting chat when recording starts — https://fireflies.ai/desktop
- Speaker labels from meeting participants (bot mode); rename speakers by hand, then regenerate notes — https://fireflies.ai/notetaker, https://guide.fireflies.ai/articles/1234873612-how-to-edit-speaker-labels-in-uploaded-files
- Speaker names remembered across meetings by voice: not found.
- 100+ languages, auto-language detection; multi-language mode — Business — https://fireflies.ai/pricing
- Re-transcribe a meeting in another language (max 3 times) — https://guide.fireflies.ai/articles/1881999022-how-to-re-transcribe-a-meeting-into-a-different-language
- Recording limit per meeting: 2 h (Free/Pro), 3 h (Business), 4 h (Enterprise) — https://fireflies.ai/pricing
- Video recording 720p (Pro), 1080p (Business) — https://fireflies.ai/pricing
- File upload: MP3, MP4, WAV, M4A — Free — https://fireflies.ai/notetaker; size limits per help guide https://guide.fireflies.ai/articles/3893959957-how-to-upload-and-transcribe-audio-or-video-files-in-fireflies
- YouTube import: no native import found; only a Zapier playlist automation — https://zapier.com/apps/fireflies/integrations/youtube/255599461/upload-new-youtube-playlist-videos-as-audios-in-firefliesai
- Dialers: Aircall, RingCentral, Zoom Phone, OpenPhone, Dialpad — https://fireflies.ai/integrations
- Fireflies Clips screen recorder (free) and Fly phone recording device (first look) announced 12 Nov 2026 — https://cxotoday.com/media-coverage/fireflies-ai-evolves-from-ai-notetaker-to-ai-teammate-in-its-most-significant-expansion-to-date/

### Notes & AI
- AI summaries: overview, key decisions, action items with owners — Free limited, Pro unlimited — https://fireflies.ai/notetaker
- Custom notes (tailored summaries) — https://fireflies.ai/notetaker
- Expandable summaries: click a bullet to see what was said — Free — https://fireflies.ai/pricing
- AskFred: chat with a meeting and across meetings, documents, email, Slack — Free limited — https://fireflies.ai/pricing, https://fireflies.ai
- AI Skills: 200+ skills, run with "/" during calls — Pro — https://fireflies.ai/notetaker, https://fireflies.ai/desktop
- AI credits per seat: 20/20/30/50 — https://fireflies.ai/pricing
- Global search and search within meetings (keyword, speaker, timestamp) — Free — https://fireflies.ai/pricing
- Edit transcript, timestamped notes, playback speed 1x–3x — Free — https://fireflies.ai/pricing
- Soundbites (audio clips), comments, bookmarks — https://fireflies.ai/pricing
- Tasks / action items tracker — Pro — https://fireflies.ai/pricing
- Feed, contacts, insights — https://fireflies.ai/pricing
- Personal Assistant, Daily Brief, Meeting Prep — Pro — https://fireflies.ai/pricing
- Email Assistant (Gmail/Outlook triage, draft replies) — Pro — https://fireflies.ai/pricing
- Slack Assistant (@Fred) — https://fireflies.ai
- FredBots (scheduled recurring tasks) — https://fireflies.ai
- Voice Agents (AI takes screening/sales/support calls) — Pro — https://fireflies.ai/pricing
- Conversation intelligence: sentiment, talk time, topic trackers, question detection — Business — https://fireflies.ai/pricing
- Live translation during calls (Live Assist) — announced 12 Nov 2026 — cxotoday link above. Translating a finished transcript: not found (Fireflies blog says it does transcription, not translation: https://fireflies.ai/blog/fireflies-multi-language-transcription/).
- Fireflies Scheduler (booking links) — free, announced 12 Nov 2026 — cxotoday link above

### Integrations & export
- 240+ apps, incl. 100+ MCP connectors — https://fireflies.ai/integrations
- Video: Zoom, Google Meet, Teams, Webex, GoToMeeting, Dialpad — https://fireflies.ai/integrations
- CRM: HubSpot, Salesforce, Intercom, Odoo, folk, Sugar.ai, "25+ CRMs" — https://fireflies.ai/integrations, https://fireflies.ai
- Project management: Jira, Asana, Trello, Wrike, Todoist, Zoho Projects, Flowlu — same
- ATS: Greenhouse, Lever, Ashby, Gem, Workable, Breezy HR, Loxo — same
- Notes/docs: Notion, Word, Excel, Google Sheets, Smartsheet, Confluence — same
- Chat: Slack, WhatsApp, Telegram, email — same
- Storage: Dropbox, OneDrive, Amazon S3, Snowflake — same
- Other: Zapier, Miro, Canva, Figma, Replit, Manus, Magic Patterns, Poke — same
- Download transcript as PDF, DOCX, SRT, CSV, JSON, MD; summary as DOCX, PDF, JSON, MD; audio MP3; video MP4 — Pro — https://guide.fireflies.ai/articles/3319752033-how-to-download-transcripts-summaries-and-meeting-recordings-from-fireflies
- Password-protected share links for guests without an account (beta, Aug 2026) — https://releasebot.io/updates/firefliesai/fireflies

### Team & admin
- Team workspaces, channels (3 public on Free; private on Business), user groups — https://fireflies.ai/pricing
- Team analytics for admins — Business — https://fireflies.ai/pricing
- Rules engine (auto join/share/route) — Enterprise — https://fireflies.ai/pricing
- SSO, SCIM, audit logs API, super admin, custom data retention, private storage — Enterprise — https://fireflies.ai/pricing
- SOC 2 Type II, GDPR, ISO 42001, HIPAA/FERPA (Enterprise) — https://fireflies.ai/security
- AES-256 at rest, TLS in transit — https://fireflies.ai/security
- Enterprise installers for the desktop app — https://fireflies.ai/desktop

### Developer (API, MCP, CLI)
- GraphQL API (transcripts, summaries, upload, live join, users, AskFred) — Free with lower limits — https://fireflies.ai/api
- Webhooks (transcribed, summary ready, bot joined; signing) — https://fireflies.ai/api
- MCP server at https://api.fireflies.ai/mcp, OAuth or API key; tools for search, transcripts, summaries, sharing, soundbites, uploads (paid) — https://docs.fireflies.ai/mcp-tools/overview
- CLI: not found.

### Other
- "Fred" rebrand as AI teammate across meetings, email, Slack, tasks — https://fireflies.ai
- Bot name customisation is a paid add-on — https://fireflies.ai/pricing

## Recent changes
- 12 Nov 2026 — Fred launch: Command Mode, Clips screen recorder, Email/Slack Assistant, Knowledge Search, FredBots, Voice Agents, Scheduler, Fly device preview, 240+ integrations — https://cxotoday.com/media-coverage/fireflies-ai-evolves-from-ai-notetaker-to-ai-teammate-in-its-most-significant-expansion-to-date/
- 12 Nov 2026 — API v2.34.0: paid users upload local audio/video via AI assistants or the API — https://releasebot.io/updates/firefliesai/fireflies
- Recent (date not shown) — iOS app 0.8.0: Fireflies Talk via Fireflies Keyboard; Daily Brief, Meeting Prep, Tasks on home screen — https://apps.apple.com/us/app/fireflies-ai-notetaker/id6463164203
- 8 Oct 2026 — API v2.28.0/v2.29.0: 10x API limits for Free and Pro, pooled team limits; uploads take a meeting date — https://releasebot.io/updates/firefliesai/fireflies
- 29 Sep 2026 — Fireflies Talk dictation on Mac and Windows — https://techcrunch.com/2026/09/29/fireflies-adds-dictation-to-its-desktop-notetaking-apps/
- 28 Sep 2026 — Privacy policy and Talk terms updated — https://fireflies.ai/privacy, https://fireflies.ai/terms/talk
- 25 Aug 2026 — password-protected share links (beta) — https://releasebot.io/updates/firefliesai/fireflies
- Aug 2026 — Email Assistant added to Pro (third-party pricing tracker) — https://pricingsaas.com/companies/fireflies/diffs/2026W34
- Jun 2026 — free storage cut, per-team billing; audit logs API (third-party tracker, same URL)
- Official changelog https://fireflies.circle.so/c/fireflies-product-updates/ did not load for an automated fetch.

## What users praise / complain about
Praise:
- Accurate transcripts, easy to use, no note-taking needed (Product Hunt 4.6/5, 32 reviews) — https://www.producthunt.com/products/fireflies-ai/reviews
- Speaker identification and concise summaries (App Store 4.8/5, 5.7K ratings) — https://apps.apple.com/us/app/fireflies-ai-notetaker/id6463164203
- Good with medical/scientific jargon — same App Store page
- Strong data-privacy commitments for team use — same App Store page
- Action items, searchable transcripts, integrations work — Product Hunt page

Complaints:
- Bot joins meetings uninvited, keeps joining via calendar; seen as intrusive — https://www.inc.com/bruce-crumley/your-company-needs-rules-for-ais-recording-online-meetings-heres-why/91210137, App Store and Product Hunt pages
- Free plan thin; "pay to download their own data" — Product Hunt page
- Summary limits, storage cleanup by hand, AI credit limits — Product Hunt page, https://www.g2.com/products/fireflies-ai/reviews_and_filters
- Can't edit notes on phone/iPad, only web; login with Google/Microsoft required — App Store page
- Weaker non-English, misses context in noise; bot joins late or glitches — Product Hunt page, https://geekflare.com/software/fireflies-review/
- Reddit: no direct thread found in search; Inc. cites a Reddit MSP post about uninvited bots (link above).

## Sources
- https://fireflies.ai
- https://fireflies.ai/pricing
- https://fireflies.ai/desktop
- https://fireflies.ai/talk
- https://fireflies.ai/terms/talk
- https://fireflies.ai/notetaker
- https://fireflies.ai/live-assist
- https://fireflies.ai/product/features
- https://fireflies.ai/product/chrome-extension
- https://fireflies.ai/integrations
- https://fireflies.ai/security
- https://fireflies.ai/privacy
- https://fireflies.ai/api
- https://docs.fireflies.ai/mcp-tools/overview
- https://guide.fireflies.ai/articles/1208704416-getting-started-with-the-fireflies-desktop-app
- https://guide.fireflies.ai/articles/9115463123-does-the-desktop-app-save-an-audio-recording
- https://guide.fireflies.ai/articles/3319752033-how-to-download-transcripts-summaries-and-meeting-recordings-from-fireflies
- https://guide.fireflies.ai/articles/1881999022-how-to-re-transcribe-a-meeting-into-a-different-language (search result)
- https://guide.fireflies.ai/articles/1234873612-how-to-edit-speaker-labels-in-uploaded-files (search result)
- https://guide.fireflies.ai/articles/3893959957-how-to-upload-and-transcribe-audio-or-video-files-in-fireflies (search result)
- https://guide.fireflies.ai/articles/8186888414-talk-to-fireflies-in-live-meetings (search result)
- https://fireflies.ai/blog/fireflies-talk-vs-wispr-flow
- https://fireflies.ai/blog/fireflies-multi-language-transcription/ (search result)
- https://techcrunch.com/2026/09/29/fireflies-adds-dictation-to-its-desktop-notetaking-apps/
- https://cxotoday.com/media-coverage/fireflies-ai-evolves-from-ai-notetaker-to-ai-teammate-in-its-most-significant-expansion-to-date/
- https://releasebot.io/updates/firefliesai/fireflies
- https://pricingsaas.com/companies/fireflies/diffs/2026W34 (search result)
- https://apps.apple.com/us/app/fireflies-ai-notetaker/id6463164203
- https://www.producthunt.com/products/fireflies-ai/reviews
- https://www.inc.com/bruce-crumley/your-company-needs-rules-for-ais-recording-online-meetings-heres-why/91210137 (search result)
- https://www.g2.com/products/fireflies-ai/reviews_and_filters (search result)
- https://geekflare.com/software/fireflies-review/ (search result)
- https://zapier.com/apps/fireflies/integrations/youtube/255599461/upload-new-youtube-playlist-videos-as-audios-in-firefliesai (search result)
- https://fireflies.circle.so/c/fireflies-product-updates/ (did not load)

## Re-check 17 Dec 2026 (for sokki.org/vs/fireflies)

Task: re-check price, Free limits, data, bot, platforms and features on Fireflies' own pages for the comparison page sokki.org/vs/fireflies. Pages fetched 17 Dec 2026 (pricing page read from its raw HTML, since the rendered page hides the numbers).

**Price** (https://fireflies.ai/pricing), unchanged since 5 Dec:
- Free $0 "Free forever".
- Pro $18 per seat/month billed monthly, $10 per seat/month billed annually.
- Business $29 monthly, $19 annually ("MOST POPULAR").
- Enterprise $39 per seat/month, "ANNUAL ONLY".
- "Save up to 44%" on annual billing. Volume discounts above 50 members.

**Free plan limits** (CHANGED: the transcription limit is new or was missed on 5 Dec):
- Pricing card says "Unlimited transcription*" (with an asterisk); the comparison table says Transcript "Limited". https://fireflies.ai/pricing
- Help center: the Free plan includes "3 meeting transcriptions by default". Unlimited transcription only if Auto-join is on with "All meetings with web-conf link" AND recaps go to "Everyone on the invite": "Unlimited transcriptions apply only when both are selected." It covers bot meetings, the Chrome extension and the mobile app; desktop app and uploads not mentioned. Applies to accounts created on or after 1 Sep 2026. https://guide.fireflies.ai/articles/8632872350-unlock-unlimited-transcriptions-on-the-fireflies-free-plan, https://guide.fireflies.ai/articles/6176608577-free-tier-features
- Storage "400 mins of storage/team" (per team, not per seat). When full, new meetings "stay locked until you upgrade or free up space"; earlier ones stay accessible. https://fireflies.ai/pricing, https://guide.fireflies.ai/hc/en-us/articles/360020248558-Learn-about-transcription-credits-storage-and-rate-limits-for-meetings
- AI credits: pricing says "20 AI credits"; the Free guide says "20 one-time AI credits" on sign-up, shared by the team (CHANGED/clarified: one-time, not monthly). AI summaries "Limited", made from those credits. https://guide.fireflies.ai/articles/6176608577-free-tier-features
- Recording limit 2 h per meeting (Pro 2 h, Business 3 h, Enterprise 4 h). https://fireflies.ai/pricing
- History: no retention period stated; limited only by the 400-minute storage. Downloads of transcripts/recordings: Pro and up. https://fireflies.ai/pricing
- Pro storage 8,000 min/seat; Business and Enterprise unlimited. https://fireflies.ai/pricing

**Where the meeting goes:** cloud.
- Privacy policy (Last Updated: September 28, 2026): "We do not use personal information for AI model training"; "We do not collect, use, or sell personal data for the purpose of training large language models."; "Zero Data Retention policy for meeting content" for third-party vendors; data processed and stored "on servers located in the United States and other countries"; deleted "within 30 days" after closing the account. https://fireflies.ai/privacy
- Security page: Fireflies "does not use your meeting data to train AI models"; "our AI vendors don't retain it after processing"; AES-256 at rest, TLS in transit; SOC 2 Type II, ISO 42001; GDPR and HIPAA-ready on Enterprise with Private Storage. https://fireflies.ai/security
- Default data kept per meeting: video, audio, transcript and summary ("All four are ticked by default"); default meeting privacy "Teammates & anyone with link". https://guide.fireflies.ai/articles/7665784907-fireflies-settings-complete-overview-configuration-guide
- Botless desktop capture: help pages say it captures "audio directly from your device" and saves no audio file; they do not say in words that audio goes to Fireflies' servers (transcription and summaries are a cloud service; treat "processed in Fireflies' cloud" as inferred, not quoted). https://guide.fireflies.ai/articles/9115463123-does-the-desktop-app-save-an-audio-recording
- Talk dictation: "sends your dictation audio, the transcribed text, and the Screen Context" to Fireflies and subprocessors; no audio stored after processing; text stored on the device (effective 28 Sep 2026). https://fireflies.ai/terms/talk

**Bot in the call:**
- The default way is the Notetaker bot, invited as fred@fireflies.ai; auto-join options: "All meetings with web-conf link", "Only meetings that I own", "Only meetings with teammates", "Only when I invite fred@fireflies.ai". https://guide.fireflies.ai/articles/5074225515
- Default auto-join setting for a new account: not stated on any official page found (UNVERIFIED). The Free plan's unlimited transcription requires the "all meetings" setting, see above.
- Recap email default: "By default, this is set to Everyone on the invite." https://guide.fireflies.ai/articles/1605971414-learn-about-the-fireflies-auto-join-and-email-recap-settings
- Bot name customisation: paid add-on for Pro and Business. https://fireflies.ai/pricing
- Bot-free options: desktop app "Take Notes" ("captures the conversation on your device without adding a Fireflies bot"; speaker labels not available, Speaker 1/2; audio/video not saved) https://guide.fireflies.ai/articles/1208704416-getting-started-with-the-fireflies-desktop-app, https://fireflies.ai/desktop. Chrome extension "without the presence of a bot", presented for Google Meet, in Chrome, Brave, Edge https://fireflies.ai/product/chrome-extension. Both listed on the Free plan card ("Desktop app", "Chrome extension") https://fireflies.ai/pricing.

**Other facts:**
- Account required: yes. Pricing FAQ: "Today sign in is only possible via Google Auth or Outlook Auth"; the desktop guide also shows "Continue with Apple". https://fireflies.ai/pricing, https://guide.fireflies.ai/articles/1208704416-getting-started-with-the-fireflies-desktop-app
- Offline: not mentioned on any page checked (UNVERIFIED; it is a cloud service).
- Dictation: Fireflies Talk, "Free and unlimited on every plan", 90+ languages, desktop (Mac, Windows), iPhone (iOS 18+), Android (13+), cloud-processed. https://fireflies.ai/talk, https://fireflies.ai/terms/talk
- Notes emailed to attendees: yes, recap to everyone on the invite by default (link above).
- CRM/team: "App & CRM integrations on the premium tiers" (Pro and up); pricing table shows Integrations "All" on every tier, so plan gating of CRM is unclear (UNVERIFIED). Team workspaces, channels, Business analytics and conversation intelligence, Enterprise rules engine, SSO/SCIM. https://fireflies.ai/pricing
- Languages: "Transcription in 100+ languages" (pricing); help center table lists 115 languages incl. German; pricing FAQ: "English is the primarily language ... Spanish, French, Portuguese, Italian, and 100+ other languages in beta." Multi-language mode: Business. https://fireflies.ai/pricing, https://guide.fireflies.ai/articles/2973706448-learn-about-fireflies-supported-languages
- Platforms: web, desktop app (Mac, Windows; OS minimums not stated on today's pages), mobile app (Android, iOS), Chrome extension. Linux: no download found. https://fireflies.ai/pricing, https://fireflies.ai/desktop
- API: GraphQL API on every plan; Free 30/min and 500/day, Pro 60/min and 5,000/day, Business/Enterprise pooled. https://fireflies.ai/pricing
- MCP: official remote server https://api.fireflies.ai/mcp (OAuth or API key); uploads need a paid plan. https://docs.fireflies.ai/mcp-tools/overview
- Open source: no; no public source repository found (closed SaaS).

**Where Fireflies is clearly better than a free local app** (honest points for the page):
- Works with no install for others: notes and recaps reach every attendee by email and share link; team workspace, channels, comments, soundbites.
- Bot mode records even when you aren't in the meeting, and gets speaker names from the meeting platform.
- Video recording (720p Pro, 1080p Business) and playback.
- Mobile apps on iOS and Android; web access from any device.
- 240+ integrations incl. CRMs (HubSpot, Salesforce), project tools, Zapier; dialer integrations.
- Admin and compliance: SSO/SCIM, audit logs, SOC 2 Type II, HIPAA-ready (Enterprise).
- Conversation intelligence (talk time, sentiment, topic trackers) across a team.
- No local hardware needed: cloud models run the same on any laptop.

**Changed since 5 Dec:** Free plan transcription is capped at 3 meetings for accounts created since 1 Sep 2026 unless auto-join for all meetings and recap-to-everyone are both on; Free AI credits are 20 one-time, not monthly; Free storage confirmed per team (400 min). Prices unchanged.

**Unverified:** default auto-join setting for new accounts; explicit wording that botless desktop audio is sent to the cloud; offline use; which tier gates CRM integrations; macOS/Windows minimum versions (the 5 Dec note's macOS 12+/Windows 10+ was not re-found today).
