# Aqua Voice

Checked 5 Dec 2026. Vendor: Aqua Voice, Inc.; country not stated. Website: https://aquavoice.com.

**One line:** Cloud dictation app with its own speech model (Avalon), voice editing, and a botless meeting notetaker (since 10 Nov 2026).

**Platforms:** Mac yes (one download for Apple Silicon and Intel, macOS 12.4+, Notetaker system audio needs 14.2+) · Windows yes (10/11) · Linux partial (only an "Omarchy (Unofficial)" device guide in the nav; no download) · iOS yes (keyboard, iOS 26+) · Android yes (Android 10+, Aqua button above the keyboard, not a keyboard) · web no.

**Licence:** closed source.

**Pricing** (https://aquavoice.com/pricing):
- Free $0: "2,000 Words" (the page doesn't say per week or in total), first 3 meetings; Avalon 1.5, Deep Context, MCP/CLI.
- Pro $10/month yearly, $12 monthly: unlimited words, 3 meetings a month, custom instructions, personal dictionary.
- Max $19/month yearly, $24 monthly: unlimited meetings, Realtime Mode, Voice Commands (incl. "Send It"), early access.
- Business $19/seat/month yearly, $24 monthly, min. 2 seats: team billing, SSO, SCIM, usage reports, Zero Data Retention, shared dictionaries. Over 20 users: contact.
- Students: Pro $3, Max $5.70/month yearly.

**Where it runs:**
- Speech: cloud only. "Aqua processes audio in the cloud, where the Avalon model runs, so there is no offline mode" — https://aquavoice.com/download
- Meeting notes: cloud ("Generate notes"); meetings kept until you delete them; meeting audio deleted after the transcript unless "Save audio" is on — https://aquavoice.com/privacy
- Training / retention: with Privacy Mode off, dictation audio and transcripts are stored "to provide and improve the Services"; with it on, not stored. Privacy Mode default: not stated in the policy or FAQ. The homepage says "Dictation audio and transcripts are not stored on our servers or used to improve our models" — this conflicts with the policy unless Privacy Mode is on by default (not confirmed). HIPAA BAA forces Privacy Mode on — https://aquavoice.com/info/faq
- Privacy policy names ad partners (Google, Meta, Reddit, X, LinkedIn, OpenAI, Apple) and analytics vendors (Branch, Stape, Dub).

**Account required:** not stated explicitly; the privacy policy describes registering with name and email, and mobile apps sync after sign-in. Likely yes, not confirmed.

## Features

### Dictation
- Hold a key and speak; types at the cursor and removes "ums" — Free — https://aquavoice.com
- Avalon speech model (1.5 in apps; avalon-2 in the API) — Free — https://aquavoice.com/pricing, https://aquavoice.com/docs/quickstart
- Deep Context (screen context) — Free — https://aquavoice.com/pricing
- Custom instructions — Pro — same
- Personal dictionary and replacements, synced across devices; bulk add (3 Jun 2026); shared dictionaries — Pro / Business — same, https://aquavoice.com/changelog
- Edit Mode — select text, say the change; fixes names, translates, reformats — tier not stated (Android Edit button) — changelog 20 Jul 2026
- Translation — via Edit Mode only — changelog 20 Jul 2026
- Realtime Mode — words appear while speaking, hands-free — Max — https://aquavoice.com/pricing
- Voice Commands and "Send It" — say "send it" to insert and submit; choose Enter, ⌘+Enter, Ctrl+Enter or paste only — Max — changelog 26/29 Jul 2026
- Languages — English, Spanish, French, German, Japanese, Mandarin, Arabic "and more"; per-dictation auto-detect; better Japanese (6 Oct 2026) — https://aquavoice.com/info/faq
- Aqua Pen — draw on screen while dictating, pastes a screenshot of the circled area after the words; works with Claude, ChatGPT, Cursor, Codex; captures slides during Notetaker — Free, Mac and Windows — changelog 14 Nov 2026
- Aqua Pet — animated pet in the floating bar, unlockable items — Free (extras Pro/Max) — changelog 15 Oct 2026
- Start from the mouse (30 Jul 2026); Action Button on iPhone (27 Aug 2026); choose allowed microphones (4 Sep 2026) — https://aquavoice.com/changelog
- iPhone keyboard records itself without switching apps; English autocorrect, suggestions, swipe typing — changelog 22 Nov 2026
- Android: Aqua button above any keyboard — changelog 6 Oct 2026
- Snippets — not found (replacements exist).
- Styles per app — not found.
- Local / offline model — no.
- File transcription — via CLI (`aqua transcribe memo.m4a`) and API — changelog 2 Oct 2026, https://aquavoice.com/docs/quickstart
- YouTube import — not found.

### Meetings (Notetaker)
- Botless — mic plus computer audio on Mac/Windows; works in Zoom, Meet etc. — Free 3 meetings / Pro 3 a month / Max unlimited — https://aquavoice.com/changelog, https://aquavoice.com/info/faq
- Platforms — Mac, Windows, iPhone, Android — https://aquavoice.com/info/faq
- Speaker diarization — each line labelled by speaker — same
- Summary — "Generate notes" / "notes on request" after the meeting — same
- Slide screenshots during meetings (with Aqua Pen) — changelog 14 Nov 2026
- Meeting folders, sharing, invites, people list — via MCP tools — https://aquavoice.com/docs/mcp
- Import from Granola and Otter — changelog (Notetaker entry)
- Search across meetings — via MCP in Claude/ChatGPT — changelog 10 Nov 2026
- Calendar integration — not found.
- Auto-detect meetings — not found.
- Live transcript — not found.
- Speaker names remembered — not found ("people" list in MCP; naming not described).
- Templates, action items — not found.

### Integrations & export
- Claude Connector and ChatGPT plugin ("Add to Claude" / "Add to ChatGPT" buttons, 3 Nov 2026) — https://aquavoice.com/changelog
- MCP server, 27 tools (13 read, 14 write): meetings, screenshots, shares, folders, people, dictations, settings — https://aquavoice.com/docs/mcp
- API transcription output: JSON, SRT, VTT, diarized JSON — https://aquavoice.com/docs/quickstart
- Slack/Notion/CRM integrations — not found.

### Team & admin
- Team billing, SSO, SCIM, usage reports, Zero Data Retention, shared dictionaries — Business — https://aquavoice.com/pricing
- HIPAA BAA signable in Settings — https://aquavoice.com/info/faq

### Developer (API, MCP, CLI)
- REST API — `/v1/dictations` (dictate or edit), `/v1/audio/transcriptions` (avalon-2, diarization, SRT/VTT), async jobs; API pricing not on the page — https://aquavoice.com/docs/quickstart
- MCP — Free (listed on the Free plan) — https://aquavoice.com/pricing, https://aquavoice.com/docs/mcp
- CLI `aqua` — manage dictionary, replacements, instructions; transcribe files; `aqua setup claude|codex` — Free — changelog 2 Oct 2026

### Other
- Liquid Glass design (22 Sep 2026) — https://aquavoice.com/changelog
- Screen or video recording — not found (only Aqua Pen screenshots).

## Recent changes
From https://aquavoice.com/changelog:
- 22 Nov 2026 — iPhone keyboard dictates in place (no swipe back), autocorrect, swipe typing.
- 14 Nov 2026 — Aqua Pen.
- 10 Nov 2026 — Notetaker (botless, all platforms, diarized, notes on request).
- 3 Nov 2026 — one-click add to Claude or ChatGPT.
- 15/17 Oct 2026 — Aqua Pet.
- 6 Oct 2026 — Android app; better Japanese.
- 2 Oct 2026 — `aqua` CLI.
- 22 Sep 2026 — Liquid Glass; more reliable iPhone dictation.
- 4 Sep 2026 — Aqua API and MCP; choose microphones.
- 27 Aug 2026 — Action Button dictation.
- 26–29 Jul 2026 — Send It; Max plan.
- 20 Jul 2026 — Edit Mode.
- 1 Jun 2026 — Business plan.

## What users praise / complain about
Praise (Product Hunt, 5.0/5 from 16 reviews — https://www.producthunt.com/products/aqua/reviews):
- Speed ("insanely fast and accurate. especially for coding").
- Accuracy, little editing needed.
- Custom vocabulary for technical terms.

Complaints:
- Needs internet; reviewers want offline processing — https://www.producthunt.com/products/aqua/reviews
- Occasional crashes; long text fails to paste — same
- Asks for Linux client (and earlier iOS/mobile, since shipped) — same
- Wants a very quiet whisper mode — same
- Trustpilot: 3.3 from 1 review (too few to weigh) — https://ca.trustpilot.com/review/aquavoice.com (via search)

## Sources
- https://aquavoice.com
- https://aquavoice.com/pricing
- https://aquavoice.com/privacy
- https://aquavoice.com/info/faq
- https://aquavoice.com/download
- https://aquavoice.com/changelog
- https://aquavoice.com/docs/quickstart
- https://aquavoice.com/docs/mcp
- https://www.producthunt.com/products/aqua/reviews
- Earlier context: docs/research/competitors-2026-12.md (3 Dec 2026)
