# Yogurt
Checked 5 Dec 2026. Vendor: Frigade Inc. (Windows installer "signed by Frigade Inc."; site says backed by Y Combinator; country not stated). Website: https://yogurt.so.

**Hands-on (28 Dec 2026):** used as a normal user would (black box), see [`../competitors-hands-on-2026-12.md`](../competitors-hands-on-2026-12.md#per-app).

**One line:** free, fully local meeting notes for Mac, Windows and Linux: records mic + call audio, transcribes and summarises on the computer, names speakers from Zoom/Teams/Meet, answers questions across meetings. No dictation. Launched mid-November 2026 and ships several releases a day.

**Platforms:** Mac yes (Apple Silicon, macOS 14.4+) · Windows yes (10 v2004+, x64) · Linux yes (x64 AppImage, Ubuntu 22.04+) · iOS beta (source in `ios/`, "no App Store version yet", install yourself from Xcode, iOS 26+) · Android no · web no. All need 8 GB RAM.

**Licence:** MIT (https://github.com/FrigadeHQ/yogurt, 4,213 stars, 65 open issues on 5 Dec 2026; repo created 10 Nov 2026).

**Pricing:** free. "Yogurt is free and open source under the MIT license. No account is needed." No paid plan listed.

**Where it runs:** all local. Speech: Parakeet TDT 0.6B v3 (English + 24 European languages) and Whisper (large-v3-turbo or smaller by hardware) through whisper.cpp; Apple SpeechAnalyzer for live words on supported Macs. Voice separation: TitaNet Large via sherpa-onnx. Notes and answers: local Gemma 4, gpt-oss or Qwen3 through llama.cpp, picked for the hardware. "There is no telemetry." Online only for model downloads, update checks and an optional calendar link. "Yogurt has no server that receives them, so nobody at Yogurt can read them." Models "don't learn from your meetings." Audio saved by default, can be turned off.

**Account required:** no.

## Features

### Dictation
- None found (no dictation in README, site or help).

### Meetings
- Botless capture — mic + system audio, any call app — Free — https://github.com/FrigadeHQ/yogurt#faq
- Call detection — Zoom, Teams, Meet; browser calls via tab title or a nearby calendar event with a call link; offers to record, never starts on its own; switch to turn detection off (29 Nov) — Free — README FAQ, https://yogurt.so/updates
- Automatic stop when the call ends — Free — README
- Meeting reminders — countdown before calendar meetings with others (4 Dec) — Free — https://yogurt.so/updates
- Live transcript — Free; slow computers transcribe after the meeting; choose live / after / on request (30 Nov) — README, updates
- Speaker names from the call app — reads names from Zoom, Teams and Meet (Mac via Accessibility; Windows/Linux too per README) — Free — README
- Voice labels (Speaker 1, Speaker 2) for the other side — beta (2 Dec) — Free — https://yogurt.so/updates
- Languages — 99 languages; Auto follows each side and mid-meeting switches; English by default — Free — README FAQ
- Custom vocabulary — names and words spelled right — Free — README FAQ
- Upload a file — MP3, M4A, WAV → transcript and notes — Free — README FAQ
- Calendar — macOS calendars via system access (choose calendars), private calendar link on Windows/Linux; attendees used for notes — Free — README FAQ, https://github.com/FrigadeHQ/yogurt/blob/main/docs/README.md
- Save audio on/off — Free — README FAQ
- Own notes during the call, merged into the summary — Free — README
- iPhone app — records, transcribes, writes draft notes and searches on the phone (Apple Intelligence for notes); syncs with the computer over local Wi-Fi with a pairing code, nothing through the internet — beta, self-install — https://github.com/FrigadeHQ/yogurt/blob/main/ios/README.md

### Notes & AI
- Summaries — written from the conversation and your notes; summary language selectable (17 Nov) — Free — README, updates
- Summary timing — after the call or on request (30 Nov) — Free — updates
- Ask — questions across one meeting, a folder or all meetings, answers link to sources; step-by-step search (4 Dec) — Free — README FAQ, updates
- Folders and search — by folder, title, notes or transcript — Free — README
- Templates — not found
- Action items — not listed as a separate feature — not found
- Own API key or server — not available; open request #25 — https://github.com/FrigadeHQ/yogurt/issues/25

### Integrations & export
- Copy notes or transcripts; save as Markdown — Free — README
- Markdown folder copy of every meeting, kept up to date (works with Obsidian, Dropbox, Google Drive) (28 Nov) — Free — updates
- Yogurt for Obsidian plugin (4 Dec) — Free — updates
- Granola import via Connect, full history (2 and 4 Dec) — Free — updates
- Backup and restore to one ZIP, works across Mac/Windows/Linux — Free — docs/README.md
- No Slack, Notion or CRM integrations found.

### Team & admin
- None.

### Developer (API, MCP, CLI)
- Local MCP server — read meetings, notes, transcripts, saved audio and calendar details; write (filing, renaming, notes, recording) only with a second switch; off by default; Unix socket 0600 / Windows named pipe; `npx yogurt-mcp` (2 Dec) — Free — README FAQ, updates
- CLI — not found

### Other
- 32 app languages — Free — README FAQ
- Homebrew cask — Free — README
- Hardware check picks transcription and notes models during setup — Free — README FAQ

## Recent changes
All releases since launch (v0.3.98 to v0.3.109 between 1 and 4 Dec alone). From https://yogurt.so/updates:
- 4 Dec: Granola import with attendees and full transcripts, meeting reminder countdown, step-by-step Ask for everyone, Obsidian plugin, folder notes keep Obsidian properties.
- 3 Dec: Ask reads selected transcripts before giving up; iPhone app reconnects after network changes.
- 2 Dec: speaker voice labels (beta), `npx yogurt-mcp`, meeting language choice with Auto, audio saved with folder copies, Zoom name matching across formats.
- 30 Nov: choose when transcription and summaries happen; transcribe after the call to save battery.
- 29 Nov: new Parakeet model; Teams names in any Teams language; settings search; detection off switch.
- 28 Nov: Markdown folder copy of each meeting.
- 23–24 Nov: Teams speaking indicator, 1:1 caller names; sidebar folders.
- 19–21 Nov: audio file import; MCP access for AI apps.
- 16–18 Nov: Ask scope, summary language, private calendar link on Windows/Linux, multi-language transcription.

## What users praise / complain about
Praise:
- 4,213 stars in under four weeks; site counts "97 changes this month" — https://github.com/FrigadeHQ/yogurt , https://yogurt.so/

Complaints:
- Speaker names fail in Teams on Windows (#83, 29 comments) and macOS (#138, 11 comments) — https://github.com/FrigadeHQ/yogurt/issues/83 , https://github.com/FrigadeHQ/yogurt/issues/138
- Poor transcription quality outside English (#107, 17 comments) — https://github.com/FrigadeHQ/yogurt/issues/107
- Freezing (#82, 10 comments) — https://github.com/FrigadeHQ/yogurt/issues/82
- No names when the call window is in the background (#112, 9) and Zoom 7.2.5 gallery view attribution failing (#230, 7) — https://github.com/FrigadeHQ/yogurt/issues/112 , https://github.com/FrigadeHQ/yogurt/issues/230
- Live transcript widget pops up on its own and can't be moved (#217, 5) — https://github.com/FrigadeHQ/yogurt/issues/217

Top asks (by reactions): transcription-only mode without the notes model (#29, 6), own server or API key (#25, 4), correcting misheard words in a transcript (#63, 3), keep and search screens shared in a call (#204, 2), delete recordings after a set time (#64, 2), release notes before updating (#73, 2), auto-start recording on detected calls (#200), direct Google Calendar sign-in (#90), import from Granola/Markdown/CSV (#91, partly shipped 4 Dec).

## Sources
- https://yogurt.so/
- https://yogurt.so/updates
- https://github.com/FrigadeHQ/yogurt (README, repo metadata via GitHub API)
- https://github.com/FrigadeHQ/yogurt/blob/main/docs/README.md
- https://github.com/FrigadeHQ/yogurt/blob/main/ios/README.md
- https://github.com/FrigadeHQ/yogurt/issues (open issues by reactions and comments, via `gh`)
- https://github.com/FrigadeHQ/yogurt/releases
