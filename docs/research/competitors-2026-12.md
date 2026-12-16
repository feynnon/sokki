# Dictation and meeting-notes apps: market overview (December 2026)

Per-app files, the feature matrix and the gap list: [`competitors/`](competitors/README.md) (5 Dec 2026).

Checked 3 Dec 2026, from each vendor's own pricing page, docs, privacy policy or GitHub repo
(fetched that day; a few prices were served in EUR because the fetch came from the EU). Nothing
here is from memory. Prices and plans change often: re-check before quoting this after
February 2027.

**Task (Robin, 3 Dec 2026, via the CEO):** the launch texts should say what readers think when
they compare apps, name the apps they know, and say fairly where each one's catch is. "Hier hat
jemand seine Hausaufgaben gemacht." This file is the evidence behind those texts.

## Short version

- **Bots are on the way out.** Granola, Notion, Zoom and Teams never needed one; Otter, Fireflies
  and tl;dv now ship a botless desktop app; Fathom has a botless Mac beta (April 2026). A bot is
  still the default way in for Fathom and tl;dv.
- **Botless almost always means cloud.** Every commercial app above transcribes or summarises on
  its own or a third party's servers. Granola and Fathom train on de-identified meeting data unless
  you opt out, Otter's policy names training on de-identified recordings and transcripts; Fireflies, tl;dv, Notion, Zoom and Microsoft
  promise not to.
- **Dictation and meetings are merging.** Wispr Flow, Aqua, Superwhisper (Pro), Granola and
  Fireflies now do both. So "two apps" is no longer a pain with every vendor.
- **Local costs extra with the polished apps.** Superwhisper puts NVIDIA's open Parakeet model,
  meetings and system audio in Pro ($8.49/month); MacWhisper puts Parakeet and system audio in
  Pro (€69 once); Meetily puts speaker identification in Pro ($10/user/month).
- **Free limits:** Granola shows 30 days of meeting history; tl;dv keeps recordings up to
  3 months and writes AI notes for 10 meetings; Fireflies stores 400 minutes per team; Otter gives
  300 minutes a month, 30 per meeting; Zoom 3 summaries a month.
- **Free, local, open source:** Handy and VoiceInk (dictation only), Meetily and Yogurt (meetings
  only), OpenWhispr and Muesli (both). **Muesli is closest to Sokki**: Mac, dictation plus
  meetings, local by default, summaries with a local model or Claude Code. It labels speakers but
  can't name them yet.

Where Sokki stands against this (true on `meetings` as of 3 Dec 2026): recordings stay on the
Mac; no bot, no account, no paid tier; dictation, meetings and autocorrect in one app; voices named
once are remembered; an optional notice in the meeting chat and the notes mailed from the user's
own mailbox; workflows hand tasks to the user's Claude Code or Codex. Its weak spots: Mac only, and
the built-in summary model is clearly behind the user's own Claude Code (`KNOWN_ISSUES.md` R16,
`summary-mixups-2026-12.md`). With Claude Code or Codex the transcript goes to that vendor.

## Meeting notes

