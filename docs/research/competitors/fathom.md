# Fathom

Checked 5 Dec 2026. Vendor: Fathom Video Inc. (App Store seller name). Acquired by Superhuman, announced 14 Sep 2026 (https://blog.superhuman.com/superhuman-acquires-fathom/); the post does not say whether Fathom stays a standalone product. Country: the privacy policy says the service is "hosted in the United States"; headquarters not stated on the pages fetched. Website: https://www.fathom.ai/.

**One line:** cloud AI meeting notetaker that records Zoom, Google Meet, Teams and Slack Huddles with a bot or (Mac, beta) without one, then writes summaries, action items and answers questions across meetings. No dictation.

**Platforms:**
- Mac: yes, desktop app. Bot-free capture needs macOS 14.2+ (https://www.fathom.ai/features/bot-free-capture). The App Store listing says the Mac version needs macOS 15.6+ and an Apple M1 or later (https://apps.apple.com/us/app/fathom-ai-notetaker/id6751613402). Intel: not confirmed.
- Windows: partial. Desktop app exists (EXE and MSI installers, https://help.fathom.video/en/articles/449088). Fathom 3.0 (bot-free, new app) is "being tested with a limited number of Windows users"; bot-free on Windows is "a limited Microsoft Teams alpha" (https://help.fathom.video/en/articles/11577345). The What's new page lists the full PC experience under "Coming soon" (https://www.fathom.ai/whats-new).
- Linux: not found.
- iOS: yes, since Oct 2026, for in-person conversations; virtual meeting capture "remains desktop-based" (App Store listing; release notes https://help.fathom.video/en/articles/6220097). Requires iOS 18.6+.
- Android: not found.
- Web: yes, a web app for calls (release notes July 2026 mention "the web and desktop apps"). The bot can join calls regardless of the user's OS.

**Licence:** closed source.

**Pricing** (https://www.fathom.ai/pricing, https://help.fathom.video/en/articles/5290881):
- Free, $0: unlimited recordings, transcription and storage; bot-free (beta) or bot capture; instant AI summaries; clips, playlists, search. Limits: 15+ prebuilt templates only for the first 5 calls each month, then only the General/Enhanced template; no AI action items; no AI follow-up emails; Ask Fathom "limited use"; MCP access 30 days; CRM sync up to 3 users per email domain.
- Premium, $20/user/month monthly or $16 yearly: everything unlimited for one person; advanced summaries, action items, follow-up emails, meeting assistant, MCP; custom bot name on Zoom.
- Team, $19/user/month or $15 yearly, minimum 2 users: shared workspace (folders, comments, mentions, playlists), trackers, team-wide search and Ask Fathom, HIPAA with standard BAA, unlimited MCP users.
- Business, $34/user/month or $25 yearly, minimum 2 users: unlimited CRM users, CRM field sync, Deal View, coaching metrics, AI scorecards, custom summaries.
- Enterprise, about $35/user/month, annual only (the page also shows $34; label unclear): Launch Assist, custom-built summaries, SSO/SCIM, custom data retention, custom BAA, dedicated success manager.

**Where it runs:** cloud for everything. Recording, transcription and summaries are processed on Fathom's servers (hosted in the US). The desktop app only captures. Subprocessors for speech and AI are not named in the privacy policy.
Data training: "de-identified data created from Meeting Content Information" may train Fathom's in-house models "depending on account settings"; "You can opt out from this use of your data in your account settings." Third parties (OpenAI, Anthropic, Google named as examples) are not allowed to train on it. Retention: "as long as necessary"; custom retention only on Enterprise. (https://www.fathom.ai/privacy, last updated 16 Aug 2026)

**Account required:** yes. Bot-free capture needs "a licensed Fathom user" in the meeting (https://www.fathom.ai/features/bot-free-capture).

## Features

### Dictation
- None found. Fathom does not offer dictation or a keyboard.

### Meetings
- Meeting bot — Fathom Notetaker joins Zoom, Meet, Teams, Slack Huddles; can "get stuck waiting for admission" in Zoom waiting rooms — Free — https://help.fathom.video/en/articles/448704
- Bot-free capture (beta) — Mac desktop app records Zoom, Google Meet, Slack Huddles without a bot; Teams "coming soon"; Windows "coming soon" — Free — https://www.fathom.ai/features/bot-free-capture
- Capture modes per meeting — Bot Video, bot-free Video, Audio + transcript, Transcript only; set a default, change per meeting from the tray — Free — https://help.fathom.video/en/articles/11577345
- Bot-free video — Zoom (June 2026, beta), Google Meet on Mac (Oct 2026, needs Chrome extension) — Free — https://help.fathom.video/en/articles/6220097
- Meeting detection — desktop app shows a "Capture Meeting" prompt when a meeting is detected; "Capture Now" to start — Free — https://help.fathom.video/en/articles/449088
- Auto-capture rules — all, external only, internal only, or none; admins set defaults per External/Internal/Unscheduled (Aug 2026) — Free / Team admin — https://help.fathom.video/en/articles/449088, https://help.fathom.video/en/articles/6220097
- Slack Huddle auto-capture preference (June 2026) — Free — https://help.fathom.video/en/articles/6220097
- Calendar — upcoming-meeting toolbar notifications, "Join Meeting" notifications; meeting titles match calendar event titles (Mar 2026) — Free — https://help.fathom.video/en/articles/449088, https://help.fathom.video/en/articles/6220097
- Start-or-cancel prompt after 10 s of waiting (Apr 2026) — https://help.fathom.video/en/articles/6220097
- Recording notice — chat message, email to external attendees, or both; at least one stays on; admins can enforce the chat message and edit its wording — Free / Team admin — https://help.fathom.video/en/articles/11577345, https://www.fathom.ai/features/bot-free-capture
- Hide app during screen sharing — https://help.fathom.video/en/articles/449088
- macOS toolbar recording indicator (May 2026) — https://help.fathom.video/en/articles/6220097
- Speaker attribution — also in bot-free recordings — Free — https://www.fathom.ai/features/bot-free-capture
- Remembering speaker voices across meetings — not found.
- Live summary — updates during the call (Fathom 3.0) — Free — https://help.fathom.video/en/articles/11577345
- Live transcript during the call — not found.
- Scratch pad — private notes during the call, @mention teammates or external contacts by email — https://help.fathom.video/en/articles/11577345
- In-person meetings — iOS app; start from Control Center or the Action Button (iOS 1.0.4) — Free — https://apps.apple.com/us/app/fathom-ai-notetaker/id6751613402
- Languages — transcripts in 38 languages; Fathom 3.0 eligible in 20 languages — Free — https://help.fathom.video/en/articles/296192, https://help.fathom.video/en/articles/11577345
- Custom bot name (Zoom only) and recording-banner control — Premium — https://help.fathom.video/en/articles/5290881
- Admins can block bot-free capture org-wide (Aug 2026) — Team — https://help.fathom.video/en/articles/6220097

### Notes & AI
- Instant AI summary after the call — Free — https://www.fathom.ai/pricing
- Templates — 15+ prebuilt; Free only for the first 5 calls a month — Free (limited) / Premium — https://help.fathom.video/en/articles/5290881
- Customizable summaries — Premium; custom org summaries on Business/Enterprise — https://www.fathom.ai/pricing
- Summary translation — summaries in 7 languages (German, Portuguese, Spanish, Dutch, English, French, Italian); default summary language setting (Sep 2026) — Premium/Team — https://help.fathom.video/en/articles/296192, https://help.fathom.video/en/articles/6220097
- AI action items — Premium — https://help.fathom.video/en/articles/5290881
- AI follow-up emails — Premium — https://help.fathom.video/en/articles/5290881
- Ask Fathom — chat across all meetings with citations to transcript moments; keyword search over titles, participants, transcripts (Oct 2026) — Free (limited) / Premium — https://www.fathom.ai/product, https://help.fathom.video/en/articles/6220097
- Search across calls — Free — https://www.fathom.ai/pricing
- Clips, highlights, playlists — Free — https://www.fathom.ai/pricing, https://www.fathom.ai/
- Trackers — flag topics automatically — Team — https://www.fathom.ai/pricing
- Insights and alerts — patterns, risks, sentiment; alerts for people who missed the call — https://www.fathom.ai/
- Coaching metrics, AI scorecards — Business — https://www.fathom.ai/pricing
- Deal View — all calls on a deal — Business — https://www.fathom.ai/pricing
- Short summaries in desktop "My Meetings" (June 2026) — https://help.fathom.video/en/articles/6220097

### Integrations & export
- CRM — HubSpot, Salesforce, Close (help center), Planhat, Zero, Pylon; CRM field sync on Business; install from HubSpot marketplace (Nov 2026) — https://www.fathom.ai/integrations, https://help.fathom.video/en/articles/5290881
- Slack, Notion, Asana, Glean, Superhuman Go — https://www.fathom.ai/integrations
- Automation — Zapier, Make, Dust, Composio, Maton, Attive — https://www.fathom.ai/integrations
- Bulk transcript export as ZIP via TranscriptExporter (third-party listing) — https://www.fathom.ai/integrations
- Recording download via the API (July 2026) — https://help.fathom.video/en/articles/6220097
- Other export formats (SRT, DOCX, PDF) — not found.

### Team & admin
- Shared workspace with folders, comments, mentions — Team — https://www.fathom.ai/pricing
- Admin access to any meeting (off by default), Auto-Join Workspace team selection (Oct 2026); permissions on invite (Nov 2026) — Team — https://help.fathom.video/en/articles/6220097
- HIPAA (BAA), SOC 2 Type II, GDPR; SSO/SCIM on Enterprise — https://www.fathom.ai/, https://www.fathom.ai/pricing
- Windows MSI for org-wide deployment; no Mac deployment package; auto-updates can't be turned off — https://help.fathom.video/en/articles/449088

### Developer (API, MCP, CLI)
- Public API — read access to meetings, highlights, meeting types, `shared_with`, `meeting_url`, webhooks with test payload (June–July 2026) — https://help.fathom.video/en/articles/6220097
- MCP server — `https://api.fathom.ai/mcp`, setup guides for ChatGPT, Claude, Claude Code — Free 30 days / Premium unlimited — https://developers.fathom.ai/mcp-docs, https://help.fathom.video/en/articles/5290881
- CLI — not found.

### Other
- Points and Rewards Hub for usage and referrals (Nov 2026) — https://help.fathom.video/en/articles/6220097

## Recent changes
From https://help.fathom.video/en/articles/6220097 (fetched 5 Dec 2026):
- Nov 2026: permissions when inviting team members; Points and Rewards Hub; install from HubSpot App Marketplace.
- Oct 2026: bot-free video on Google Meet for Mac; admins can access any meeting; Auto-Join Workspace team selection; Ask Fathom keyword search; Fathom 3.0 for 19 more languages; iOS app on the App Store.
- Sep 2026: admins can enforce the consent chat message for bot-free meetings; default summary language. Superhuman acquisition announced 14 Sep (https://blog.superhuman.com/superhuman-acquires-fathom/).
- Aug 2026: admin defaults for auto-capture and visibility; admins can block bot-free capture.
- Jul 2026: recording downloads in the API; CRM deal association on calls.
- Jun 2026: Slack Huddle auto-capture; API webhooks test, `shared_with`, `meeting_url`, highlights, meeting types; Ask Fathom and short summaries in the desktop app; botless Zoom video for beta users.
- Earlier: Apr 2026 Fathom 3.0 with bot-free capture and live summaries (TechCrunch, https://techcrunch.com/2026/04/15/fathom-adds-a-bot-less-meeting-mode-in-a-bid-to-take-on-granola/).

## What users praise / complain about
Reddit could not be fetched (blocked) and searches returned no Reddit threads: not found.

Praise:
- Free plan: "The free plan is genuinely generous (rare these days)." Product Hunt, 5.0 from 316 reviews — https://www.producthunt.com/products/fathom/reviews
- "Fathom just works - it captures every meeting, transcribes accurately, and gets out of my way." — https://www.producthunt.com/products/fathom/reviews
- Ask Fathom called "one of the most impressive features" — https://www.producthunt.com/products/fathom/reviews
- iOS app: 4.6 from 20 ratings; "records, transcribes, and creates viable and important action items" — https://apps.apple.com/us/app/fathom-ai-notetaker/id6751613402

Complaints:
- Bot joining and connection problems — https://www.producthunt.com/products/fathom/reviews; bot can get stuck in Zoom waiting rooms — https://help.fathom.video/en/articles/448704
- Search: "regularly unable to find the calls where something was mentioned" — https://www.producthunt.com/products/fathom/reviews
- Free plan too limited for some ("if they had made the Free plan more indispensable…") — https://www.producthunt.com/products/fathom/reviews
- Interface "a little clunky", hard for teams — https://www.producthunt.com/products/fathom/reviews
- Hard to stop or remove the notetaker; several attendees each bring their own Fathom bot (Capterra and G2 quotes seen only in search snippets; pages returned 403) — https://www.capterra.com/p/276054/Fathom/reviews/, https://www.g2.com/products/fathom-video

## Sources
- https://www.fathom.ai/
- https://www.fathom.ai/pricing
- https://www.fathom.ai/product
- https://www.fathom.ai/features/bot-free-capture
- https://www.fathom.ai/whats-new
- https://www.fathom.ai/integrations
- https://www.fathom.ai/privacy
- https://help.fathom.video/en/articles/6220097 (release notes)
- https://help.fathom.video/en/articles/449088 (desktop app)
- https://help.fathom.video/en/articles/11577345 (Fathom 3.0 upgrade)
- https://help.fathom.video/en/articles/5290881 (Free vs Premium)
- https://help.fathom.video/en/articles/296192 (languages)
- https://help.fathom.video/en/articles/448704 (Zoom configuration)
- https://developers.fathom.ai/mcp-docs
- https://apps.apple.com/us/app/fathom-ai-notetaker/id6751613402
- https://www.producthunt.com/products/fathom/reviews
- https://techcrunch.com/2026/04/15/fathom-adds-a-bot-less-meeting-mode-in-a-bid-to-take-on-granola/
- https://blog.superhuman.com/superhuman-acquires-fathom/
- Tried, blocked: https://www.g2.com/products/fathom-video/reviews (403), https://www.capterra.com/p/276054/Fathom/reviews/ (403), reddit.com (not fetchable)

## Re-check 17 Dec 2026 (for sokki.org/vs/fathom)

Task: re-verify price, Free limits, data flow, bot, platforms and features on Fathom's own pages for the comparison page sokki.org/vs/fathom. All pages fetched 17 Dec 2026.

**Price** (https://www.fathom.ai/pricing), per user per month, monthly / billed yearly:
- Free $0, "Free forever". Premium $20 / $16. Team $19 / $15, min. 2 users. Business $34 / $25, min. 2 users. Enterprise $35, "Annual only" (page also shows $34; label still garbled). Annual "saves 25%+". Unchanged since 5 Dec.

**Free plan limits** (https://help.fathom.video/en/articles/5290881, https://www.fathom.ai/pricing):
- "Unlimited recordings + transcriptions"; unlimited storage (no history limit stated) on Free and Premium alike.
- AI summaries on every call, but the 15+ prebuilt templates only "for your first 5 calls each month"; no monthly cap on summaries themselves is stated.
- AI action items and AI follow-up emails: Premium only.
- Ask Fathom about one call: first 5 calls each month; account-wide Ask Fathom listed on Free without a stated limit.
- MCP on Free: first 5 users per company work domain unlimited, others and personal emails a 30-day trial (changed wording vs 5 Dec, which said "30 days").
- CRM sync: up to 3 users per email domain on Free and Premium.

**Where the meeting goes:**
- "All Fathom data is stored in the United States" (https://help.fathom.video/en/articles/296512); "Our Service are hosted in the United States" (https://www.fathom.ai/privacy, last updated 16 Aug 2026).
- NEW: Trust Center names subprocessors handling meeting content: Google Cloud Platform (primary cloud), Anthropic, OpenAI, ElevenLabs (labelled "AI provider"), all USA, all marked as barred from training on customer data; a "View all" list was not readable (https://trust.fathom.video). Which provider transcribes vs summarises is not stated.
- Training: help center answers "No!" to training on customer data, but says Fathom uses "de-identified customer data to improve the accuracy of our proprietary AI models"; opt out "anytime" in My Settings, Team Edition admins can opt out all users (https://help.fathom.video/en/articles/296512). Privacy policy: de-identified data from meeting content may train in-house models "depending on account settings"; "You can opt out from this use of your data in your account settings" (https://www.fathom.ai/privacy). So: on by default for in-house models, opt-out.
- Certifications: SOC 2 Type II, HIPAA, GDPR, CCPA (https://trust.fathom.video).

**Bot in the call:**
- Bot (Fathom Notetaker) or bot-free capture, chosen per user; bot-free "is in beta and available on every Fathom plan, including Free" (https://www.fathom.ai/features/bot-free-capture).
- Default mode: not stated on any page fetched (desktop help: the default is a user setting: Video (bot-free), Audio, Transcript or Bot Video; if bot-free video is unavailable, a setting decides bot vs audio-only, https://help.fathom.video/en/articles/449088). Unverified which is the factory default.
- Mac: bot-free on macOS 14.2+ for Zoom (desktop client), Google Meet (Chrome extension), Slack Huddles (https://www.fathom.ai/features/bot-free-capture). Teams: feature page still says "coming soon", but the 3.0 article says new users can record bot-free on Zoom, Meet and Teams (https://help.fathom.video/en/articles/11577345).
- CHANGED: Windows bot-free is now live for new sign-ups (Dec 2026 release note): Zoom, Meet, Teams; needs Windows 11, browser set to English, Chrome extension (https://help.fathom.video/en/articles/6220097). 3.0 article: Windows "Limited early access" (https://help.fathom.video/en/articles/11577345). Feature page still says "Windows support is coming soon" (stale).
- A licensed Fathom user must be in the meeting; Fathom can post a chat notice and/or email external attendees; at least one notice required (https://www.fathom.ai/features/bot-free-capture, https://help.fathom.video/en/articles/11577345).

**Other facts:**
- Account: required (licensed user, above).
- Offline: not addressed anywhere; all processing is in Fathom's cloud, so effectively no. Unverified as an explicit statement.
- Dictation: none found.
- Notes emailed to attendees: yes, recap emails; NEW Dec 2026: one recap per meeting when several attendees record (https://help.fathom.video/en/articles/6220097). AI follow-up emails are Premium (https://help.fathom.video/en/articles/5290881).
- CRM/team: HubSpot, Salesforce etc.; Team shared workspace, trackers, HIPAA BAA; Business CRM field sync, Deal View, AI scorecards; Enterprise SSO/SCIM, custom retention (https://www.fathom.ai/pricing).
- Languages: transcripts in 38 languages; summaries auto-translated for Spanish, Portuguese, German, French, Italian, Dutch (https://help.fathom.video/en/articles/296192); Fathom 3.0 (bot-free) on Mac in 20 languages, new users must have English browser language (https://help.fathom.video/en/articles/11577345).
- Platforms: Mac and Windows desktop app (https://help.fathom.video/en/articles/449088), web app, iOS app available (virtual and in-person per https://www.fathom.ai/ios-app). Android: no official app found (no Google Play listing; not mentioned on Fathom pages). Linux: not found.
- MCP: `https://api.fathom.ai/mcp`, ChatGPT, Claude, Claude Code, any MCP client (https://developers.fathom.ai/mcp-docs). Public API with webhooks: per release notes Jun–Jul 2026, not re-checked today.
- Open source: no (closed source; no repo found).

**Where Fathom is clearly better than a free local app:**
- Nothing to install or run on the computer for the bot path; the bot works from any OS, also when the laptop is closed or the person isn't in the call.
- Team features: shared workspace, comments, admin controls, CRM field sync, coaching scorecards, deal view.
- Video recording, clips and playlists to share with colleagues.
- iOS app for in-person meetings, synced with the desktop.
- Formal compliance: SOC 2 Type II, HIPAA BAA, SSO/SCIM on Enterprise.
- Generous Free plan with unlimited cloud storage and recordings.
- Large hosted models (Anthropic, OpenAI) for summaries; no local hardware limits.

**Changed since 5 Dec:** Windows bot-free released for new sign-ups (Dec 2026); Teams bot-free for new users per 3.0 article; one recap email per meeting; Trust Center subprocessor names now known (GCP, Anthropic, OpenAI, ElevenLabs); MCP free-tier wording (5 users per work domain unlimited, else 30-day trial); iOS page now presents both virtual and in-person use. Prices unchanged.

**Unverified:** factory default capture mode (bot vs bot-free); which AI provider transcribes; full subprocessor list ("View all" not readable); explicit offline statement; public REST API status today; Intel Mac support.
