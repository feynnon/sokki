# Competitors, hands-on: how the apps feel (28 Dec 2026)

**Task (Robin, 28 Dec 2026):** "could you install dictation and meeting note apps that fit this
style, that have a free tier? To let an agent play with them and see if we don't find any further
inspiration in such apps maybe?" Agreed rule: **black box only.** Agents used the apps the way a
normal user would. Nobody decompiled anything, read app bundles, or copied code or prompt text.
What follows is ideas and UX patterns only.

The desk research from vendor pages (5 Dec) is in [`competitors/`](competitors/README.md). This
file adds what those pages can't show: onboarding, the first minute, empty states, file import,
speed, the notes layout, speaker naming, settings and paywalls.

## How it was done

- 11 apps, free tier or trial, installed with `brew install --cask`, all on one Mac (M1 Pro,
  32 GB, macOS 26). Each app ran on a hidden virtual display (backstage) and was driven only
  through Accessibility. Afterwards each was uninstalled with `--zap`.
- **No microphone, no permission grants, no accounts.** Live dictation, live meetings and
  anything behind a sign-in were not tested. Each app's notes say what stayed behind the wall.
- **Test audio was synthetic:** made with macOS `say`, 16 kHz WAV. It had three files: German
  dictation, 10 s, with the names Lisa and Thomas and the words "Release Notes" and "Budget";
  English, 8 s; and a two-voice English planning meeting, 30 s, with 6 turns, one decision and
  three tasks. Speed is wall clock from start to text, measured once per app on a busy Mac.
  Treat the numbers as rough.
- Screenshots (88, 25 of them in the report) stay out of this public repo: they show other
  vendors' apps. The HTML report with the key screens is private (`share`); its source and all
  screenshots are in Robin's reports folder (`reports/competitors-hands-on*`).
- Not tested: Fathom (installed on this Mac and signed in to a real account, so it would show
  real meetings), Otter, Fireflies and tl;dv (bot-first, web and account), Aqua and Willow
  (account first). Talat and Daisy have no free cask.

### Speed and quality on the synthetic files

| App | Engine (free) | German 10 s | Meeting 30 s | Speakers in the meeting | Notes |
|---|---|---|---|---|---|
| VoiceInk | Whisper Tiny, local | 1.9 s for all 3 files | (in the 1.9 s) | none | German: 2 wrong words |
| Spokenly | Cloud (default!) | 3.1 s | 3.0 s | 2, all 6 turns right | German near perfect |
| MacWhisper | Large v3 Turbo, local | 7.0 s (first load) | 5.5 s (CLI 3.4 s) | none on free | all words right; full stops became commas |
| OpenWhispr | Whisper Small, local | 1.8 s | 13.6 s (with speakers) | 2, all 6 turns right | German: 1 wrong word |
| Muesli | Apple Speech (meetings) / Cohere Nano (CLI) | 4.1 s (CLI) | 50 s (first import) | collapsed into "Multiple speakers" | German perfect via CLI |
| Meetily | Parakeet v3, local | 1.3 s | < 5 s | none | English perfect; German dropped 1 word |
| Yogurt | Parakeet, local | 1.3 s | < 10 s, speakers +5 s | 2, turns shifted by a sentence | German perfect |

Not measured: Superwhisper (file transcription is Pro), Wispr Flow and Granola (account wall),
Handy (blocked at the Accessibility step).

## Per app

### Handy 0.10.3 (local dictation; Sokki is a fork of it)
- **Stood out:** The new onboarding is the same as Sokki's. It uses the same screens and the
  same strings ("Two permissions, then you're set", "Allow both to continue"): a language picker
  with chips preselected from the macOS languages, then a permission step. Handy and Sokki now
  share this flow.
- **Steal:** the tray's Language submenu lists only the languages you picked, plus "Other
  languages".
- **Annoyed:** there's no way past the permission step without Accessibility, so you can't look
  at settings or transcribe a file first. Sokki has the same block, see idea 1.