| App | Price (free / paid) | Bot | Where it runs | The catch | Done well | Sources |
|---|---|---|---|---|---|---|
| Granola | Free: "Meeting history 30 days"; Business $14/user/month | none | Cloud: Deepgram/Assembly for speech, OpenAI/Anthropic for notes; notes and transcripts "stored indefinitely by default" on US AWS | transcripts in its cloud; trains on anonymised data unless you opt out; free plan shows 30 days | no bot, any call app; voice typing now free | granola.ai/pricing, /security, /voice-typing |
| Fathom | Free: unlimited recordings; Premium $20 ($16 yearly) | default; botless Mac beta since Apr 2026 (Zoom, Meet, Slack; Teams "coming soon") | Cloud, recordings stored | bot by default, "can get stuck waiting for admission" in Zoom waiting rooms; de-identified data may train its models unless you opt out | generous free plan | fathom.ai/pricing, /privacy, /features/bot-free-capture; help.fathom.video/en/articles/448704; TechCrunch 15 Apr 2026 |
| Otter | Free: 300 min/month, 30 min/meeting; Pro $16.99 ($8.33 yearly) | botless desktop app or visible bot | Cloud | free limits; trains on de-identified recordings and transcripts | Mac and Windows app without bot | otter.ai/pricing, /privacy-policy, /blog/bot-free-ai-notetakers |
| Fireflies | Free: 400 min storage/team, limited summaries; Pro $18 ($10 yearly) | bot is the main mode; botless desktop app | Cloud | free storage cap; all in its cloud | no-training promise; free dictation (Fireflies Talk) | fireflies.ai/pricing, /desktop, /security, /talk |
| tl;dv | Free: recordings kept up to 3 months, AI notes for 10 meetings; Pro €29 (€18 yearly) | bot via extension; botless desktop app | Cloud (EU company) | free retention and note cap; bot is the main mode | EU-based, no-training promise | tldv.io/app/pricing, /google-meet, /privacy |
| Notion AI Meeting Notes | Business plan only (€19.50/seat) | none | Cloud; sub-processors OpenAI, Anthropic, Baseten, X.AI, AssemblyAI | paid plan; audio to five sub-processors | notes land in Notion | notion.com/help/ai-meeting-notes, /help/ai-meeting-notes-security-and-privacy |
| Zoom AI Companion ("ZoomMate") | Free: summaries for 3 meetings/month; paid add-on | none in Zoom; optional bot for Meet/Teams since Aug 2026 | Cloud | 3 free summaries; full use needs a Zoom plan | built into Zoom; no training on content | zoom.com/en/products/ai-assistant, /whats-new, /trust/privacy |
| Teams intelligent recap | Teams Premium $10/user/month or Copilot Business $18, on top of Microsoft 365 | none | Microsoft cloud; needs a saved transcript | Teams meetings only; extra licence; attendees don't get the recap | stays inside the company's Microsoft 365 | learn.microsoft.com/en-us/microsoftteams/intelligent-recap-calls-meetings; microsoft.com/…/teams/premium |
| Meetily | Community edition free (MIT); Pro $10/user/month yearly | none | Local; cloud summary optional | speaker identification and meeting auto-detect are Pro; no dictation; 239 open issues (e.g. #228 crash at record start, #456 GPU unused) | local, MIT, Windows/Mac/Linux | github.com/Zackriya-Solutions/meetily, meetily.ai/pricing |
| Yogurt (FrigadeHQ) | free, MIT | none | Local (whisper.cpp/Parakeet, llama.cpp) | three weeks old; notes only; speaker names fail in some call apps (#83, #138, #230); no own API key yet (#25) | local, no account, Mac/Windows/Linux | github.com/FrigadeHQ/yogurt |
| Shadow (Taper Labs; added 16 Dec) | Free: unlimited recording and transcripts, no AI notes; Plus $12 ($8 yearly) | none | Speech, speakers and voices on the Mac (Apple silicon only); notes, Ask, titles and name matching through OpenAI/Google/Anthropic, no local LLM, no own key | account required; Mac only; AI notes only in the cloud and paid | speaker names read live from Zoom/Teams/Meet/Slack; voices matched only against the invitees; Obsidian vault agents read | shadow.do/pricing, /help/review-a-meeting, /blog/v2-5-speaker-1-has-a-name-now, /help/privacy-and-data |
| Muesli (Muesli-HQ) | free, MIT | none | Local by default; summaries via API keys, ChatGPT sign-in, Claude Code, Ollama | Apple Silicon Mac only; speakers labelled, not named (#31, #638); #496 dictation can't pick an external mic | dictation + meetings, local, own Claude Code | github.com/Muesli-HQ/muesli, muesli.works |

## Dictation

| App | Price (free / paid) | Meetings? | Where it runs | The catch | Done well | Sources |
|---|---|---|---|---|---|---|
| Wispr Flow | Free: "Limited words per week" (number not published); Pro $15 ($12 yearly) | yes, botless notetaker | Cloud: "Transcription always occurs on the cloud" | every word goes to its servers | polished, Mac/Windows/iPhone/Android | wisprflow.ai/pricing, /data-controls |
| Superwhisper | Free: all Whisper models; Pro $8.49/month, $84.99/year, $249.99 once | Pro (free trial words only) | Local or cloud | Parakeet (open model, runs on your Mac), meetings and system audio are Pro | free unlimited local Whisper dictation | superwhisper.com/docs/billing/plans, /docs/models/voice |
| MacWhisper | Free version; Pro €69 once | Pro (system audio, speaker recognition) | Local by default | Parakeet, system audio and speakers need Pro; strongest at file transcription | one-time price | goodsnooze.gumroad.com/l/macwhisper |
| Aqua Voice | Free: 2,000 words, 3 meetings; Pro $10–12 | yes, botless | Cloud: "there is no offline mode" | cloud only; with Privacy Mode off, dictation audio is stored "to provide and improve the Services" | own model (Avalon), all platforms | aquavoice.com/pricing, /download, /privacy |
| Willow | Free: the "weaker" model; Pro $12–15 | not found | Cloud by default; offline mode exists | free tier gets a weaker model; zero data retention only on Business ($28+) | all platforms | willowvoice.com/pricing, /privacy-policy |
| Apple Dictation | free, built in | no | on device or Apple's servers, by language/device | stops after 30 s of silence; no meetings | already installed | support.apple.com/guide/mac-help/use-dictation-mh40584/mac; apple.com/legal/privacy/data/en/ask-siri-dictation |
| Handy (Sokki's base) | free, MIT | no ("One tool, one job") | Local | dictation only; open bugs, e.g. #502 pastes the clipboard instead of the spoken text | free, offline, Mac/Windows/Linux | handy.computer, github.com/cjpais/Handy |
| OpenWhispr | Free: local dictation unlimited, cloud 2,000 words/week, 5 h meetings/month; Pro $6.67/user/month yearly | yes | Local or cloud | metered cloud tiers; 280 open issues, e.g. #462 Whisper hallucinations in silence, #1280 note recording ignores the custom endpoint | MIT, Mac/Windows/Linux, meetings with diarization | openwhispr.com/pricing, github.com/OpenWhispr/openwhispr |
| VoiceInk | $25+ once after a 7-day trial (source GPL-3.0) | no ("not planned", #31, #199) | Local | Mac and dictation only | local Whisper and Parakeet, one-time price | tryvoiceink.com/buy, github.com/Beingpax/VoiceInk |

## Re-check, 5 Dec 2026: Wispr Flow, OpenWhispr, MacWhisper

**Task (Robin, 5 Dec):** a tester asked "what's the advantage over Wispr Flow, OpenWhispr & co?";
research what these three really do so the answer doesn't underrate them. Vendor pages and README
only, fetched 5 Dec.

- **All three take meeting notes without a bot.** "Meetings without a bot" is no edge over any of
  them. Wispr Flow's Notetaker: Mac, Windows, iPhone; speakers named, summary, next steps; Zoom,
  Meet, Teams, Slack huddles, in person. MacWhisper: "Automatically record meetings in Zoom, Teams,
  Webex, Skype, Chime, Discord", with start/end detection. OpenWhispr: auto-detects Zoom, Teams,
  FaceTime, plus calendar links (Google, Microsoft, Apple).
- **Wispr Flow** stays cloud-only ("Transcription always occurs on the cloud"). "Privacy Mode" is now
  the "Improve the model for everyone" switch; audio is discarded after transcription. Dictation
  extras: styles per app, snippets, dictionary, Command Mode. Free plan: a weekly word allowance
  (homepage FAQ: 2,000 words). Pro $12/month yearly, $15 monthly.
- **OpenWhispr** is the closest open-source rival. MIT; macOS (Apple silicon and Intel), Windows,
  Linux; iOS app with Pro. Local speech models Whisper, Parakeet, Cohere Transcribe; "local speaker
  diarization ... with voice fingerprint recognition across meetings, no cloud required"; local LLM
  via llama.cpp; "all core features ... work with local models or cloud providers"; custom
  dictionary learned from corrections; voice agent (Agent mode is Pro); file and YouTube import;
  semantic search; MCP server and API. Free: 5 h of meeting recordings a month (the README lists
  it under OpenWhispr Cloud; whether local-only meetings count is not stated). Pro $80/year:
  20 h meetings; Business $160/year: unlimited.
- **MacWhisper** is local and strongest at files: formats, YouTube, batch, watch folders, subtitle
  export, speaker recognition, Notion/Obsidian/webhook export, CLI. Dictation with app-specific
  prompts; summaries and chat through your own API key or Ollama/LM Studio. Closed source. Pro now
  €64 once (was €69 on 3 Dec, fetched from the EU). Dictation and meeting detection only in the
  direct download, not the App Store version.

**What is left for Sokki against these three** (Sokki facts from README.md on `meetings`, 5 Dec):
autocorrect while typing in apps macOS leaves alone (none of the three has it); summaries on the
Mac with a built-in model and no setup (MacWhisper needs Ollama/LM Studio or a key; OpenWhispr's
local summaries not confirmed); no paid tier and no meeting-hour cap (OpenWhispr 5 h/month free,
MacWhisper Pro €64, Wispr cloud); open source (vs Wispr, MacWhisper). Against OpenWhispr the gap is
small: it runs on Windows and Linux and has an iOS app, Sokki doesn't.

Sources: wisprflow.ai, wisprflow.ai/pricing, wisprflow.ai/privacy, wisprflow.ai/data-controls
(updated 18 Aug 2026); openwhispr.com, openwhispr.com/pricing, github.com/OpenWhispr/openwhispr;
macwhisper.com, docs.macwhisper.com (article 40, updated 6 Aug 2026).

## Not verified

Whether Granola hides or deletes notes older than 30 days on the free plan (the page says only
"Meeting history 30 days"); Wispr's free word cap; Aqua's Privacy Mode default; which Otter plans
include the botless app; the asterisk on tl;dv's "up to 3 months"; USD prices for Notion, Zoom,
tl;dv and MacWhisper.

## How the launch texts use this

Fair and sourced only: name what each app does well next to its catch; for open-source tools, only
facts from their own README or open issues; "can get stuck" for Fathom, not "often"; "shows 30 days
of history" for Granola, not "deletes". The texts themselves are not in the repo.
