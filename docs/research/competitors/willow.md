# Willow (Willow Voice)

Checked 5 Dec 2026. Vendor: Willow Care, Inc.; country not stated. Website: https://willowvoice.com.

**One line:** Cloud dictation app with AI cleanup, a writing assistant ("Scribe") and an on-device offline mode; no meeting notes.

**Platforms:** Mac yes (Apple Silicon/Intel not stated) · Windows yes · Linux no (not listed) · iOS yes (keyboard) · Android yes (Google Play link on /download) · web no.

**Licence:** closed source.

**Pricing** (https://willowvoice.com/pricing):
- Basic (Free) $0: "Unlimited weaker speech-to-text model (Frontier Mini)", "Limited personalization", "20 Scribe uses per week". A Product Hunt reviewer quotes "The free tier is 2,000 words a week" and the changelog (Jul 2026) mentions "a free weekly allowance on Mac"; no exact number on the pricing page.
- Pro $15/user/month, $12 with "Save 20%" (likely yearly, not labelled): Frontier Pro model unlimited, unlimited Scribe, style memory, longer dictations, priority transcription.
- Business $35, $28 discounted (per user not stated): enforced privacy mode (zero data retention), SOC 2 Type II, enforced HIPAA, admin and team controls.
- Enterprise custom: invoice billing, SSO/SAML, MSA & DPA, usage dashboards and API, dedicated support.

**Where it runs:**
- Speech: cloud by default (Frontier Mini / Frontier Pro). Offline Mode runs "fully on-device on Mac and iOS"; Windows uses zero-data-retention cloud processing (blog, Apr 2026) — https://willowvoice.com/blog/best-offline-speech-to-text-tools. The changelog of 10 Nov 2026 lists team controls for Offline Mode on Windows too, so Windows offline may exist now (not confirmed).
- Scribe (writing): cloud.
- Training: not by default. Private Mode is the default; in it "Willow and its service providers do not retain that audio or use it for model training". Sharing text for model improvement is opt-in. Providers are under zero-data-retention and no-training terms — https://willowvoice.com/privacy-policy. (This updates competitors-2026-12.md, which said zero retention only on Business: Business *enforces* it for the team.)
- Transcript history stored locally; option for local-only storage on Mac (Oct 2026) — https://willowvoice.com/changelog

**Account required:** not stated.

## Features

### Dictation
- Dictation in any text field — hold a hotkey, text at the cursor, ~200 ms claimed — Free — https://willowvoice.com
- Smart formatting — removes filler words, fixes punctuation and self-corrections — Free — same
- Frontier Pro model (launched 8 Jul 2026) — Pro; Frontier Mini — Free — https://willowvoice.com/pricing
- Style matching — learns your tone across email, Slack, docs — Pro ("Smart memory of your writing style") — same
- Per-app writing tones (Early Nov 2026) — tier not stated — https://willowvoice.com/changelog
- Auto-learning dictionary — learns from edits across apps (Aug 2026); add terms by hand; import from other dictation apps (27 Nov 2026) — Free with limits — https://willowvoice.com, https://willowvoice.com/changelog
- Shortcuts (snippets) — insert saved phrases with a command — tier not stated — https://willowvoice.com
- Knowledge / About You — personal context for dictation and Scribe — changelog Oct–Nov 2026
- Whisper mode — handles whispering, background noise, fast speech — https://willowvoice.com
- 100+ languages with switching; Romanized (Latin-letter) output (3 Dec 2026) — https://willowvoice.com, https://willowvoice.com/changelog
- Offline Mode — on-device dictation — tier not stated — https://willowvoice.com
- Mute your mic on calls while dictating (3 Dec 2026) — https://willowvoice.com/changelog
- Recover cancelled recordings; audio playback and download in History; on-device fallback on Mac (Jul–Aug 2026) — same
- Hands-free paste (Windows, Aug 2026); Caps Lock as dictation key (Sep 2026) — same
- iOS keyboard with voice editing — https://techcrunch.com/2025/11/12/willows-voice-keyboard-lets-you-type-across-all-your-ios-apps-and-actually-edit-what-you-said (via search)
- Translation — not found (a reviewer reports non-English speech sometimes comes out translated to English by mistake).
- File transcription — not found.
- YouTube import — not found.
- Voice command edit mode — not found as such (Scribe covers rewriting; iOS keyboard "edit what you said").

### Notes & AI
- Willow Scribe — turns rough spoken notes into polished text in your voice; remembers conversation context, typed follow-ups, uses Slack DMs as context on Mac; drafts saved in History; own shortcut — Free 20 uses/week, Pro unlimited — https://willowvoice.com/pricing, https://willowvoice.com/changelog

### Meetings
- None found on the site, pricing page or changelog.

### Integrations & export
- Works in any text field (Slack, Gmail, Cursor, Notion, iMessage); no formal integrations — https://willowvoice.com
- Export — copy last transcript from the bar/tray; audio download in History — https://willowvoice.com/changelog

### Team & admin
- Shared team dictionary — https://willowvoice.com/pricing
- Team controls: pin one app version, manage updates, Scribe and Offline Mode; history deleted when leaving an auto-deleting team (Nov 2026) — https://willowvoice.com/changelog
- Team leaderboard (Mac 2.1.x) — internal changelog via search
- Enforced privacy mode, HIPAA, SOC 2 Type II — Business — https://willowvoice.com/pricing
- SSO/SAML — Enterprise — same

### Developer (API, MCP, CLI)
- API — "Advanced usage dashboards and API" on Enterprise only — https://willowvoice.com/pricing
- MCP — not found.
- CLI — not found.
- "Willow for Developers" launch (11 Feb 2026, Product Hunt) — contents not checked.

### Other
- Dark appearance (Oct–Nov 2026); sharing dictation recaps and milestones (Jun 2026) — https://willowvoice.com/changelog
- Screen or video recording — not found.

## Recent changes
From https://willowvoice.com/changelog:
- 3 Dec 2026 (Mac) — mute mic on calls while dictating, Romanized output, click-through bar, reconnection hang fix.
- 27 Nov 2026 (Mac) — import dictionary from another dictation app; paged Scribe panel.
- 9–11 Nov 2026 (Mac, Windows) — team controls for version, updates, Scribe, Offline Mode.
- Early Nov 2026 (Mac) — per-app writing tones; Knowledge tags; Scribe drafts in History.
- Oct–Nov 2026 — dark appearance; Scribe remembers conversation; About You; local transcript storage on Mac.
- Sep 2026 — own shortcut for Scribe; Caps Lock dictation.
- Aug 2026 — Auto Dictionary learns from edits; audio playback/download.
- Jul 2026 — recover cancelled recordings; free dictation on Windows, free weekly allowance on Mac; Frontier Pro model (8 Jul, Product Hunt).
- Jun 2026 — first-run guidance; spreadsheet dictation on Windows.

## What users praise / complain about
Praise (Product Hunt, 4.9/5 from 15 reviews — https://www.producthunt.com/products/willow-voice/reviews):
- Fast and accurate ("Willow by far has been fast and accurate").
- Cleanup handles self-corrections and formatting.
- Responsive team.

Complaints:
- Lag: frequent "Takes longer than usual." — same page
- Non-English speech gets translated into English with fast dictation on — same
- iOS experience clunky (older reviews also note no Android app, since shipped) — same
- Pro is expensive; free tier 2,000 words a week — same
- iOS keyboard needs constant background audio access, battery drain — https://maketecheasier.com/willow-dictation-keyboard-app/ (via search)

## Sources
- https://willowvoice.com
- https://willowvoice.com/pricing
- https://willowvoice.com/privacy-policy
- https://willowvoice.com/changelog
- https://willowvoice.com/download
- https://willowvoice.com/blog/best-offline-speech-to-text-tools
- https://www.producthunt.com/products/willow-voice/reviews
- Earlier context: docs/research/competitors-2026-12.md (3 Dec 2026)