### VoiceInk 2.31 (local dictation, 7-day trial, then a licence)
- **Stood out:** everything hangs on "Modes". A mode switches on by itself per app, website or
  trigger word, and comes in ready bundles ("Email +10", "Messaging +13"). The model catalogue has
  43 models with filter chips, and it found a running Ollama by itself. Files dropped on the app
  queue as rows that expand in place.
- **Steal:** modes that pick themselves per app from ready bundles. "Paste last (original)" next
  to "Paste last (enhanced)", and "Retry last transcription", as hotkeys. A vocabulary that
  suggests a word after one correction and can take names from the screen.
- **Annoyed:** with no mode set up, file transcription sits at "Waiting" with no hint why.
  Saving a mode without a name fails silently. A trial banner sits above everything.

### Spokenly 2.36.18 (dictation, local and cloud)
- **Stood out:** the best file flow. A "Ready to transcribe" sheet shows file, length, model and
  one "Identify speakers" switch, and ⏎ starts it. The document then opens by itself with an AI
  title. A Speakers panel says "rename everywhere" and "removing a speaker keeps the text". Export
  goes to TXT, SRT, VTT, Markdown and Final Cut. "Press Return to send" can be set to apply only
  in agents and terminals. Home shows your speaking pace against 40 wpm typing.
- **Steal:** the one-sheet file import, the speakers panel, subtitle export, and Return-to-send
  for agents and terminals.
- **Annoyed:** the default engine is cloud, while onboarding says "recordings are saved locally".
  An MCP server is on by default, and any local app can then read transcripts. The onboarding has
  no skip.

### Superwhisper 3.9.1 (dictation; meetings and file transcription in Pro)
- **Stood out:** the calmest onboarding of the 11, 4 small cards. The shortcut step shows a
  picture of the real keyboard zoomed in on the key. The mode card says plainly what the free plan
  runs ("Whisper Medium on your Mac, with no formatting"). Vocabulary is one field: ⏎ adds a
  word, ⌘⏎ turns it into a replacement. Modes are plain JSON files in a user folder.
- **Steal:** the keyboard picture for the hotkey, the honest one-line plan note where you choose,
  and the one-field vocabulary.
- **Annoyed:** you can't go on until you really press the hotkey. The mic goes live on the mic
  test without a word. Opening a file shows a paywall. Uninstalling leaves the user folder and
  the permissions behind, so a reinstall quietly brings back old data.

