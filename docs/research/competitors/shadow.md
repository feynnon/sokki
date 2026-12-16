# Shadow (shadow.do)
Checked 16 Dec 2026. Vendor: Taper Labs, Inc. (maker Jay Song, "ex-Samsung Ventures"; pre-seed $500k per its Product Hunt profile; data "stored and/or processed in United States and South Korea"; country of incorporation not stated). Website: https://www.shadow.do. Docs: https://www.shadow.do/help. Raw page text from this check is not kept (vendor pages; re-fetch from the sitemap).

**Task (16 Dec 2026):** a Handy user named shadow.do as strong at speaker identification, "fully local"; Robin asked the same day: "add it in the competitor overview. Look into its features, anything to learn for us?" The findings for Sokki are in the release manager's report and in `../competitors-2026-12.md`.

**Not to confuse:** "Shadow 2.0" on Product Hunt (shadowlabs.ai, May 2026) is another product; some directories mix them up.

**One line:** a bot-free Mac meeting recorder: transcription, speaker separation and voice matching on the Mac, notes, Ask and Skills through cloud LLMs (OpenAI, Google, Anthropic), everything written as a Markdown vault that works as an Obsidian vault and that agents read directly.

**Platforms:** Mac only (Apple silicon, macOS 14.2+). Windows and "other devices": waitlist (https://www.shadow.do/download). No iOS, Android, Linux or web app.

**Licence:** closed.

**Pricing** (https://www.shadow.do/pricing):
- Free, "forever": unlimited recording, transcription and Smart Screenshots, no history limit.
- Plus $12/month or $8/month yearly: AI meeting notes, Meeting Skills, Action Skills (voice typing), Ask/chat. Every download gets 2 weeks of Plus, no card.
- Terms: accounts above 5× the average paid customer's usage may be rate-limited; no refunds (https://www.shadow.do/legal/terms-of-service).

**Where it runs:** capture, transcription (model "that matches the languages you speak", picked at setup; which model is not named), diarization, voice records and the vault on the Mac; "Audio never leaves your device". Skills, Ask, automatic titles, attendee name matching, Share to Web and webhooks send transcripts, screenshots, notes and calendar context "via our servers" to OpenAI, Google and Anthropic ("not limited to"). No local LLM, no own API key (https://www.shadow.do/help/privacy-and-data, https://www.shadow.do/action). Analytics: Sentry, PostHog, Google Analytics, Microsoft Clarity (privacy policy, updated 12 Sep 2026).

**Account required:** yes. Setup starts with "Sign in with the link sent to your email" (https://www.shadow.do/help/quick-start); terms: "To use our Service, you need to create an Account." The app wasn't installed for this check.

## Features

### Meetings
- Bot-free capture, mic + system audio; Autopilot: Enabled / Ask Me (20 s prompt) / Disabled; stops 5 s after the meeting ends; Ctrl+Shift+S by hand — Free — https://www.shadow.do/help/capture-a-meeting
- Apps: Zoom, Teams (new), Webex, GoTo, Lark, Slack huddle, Discord as Mac apps; Meet in Chrome, Safari, Edge, Firefox, Brave, Dia; Zoom and Teams also in Chrome — same page
- In-person mode (mic only); since v1.3 everything on the own mic counts as "you", so in-person meetings must be marked by hand — https://www.shadow.do/blog/shadow-is-now-your-live-meeting-sidekick (15 Sep 2025)
- Echo cancellation (optional), preferred mic; no longer changes the system input — v2.5, https://www.shadow.do/blog/v2-5-speaker-1-has-a-name-now (1 Dec 2026)
- Keeps recording when the Mac is busy and transcribes later; a new meeting can start while the last one processes — https://www.shadow.do/help/quick-start
- Smart Screenshots: the meeting window each time its content changes, or a whole screen (v2.5); manual shot Ctrl+Shift+X; alert when the source is hidden — Free — https://www.shadow.do/help/smart-screenshots
- Languages: "around 100, works best in English" — home page FAQ
- Calendar: Google only; next event in the menu bar, a notice 1 min before with a join button — https://www.shadow.do/blog/v1-8-see-your-next-meeting----right-in-the-menu-bar (13 Jan 2026)

### Speakers
- Diarization on the Mac; a speaker is "only a meeting-local voice group … not automatically a verified person" — https://www.shadow.do/help/review-a-meeting
- **Names from the meeting app** (beta, on by default, free): reads who Zoom, Teams, Meet (Chrome/Safari) or Slack shows as speaking, through Accessibility; names appear live, also in 1:1 calls. Limits: the meeting window must be visible; Zoom and Teams in a browser aren't read; when one person is split into several voices, only the largest gets the name — v2.5 post; https://www.shadow.do/help/calendar-and-settings
- **Match names to attendees** (beta, Plus, cloud): an LLM matches a name the app shows ("Bob") to a calendar attendee; only names and emails are sent — https://www.shadow.do/help/privacy-and-data
- **Voice memory:** learned from "clear solo stretches" once the user assigns a speaker to a person. In later meetings it compares **only with that meeting's attendees** and leaves a speaker unassigned when unsure. Old recordings aren't reprocessed. Voice records stay on the Mac, outside the vault; switch "Recognize speakers from past meetings" — https://www.shadow.do/help/review-a-meeting
- "Me" is the own mic, and the person whose email matches the account; v2.5 fixed "Me" turning into "Speaker 1" on headset calls — https://www.shadow.do/help/vault-and-local-files
- Corrections: rename or assign by hand, "Shadow keeps your choice"; renaming a person updates every meeting they attended; deleting a person turns their speakers back into "Speaker N" everywhere — same pages
- No enrolment step for the own voice found.

### Notes and AI
- Meeting Skills: editable prompts (notes, outline, action items, follow-up mail, BANT, custom), by hand or automatically at the end — Plus — https://www.shadow.do/help/meeting-skills
- Ask about one meeting, with its screenshots and @-references, last 30 messages of context; live in-meeting assistant since v1.3 — Plus — https://www.shadow.do/help/review-a-meeting. Chat across all meetings: not documented (a reviewer asked for it).
- Automatic titles (cloud, can be turned off).

### Storage and agents
- Vault: `Meetings/<yyyy>/<mm>/<date title>/` with a title page (frontmatter), `Transcript.md`, Skill results, `Notes.md`, screenshots, audio; `People/<name> (<email>).md`. Edits made in Obsidian sync back; conflicts go to `Unsynced Files/` — https://www.shadow.do/help/vault-and-local-files, https://www.shadow.do/obsidian
- `SHADOW.md` at the vault root tells agents (Claude Code, Codex, OpenClaw) how the vault is laid out: "No connector or API key" — https://www.shadow.do/agents, https://www.shadow.do/blog/give-claude-code-and-codex-your-meeting-history (28 Oct 2026)
- No MCP server, connector, API or CLI: "does not offer an MCP server or connector" — https://www.shadow.do/llms.txt
- No sync of its own; several Macs share a vault through iCloud Drive or Google Drive — https://www.shadow.do/help/move-to-a-new-mac
- Retention: audio and screenshots each "Forever" by default; expiry removes media only — https://www.shadow.do/help/privacy-and-data

### Dictation and other
- Action Skills: Voice Typing on Fn (local transcription, then LLM cleanup), Quick Reply, Refine Text, custom skills with voice, screen and selected text; paste at the cursor or an overlay; Quick Access on double Ctrl — Plus — https://www.shadow.do/help/action-skills. Not available while a meeting records.
- No personal dictionary or snippets, by its own account — https://www.shadow.do/blog/best-voice-typing-apps-for-mac-2026 (20 May 2026)
- Webhooks for Skill results (Zapier, n8n, Make named); no native Slack, Notion or CRM — home page, v1.7
- People pages (app and vault); Share to Web (privacy policy; no help page); menu-bar mode (v1.6, 11 Nov 2025)
- Permissions: Microphone, System Audio, Screen Recording, Accessibility, all required to continue setup — https://www.shadow.do/help/permissions

## Users
Product Hunt: 4.92 from 24 reviews (https://www.producthunt.com/products/shadow-4/reviews); launches 15 Jul 2024, 18 Dec 2025, 18 May 2026.
- Praise: runs quietly without a bot, reliable auto-start, Obsidian export, multilingual, responsive founder.
- Complaints: speaker attribution "could stand to be more accurate" (several reviewers, before v2.5), transcription "sometimes somehow inaccurate", heavy on resources (since improved), Mac only, "very un-Mac-like", which LLM sees the data (https://www.producthunt.com/p/shadow-4/shadow-31c74aaf-0bb8-4c84-b7be-374058fc4ebe).
- eesel review (8 Jul 2026, a competitor): occasional lag, opinionated Mac-only design — https://www.eesel.ai/blog/shadow-review
- No Reddit, HN or X threads found. No review of v2.5's speaker names yet.

## Recent changes
From https://www.shadow.do/blog (there are no posts for v1.9–v2.4):
- 1 Dec 2026, v2.5 "Speaker 1 Has a Name Now": names from the meeting app, attendee matching, echo cancellation, whole-screen screenshots.
- 28 Oct 2026: vault for Claude Code and Codex (`SHADOW.md`).
- 13 Jan 2026, v1.8: next meeting in the menu bar.
- 16 Dec 2025, v1.7: auto-detected screenshots, all-new Skills, Ask about what you saw.
- 11 Nov 2025, v1.6: menu-bar mode. 16 Sep 2025, v1.4: Smart Screenshots. 15 Sep 2025, v1.3: live sidekick. 2 Jun 2025: Shadow 1.0.

## Not verified
Transcription and diarization models; country of incorporation; whether anything works without an account; Share to Web and in-app search; G2 reviews (403); demo videos (none found).
