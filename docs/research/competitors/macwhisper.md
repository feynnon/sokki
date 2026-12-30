# MacWhisper

Checked 5 Dec 2026. Vendor: Good Snooze (Jordi Bruin), Netherlands. Website: https://macwhisper.com.

**Hands-on (28 Dec 2026):** used as a normal user would (black box), see [`../competitors-hands-on-2026-12.md`](../competitors-hands-on-2026-12.md#per-app).

**One line:** A Mac app for local file transcription that also does system-wide dictation and
records meetings without a bot. It is strongest at files.

**Platforms:** Mac yes (Apple Silicon and Intel. The Gumroad page warns: "Performance on older Intel
based Macs can also be bad". Parakeet, Qwen3-ASR, local speaker recognition and voiceprints need an
M-series Mac). iPhone and iPad yes, through the "Whisper Transcription" app (also on Mac App Store
and Vision Pro). Windows no. Linux no. Android no. Web no.

**Licence:** closed source.

**Pricing:**
- Free: €0, "Free forever". Mic recording, file transcription (mp3, wav, m4a, ogg, opus, mov, mp4),
  100 languages, .srt/.vtt/.txt export, system-wide dictation with Whisper, Whisper Tiny to Large
  ("some models are only fully available for Pro users").
- Pro: €64 once per licence on macwhisper.com on 5 Dec 2026 (a Black Friday banner was showing).
  Gumroad lists the single Pro licence at €69. Volume: 5 licences €59 each, 10 €54, 20 €49,
  50 €47. "Includes lifetime updates." 7-day refund. 25% off for journalists, students and
  non-profits. MDM deployment for IT.
- Mac App Store version ("Whisper Transcription"): free with in-app purchases. The US listing shows
  Pro $6.99, $8.99, $29.99, Pro Lifetime $89.99 and $99.99, Pro & Assistant $12.99. Billing periods
  are not shown.
- Assistant (optional subscription): cloud transcription on MacWhisper's servers, chat, summaries,
  translation into 30+ languages. App Store: $5.99/week, $9.99/month, $89.99/year.
- iOS: local models "free to use", no Pro unlock.

**Where it runs:**
- Speech: local by default (Whisper via whisper.cpp/WhisperKit, Parakeet v2/v3, Qwen3-ASR). Cloud
  speech is optional, through your own key (OpenAI, ElevenLabs, Deepgram, Groq, Gladia, Gemini, custom
  Whisper servers) or the Assistant subscription.
- Summaries, chat and dictation cleanup: your own API key (OpenAI, Anthropic, Google, xAI, Deepseek,
  Azure, OpenRouter, Groq, custom OpenAI-compatible endpoint) or a local model through Ollama or LM
  Studio. No built-in local LLM found.
- Privacy policy (last updated 14 Feb 2024): "No data (audio, text or other) leaves your device".
  The app sends only "anonymous analytics events related to the licensing status". The policy does
  not cover cloud providers, retention or training. The App Store version's label says it collects
  usage data for analytics, not linked to you.
- Training on user data: not mentioned. Nothing suggests it.

**Account required:** no. Pro is a licence key.

## Features

### Dictation
- System-wide dictation — dictate into any text field with a keyboard shortcut — Free (direct download only, not App Store) — https://macwhisper.com, https://docs.macwhisper.com/article/14-how-to-use-the-dictation-feature
- "High quality" dictation with the best Whisper models — Pro — https://macwhisper.com
- Automatic spelling, punctuation and grammar improvement — needs an AI service set up — Pro — https://goodsnooze.gumroad.com/l/macwhisper
- Dictate with AI prompts — e.g. fix grammar, translate, turn a note into an email — Pro — https://docs.macwhisper.com/article/14-how-to-use-the-dictation-feature
- App-specific prompts — a different prompt per app — Pro — https://macwhisper.com
- Dictation overlay menu — rebuilt in 15.11 — ? — https://releasebot.io/updates/macwhisper
- Audio muting during dictation, including with Bluetooth headphones — ? — https://releasebot.io/updates/macwhisper
- Export dictation audio, also for several dictations at once (14.8, 15.8) — ? — https://releasebot.io/updates/macwhisper
- "Global" — a Spotlight-style window for quick transcription and pasting into other apps — Pro — https://goodsnooze.gumroad.com/l/macwhisper, https://docs.macwhisper.com/article/16-global
- Menu bar app — Pro — https://goodsnooze.gumroad.com/l/macwhisper
- iOS keyboard ("Whisper keyboard") — dictate into any app on iPhone, local (iPhone 15+) or cloud — iOS app — https://docs.macwhisper.com/article/33-macwhisper-for-ios
- Custom dictionary, snippets, voice command/edit mode: not found on the Mac app.

### Meetings
- Meeting recording without a bot — Zoom, Teams, Webex, Skype, Chime, Discord, Slack, Telegram, WhatsApp, and browsers (Arc, Brave, Chrome, Edge, Firefox, Safari). FaceTime excluded — Pro — https://docs.macwhisper.com/article/30-record-meetings
- Meeting detection — "Meeting Detected" notification with a Record button; pick which apps are watched. Direct download only — Pro — https://docs.macwhisper.com/article/30-record-meetings, https://docs.macwhisper.com/article/40-macwhisper-whisper-transcription-difference
- Automatic stop — when the meeting ends (15.6) or the recorded app quits (15.10) — Pro — https://releasebot.io/updates/macwhisper
- Live meetings — real-time transcript, window can stay on top, copy or transfer during the call (15.0/15.2, beta) — Pro, WhisperKit and Parakeet only — https://9to5mac.com/2026/09/23/macwhisper-update-brings-real-time-meeting-transcripts-improved-speaker-recognition-more/
- Redesigned meeting window (16.0) — Pro — https://releasebot.io/updates/macwhisper
- Microphone and audio warnings during recording (15.11) — ? — https://releasebot.io/updates/macwhisper
- Echo cancellation for app audio (beta) — ? — https://releasebot.io/updates/macwhisper
- App audio capture — record any app's audio — Pro — https://macwhisper.com
- Calendar integration: not found.
- The meetings help article (updated 15 Jul 2025) still says meeting recording is beta, may lose data, and groups all remote people as one speaker. Later releases added diarization in live meetings.

### Notes & AI
- Speaker recognition, local — WhisperKit models, NVIDIA Nemotron 3 Diarization, up to 8 speakers, also in live meetings — Pro, M-series — https://goodsnooze.gumroad.com/l/macwhisper, https://9to5mac.com/2026/09/23/macwhisper-update-brings-real-time-meeting-transcripts-improved-speaker-recognition-more/
- Speaker recognition, cloud — ElevenLabs, Deepgram, Gemini — Pro — https://docs.macwhisper.com/article/32-automatic-speaker-recognition-in-macwhisper
- Rename, merge and recolour speakers; number keys reassign segments; add up to two speakers by hand — Free/Pro — https://docs.macwhisper.com/article/32-automatic-speaker-recognition-in-macwhisper
- Voice recognition across recordings — voiceprints from named speakers, auto-name or ask to confirm, on device; Settings > People can build prints from old transcripts or delete them (16.0, 26 Nov 2026) — Pro, Apple silicon — https://9to5mac.com/?p=1084092
- Summaries — Pro (own key or local Ollama/LM Studio) or Assistant — https://macwhisper.com, https://docs.macwhisper.com/article/22-assistant
- Chat with a transcript — Pro or Assistant — https://macwhisper.com
- Ready-made and custom prompts — Pro — https://macwhisper.com
- Action items: no dedicated feature found; only through prompts.
- Filler-word removal ("um", "uh") — Free — https://goodsnooze.gumroad.com/l/macwhisper
- Ignore [SILENCE] segments; remove duplicated segments — ? — https://goodsnooze.gumroad.com/l/macwhisper
- Editor view — edit on the main screen, paragraphs, bookmarks, faster speaker reassignment (14.0) — Free — https://9to5mac.com/2026/07/14/macwhisper-14-launches-with-a-new-transcript-editor-faster-performance-more/
- Full-text and speaker search across all transcripts — Free — https://goodsnooze.gumroad.com/l/macwhisper
- Folders and subfolders for transcripts and meetings (15.0) — ? — https://9to5mac.com/2026/09/23/macwhisper-update-brings-real-time-meeting-transcripts-improved-speaker-recognition-more/
- Star segments, compact mode, playback 0.5–3x synced to text, timecodes — Free — https://goodsnooze.gumroad.com/l/macwhisper

### Transcription and files
- File transcription by drag and drop, also straight from Voice Memos — Free — https://goodsnooze.gumroad.com/l/macwhisper
- YouTube and media URL transcription — Pro — https://goodsnooze.gumroad.com/l/macwhisper
- Batch transcription — Pro — https://docs.macwhisper.com/article/19-batch-transcription
- Watch folders — auto-transcribe new files into chosen formats — Pro — https://macwhisper.com
- Podcasts — one track per host, export one file per speaker — Pro — https://macwhisper.com
- Models — Whisper Tiny to Large v3, custom GGML, WhisperKit, distilled models (Pro), Parakeet v2/v3 "up to 300x realtime" (Pro, M-series), Qwen3-ASR (Pro, macOS 26 + M-series) — https://goodsnooze.gumroad.com/l/macwhisper
- 100+ languages; app UI in English, Dutch, German, Italian, Spanish, French, Japanese, Simplified Chinese, Swedish, Finnish — https://goodsnooze.gumroad.com/l/macwhisper, https://releasebot.io/updates/macwhisper
- Whisper settings (beam search, greedy, beam size) — Free — https://goodsnooze.gumroad.com/l/macwhisper

### Translation and video
- Translate transcripts — Whisper (to English), own DeepL key, AI provider, or Assistant — Pro — https://goodsnooze.gumroad.com/l/macwhisper
- Live captions with live translation, from mic or system audio — Pro — https://goodsnooze.gumroad.com/l/macwhisper
- Subtitles .srt/.vtt, inline video player, several subtitle languages at once — Free (generate) / Pro (translate) — https://macwhisper.com

### Integrations & export
- Export .txt, .srt, .vtt (Free); .md, .pdf, .html, .docx, .csv, .dote, .whisper (audio plus edits) (Pro); custom export formats (Pro) — https://macwhisper.com, https://goodsnooze.gumroad.com/l/macwhisper
- Auto-upload to Notion, Obsidian, Zapier, Make.com, n8n, custom webhook — Pro — https://macwhisper.com
- Apple Intelligence, Siri and Shortcuts — system search, open transcripts with Siri, text into Shortcuts (macOS 27) — ? — https://9to5mac.com/2026/09/23/macwhisper-update-brings-real-time-meeting-transcripts-improved-speaker-recognition-more/
- Share menu support (15.0) — ? — https://releasebot.io/updates/macwhisper
- Import library from the Whisper Transcription app (16.1) — ? — https://releasebot.io/updates/macwhisper

### Team & admin
- MDM deployment, MDM option to turn off integrations (15.12) — direct download — https://docs.macwhisper.com/article/40-macwhisper-whisper-transcription-difference, https://releasebot.io/updates/macwhisper
- Volume licences (5 to 50+) — https://goodsnooze.gumroad.com/l/macwhisper
- Shared team workspace: not found.

### Developer (API, MCP, CLI)
- CLI `mw` — status, list and pick models, `mw transcribe` files or folders with `--speakers`, `--format`, `--model`, `--language`. txt/srt/vtt/csv for everyone; json/md/html/avid need Pro. Launches the app if needed. Meant for scripts and AI agents (updated 22 Jul 2026) — https://docs.macwhisper.com/article/57-macwhisper-command-line-tool
- API or MCP server: not found.

### Other
- Audio-only meeting capture. No screen or video recording found (it transcribes video files).
- Featured in Apple keynotes (vendor claim) — https://macwhisper.com

## Recent changes
Dates from releasebot.io (first-seen dates, not official) and 9to5Mac. No official changelog page found.
- 14 Jul 2026 — 14.0: editor view, lower idle CPU, redesigned AI services, Deepgram EU/US region; 14.1 adds Gladia.
- 23 Sep 2026 (9to5Mac) — 15.0–15.2: live meeting transcripts (beta), Nemotron 3 diarization up to 8 speakers, Qwen3-ASR, folders, Apple Intelligence/Siri/Shortcuts, Share menu.
- 14.8 / 14.8.1 — dictation audio export, Gemini cloud transcription with speakers.
- 14 Oct 2026 — 15.6: more UI languages, auto-stop meeting recording.
- 20–22 Oct 2026 — 15.7–15.8: live transcription GPU/Neural Engine changes to protect call camera effects; multi-dictation audio export; Qwen3-ASR opt-in on M1.
- 29 Oct 2026 — 15.9: new AI model support, better Qwen3-ASR language handling.
- 5 Nov 2026 — 15.10: meeting ends when the recorded app quits.
- 17 Nov 2026 — 15.11: mic/audio warnings while recording, rebuilt dictation overlay menu.
- 24 Nov 2026 — 15.12: meeting recording reliability, MDM integrations switch.
- 26–27 Nov 2026 — 16.0: voice recognition across recordings, redesigned meeting window; 16.0.1 YouTube fix.
- 3 Dec 2026 — 16.1: import from Whisper Transcription, Italian, better live meeting recovery.
- iOS app (App Store): 5.3 widgets (4 Nov), 5.4 pause/resume voice memos and a recording-loss fix (9 Nov), 5.5 double-storage fix (20 Nov), 5.6 log export.

## What users praise / complain about
Closed source, no issue tracker. Reddit could not be fetched (blocked), so Reddit threads are not included.

Praise:
- Gumroad: 4.5/5 from 3,015 ratings (80% five stars), 679,860 "sales" including free downloads — https://goodsnooze.gumroad.com/l/macwhisper
- Product Hunt: 4.9/5 from 7 reviews; accuracy "even with somewhat dodgy recordings", on-device, native feel, value — https://www.producthunt.com/products/macwhisper/reviews
- One-time price, no subscription (vendor and user quotes) — https://macwhisper.com
- Live meetings were near the top of its public roadmap before shipping; remembering speakers was "much-requested" (roadmap URL not found) — https://9to5mac.com/2026/09/23/macwhisper-update-brings-real-time-meeting-transcripts-improved-speaker-recognition-more/, https://9to5mac.com/?p=1084092

Complaints:
- Transcription loops (same sentence repeated dozens of times), skipped audio, "Remove duplicated segments" not working (Trustpilot, Nov 2025); poor quality even with Large models (Nov 2026) — https://ca.trustpilot.com/review/macwhisper.helpscoutdocs.com
- Support: refunds and invoices unanswered, a Pro purchase arriving without a licence key (Trustpilot 2.4/5, 6 reviews, Sep–Nov 2026) — https://ca.trustpilot.com/review/macwhisper.helpscoutdocs.com
- Whisper Transcription app: 3.9/5 from 178 ratings (US); an update broke speaker editing ("unknown" speakers) and split transcript from AI chat; "speaker identification needs a lot of improvement" — https://apps.apple.com/us/app/whisper-transcription/id1668083311
- Confusing two versions: dictation, meeting detection, all AI providers and the CLI only in the direct download; the App Store version is a subscription — https://docs.macwhisper.com/article/40-macwhisper-whisper-transcription-difference
- Meeting recording labelled beta with "occasional issues or data loss" in the docs — https://docs.macwhisper.com/article/30-record-meetings
- Dictation does not work in some apps (help article with a workaround) — https://macwhisper.helpscoutdocs.com/article/44-dictation-not-working-in-specific-apps

## Sources
Fetched 5 Dec 2026:
- https://macwhisper.com
- https://macwhisper.com/legal/privacy-policy
- https://goodsnooze.gumroad.com/l/macwhisper
- https://docs.macwhisper.com
- https://docs.macwhisper.com/article/40-macwhisper-whisper-transcription-difference (updated 6 Aug 2026)
- https://docs.macwhisper.com/article/30-record-meetings (updated 15 Jul 2025)
- https://docs.macwhisper.com/article/14-how-to-use-the-dictation-feature (updated 24 Feb 2025)
- https://docs.macwhisper.com/article/57-macwhisper-command-line-tool (updated 22 Jul 2026)
- https://docs.macwhisper.com/article/32-automatic-speaker-recognition-in-macwhisper (updated 20 Jul 2025)
- https://docs.macwhisper.com/article/33-macwhisper-for-ios (updated 2 Dec 2026)
- https://docs.macwhisper.com/article/22-assistant (updated 15 Jul 2025)
- https://apps.apple.com/us/app/whisper-transcription/id1668083311
- https://releasebot.io/updates/macwhisper
- https://9to5mac.com/2026/07/14/macwhisper-14-launches-with-a-new-transcript-editor-faster-performance-more/
- https://9to5mac.com/2026/09/23/macwhisper-update-brings-real-time-meeting-transcripts-improved-speaker-recognition-more/
- https://9to5mac.com/?p=1084092 (MacWhisper 16, 27 Nov 2026)
- https://www.producthunt.com/products/macwhisper/reviews
- https://ca.trustpilot.com/review/macwhisper.helpscoutdocs.com
- https://macwhisper.helpscoutdocs.com/article/44-dictation-not-working-in-specific-apps (search result only)

## Re-check 17 Dec 2026 (for sokki.org/vs/macwhisper)

Task: check again on the vendor's own pages, on 17 Dec 2026, the facts the comparison page
sokki.org/vs/macwhisper uses. Each fact has its source. "Unverified" means no vendor page says it.

**Price**
- Free: "€0 … Free forever"; Pro: "Pay Once, €64 / license, Includes lifetime updates". No sale
  banner on 17 Dec (on 5 Dec a Black Friday banner showed €64) — https://macwhisper.com
- Gumroad: single Pro licence (personal use) €69; 5 licences €59 each, 10 €54, 20 €49, 50 €47;
  "One time payment, no subscription"; 7-day refund; 25% off for journalists, students,
  non-profits — https://goodsnooze.gumroad.com/l/macwhisper
- Direct version: one-time lifetime licence, no subscription. App Store version: in-app purchases
  with weekly, monthly, yearly subscriptions — https://docs.macwhisper.com/article/40-macwhisper-whisper-transcription-difference
- App Store "Whisper Transcription" (US): free with IAP: Pro $6.99, $8.99, $29.99 (periods not
  shown); Pro Lifetime $69.99 and $79.99; Pro & Assistant $12.99; Assistant $5.99 weekly,
  $9.99 monthly, $89.99 yearly — https://apps.apple.com/us/app/whisper-transcription/id1668083311
- Assistant: optional subscription; cloud transcription "on our powerful servers", summaries,
  chat, translation into 30+ languages (macOS); advises not to use it with sensitive data. No price
  on the page — https://docs.macwhisper.com/article/22-assistant
- iOS: "all features, including local models, are free to use" — https://docs.macwhisper.com/article/22-assistant

**Free vs Pro** (Gumroad lists "Full Feature List" (free) and "MacWhisper Pro") — https://goodsnooze.gumroad.com/l/macwhisper
- Free list: file transcription (mp3, wav, m4a, ogg, opus, mov, mp4), mic recording, 100 languages,
  editor, full-text and speaker search, folders, .srt/.vtt/csv/dote/docx/pdf/md/html export,
  .whisper files, filler-word removal, "System wide dictation with Whisper", "Automatically record
  meetings in Zoom, Teams, Webex, Skype, Chime, Discord and more", Apple Intelligence/Shortcuts,
  "some models are only fully available for Pro users".
- Pro only: Parakeet v2/v3 (M-series), Qwen3-ASR (macOS 26 + M-series), WhisperKit and distilled
  models, automatic speaker recognition (local, M-series only; or ElevenLabs/Deepgram), Nemotron 3
  diarization, voiceprints across files, realtime meeting transcription with speakers (WhisperKit
  and Parakeet only), "Record and transcribe system audio (to record meetings for example)", batch,
  YouTube, watch folders, live captions with translation, CLI for scripts and AI agents,
  Notion/Make/n8n/Zapier/Obsidian/webhooks, custom export formats, all AI providers (own key or
  Ollama), cloud transcription with own key, dictation grammar cleanup (needs an AI service),
  menu bar app, Global.
- Conflict, unverified: the free list names automatic meeting recording, the Pro list names system
  audio recording "to record meetings". The meetings help page doesn't say. Treat meeting recording
  of the other side as Pro until tested.
- AI dictation prompts need "an active MacWhisper Pro license" and your own AI key —
  https://docs.macwhisper.com/article/14-how-to-use-the-dictation-feature

**Where it runs**
- "We use local models to transcribe your files"; you can switch between remote and local models —
  https://macwhisper.com. Gumroad: "All transcription is done on your device, no data leaves your
  machine" — https://goodsnooze.gumroad.com/l/macwhisper
- Cloud speech optional: own key for OpenAI, ElevenLabs, Deepgram, Groq, Gladia, custom Whisper
  servers (Pro) — Gumroad; all OpenRouter transcription models (16.3) — https://releasebot.io/updates/macwhisper
  (third-party mirror of release notes)
- Summaries and chat: own API key (OpenAI, Anthropic, Groq, xAI, Azure, Deepseek, Google,
  OpenRouter, custom OpenAI-compatible) or "local AI models with Ollama and LM Studio" —
  https://macwhisper.com. No built-in local LLM found. Or the Assistant subscription (cloud).
- Privacy policy still dated 14 Feb 2024: "No data (audio, text or other) leaves your device";
  anonymous licence analytics — https://macwhisper.com/legal/privacy-policy

**Meetings**
- "No bots joining"; Zoom, Teams, Webex, Skype, Chime, Discord; "Automatic meeting start and end
  detection" — https://macwhisper.com
- Meeting detection only in the direct version — https://docs.macwhisper.com/article/40-macwhisper-whisper-transcription-difference
- Help page (still dated 15 Jul 2025): beta, "occasional issues or data loss", remote people
  "grouped as one speaker", no FaceTime — https://docs.macwhisper.com/article/30-record-meetings
  (outdated against Gumroad's realtime meeting transcription with speaker recognition)
- Speaker recognition: local WhisperKit models or ElevenLabs/Deepgram — https://docs.macwhisper.com/article/32-automatic-speaker-recognition-in-macwhisper;
  Pro, local only on M-series Macs; voiceprints across files Pro — https://goodsnooze.gumroad.com/l/macwhisper
- Calendar integration: still not found.

**Dictation**
- System-wide dictation with Whisper is in the free list — https://goodsnooze.gumroad.com/l/macwhisper
- Direct download only: "Dictation is only available in MacWhisper sold on www.macwhisper.com, not
  on the App Store version" — https://docs.macwhisper.com/article/14-how-to-use-the-dictation-feature

**Platforms and other**
- Mac (macOS 14+, M-series recommended, Intel works; >8 GB RAM for Medium/Large) —
  https://goodsnooze.gumroad.com/l/macwhisper. iPhone, iPad, Mac, Vision Pro via Whisper Transcription
  (iOS 18+, macOS 15+, visionOS 2+) — https://apps.apple.com/us/app/whisper-transcription/id1668083311.
  No Windows, Linux, Android on any vendor page.
- iOS: Whisper keyboard dictates in any app; local models need iPhone 15 or newer —
  https://docs.macwhisper.com/article/33-macwhisper-for-ios. The App Store text says iPhone 13 or
  newer / M-series iPad — https://apps.apple.com/us/app/whisper-transcription/id1668083311 (conflict).
- Account: none found; Pro is a licence key ("fill in your license key") — https://goodsnooze.gumroad.com/l/macwhisper
- Open source: no. Closed; builds on whisper.cpp — https://goodsnooze.gumroad.com/l/macwhisper
- Offline: local transcription works offline — https://macwhisper.com
- CLI `mw` (status, models, transcribe; json/md/html/avid need Pro), talks to the running app over a
  local socket — https://docs.macwhisper.com/article/57-macwhisper-command-line-tool. API or MCP
  server: not found on any vendor page or help center index — https://docs.macwhisper.com
- Languages: 100+ transcription languages — https://goodsnooze.gumroad.com/l/macwhisper; app UI in
  10 languages (App Store) — https://apps.apple.com/us/app/whisper-transcription/id1668083311
- Ratings: Gumroad 4.5/5 from 3,077 ratings, 699,236 "sales" incl. free downloads; App Store 3.9/5
  from 179 ratings (US).

**Where MacWhisper is clearly stronger than a free local app**
- File work: many input formats, YouTube URLs, batch, watch folders, podcasts per track —
  https://goodsnooze.gumroad.com/l/macwhisper
- Subtitles: .srt/.vtt, inline video player, several subtitle languages, translated subtitles,
  live captions; 16.4 (Dec 2026) made subtitle splitting configurable — https://releasebot.io/updates/macwhisper
- iPhone, iPad and Vision Pro app with a dictation keyboard
- Many cloud speech providers and AI providers to choose from
- Export formats (.docx, .pdf, .html, .dote, custom) and integrations (Notion, Obsidian, Zapier, Make, n8n)
- Many model choices: Whisper, Parakeet, Qwen3-ASR, Cohere Transcribe 2 (16.2)
- Polish and track record: Apple-keynote featured (vendor claim), ~700k Gumroad downloads

**Changed since 5 Dec 2026**
- macwhisper.com still shows €64 but the Black Friday banner is gone; Gumroad single licence still €69.
- App Store Pro Lifetime now $69.99 and $79.99 (was $89.99 and $99.99).
- New releases (dates first seen by releasebot.io): 16.2 (10 Dec, Cohere Transcribe 2 and Nano
  on-device, 14 languages), 16.3 (11 Dec, all OpenRouter transcription models with EU/US region,
  automatic summaries mentioned in bugfixes), 16.4 (16 Dec, better subtitle splitting, Control+1–9
  speaker keys). 16.2 confirmed also by https://www.switchingtomac.com/macwhisper-16-1-library-import-whisper-transcription/
- Gumroad ratings 3,077 (was 3,015); downloads 699,236 (was 679,860); App Store 179 ratings (was 178).
- Gumroad free list now names automatic meeting recording (see conflict above; not checked whether
  it was there on 5 Dec).

**Unverified**
- Whether recording the other side of a call needs Pro (conflicting Gumroad lists).
- Billing periods of App Store Pro $6.99/$8.99/$29.99; the Assistant price on the vendor's own site.
- Release dates are releasebot.io first-seen dates, not an official changelog.
