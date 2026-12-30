# Wispr Flow

Checked 5 Dec 2026. Vendor: Wispr (also "Wispr Flow"); country not stated on the site. Website: https://wisprflow.ai.

**Hands-on (28 Dec 2026):** used as a normal user would (black box), see [`../competitors-hands-on-2026-12.md`](../competitors-hands-on-2026-12.md#per-app).

**One line:** Cloud dictation app that types into any app, plus a botless meeting notetaker (since Aug 2026).

**Platforms:** Mac yes · Windows yes · Linux no (not listed) · iOS yes (iPhone/iPad keyboard; Notetaker on iPhone) · Android yes (dictation; Notetaker "coming to Android phones in 2027") · web no. Apple Silicon/Intel: not stated.

**Licence:** closed source.

**Pricing** (https://wisprflow.ai/pricing):
- Free $0: dictation in any app with a weekly allowance; the pricing page says only "Limited words per week", the homepage FAQ says "free for 2,000 words per week". Notetaker with 30-day history. Meetings recorded "Unlimited*" (abuse limits).
- Pro $15/person/month monthly, $12 yearly: unlimited dictation, unlimited Notetaker history, "MCP and app connectors", shared workspace and billing.
- Growth $23 (Collaboration seat) / $33 (Full seat) per person/month monthly; $18 (Limited) / $26 (Full) yearly: SSO/SAML, org-wide controls, departments, usage reporting, shared dictionary and snippets, no word limits.
- Enterprise: custom. SCIM, audit logs, "Model training locked off", free IT admin seats, HIPAA-ready, ISO 27001, SOC 2 Type II.
- New teammates invited by an admin get a 14-day trial (changelog 21 Aug 2026).

**Where it runs:**
- Speech: cloud only. "Transcription always occurs on the cloud" (https://wisprflow.ai/data-controls). Own model Canto / Canto-2.
- Summaries and Notetaker transcripts: cloud ("stored on Wispr's private cloud for cross-device syncing"); some Notetaker features use third-party AI providers.
- Training: opt-out for Free/Pro. The privacy page says "Turn it off and nothing you say is ever used to train our models"; the switch ("Improve the model for everyone", formerly "Privacy Mode") default is not stated explicitly. Growth/Enterprise: off and locked (https://wisprflow.ai/privacy, changelog 2 Oct 2026).
- Retention: audio deleted after transcription unless "Dictation cloud storage" is on; local history keep / 24 h / never; Notetaker retention configurable. Zero-data-retention agreements with third-party AI providers, except some Notetaker features (briefs).

**Account required:** not stated explicitly; the apps have sign-in (Google sign-in mentioned in changelog 21 Aug 2026). Likely yes, not confirmed.

## Features

### Dictation
- Dictation in any app — hold or push-to-talk, types where the cursor is — Free — https://wisprflow.ai
- Auto edits — removes filler words, handles self-corrections, punctuation, formatting — Free — https://wisprflow.ai
- Writing styles per app — Formal / Casual / Very Casual tone per app — Free — https://wisprflow.ai
- Snippets — say a cue, insert saved text (links, bios); rich text since 29 Jul 2026 — Free — https://wisprflow.ai, https://wisprflow.ai/whats-new
- Personal dictionary — learns names automatically or add by hand; share with team — Free (team sharing: Growth) — https://wisprflow.ai
- Command Mode — select text, speak an instruction (rewrite, change tone, translate); off by default under Settings → Experimental; Mac and Windows — Pro — https://docs.wisprflow.ai/articles/4816967992-how-to-use-command-mode
- Translation — via Command Mode ("translate to Spanish"); no live spoken translation found — Pro — same source
- Whisper mode — dictate quietly — tier not stated — https://wisprflow.ai/llms.txt
- 100+ languages with auto-detect and a language picker in the Flow bar — Free — https://wisprflow.ai
- Developer dictation — syntax-aware dictation, file tagging in Cursor and Windsurf — tier not stated — https://wisprflow.ai/llms.txt
- Flow Bar — draggable to left/right edge, remembers position — Free — changelog 9 Jul 2026
- Dictation history with audio playback (last 14 days) — Free — changelog 5 Aug 2026
- Scratchpad — notes that sync across devices — tier not stated — changelog 28 Sep 2026
- "Ask Wispr" with reusable skills — tier not stated — changelog 30 Oct 2026
- Mic handling — automatic mic ranking and fallback, virtual/routing devices as mic, warns when mic hears nothing — Free — changelog 24 Jun, 21 Aug, 9 Oct 2026
- iOS keyboard — dictation keyboard; saved typing shortcuts and start/stop sounds (27 Nov 2026) — Free — https://wisprflow.ai/llms.txt, https://wisprflow.ai/whats-new
- Android app — dictation (keyboard status unclear; llms.txt still says "coming soon", changelog shows Android 2.x releases) — Free — https://wisprflow.ai/whats-new
- File transcription — not found.
- YouTube import — not found.
- Local / offline model — no ("always ... on the cloud").

### Meetings (Notetaker)
- Botless recording — captures Zoom, Google Meet, Teams, Slack huddles and in-person meetings from the computer, "without a bot joining the call" — Free (30-day history) / Pro (unlimited history) — https://wisprflow.ai/notetaker
- Platforms — Mac (5 Aug 2026), Windows (15 Sep 2026), iPhone (free for all since 19 Nov 2026); Android in 2027 — https://wisprflow.ai/notetaker, https://wisprflow.ai/whats-new
- Calendar — Google Calendar and Outlook; see upcoming meetings, one tap to record — Free — https://wisprflow.ai/notetaker
- Auto-detect — offers to start notes when you are in a call not on the calendar — Free — https://wisprflow.ai/notetaker
- Live transcript — separates you from other speakers live — Free — https://wisprflow.ai/notetaker
- Speaker names — full names in the polished transcript after the meeting; rename a speaker once for the whole transcript — Free — https://wisprflow.ai/notetaker
- Speaker detection in Teams gallery view and Google Meet — changelog 9 Oct 2026
- Summary — key takeaways, decisions, next steps; "follow your notes" (shaped by what you typed in the call, no fixed template) — Free — https://wisprflow.ai/notetaker
- Regenerate summary in another language — changelog 27 Nov 2026
- Your own notes during the meeting — Free — https://wisprflow.ai/notetaker
- "What did I miss?" — recap of the last few minutes — https://wisprflow.ai/notetaker
- Pause / save, tap to record; iOS widgets, Lock Screen and Action Button start (3 Dec 2026) — https://wisprflow.ai/whats-new
- Ask AI / chat with meetings — prompts like "List action items", "Coach me", "Write a weekly recap" — https://wisprflow.ai/notetaker
- Drafts from meetings — follow-up emails, project updates, briefs — search snippet of changelog (Sept 2026)
- Search across meetings — searches past notes and the web, links to sources — https://wisprflow.ai/notetaker
- Sharing — share notes by link (summary only) or email (full transcript), team or public web view — search result for https://wisprflow.ai/notetaker pages
- @-mention people in notes; hover a name for a contact card — changelog 9 Oct 2026
- Import from Otter (4 Sep 2026) and Granola — https://wisprflow.ai/notetaker, https://wisprflow.ai/whats-new
- 21 transcription languages for meetings — https://wisprflow.ai/notetaker
- Consent — optional consent acknowledgment (admin), notice added to calendar invites — https://wisprflow.ai/notetaker
- Templates — not found (notes follow your own notes instead).
- Export formats (PDF, DOCX, Markdown) — not found.

### Integrations & export
- MCP — Claude, ChatGPT, Gemini and other MCP tools read meeting history — Pro ("MCP and app connectors") — https://wisprflow.ai/notetaker, https://wisprflow.ai/pricing
- Connected tools (Gmail, Slack) used as context for spelling — https://wisprflow.ai/notetaker
- Works in any text field (Gmail, Slack, iMessage, Notion, terminals, Cursor, ChatGPT, Claude) — not formal integrations — https://wisprflow.ai
- CRM (Salesforce, HubSpot), Notion export — not found.

### Team & admin
- Shared workspace and billing — Pro — https://wisprflow.ai/pricing
- Shared dictionary and snippets (org-wide or per department) — Growth — https://wisprflow.ai/pricing, changelog 4 Sep 2026
- Admin portal, seat management, bulk invites, daily digest of new teammates — Pro teams / Growth — changelog 29 Jul, 21 Aug 2026
- Admins turn Notetaker on/off org-wide — changelog 28 Aug 2026
- Admins see note and transcript access, including anonymous share-link views — Enterprise/Growth — changelog 2 Oct 2026
- SSO/SAML, SCIM, audit logs, departments, usage reporting — Growth / Enterprise — https://wisprflow.ai/pricing
- Leaderboard — Pro teams — changelog 29 Jul 2026
- Compliance — SOC 2 Type II, ISO 27001, HIPAA — https://wisprflow.ai, https://wisprflow.ai/data-controls

### Developer (API, MCP, CLI)
- MCP server for meeting history — Pro — https://wisprflow.ai/notetaker
- Public API — not found.
- CLI — not found.

### Other
- Dark mode (19 Oct 2026); Desktop Hub in German, Spanish, Italian, Portuguese (10 Jun 2026) — https://wisprflow.ai/whats-new
- Accessibility / hands-free operation — https://wisprflow.ai/llms.txt
- Screen or video recording — not found.

## Recent changes
From https://wisprflow.ai/whats-new:
- 3 Dec 2026 — iOS 2.0.6: start Notetaker from Home/Lock Screen widgets or Action Button.
- 27 Nov 2026 — regenerate meeting summaries in another language.
- 24 Nov 2026 — Canto-2 speech model (better names and terms), Americas first.
- 19 Nov 2026 — Notetaker on iOS, free for all users.
- 30 Oct 2026 — faster summaries after long meetings; reusable skills in "ask Wispr" and meeting chats.
- 19 Oct 2026 — dark mode on Mac and Windows.
- 9 Oct 2026 — meeting upload recovery, speaker detection in Teams gallery / Meet, @-mentions, contact cards, silent-mic warning.
- 2 Oct 2026 — model training locked off for Growth/Enterprise; access logs for notes.
- 17 Sep 2026 — Canto, first in-house speech model, for all users.
- 15 Sep 2026 — Notetaker on Windows with MCP, 21 languages, Outlook/Google Calendar, Otter import, admin controls.
- 4 Sep 2026 — Otter import; org-wide or department dictionary sharing.
- 28 Aug 2026 — admins toggle Notetaker; self-serve Growth plan.
- 21 Aug 2026 — virtual audio devices as mic; 14-day trial for invited teammates.
- 5 Aug 2026 — Notetaker launches on Mac; dictation audio playback (14 days).
- 29 Jul 2026 — rich text snippets; team leaderboard.
- 9 Jul 2026 — reliability update (99.9% uptime, 30% lower latency, Auto Cleanup fix); movable Flow Bar.
- 24 Jun 2026 — mic ranking/fallback; clamshell dictation.
- 4–17 Jun 2026 — several reliability updates after outages; "Cloud Sync" setting added.

## What users praise / complain about
Praise:
- Speed and productivity ("three and a half times quicker than I can type") — Product Hunt, 4.8/5 from 84 reviews — https://www.producthunt.com/posts/wispr-flow/reviews
- Accuracy, including technical terms; works in every app — same
- Mixed-language handling (keeps English words in Czech text) — same

Complaints:
- Privacy: no offline or local mode; reviewers want clearer data handling — https://www.producthunt.com/posts/wispr-flow/reviews
- Resource use and Windows stability ("electron based and uses 800 megabytes of RAM"; Store version "just crashes") — same
- Reliability and outages; Wispr's own changelog has reliability updates on 4, 10 and 17 Jun and 9 Jul 2026 — https://wisprflow.ai/whats-new
- Over-aggressive Auto Cleanup changing words; Flow Bar covering app controls; accuracy problems (from 700+ answers Wispr collected, Digital Trends, 29 Jul 2026) — https://www.digitaltrends.com/computing/wispr-flow-asked-its-haters-what-was-wrong-and-more-than-700-people-answered/
- Setup friction, permissions and upsells — Product Hunt, same link

## Sources
- https://wisprflow.ai
- https://wisprflow.ai/pricing
- https://wisprflow.ai/data-controls
- https://wisprflow.ai/privacy
- https://wisprflow.ai/whats-new
- https://wisprflow.ai/notetaker
- https://wisprflow.ai/llms.txt
- https://docs.wisprflow.ai/articles/4816967992-how-to-use-command-mode (via search result)
- https://www.producthunt.com/posts/wispr-flow/reviews
- https://www.digitaltrends.com/computing/wispr-flow-asked-its-haters-what-was-wrong-and-more-than-700-people-answered/
- Earlier context: docs/research/competitors-2026-12.md (3 and 5 Dec 2026)
