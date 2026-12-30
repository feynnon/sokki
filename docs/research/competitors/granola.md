# Granola

Checked 5 Dec 2026. Vendor: Granola, Inc. (footer: "Made with ♥ in Shoreditch", London). Website: https://www.granola.ai/.

**Hands-on (28 Dec 2026):** used as a normal user would (black box), see [`../competitors-hands-on-2026-12.md`](../competitors-hands-on-2026-12.md#per-app).

**One line:** Botless AI meeting notepad in the cloud: you type rough notes, Granola merges them with a live transcript into "enhanced" notes, plus chat over your meetings and (new) free voice typing.

**Platforms:** Mac yes (macOS 14.2 or later; Apple Silicon/Intel not stated by the vendor). Windows yes (Windows 10 or later). Linux no (not listed). iOS yes (iOS 18+, plus Apple Watch since 28 Jul 2026). Android yes (since 1 Jul 2026). Web partial: notes.granola.ai views and edits notes, no recording ("The web app can only view and edit notes").

**Licence:** closed source.

**Pricing** (https://www.granola.ai/pricing, monthly per user, no yearly prices shown):
- Basic, $0: unlimited meeting notes, but "Meeting history 30 days" (homepage: upgrade "to view and work with notes older than 30 days"); chat on "Auto" model only, chat searches the last 30 days; templates, shared folders, speaker tags, Slack, voice typing, all apps; MCP limited to last 30 days and no transcript tools. No follow-up emails, briefs, workspace dictionary, Notion/CRM/Zapier, API.
- Business, $14: unlimited history, chat model choice incl. "thinking" models, pre-meeting briefs, follow-up emails, workspace dictionary, Notion, Salesforce (up to 25 connections), Attio, HubSpot, Pipedrive, Zapier, MCP + API, central billing.
- Enterprise, $35: SSO/SCIM (50+ seats), admin controls, org-wide auto-deletion, training off by default, HIPAA workspaces, audit API, org-wide notice that Granola is used.

**Where it runs:** cloud for everything.
- Meeting speech: "Audio passes directly from your microphone and system audio to our transcription provider in real time" (docs); providers named on the security page: Deepgram and Assembly. Audio not stored ("Granola doesn't store the audio from meetings"); mobile caches audio temporarily.
- Summaries and chat: OpenAI and Anthropic models (security page). No local model, no own API key ("doesn't support bringing your own models").
- Dictation: cloud. Audio, dictionary and language go to its "transcription and AI providers"; dictation audio kept encrypted on the computer for 24 h for retries (setting can delete immediately).
- Storage: notes and transcripts "stored indefinitely by default" in a US AWS VPC. Optional transcript auto-deletion (1 day to 1 year).
- Training: "By default on Basic and Business plans, Granola may use anonymized data to improve our services." Opt-out per user in Settings (not yet on Android). Enterprise opted out by default. Third parties may not train on the data. SOC 2 Type 2, GDPR, DPA.

**Account required:** yes (Google or Microsoft account; Enterprise SSO).

## Features

### Dictation (Voice typing, beta, free on all plans)
- Voice typing into any app — hold fn (Mac) or Left Ctrl+Win (Windows); hands-free by double-tap or hold+Space; Esc cancels; max 20 min per dictation — Free — https://docs.granola.ai/help-center/voice-typing/intro.md, https://www.granola.ai/voice-typing
- AI cleanup — removes filler words and repeats, adds punctuation, paragraphs, lists; "never acts on your instructions" (no command mode) — Free — https://docs.granola.ai/help-center/voice-typing/intro.md
- Dictation styles per app category — Email, Work chat, Personal chat, Everything else; styles Formal, Casual, Very casual, Excited; only change capitalisation/punctuation/spacing; code editors and terminals untouched — Free — https://docs.granola.ai/help-center/voice-typing/dictation-styles.md
- Smart context — reads text from the active app (Accessibility / UI Automation) to match tone and spelling; skips password fields — Free — https://docs.granola.ai/help-center/voice-typing/dictation-history-and-privacy.md
- Dictionary — up to 300 terms, 50 chars/6 words each; auto-adds words you correct right after dictating; separate from the meeting jargon list — Free (tier not stated on page; pricing lists voice typing on Basic) — https://docs.granola.ai/help-center/voice-typing/spelling-names-and-terms.md
- Replacements (snippets) — spoken phrase expands to saved text, e.g. an email address — tier not stated — same URL
- Uses meeting context for spelling — "knows your colleagues' names and the jargon you use in meetings" — Free — https://www.granola.ai/voice-typing
- Languages — up to three system languages or Auto-detect; mixed languages kept as spoken; "It doesn't translate" — Free — https://docs.granola.ai/help-center/voice-typing/intro.md
- Mobile keyboard — iPhone: Granola keyboard with "Voice type"; Android: Granola bubble above the keyboard — Free — https://www.granola.ai/voice-typing
- Mic choice, mute other audio, sound effects — Free — https://docs.granola.ai/help-center/voice-typing/intro.md
- Dictation history — keep until deleted (default), delete after 24 h, or delete immediately; optional sync across devices — Free — https://docs.granola.ai/help-center/voice-typing/dictation-history-and-privacy.md
- Enterprise admins can turn voice typing off — Enterprise — https://docs.granola.ai/help-center/voice-typing/intro.md

### Meetings
- Botless capture of system audio + mic on desktop; works with Zoom, Meet, Teams, Slack huddles, in person — Free — https://www.granola.ai/
- Can't isolate one app: "other audio on your computer can appear in the transcript" — https://docs.granola.ai/help-center/taking-notes/transcription.md
- Meeting detection — calendar pop-up 1 min before events with 2+ attendees; mic-in-use detection prompts "Meeting/Call/Huddle detected"; user clicks to start (no silent auto-record: "never transcribes a meeting in the background unless you've opened a note") — Free — https://docs.granola.ai/help-center/taking-notes/notifications.md
- Auto-stop — after 15 min without audio, sleep, or call end — Free — https://docs.granola.ai/help-center/taking-notes/transcription.md
- Live transcript panel — pause, search, copy, delete chunks — Free — same URL
- Speaker tags — Me/Them by default; real names from display names in Meet (Chrome/extension), Zoom and Teams desktop apps, desktop only; can't split people on one shared device; not added to older transcripts; whether names are remembered across meetings not stated — Free — https://docs.granola.ai/help-center/taking-notes/speaker-attribution.md
- Mobile in-person meetings with speaker distinction; phones can't capture other apps' call audio — Free — https://docs.granola.ai/help-center/taking-notes/transcription.md
- Phone call notes — outbound calls only via Granola dialer, iOS and Android; "Granola doesn't charge for these calls" — tier not stated — https://docs.granola.ai/help-center/ios/phone-calls.md
- Apple Watch — start notes from the watch — Free (pricing lists Watch app on Basic) — https://www.granola.ai/updates
- Screen snapshots — screenshots of what others share, attached to the note; macOS 14+/Windows 11+; Enterprise needs admin enable — tier not stated — https://docs.granola.ai/help-center/taking-notes/capture-shared-screens.md
- Languages — 31 on desktop, 17 on mobile (docs); changelog 2 Sep 2026 says 32; no live translation — Free — https://docs.granola.ai/help-center/customising-granola/multi-language.md
- Jargon list for transcription (personal or workspace) — workspace dictionary Business — https://docs.granola.ai/help-center/customising-granola/customising-transcription.md, https://www.granola.ai/pricing
- Consent tools — automatic chat message in Meet/Zoom/Teams/Slack huddles, "Watermark", calendar "Heads Up" (Google/Outlook), let participants stop transcription — Free (message); org-wide notice Enterprise — https://docs.granola.ai/llms.txt, https://www.granola.ai/pricing
- Transcript auto-deletion 1 day–1 year; Enterprise also "after notes generated" — https://docs.granola.ai/help-center/consent-security-privacy/transcript-auto-deletion.md
- PII redaction — page exists, details not fetched — https://docs.granola.ai/llms.txt
- No audio/video file import: "Pre-recorded audio and video files (such as MP3 or MP4) aren't supported"; no YouTube — https://docs.granola.ai/help-center/getting-more-from-your-notes/import-transcripts-in-chat.md

### Notes & AI
- Enhanced notes — your typed notes + transcript into a summary with action items and follow-ups — Free — https://www.granola.ai/
- Templates — built-in by category, custom (private or shared to company domain), apply with `/` during or after a call — Free (pricing: "customized note templates" on Basic) — https://docs.granola.ai/help-center/taking-notes/customise-notes-with-templates.md
- Summary language — Auto or set (desktop); mobile uses majority language — Free — https://docs.granola.ai/help-center/customising-granola/multi-language.md
- Granola Chat — across all meetings, one meeting, a folder or selected meetings; file uploads; can translate quotes — Free on Auto model and last 30 days; model choice + full history Business — https://docs.granola.ai/help-center/getting-more-from-your-notes/chatting-with-your-meetings.md
- Recipes — saved prompts run with `/`, single or multiple meetings — Free (Auto model) — https://docs.granola.ai/help-center/getting-more-from-your-notes/recipes.md
- Import transcripts into chat — .vtt, .srt, .txt, .md, .docx, .pdf, up to 200,000 characters — tier not stated — https://docs.granola.ai/help-center/getting-more-from-your-notes/import-transcripts-in-chat.md
- Pre-meeting briefs — attendee info and prior discussion before external meetings — Business — https://www.granola.ai/pricing
- Follow-up emails — drafted, you send (Gmail only, undo ~10 s) — Business/trial — https://docs.granola.ai/help-center/taking-notes/follow-up-emails.md
- People and Companies — directory built from calendar attendees, enriched with photos, titles, companies — tier not stated — https://docs.granola.ai/help-center/people-and-companies.md
- Agent brief — cards on your role, priorities, relationships, glossary, refreshed overnight, readable by AI tools via MCP; after 10 meetings — Business — https://docs.granola.ai/help-center/customising-granola/agent-brief.md
- Granola Crunched — yearly recap from your notes — https://www.granola.ai/updates
- Search across notes — Free (30 days) — https://www.granola.ai/

### Integrations & export
- Slack — share links/summaries per note or auto for a folder — Free — https://docs.granola.ai/help-center/sharing/integrations/integrations-with-granola.md
- Notion — save to a Notion database — Business — same URL
- CRMs: Salesforce, Attio, HubSpot, Pipedrive, Affinity — match notes to records — Business — same URL, https://www.granola.ai/pricing
- Zapier (8,000+ apps), Webhooks — Business — same URLs
- Calendar sync — Google and Microsoft — Free — https://docs.granola.ai/help-center/getting-started/setting-up-granola-for-the-first-time.md
- Sharing — link (anyone with link or restricted), email invite, Viewer/Collaborator roles; recipients on web see notes but not transcript; notes private by default, no auto-share to attendees — Free — https://docs.granola.ai/help-center/sharing/sharing-notes.md
- Export — copy as Markdown; open draft in Gmail/Outlook; print to PDF from browser; full CSV export (notes, summaries, transcripts) emailed — Free/Business (Enterprise off by default) — https://docs.granola.ai/help-center/sharing/exporting-notes.md

### Team & admin
- Workspaces, shared Spaces & Folders, user groups, transfer notes between workspaces — Free (shared folders) — https://www.granola.ai/pricing, https://docs.granola.ai/llms.txt
- Central billing, user management — Business — https://www.granola.ai/pricing
- SSO/SCIM, usage analytics, admin controls for sharing/MCP/API/integrations, org retention, audit API, HIPAA, MDM deployment — Enterprise — same URLs

### Developer (API, MCP, CLI)
- MCP server at https://mcp.granola.ai/mcp — search/read meetings and folders on all plans (Free: last 30 days, low rate limits); transcripts and editing tools paid; clients incl. Claude, Claude Code, ChatGPT, Cursor, Gemini, Copilot — https://docs.granola.ai/help-center/sharing/integrations/mcp.md
- REST API with keys — Business/Enterprise — https://docs.granola.ai/help-center/sharing/integrations/integrations-with-granola.md
- CLI — not found.

### Other
- Referral, affiliate, student, startup and nonprofit programs — https://www.granola.ai/

## Recent changes
From https://www.granola.ai/updates:
- 1 Dec 2026 — Granola Crunched 2026 (yearly recap).
- 11 Nov 2026 — Agent brief for AI agents.
- 2 Sep 2026 — 32 languages.
- 28 Jul 2026 — Apple Watch app.
- 1 Jul 2026 — Android app.
- Voice typing marked "New" on the homepage; launch date not in the changelog fetch.
- 20 May 2026 (just outside the window) — briefs when you join a meeting.

## What users praise / complain about
Praise:
- Product Hunt: 4.8/5 from 60 reviews; summaries, accurate notes, action items — https://www.producthunt.com/products/granola/reviews
- No bot: "no awkward bot joining the call — it just works quietly in the background" — same URL
- Mixing your own typed notes with the transcript — same URL
- App Store (iPhone): 5.0 from 15K ratings; "The transcription quality is genuinely impressive" — https://apps.apple.com/us/app/id6739429409
- Chat over past meetings — same URL

Complaints:
- Speaker attribution: "Speaker attribution on a four person call is still a coin flip"; tagged 4 times — https://www.producthunt.com/products/granola/reviews, https://www.producthunt.com/products/granola/reviews?rating=2
- Summaries too short: "I usually need to ask it to write more detailed summary notes" — https://www.producthunt.com/products/granola/reviews
- Free plan copy/export loses formatting, "a massive unreadable block of text" — https://apps.apple.com/us/app/id6739429409
- Phone feature: laggy UI, notes for unanswered calls, number instead of contact name — same URL
- Setup/account issues and hard-to-reach support (2 tags each); project-management integrations missing — https://www.producthunt.com/products/granola/reviews?rating=2

Reddit: no direct thread found by search on 5 Dec 2026 (only competitor blogs summarising Reddit, not used).

## Sources
- https://www.granola.ai/
- https://www.granola.ai/pricing
- https://www.granola.ai/security
- https://www.granola.ai/voice-typing
- https://www.granola.ai/updates
- https://docs.granola.ai/llms.txt
- https://docs.granola.ai/help-center/voice-typing/intro.md
- https://docs.granola.ai/help-center/voice-typing/dictation-styles.md
- https://docs.granola.ai/help-center/voice-typing/spelling-names-and-terms.md
- https://docs.granola.ai/help-center/voice-typing/dictation-history-and-privacy.md
- https://docs.granola.ai/help-center/taking-notes/transcription.md
- https://docs.granola.ai/help-center/taking-notes/speaker-attribution.md
- https://docs.granola.ai/help-center/taking-notes/notifications.md
- https://docs.granola.ai/help-center/taking-notes/follow-up-emails.md
- https://docs.granola.ai/help-center/taking-notes/capture-shared-screens.md
- https://docs.granola.ai/help-center/taking-notes/customise-notes-with-templates.md
- https://docs.granola.ai/help-center/sharing/exporting-notes.md
- https://docs.granola.ai/help-center/sharing/sharing-notes.md
- https://docs.granola.ai/help-center/sharing/integrations/integrations-with-granola.md
- https://docs.granola.ai/help-center/sharing/integrations/mcp.md
- https://docs.granola.ai/help-center/consent-security-privacy/model-training.md
- https://docs.granola.ai/help-center/consent-security-privacy/transcript-auto-deletion.md
- https://docs.granola.ai/help-center/getting-more-from-your-notes/chatting-with-your-meetings.md
- https://docs.granola.ai/help-center/getting-more-from-your-notes/recipes.md
- https://docs.granola.ai/help-center/getting-more-from-your-notes/import-transcripts-in-chat.md
- https://docs.granola.ai/help-center/customising-granola/multi-language.md
- https://docs.granola.ai/help-center/customising-granola/agent-brief.md
- https://docs.granola.ai/help-center/people-and-companies.md
- https://docs.granola.ai/help-center/getting-started/setting-up-granola-for-the-first-time.md
- https://docs.granola.ai/help-center/troubleshooting/increased-file-limits.md
- https://docs.granola.ai/help-center/ios/phone-calls.md
- https://www.producthunt.com/products/granola/reviews
- https://www.producthunt.com/products/granola/reviews?rating=2
- https://apps.apple.com/us/app/id6739429409
