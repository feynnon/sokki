# Notion AI Meeting Notes

Checked 17 Dec 2026. Task: research for sokki.org/vs/notion. Vendor: Notion Labs, Inc. (help center footer). Website: https://www.notion.com/.

**Name:** Notion now calls the feature **Notion Notetaker** (pricing page, help center, release "Introducing: Notion Notetaker", https://www.notion.com/releases/2026-12-01). The help URLs still say `ai-meeting-notes`, and the help center keeps an "AI Meeting Notes" category. When it was renamed is not stated.

**In one line:** the meeting notes are part of the Notion workspace. The desktop app records the mic plus system audio, with no bot joining the call. Notion's cloud subprocessors transcribe the audio and Notion AI summarises it into a Notion page. There is no dictation into other apps.

**Platforms** (https://www.notion.com/help/ai-meeting-notes):
- Mac: yes, the desktop app 4.7.0+ on "macOS 13 or later". It captures "all sides of the conversation using your system audio and mic".
- Windows: yes, the desktop app ("you must be on the latest version").
- Linux: no desktop app found.
- Web/browser: yes, but "Only mic inputs will be transcribed. System audio won't be captured". It is meant for in-person meetings.
- iOS and Android: yes, through the Notion app. It records only "the sound your phone's microphone picks up", so the other people on a video call are not captured when you wear headphones.

**Licence:** closed source. The open-source `notion-mcp-server` on GitHub "is no longer actively maintained" (https://developers.notion.com/docs/get-started-with-mcp).

**Pricing** (https://www.notion.com/pricing; the page shows EUR by geolocation, so the USD and EUR amounts below come from the price table embedded in the same page):
- Free, $0. Notion AI Standard credits: "Limited Trial".
- Plus: $12 per seat per month billed monthly, or $10 billed yearly ($120/yr). EUR: €11.50 / €9.50. Notion AI: "Trial of Notion AI", Standard credits "Limited Trial".
- Business: $24 per seat per month billed monthly, or $20 billed yearly ($240/yr). EUR: €23.50 / €19.50. Includes 1,500 Standard and 500 Select credits per seat per month.
- Enterprise: $35 per seat per month billed monthly, or $28 billed yearly ($336/yr). EUR: €34 / €27.50. The page shows "Custom pricing". Enterprise adds "Notetaker transcript deletion" (auto-delete schedule) and zero data retention at the LLM providers.
- Which plans get Notetaker: the help page says "You must be on Notion's Business or Enterprise Plan to use Notion Notetaker", and it is "also available for eligible mobile subscriptions where Notion AI is included" (https://www.notion.com/help/ai-meeting-notes). The pricing comparison table ticks "Notetaker" on all four plans. Read together, Free and Plus get only the limited AI trial. The size of that trial in meetings or minutes is not stated: the AI FAQ says Free and Plus get "a limited number of complimentary AI responses" (https://www.notion.com/help/notion-ai-faqs).
- AI add-on: no longer sold as a plan option. The FAQ says "Notion AI is available on Business and Enterprise Plans". Extra usage is bought as Notion credits ("Admins can purchase Notion credits"). The page data still holds an "ai" add-on price ($10 monthly, $96 yearly), probably a legacy price for old subscribers (unverified).
- Product page: "already built into Notion. No extra seat to pay for" (https://www.notion.com/product/ai-meeting-notes).

**Where it runs:** in the cloud. On desktop and in the browser, "the audio file is sent directly to our sub-processors for real-time transcription. Sub-processors do not store audio." A temporary local copy stays on the device for up to 24 hours. If real-time processing fails, the audio is uploaded to Notion's servers and kept "for up to 3 days to reattempt processing". On mobile the audio is uploaded to Notion's servers, deleted right after processing, and kept up to 30 days if processing or deletion fails. Subprocessors: "Notion Notetaker engages sub-processors (OpenAI, Anthropic, Baseten Labs, X.AI, and AssemblyAI) to record the meeting, process the audio file into a transcription, and then produce insights". Retention: "By default, we retain meeting audio and transcripts for 1 day, and audio is deleted as soon as it's transcribed" (the wording is ambiguous next to the rest of the page, which keeps transcripts as part of the note). Storing audio locally is off by default; a workspace owner can opt in, and then the 10 most recent recordings stay on the device. (https://www.notion.com/help/ai-meeting-notes-security-and-privacy)
- Training: "By default, neither Notion nor our AI providers use your Customer Data to train any models." The AI providers keep data for "30 days or fewer" on Free, Plus and Business; Enterprise gets zero data retention for most models (https://www.notion.com/help/notion-ai-security-practices). The product page says: "Your meetings are never used to train AI models." A workspace owner can choose to share workspace data "with Notion to help improve Notion AI" (opt-in; https://www.notion.com/help/notion-ai-faqs).
- Offline: "Notion Notetaker is not currently supported while offline" (https://www.notion.com/help/ai-meeting-notes).

**Account required:** yes, a Notion account and workspace.

## Features

### Dictation
- No system-wide dictation found. "Voice input for Notion AI is now on desktop" (6 Apr 2026). It is for talking to Notion's Agent, not for typing into other apps — https://www.notion.com/releases/2026-04-06

### Meetings
- No bot. The desktop app captures the mic and system audio; the help pages mention no bot joining calls — https://www.notion.com/help/ai-meeting-notes
- Works with any call app: "works with every video-conferencing tool" — https://www.notion.com/releases/2026-12-01
- Call detection: on desktop, "Notion also sends you a notification to start Notion Notetaker when you join a video call", based on a process using the microphone ("Notion does not listen to the audio … to provide these notifications"). It can stop by itself when you leave the call — https://www.notion.com/help/ai-meeting-notes
- Calendar: syncs with the calendar and can start automatically; one click from Notion Calendar — https://www.notion.com/releases/2026-12-01, https://www.notion.com/help/ai-meeting-notes
- Start with `/meet` in any page, from the Meeting notes tab, or with the compose button — https://www.notion.com/help/ai-meeting-notes
- Limits: "a daily usage limit of 10 hours per user". A summary needs at least 300 transcribed characters (about 1 minute). No per-meeting maximum is stated — https://www.notion.com/help/ai-meeting-notes
- Speaker labels: "works best for virtual one-on-one meetings", limited in group, in-person, browser and mobile meetings. More reliable labels on Google Meet (Chrome extension, desktop only) and on Zoom on Mac. A note linked to a calendar event can name the other person. Remembering voices across meetings: not found — https://www.notion.com/help/ai-meeting-notes, https://www.notion.com/help/install-the-notion-notetaker-add-on
- Languages: 23 listed (Arabic, Cantonese, Chinese Simplified and Traditional, Danish, Dutch, English, Finnish, French, German, Hebrew, Indonesian, Italian, Japanese, Korean, Norwegian, Polish, Portuguese, Russian, Spanish, Swedish, Thai, Vietnamese) — https://www.notion.com/help/ai-meeting-notes
- Consent: reminder to disclose; a consent message by text, by voice playback, or said aloud; owners can enforce it workspace-wide. In Google Meet the add-on posts and pins a chat message — https://www.notion.com/help/ai-meeting-notes, https://www.notion.com/help/install-the-notion-notetaker-add-on
- VDI: may capture only the mic unless Notion's local plugin is installed — https://www.notion.com/help/install-the-notion-notetaker-add-on

### Notes & AI
- Summary with action items, written into a Notion page or a meetings database (summary, notes, transcript). Notes you type beforehand are used in the summary — https://www.notion.com/help/ai-meeting-notes
- Custom instructions; skills that run during or after meetings, up to 12 each — https://www.notion.com/help/ai-meeting-notes
- Follow-ups: a note can become a shared doc, a project plan with owners and dates, or "a follow-up drafted in your voice" — https://www.notion.com/releases/2026-12-01
- Notion Agent and workspace search over meetings and every other page — https://www.notion.com/pricing

### Sharing
- Each note has its own page permissions. "Auto-share with internal calendar event participants" covers workspace members only. People outside the company are invited as guests by name; there is no password link — https://www.notion.com/help/ai-meeting-notes-security-and-privacy, https://www.notion.com/help/ai-meeting-notes
- Notes are not sent to attendees by mail automatically: not found.

### Developer (API, MCP)
- Hosted MCP server at `https://mcp.notion.com/mcp` with OAuth; "works on every plan". MCP tokens, connected-source search and higher rate limits need Business or Enterprise — https://developers.notion.com/docs/get-started-with-mcp
- MCP tool `notion-query-meeting-notes` — https://developers.notion.com/guides/mcp/tools-faqs (from search results; page not opened)

### Admin & security
- A workspace owner can turn meeting notes off ("Enable Meeting notes for workspace"); Enterprise can auto-delete transcripts on a schedule; delete APIs — https://www.notion.com/help/ai-meeting-notes-security-and-privacy

## Where Notion is clearly better than a free local app (honest)
- The notes live in the workspace teams already use: databases, projects, tasks, comments and permissions. Meetings link to project pages.
- Team sharing with page-level access and guests; auto-sharing with internal attendees.
- One AI search and Agent across meetings, docs, and connected Slack, GitHub and others (Business+).
- Works on iOS, Android and the web as well as desktop; Notion Calendar starts notes with one click.
- Admin controls (SSO, retention, consent enforcement) for companies.
- Cloud models (OpenAI, Anthropic and others) can write better summaries than small local models, and Notion's servers do the work, not your laptop.

## Not verified
- The size of the Free and Plus trial for Notetaker in meetings or minutes.
- Whether the $10 "ai" add-on can still be bought (it is only in the page data).
- When "AI Meeting Notes" was renamed to "Notion Notetaker".
- What the "1 day" default retention means for transcripts that stay in the note.
- Speaker recognition across meetings by voice.

## Sources
- https://www.notion.com/pricing (fetched 17 Dec 2026, plan table and embedded price data)
- https://www.notion.com/product/ai-meeting-notes
- https://www.notion.com/product/notetaker
- https://www.notion.com/help/ai-meeting-notes
- https://www.notion.com/help/install-the-notion-notetaker-add-on
- https://www.notion.com/help/ai-meeting-notes-security-and-privacy
- https://www.notion.com/help/notion-ai-security-practices
- https://www.notion.com/help/notion-ai-faqs
- https://www.notion.com/releases/2026-12-01
- https://www.notion.com/releases/2026-04-06
- https://developers.notion.com/docs/get-started-with-mcp
- Tried, not readable: https://notion.notion.site/Notion-s-List-of-Subprocessors-268fa5bcfa0f46b6bc29436b21676734 (renders empty without JS)