### MacWhisper 16.4 (file transcription; dictation and meetings in Pro)
- **Stood out:** opening a file goes straight to the transcript, with no dialog and no
  permission. There's a Segments view (one card per segment) next to the flowing view, and the
  export sheet shows a live preview. An `mw` CLI comes with the app (`--persist` saves into the
  app's history).
- **Steal:** open-a-file-and-done, the Segments view, the export preview, and asking for a
  permission in context (none until you open Dictation).
- **Annoyed:** two sales screens with a 24-hour countdown before first use. A 626 MB model
  downloads without asking and then "optimises" for about 3.5 minutes. Free can't export a .txt
  in the app, but the CLI can.

### Wispr Flow 1.6 (cloud dictation, now also meeting notes)
- **Stood out:** a hard account wall; even Settings needs an account. Its slides show a new
  meeting notetaker: My thoughts, Transcript and Summary, a live bar with "Ask anything" and a
  **"What did I miss?"** button. A breadcrumb shows all 5 onboarding steps up front. The app menu
  doubles as a status board: words dictated, dictionary words, copy last transcript.
- **Steal:** "What did I miss?" in a running meeting, the onboarding breadcrumb, stats in the
  tray menu, and a "Copy sign-in link" next to the browser button.
- **Annoyed:** nothing works without an account. The calendar ask is set up before sign-in. The
  app is 623 MB.

### OpenWhispr 1.12.8 (open source, dictation and meetings, local or cloud)
- **Stood out:** a "We recommend these settings" card reads the Mac (chip, memory) and picks one
  model per job with its size. A model that won't fit says "Not enough memory". The cloud and
  local cards list the local downsides honestly. Speaker popover: a sample quote, "3 turns · first
  at 0:00", name or email, "This is me", "Merge with…". "Import from another app" found
  Superwhisper and macOS Text Replacements on this Mac. The meeting prompt names the app holding
  the mic and offers **"Don't ask for <app>"**.
- **Steal:** the speaker quote popover, import from the app you leave, and "Don't ask for <app>"
  right in the prompt.
- **Annoyed:** a sign-in wall first; the way out is a small link. Home is crowded with banners
  ("2026 Wrapped", Pro, AI). Without a language model, a note's title is the raw first line
  ("[Speaker 1] 0:00 - 0:04 Good…"). The error toast with its fix button is gone in 3 s.

### Muesli 0.8.8 (local dictation and meetings, native)
- **Stood out:** the model downloads while onboarding goes on, shown in a slim banner ("7% · ~44s
  left"). The shortcut picker is a drawn keyboard, so you tap a keycap and nothing captures a stray
  key. Settings break down storage (models, audio, video, database, free space). There's a
  post-meeting hook (your script gets the meeting ID as JSON), auto-stop when the call ends, and
  "Import from Granola".
- **Steal:** the storage breakdown, the drawn-keyboard picker, and the post-meeting hook.
- **Annoyed:** the summary defaults to ChatGPT and fails as a page of text with no fix button.
  Imported meetings use Apple Speech, not the model you just picked. Speakers collapse into
  "Multiple speakers". There are "New" badges everywhere.

### Meetily 0.5.1 (local meeting notes, Tauri)
- **Stood out:** a box under the transcript, **"Add context for AI summary"** (people involved,
  goal). Summary language is set to Auto with up to 5 pinned languages. The import dialog shows a
  file card (length, size) and an editable title. When a summary can't run, the model dialog
  opens by itself next to the error.
- **Steal:** the per-meeting context box, Auto summary language with pinned languages, and the
  fix that opens next to the error.
- **Annoyed:** the macOS mic alert fires at first launch, before any explanation. Onboarding
  forces a 2.6 GB summary model with no choice. No speakers at all. The icon sidebar has no
  labels.

### Granola 7.97 (cloud meeting notes)
- **Stood out:** one screen, "Choose your work account" (Google, Microsoft or SSO); nothing works
  without one. The SSO button opens an email field in place. The app menu has "Quit" and "Quit
  Completely".
- **Steal:** "Quit" vs "Quit completely" makes it clear that meeting detection keeps running.
- **Annoyed:** it adds a login item at first launch, before sign-in, and starts capture services
  and a menu-bar icon with nothing to do.

### Yogurt 0.3.127 (local meeting notes, Electron)
- **Stood out:** the model downloads from the welcome screen on. Permissions are split into
  Required and Optional, each with what it *adds* ("Adds speaker names to your transcript").
  "Set up later" turns the skipped ones into a sidebar checklist, **"Finish setup (4)"**. Nine
  summary templates, each with a one-sentence "when this fits"; the AI picks one per meeting and
  you can switch it on the note. A share link is encrypted on the Mac and expires after 1, 7 or 30
  days, with the transcript left out by default. Import from Granola by account, CSV or API key,
  with the exact steps in Granola. Recording indicator: Pill, Notch or Off, plus "Hide from screen
  shares".
- **Steal:** the "Finish setup" checklist, templates picked by the AI with plain descriptions,
  and the expiring encrypted link.
- **Annoyed:** about 1.4 GB of extra models plus a 5.2 GB notes model download without asking.
  "Open at login" is on by default. It filled in the Mac account's full name as "(me)" without
  asking. Speaker turns drift by a sentence.

## Top 10 ideas for Sokki

Ranked by how much a user feels it compared with the effort. Effort: S = days, M = a week or
two, L = more. "Gap" refers to the gap list in [`competitors/README.md`](competitors/README.md#gap-list-what-several-competitors-have-and-sokki-lacks).
I checked each one against Sokki's English strings on `meetings` (00d3c1412) and left out ideas
Sokki already has: model download during setup, a vocabulary that learns, speaker names from Zoom
and Meet, merging speakers, a sample meeting, and "Transcribe file".

| # | Idea | Seen in | Sokki today | Effort | Gap |
|---|---|---|---|---|---|
| 1 | **"Set up later" plus a "Finish setup (n)" checklist.** Split permissions into required and optional, each with one line saying what it adds. Skipping never blocks; what's missing waits in the sidebar with its own button. | Yogurt, MacWhisper (asks in context), Muesli | Onboarding blocks on "Allow both to continue" (the same screen as Handy). | S | – (onboarding; fits "fix in place") |
| 2 | **Templates the AI picks itself.** A few note types (1:1, standup, sales call, interview, planning…), each with a one-sentence "when this fits". The model picks one; one click switches it on the note. | Yogurt; Granola and Meetily per vendor pages | One fixed note layout | M | #5 Note templates |
| 3 | **"Add context" box per meeting.** One sentence (who, goal) under the transcript that feeds the summary when it's written again. | Meetily | Not found | S | #5 (lighter version) |
| 4 | **"Don't ask for <app>" in the call prompt.** The prompt names the app using the mic, and one click mutes the prompt for that app. | OpenWhispr | The prompt says "Call in {app}" with Record and Not now; no "never for this app" | S | – (call detection) |
| 5 | **Import from the app you're leaving.** Detect Superwhisper, Wispr Flow or MacWhisper vocabulary and Granola notes on this Mac (or take a Granola CSV or API key), then one click. | OpenWhispr, Yogurt, Muesli, Superwhisper | Takes abbreviations from macOS only | M | #11 Import |
| 6 | **Export with a live preview: SRT, VTT, DOCX, PDF.** Choose a style and format as picture tiles, see exactly what gets written. | Spokenly, MacWhisper | Markdown only | M | #13 Export |
| 7 | **Dictation style picked per app, from ready bundles** ("Email", "Messaging", "Agents & terminals"), plus Return-to-send only in agents and terminals. | VoiceInk, Spokenly | Every dictation is cleaned the same way | M | #6 Styles per app |
| 8 | **"What did I miss?" during a live meeting.** One tap answers from the live transcript, with cited passages. | Wispr Flow (meeting notetaker) | Questions only through Claude Code, the skill or MCP | M | #2 Chat with meetings |
| 9 | **Speaker popover with a sample quote.** A sample quote, "3 turns · first at 0:00", "This is me", "Merge with…": you name a voice without listening. | OpenWhispr, Spokenly ("rename everywhere") | An 8-s voice sample to listen to; naming and merging exist | S | – (voices by name) |
| 10 | **Storage breakdown in Settings.** Models, meeting audio, screen video, transcripts, free space, each with a "clean up" button. | Muesli, Yogurt (models with size) | Not found | S | – |

**Also worth a look (smaller):** stats in the tray menu (words dictated, copy last; Wispr), a
hotkey picker drawn as a keyboard (Muesli, Superwhisper), Auto summary language with pinned
languages (Meetily), a Segments view next to the flowing transcript (MacWhisper), "Paste last
original" as a hotkey (VoiceInk), "Quit" vs "Quit completely" (Granola), and an encrypted share
link that expires (Yogurt; Sokki already sends notes itself, so it's only for people without
mail).

## Patterns to avoid (seen this week)

- Sales screens and countdowns before first use (MacWhisper), and banners crowding Home
  (OpenWhispr, Muesli).
- Large model downloads without asking or without sizes (MacWhisper, Meetily, Yogurt).
- A cloud default under a "stays on this Mac" promise (Spokenly). A cloud summary default in a
  local app that fails with no fix button (Muesli).
- A permission alert at first launch with no explanation (Meetily). A login item before sign-in
  (Granola, Yogurt).
- Steps that capture a key and can't be skipped (Superwhisper, OpenWhispr). One stray key press
  became a dictation hotkey during this test.

## Sources

Hands-on, 28 Dec 2026, versions as named above (Homebrew casks). Vendor pricing for Granola from
https://www.granola.ai/pricing, fetched 28 Dec 2026. Everything else was seen in the apps
themselves.
